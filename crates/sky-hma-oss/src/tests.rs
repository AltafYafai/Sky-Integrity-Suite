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
    fs::write(data.join("log/runtime.log"), "one\ntwo\nthree\n").unwrap();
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
    let logs = service::logs(&fixture.ctx, 2)?;
    assert_eq!(logs.lines, ["two", "three"]);
    assert_eq!(logs.total_lines, 3);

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
        "disabledHooks": [{ "className": "x", "argumentCount": 1 }]
    });
    let fixture = fixture(value.clone());
    let view = service::config_data(&fixture.ctx).unwrap();
    assert_eq!(view.settings_templates["dev-options"].len(), 2);
    assert_eq!(view.settings_templates["dev-options"][1].database, "global");
    assert_eq!(view.disabled_hooks, 1);
    assert!(view.force_mount_data);
}
