use std::{collections::BTreeSet, fs, path::Path};

use anyhow::{Result, ensure};
use serde_json::Value;

use sky_core::{Context, Sysroot, fs as core_fs};
use sky_platform::{
    exec,
    packages::{self, PackageFilter},
};

use crate::{
    config, fail,
    model::{
        AppData, ConfigData, EXPECTED_CONFIG_VERSION, MANAGER_PACKAGE, MODULE_ID, ModuleState,
        StatusData,
    },
};

fn module_prop(sysroot: &Sysroot, base: &str) -> Option<(String, String)> {
    let dir = sysroot.path(base).join(MODULE_ID);
    if !dir.is_dir() {
        return None;
    }
    let text = fs::read_to_string(dir.join("module.prop")).ok()?;
    let mut id = None;
    let mut version = String::new();
    let mut version_code = String::new();
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("id=") {
            id = Some(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("version=") {
            version = value.trim().to_string();
        } else if let Some(value) = line.strip_prefix("versionCode=") {
            version_code = value.trim().to_string();
        }
    }
    (id.as_deref() == Some(MODULE_ID)).then_some((version, version_code))
}

pub fn module_state(sysroot: &Sysroot) -> ModuleState {
    let active = module_prop(sysroot, "/data/adb/modules");
    let pending = sysroot
        .path("/data/adb/modules_update")
        .join(MODULE_ID)
        .is_dir();
    let dir = sysroot.path("/data/adb/modules").join(MODULE_ID);
    let installed = active.is_some() || pending;
    let disabled = dir.join("disable").exists();
    let removed = dir.join("remove").exists();
    let (version, version_code) = active.unwrap_or_default();
    ModuleState {
        installed,
        enabled: installed && !disabled && !removed,
        pending_update: pending,
        version: (!version.is_empty()).then_some(version),
        version_code: (!version_code.is_empty()).then_some(version_code),
    }
}

fn bundled_version(ctx: &Context) -> Option<String> {
    let text = core_fs::read_optional(&ctx.paths.root.join("hma-oss/build.json"))
        .ok()
        .flatten()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value
        .get("tag")
        .and_then(Value::as_str)
        .map(ToString::to_string)
}

pub(crate) fn work_mode(dir: Option<&Path>) -> String {
    let Some(dir) = dir else {
        return "unknown".into();
    };
    let Ok(Some(text)) = core_fs::read_optional(&dir.join("status.json")) else {
        return "unknown".into();
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return "unknown".into();
    };
    match value.get("workMode").and_then(Value::as_i64) {
        Some(1) => "ok",
        Some(2) => "no_hooks",
        Some(3) => "loading",
        Some(4) => "crashed",
        _ => "unknown",
    }
    .into()
}

pub fn status(ctx: &Context) -> Result<StatusData> {
    let module = module_state(&ctx.sysroot);
    let dir = config::locate(&ctx.sysroot);
    let mut config_error = None;
    let mut config_version = None;
    let (scoped, templates, settings_templates) = match &dir {
        Some(dir) => match config::read_value(dir) {
            Ok(value) => {
                config_version = value.get("configVersion").and_then(Value::as_i64);
                config::counts(&value)
            }
            Err(error) => {
                config_error = Some(format!("{error:#}"));
                (0, 0, 0)
            }
        },
        None => (0, 0, 0),
    };
    Ok(StatusData {
        backup_present: dir
            .as_deref()
            .is_some_and(|dir| config::backup_path(dir).is_file()),
        config_present: dir
            .as_deref()
            .is_some_and(|dir| config::config_path(dir).is_file()),
        data_dir: dir.as_deref().map(|dir| ctx.sysroot.display_path(dir)),
        manager_installed: !exec::stdout_or_empty("pm", &["path", MANAGER_PACKAGE]).is_empty(),
        module,
        bundled_version: bundled_version(ctx),
        config_error,
        config_version,
        expected_config_version: EXPECTED_CONFIG_VERSION,
        work_mode: work_mode(dir.as_deref()),
        scoped_apps: scoped,
        templates,
        settings_templates,
        filter_total: dir
            .as_deref()
            .and_then(|dir| crate::diagnostics::read_stats(dir).ok())
            .map_or(0, |stats| stats.total),
        system_app_data_isolation: Some(parse_bool_prop("persist.zygote.app_data_isolation", true)),
        system_vold_data_isolation: Some(parse_bool_prop(
            "persist.sys.vold_app_data_isolation_enabled",
            false,
        )),
    })
}

/// Short line for `skyd describe`; reads only `status.json`, never `pm`.
pub fn status_line(ctx: &Context) -> Option<String> {
    let dir = config::locate(&ctx.sysroot)?;
    let mode = work_mode(Some(&dir));
    (mode != "unknown").then(|| format!("HMA-OSS: {mode}"))
}

pub fn apps() -> Vec<AppData> {
    let mut seen = BTreeSet::new();
    let mut apps = Vec::new();
    for (filter, system) in [(PackageFilter::User, false), (PackageFilter::System, true)] {
        for package_name in packages::list(filter) {
            if seen.insert(package_name.clone()) {
                apps.push(AppData {
                    package_name,
                    system,
                });
            }
        }
    }
    apps
}

pub fn config_data(ctx: &Context) -> Result<ConfigData> {
    match config::locate(&ctx.sysroot) {
        Some(dir) => Ok(config::view(&config::read_value(&dir)?)),
        None => Ok(ConfigData::default()),
    }
}

pub(crate) fn installed(ctx: &Context) -> bool {
    module_state(&ctx.sysroot).installed
}

pub fn scope_set(ctx: &Context, request: crate::model::ScopeSetRequest) -> Result<ConfigData> {
    config::scope_set(&ctx.sysroot, installed(ctx), request)
}

pub fn scope_remove(ctx: &Context, package: &str) -> Result<ConfigData> {
    config::scope_remove(&ctx.sysroot, installed(ctx), package)
}

pub fn template_set(
    ctx: &Context,
    request: crate::model::TemplateSetRequest,
) -> Result<ConfigData> {
    config::template_set(&ctx.sysroot, installed(ctx), request)
}

pub fn template_delete(ctx: &Context, name: &str) -> Result<ConfigData> {
    config::template_delete(&ctx.sysroot, installed(ctx), name)
}

pub fn settings_set(ctx: &Context, patch: crate::model::SettingsPatch) -> Result<ConfigData> {
    config::settings_set(&ctx.sysroot, installed(ctx), patch)
}

pub fn restore_backup(ctx: &Context) -> Result<ConfigData> {
    config::restore_backup(&ctx.sysroot, installed(ctx))
}

pub fn set_module_enabled(ctx: &Context, enabled: bool) -> Result<crate::model::ModuleToggleData> {
    let dir = ctx.sysroot.path("/data/adb/modules").join(MODULE_ID);
    ensure!(
        dir.is_dir(),
        fail("hma_not_installed", "HMA-OSS module is not installed")
    );
    let flag = dir.join("disable");
    if enabled {
        let _ = fs::remove_file(&flag);
    } else {
        core_fs::write_string_atomic(&flag, "")?;
    }
    Ok(crate::model::ModuleToggleData {
        module: module_state(&ctx.sysroot),
        reboot_required: true,
    })
}

fn parse_bool_prop(name: &str, default: bool) -> bool {
    match sky_platform::props::get(name).trim() {
        "true" => true,
        "false" => false,
        _ => default,
    }
}

pub use crate::diagnostics::{
    app_launch, app_users, backup_export, clean_env, config_import, diagnose, hooks_data,
    input_methods, logs, logs_clear, migrate_conflict, presets_data, prune, reset, scope_bulk_set,
    settings_keys, settings_template_delete, settings_template_save, stats, stats_clear,
    template_save, uninstall_conflict,
};
