use std::fs;

use anyhow::Result;
use serde_json::{Value, json};
use sky_core::{AppPaths, Context, Sysroot};

use crate::{
    config,
    model::{ScopeSetRequest, SettingsPatch, TemplateSetRequest},
    service,
};

struct Fixture {
    _temp: tempfile::TempDir,
    ctx: Context,
    sysroot: std::path::PathBuf,
}

fn fixture(config: Value) -> Fixture {
    let temp = tempfile::tempdir().unwrap();
    let sysroot = temp.path().join("sys");
    let root = temp.path().join("module");
    fs::create_dir_all(root.join("hma-oss")).unwrap();
    fs::write(root.join("hma-oss/build.json"), r#"{"tag":"oss-179"}"#).unwrap();
    let module = sysroot.join("data/adb/modules/hma_oss_zygisk");
    fs::create_dir_all(&module).unwrap();
    fs::write(
        module.join("module.prop"),
        "id=hma_oss_zygisk\nversion=oss-179\nversionCode=179\n",
    )
    .unwrap();
    let data = sysroot.join("data/misc/hide_my_applist_abc123");
    fs::create_dir_all(data.join("log")).unwrap();
    fs::write(
        data.join("config.json"),
        serde_json::to_string_pretty(&config).unwrap(),
    )
    .unwrap();
    fs::write(
        data.join("status.json"),
        r#"{"workMode":1,"managerUid":10234}"#,
    )
    .unwrap();
    fs::write(
        data.join("log/runtime.log"),
        "[DEBUG] <01-01 00:00:01> (Tag) one\n[ INFO] <01-01 00:00:02> (Tag) two\ncontinued\n[ERROR] <01-01 00:00:03> (Tag) three\n",
    )
    .unwrap();
    let paths = AppPaths::for_root(&root, &temp.path().join("data"));
    Fixture {
        ctx: Context {
            paths,
            sysroot: Sysroot::new(&sysroot),
        },
        sysroot,
        _temp: temp,
    }
}

fn sample_config() -> Value {
    json!({
        "configVersion": 95,
        "detailLog": false,
        "maxLogSize": 512,
        "forceMountData": true,
        "futureField": { "keep": true },
        "templates": {
            "root-apps": { "isWhitelist": false, "appList": ["com.topjohnwu.magisk"] },
            "empty-apps": { "isWhitelist": false, "appList": ["com.example"] }
        },
        "scope": {
            "com.example.app": {
                "useWhitelist": false,
                "excludeSystemApps": true,
                "applyTemplates": ["root-apps"],
                "applyPresets": ["some-preset"],
                "extraAppList": ["com.hidden.one"],
                "futureAppField": 7
            }
        }
    })
}

fn read_config(fixture: &Fixture) -> Value {
    let dir = config::locate(&fixture.ctx.sysroot).unwrap();
    config::read_value(&dir).unwrap()
}

#[test]
fn status_reports_module_service_and_counts() -> Result<()> {
    let fixture = fixture(sample_config());
    let status = service::status(&fixture.ctx)?;
    assert!(status.module.installed);
    assert!(status.module.enabled);
    assert_eq!(status.bundled_version.as_deref(), Some("oss-179"));
    assert_eq!(status.work_mode, "ok");
    assert_eq!(status.config_version, Some(95));
    assert_eq!(status.scoped_apps, 1);
    assert_eq!(status.templates, 2);
    assert!(status.config_present);
    assert!(
        status
            .data_dir
            .as_deref()
            .unwrap()
            .ends_with("hide_my_applist_abc123")
    );
    Ok(())
}

#[test]
fn scope_set_merges_and_preserves_unknown_fields() -> Result<()> {
    let fixture = fixture(sample_config());
    let view = service::scope_set(
        &fixture.ctx,
        ScopeSetRequest {
            package: "com.example.app".into(),
            patch: crate::model::AppConfigPatch {
                use_whitelist: Some(true),
                hide_installation_source: Some(true),
                ..Default::default()
            },
        },
    )?;
    let app = &view.scope["com.example.app"];
    assert!(app.use_whitelist);
    assert!(app.hide_installation_source);
    assert_eq!(app.apply_presets, ["some-preset"]);
    let stored = read_config(&fixture);
    assert_eq!(stored["futureField"]["keep"], true);
    assert_eq!(stored["scope"]["com.example.app"]["futureAppField"], 7);
    // The previous file was backed up before the write.
    let dir = config::locate(&fixture.ctx.sysroot).unwrap();
    assert!(config::backup_path(&dir).is_file());
    Ok(())
}

#[test]
fn scope_set_creates_defaults_for_new_app() -> Result<()> {
    let fixture = fixture(sample_config());
    service::scope_set(
        &fixture.ctx,
        ScopeSetRequest {
            package: "org.example.new".into(),
            patch: crate::model::AppConfigPatch {
                extra_app_list: Some(vec!["com.hidden.two".into()]),
                ..Default::default()
            },
        },
    )?;
    let stored = read_config(&fixture);
    let app = &stored["scope"]["org.example.new"];
    assert_eq!(app["useWhitelist"], false);
    assert_eq!(app["excludeSystemApps"], true);
    assert_eq!(app["extraAppList"][0], "com.hidden.two");
    Ok(())
}

#[test]
fn scope_set_rejects_dangling_template_and_bad_package() {
    let fixture = fixture(sample_config());
    let dangling = service::scope_set(
        &fixture.ctx,
        ScopeSetRequest {
            package: "com.example.app".into(),
            patch: crate::model::AppConfigPatch {
                apply_templates: Some(vec!["missing-template".into()]),
                ..Default::default()
            },
        },
    );
    assert!(dangling.is_err());
    let bad = service::scope_set(
        &fixture.ctx,
        ScopeSetRequest {
            package: "not a package".into(),
            patch: Default::default(),
        },
    );
    assert!(bad.is_err());
}

#[test]
fn restricted_gids_round_trip_as_numbers_and_heal_strings() -> Result<()> {
    // On disk the service expects List<Int>; the API carries strings.
    let mut config = sample_config();
    config["scope"]["com.example.app"]["restrictedZygotePermissions"] = json!(["1015", 3003]);
    config["defaultConfig"] = json!({ "restrictedZygotePermissions": ["1023"] });
    let fixture = fixture(config);
    let view = service::config_data(&fixture.ctx)?;
    assert_eq!(
        view.scope["com.example.app"].restricted_zygote_permissions,
        ["1015", "3003"]
    );

    // Saving from the editor writes numbers, and the write chokepoint
    // heals the untouched defaultConfig entry too.
    service::scope_set(
        &fixture.ctx,
        ScopeSetRequest {
            package: "com.example.app".into(),
            patch: crate::model::AppConfigPatch {
                restricted_zygote_permissions: Some(vec!["1015".into(), "3009".into()]),
                ..Default::default()
            },
        },
    )?;
    let stored = read_config(&fixture);
    assert_eq!(
        stored["scope"]["com.example.app"]["restrictedZygotePermissions"],
        json!([1015, 3009])
    );
    assert_eq!(
        stored["defaultConfig"]["restrictedZygotePermissions"],
        json!([1023])
    );

    // Non-numeric entries are rejected instead of corrupting the file.
    let bad = service::scope_set(
        &fixture.ctx,
        ScopeSetRequest {
            package: "com.example.app".into(),
            patch: crate::model::AppConfigPatch {
                restricted_zygote_permissions: Some(vec!["inet".into()]),
                ..Default::default()
            },
        },
    );
    assert!(bad.is_err());
    Ok(())
}

#[test]
fn template_delete_strips_scope_references() -> Result<()> {
    let fixture = fixture(sample_config());
    let view = service::template_delete(&fixture.ctx, "root-apps")?;
    assert!(!view.templates.contains_key("root-apps"));
    assert!(view.scope["com.example.app"].apply_templates.is_empty());
    Ok(())
}

#[test]
fn template_set_validates_and_stores() -> Result<()> {
    let fixture = fixture(sample_config());
    let view = service::template_set(
        &fixture.ctx,
        TemplateSetRequest {
            name: "detectors".into(),
            is_whitelist: true,
            app_list: vec!["com.example.detector".into()],
        },
    )?;
    assert!(view.templates["detectors"].is_whitelist);
    assert_eq!(
        view.templates["detectors"].app_list,
        ["com.example.detector"]
    );
    Ok(())
}

#[test]
fn settings_patch_is_partial_and_bounded() -> Result<()> {
    let fixture = fixture(sample_config());
    let view = service::settings_set(
        &fixture.ctx,
        SettingsPatch {
            detail_log: Some(true),
            ..Default::default()
        },
    )?;
    assert!(view.detail_log);
    assert_eq!(view.max_log_size, 512);
    let stored = read_config(&fixture);
    assert_eq!(stored["futureField"]["keep"], true);
    assert!(
        service::settings_set(
            &fixture.ctx,
            SettingsPatch {
                max_log_size: Some(10_000),
                ..Default::default()
            }
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn module_toggle_flips_disable_flag() -> Result<()> {
    let fixture = fixture(sample_config());
    let off = service::set_module_enabled(&fixture.ctx, false)?;
    assert!(!off.module.enabled);
    assert!(off.reboot_required);
    let flag = fixture
        .sysroot
        .join("data/adb/modules/hma_oss_zygisk/disable");
    assert!(flag.is_file());
    let on = service::set_module_enabled(&fixture.ctx, true)?;
    assert!(on.module.enabled);
    assert!(!flag.exists());
    Ok(())
}

#[test]
fn logs_tail_and_backup_restore() -> Result<()> {
    let fixture = fixture(sample_config());
    let logs = service::logs(&fixture.ctx, 2, 0, false)?;
    assert_eq!(logs.total_entries, 3);
    assert_eq!(logs.entries[0].message, "two\ncontinued");
    assert_eq!(logs.entries[1].level, "ERROR");
    let errors = service::logs(&fixture.ctx, 10, 3, true)?;
    assert_eq!(errors.entries.len(), 1);
    assert_eq!(errors.entries[0].message, "three");

    service::scope_remove(&fixture.ctx, "com.example.app")?;
    let view = service::restore_backup(&fixture.ctx)?;
    // The backup holds the config from before the removal.
    assert!(view.scope.contains_key("com.example.app"));
    Ok(())
}

#[test]
fn missing_config_is_an_error_for_writes_without_module() {
    let temp = tempfile::tempdir().unwrap();
    let sysroot = temp.path().join("sys");
    fs::create_dir_all(&sysroot).unwrap();
    let ctx = Context {
        paths: AppPaths::for_root(temp.path(), temp.path()),
        sysroot: Sysroot::new(&sysroot),
    };
    let status = service::status(&ctx).unwrap();
    assert!(!status.module.installed);
    assert_eq!(status.work_mode, "unknown");
    assert!(service::scope_remove(&ctx, "com.example.app").is_err());
}

#[test]
fn view_reads_settings_templates_and_defaults() {
    let value = json!({
        "settingsTemplates": {
            "dev-options": {
                "settingsList": [
                    { "name": "adb_enabled", "value": "0", "database": "global" },
                    { "name": "development_settings_enabled", "value": null }
                ]
            }
        },
        "disabledHooks": [{ "className": "x", "methodName": "y", "argumentCount": 1 }]
    });
    let fixture = fixture(value.clone());
    let view = service::config_data(&fixture.ctx).unwrap();
    assert_eq!(view.settings_templates["dev-options"].len(), 2);
    assert_eq!(view.settings_templates["dev-options"][1].database, "global");
    assert_eq!(view.disabled_hooks.len(), 1);
    assert_eq!(view.disabled_hooks[0].class_name, "x");
    assert!(view.force_mount_data);
}

#[test]
fn template_save_renames_and_syncs_applied_apps() -> Result<()> {
    let fixture = fixture(sample_config());
    let view = service::template_save(
        &fixture.ctx,
        crate::model::TemplateSaveRequest {
            old_name: Some("root-apps".into()),
            name: "superuser".into(),
            is_whitelist: false,
            app_list: vec!["com.topjohnwu.magisk".into(), "me.weishu.kernelsu".into()],
            applied_packages: vec!["com.example.app".into()],
        },
    )?;
    assert!(!view.templates.contains_key("root-apps"));
    assert_eq!(view.templates["superuser"].app_list.len(), 2);
    assert_eq!(view.scope["com.example.app"].apply_templates, ["superuser"]);
    // Duplicate names on create are rejected.
    assert!(
        service::template_save(
            &fixture.ctx,
            crate::model::TemplateSaveRequest {
                old_name: None,
                name: "superuser".into(),
                is_whitelist: false,
                app_list: vec![],
                applied_packages: vec![],
            }
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn settings_template_save_and_bulk_set() -> Result<()> {
    let fixture = fixture(sample_config());
    let view = service::settings_template_save(
        &fixture.ctx,
        crate::model::SettingsTemplateSaveRequest {
            old_name: None,
            name: "no-dev".into(),
            items: vec![crate::model::ReplacementItemInput {
                name: "adb_enabled".into(),
                value: Some("0".into()),
                database: "global".into(),
                connect_to_hook: false,
            }],
            applied_packages: vec!["com.example.app".into()],
        },
    )?;
    assert_eq!(view.settings_templates["no-dev"][0].name, "adb_enabled");
    assert_eq!(
        view.scope["com.example.app"].apply_setting_templates,
        ["no-dev"]
    );

    let bulk = service::scope_bulk_set(
        &fixture.ctx,
        &["com.example.a".into(), "com.example.b".into()],
        Some(crate::model::AppConfigPatch {
            use_whitelist: Some(true),
            extra_app_list: Some(vec!["com.hidden".into()]),
            ..Default::default()
        }),
    )?;
    assert!(bulk.scope["com.example.a"].use_whitelist);
    assert_eq!(bulk.scope["com.example.b"].extra_app_list, ["com.hidden"]);
    // Bulk config fills omitted fields with Kotlin defaults.
    assert!(bulk.scope["com.example.a"].exclude_system_apps);
    let cleared = service::scope_bulk_set(&fixture.ctx, &["com.example.a".into()], None)?;
    assert!(!cleared.scope.contains_key("com.example.a"));
    Ok(())
}

#[test]
fn settings_default_config_hooks_and_ignored() -> Result<()> {
    let fixture = fixture(sample_config());
    let view = service::settings_set(
        &fixture.ctx,
        crate::model::SettingsPatch {
            default_config: Some(Some(crate::model::AppConfigPatch {
                use_whitelist: Some(true),
                ..Default::default()
            })),
            disabled_hooks: Some(vec![crate::model::HookItem {
                class_name: "com.example.Service".into(),
                method_name: "check".into(),
                argument_count: 2,
            }]),
            ignored_packages_for_presets: Some(vec!["com.ignored.app".into()]),
            ..Default::default()
        },
    )?;
    assert!(view.default_config.as_ref().unwrap().use_whitelist);
    assert_eq!(view.disabled_hooks.len(), 1);
    assert_eq!(view.ignored_packages_for_presets, ["com.ignored.app"]);
    let cleared = service::settings_set(
        &fixture.ctx,
        crate::model::SettingsPatch {
            default_config: Some(None),
            ..Default::default()
        },
    )?;
    assert!(cleared.default_config.is_none());
    Ok(())
}

#[test]
fn backup_export_filters_and_import_merges() -> Result<()> {
    let fixture = fixture(sample_config());
    let exported = service::backup_export(
        &fixture.ctx,
        crate::model::BackupExportRequest {
            include_settings: false,
            trim: false,
            apps: Some(vec!["com.example.app".into()]),
            templates: None,
            settings_templates: None,
        },
    )?;
    let parsed: Value = serde_json::from_str(&exported)?;
    assert_eq!(parsed["configVersion"], -100);
    assert!(parsed.get("detailLog").is_none());
    assert!(parsed["scope"].get("com.example.app").is_some());

    // Append mode keeps current-only scope entries.
    let imported = service::config_import(
        &fixture.ctx,
        crate::model::ConfigImportRequest {
            content: exported,
            include_settings: false,
            overwrite_apps: false,
            overwrite_templates: true,
            overwrite_settings_templates: true,
            trim: false,
            apps: None,
            templates: None,
            settings_templates: None,
        },
    )?;
    assert!(imported.scope.contains_key("com.example.app"));
    assert_eq!(imported.config_version, Some(95));

    // Damaged imports are rejected without touching the file.
    assert!(
        service::config_import(
            &fixture.ctx,
            crate::model::ConfigImportRequest {
                content: "{broken".into(),
                include_settings: true,
                overwrite_apps: true,
                overwrite_templates: true,
                overwrite_settings_templates: true,
                trim: false,
                apps: None,
                templates: None,
                settings_templates: None,
            }
        )
        .is_err()
    );
    Ok(())
}
