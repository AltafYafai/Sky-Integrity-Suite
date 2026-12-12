use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result, ensure};
use serde_json::{Map, Value};

use sky_core::{Sysroot, fs as core_fs};

use crate::{
    fail,
    model::{
        AppConfigPatch, AppConfigView, ConfigData, EXPECTED_CONFIG_VERSION, ReplacementView,
        ScopeSetRequest, SettingsPatch, TemplateSetRequest, TemplateView,
    },
};

const DATA_PREFIX: &str = "hide_my_applist";
/// Deterministic directory created on first write when the HMA service has
/// not created its own yet; the service adopts any `hide_my_applist*` dir.
const CREATED_DIR: &str = "hide_my_applist_skyintegritysuite";
const CONFIG_FILE: &str = "config.json";

/// Finds the HMA service data directory under the sysroot: the
/// `/data/misc/hide_my_applist_<random>` directory, falling back to the
/// legacy `/data/system` location the service migrates from on boot.
pub fn locate(sysroot: &Sysroot) -> Option<PathBuf> {
    for base in ["/data/misc", "/data/system"] {
        if let Some(dir) = scan(sysroot.path(base)) {
            return Some(dir);
        }
    }
    None
}

fn scan(base: PathBuf) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(&base)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_dir()
                && path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with(DATA_PREFIX))
        })
        .collect();
    // Prefer a directory that already holds the config; otherwise the first.
    dirs.sort_by_key(|path| path.join(CONFIG_FILE).is_file());
    dirs.pop()
}

pub fn config_path(dir: &Path) -> PathBuf {
    dir.join(CONFIG_FILE)
}

pub fn backup_path(dir: &Path) -> PathBuf {
    dir.join("config.json.bak")
}

/// Reads and parses `config.json`. A missing file yields an empty object so
/// callers can build the first config; a malformed file is an error rather
/// than silently resetting the user's hiding rules.
pub fn read_value(dir: &Path) -> Result<Value> {
    let path = config_path(dir);
    match fs::read_to_string(&path) {
        Ok(text) => {
            let value: Value = serde_json::from_str(&text).map_err(|error| {
                fail(
                    "config_invalid",
                    format!("cannot parse {}: {error}", path.display()),
                )
            })?;
            ensure!(
                value.is_object(),
                fail(
                    "config_invalid",
                    format!("{} is not a JSON object", path.display())
                )
            );
            Ok(value)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Value::Object(Map::new())),
        Err(error) => Err(error).with_context(|| format!("read {}", path.display())),
    }
}

fn install_writable_dir(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    // The service runs as the system uid and must create its log dir and
    // temp config next to ours. Best-effort on hosts without the uid.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::os::unix::fs::chown(dir, Some(1000), Some(1000));
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o771));
    }
    Ok(())
}

/// Backs up the current config and writes the new one in place, preserving
/// the file's owner and mode for the system_server reader.
fn write(dir: &Path, value: &Value) -> Result<()> {
    let path = config_path(dir);
    if path.exists() {
        core_fs::backup_copy(&path)?;
    }
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');
    core_fs::write_bytes_preserving(&path, text.as_bytes())?;
    // What we wrote must parse back; never leave the service a broken file.
    read_value(dir)?;
    Ok(())
}

/// Locates (or, when the module is installed, creates) the data directory.
fn writable_dir(sysroot: &Sysroot, module_installed: bool) -> Result<PathBuf> {
    if let Some(dir) = locate(sysroot) {
        return Ok(dir);
    }
    ensure!(
        module_installed,
        fail(
            "hma_not_installed",
            "HMA-OSS is not installed, so it has no configuration directory"
        )
    );
    let dir = sysroot.path("/data/misc").join(CREATED_DIR);
    install_writable_dir(&dir)?;
    Ok(dir)
}

fn object_mut<'a>(value: &'a mut Value, key: &str) -> Result<&'a mut Map<String, Value>> {
    let slot = value
        .as_object_mut()
        .ok_or_else(|| fail("config_invalid", "configuration is not a JSON object"))?
        .entry(key.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !slot.is_object() {
        *slot = Value::Object(Map::new());
    }
    Ok(slot.as_object_mut().expect("object just ensured"))
}

fn string_list(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn bool_at(value: &Value, key: &str, fallback: bool) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(fallback)
}

fn app_view(value: &Value) -> AppConfigView {
    let defaults = AppConfigView::default();
    AppConfigView {
        use_whitelist: bool_at(value, "useWhitelist", defaults.use_whitelist),
        exclude_system_apps: bool_at(value, "excludeSystemApps", defaults.exclude_system_apps),
        hide_installation_source: bool_at(
            value,
            "hideInstallationSource",
            defaults.hide_installation_source,
        ),
        hide_system_installation_source: bool_at(
            value,
            "hideSystemInstallationSource",
            defaults.hide_system_installation_source,
        ),
        exclude_target_installation_source: bool_at(
            value,
            "excludeTargetInstallationSource",
            defaults.exclude_target_installation_source,
        ),
        invert_activity_launch_protection: bool_at(
            value,
            "invertActivityLaunchProtection",
            defaults.invert_activity_launch_protection,
        ),
        exclude_vold_isolation: bool_at(
            value,
            "excludeVoldIsolation",
            defaults.exclude_vold_isolation,
        ),
        restricted_zygote_permissions: string_list(value, "restrictedZygotePermissions"),
        apply_templates: string_list(value, "applyTemplates"),
        apply_presets: string_list(value, "applyPresets"),
        apply_setting_templates: string_list(value, "applySettingTemplates"),
        apply_settings_presets: string_list(value, "applySettingsPresets"),
        extra_settings: value
            .get("extraSettings")
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new())),
        extra_app_list: string_list(value, "extraAppList"),
        extra_opposite_app_list: string_list(value, "extraOppositeAppList"),
    }
}

/// Converts a stored config object into the typed view the UI consumes.
pub fn view(value: &Value) -> ConfigData {
    let mut data = ConfigData {
        config_version: value.get("configVersion").and_then(Value::as_i64),
        detail_log: bool_at(value, "detailLog", false),
        error_only_log: bool_at(value, "errorOnlyLog", false),
        max_log_size: u32::try_from(
            value
                .get("maxLogSize")
                .and_then(Value::as_u64)
                .unwrap_or(512),
        )
        .unwrap_or(512),
        force_mount_data: bool_at(value, "forceMountData", true),
        disable_activity_launch_protection: bool_at(
            value,
            "disableActivityLaunchProtection",
            false,
        ),
        alt_app_data_isolation: bool_at(value, "altAppDataIsolation", false),
        alt_vold_app_data_isolation: bool_at(value, "altVoldAppDataIsolation", false),
        skip_system_app_data_isolation: bool_at(value, "skipSystemAppDataIsolation", true),
        default_config: value
            .get("defaultConfig")
            .filter(|v| !v.is_null())
            .map(app_view),
        ignored_packages_for_presets: string_list(value, "ignoredPackagesForPresets"),
        ..ConfigData::default()
    };
    if let Some(templates) = value.get("templates").and_then(Value::as_object) {
        for (name, template) in templates {
            data.templates.insert(
                name.clone(),
                TemplateView {
                    is_whitelist: bool_at(template, "isWhitelist", false),
                    app_list: string_list(template, "appList"),
                },
            );
        }
    }
    if let Some(templates) = value.get("settingsTemplates").and_then(Value::as_object) {
        for (name, template) in templates {
            let items = template
                .get("settingsList")
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .filter_map(|item| {
                            let name = item.get("name").and_then(Value::as_str)?;
                            Some(ReplacementView {
                                name: name.to_string(),
                                value: item
                                    .get("value")
                                    .and_then(Value::as_str)
                                    .map(ToString::to_string),
                                database: item
                                    .get("database")
                                    .and_then(Value::as_str)
                                    .unwrap_or("global")
                                    .to_string(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            data.settings_templates.insert(name.clone(), items);
        }
    }
    if let Some(scope) = value.get("scope").and_then(Value::as_object) {
        for (package, app) in scope {
            data.scope.insert(package.clone(), app_view(app));
        }
    }
    data.disabled_hooks = value
        .get("disabledHooks")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    data
}

fn validate_package(package: &str) -> Result<()> {
    ensure!(
        !package.is_empty()
            && package.len() <= 255
            && package
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')),
        fail("invalid_input", format!("invalid package name: {package}"))
    );
    Ok(())
}

fn validate_packages(packages: &[String]) -> Result<()> {
    for package in packages {
        validate_package(package)?;
    }
    Ok(())
}

fn validate_template_name(name: &str) -> Result<()> {
    let name = name.trim();
    ensure!(
        !name.is_empty() && name.len() <= 64 && name.chars().all(|c| !c.is_control()),
        fail("invalid_input", "template name must be 1-64 characters")
    );
    Ok(())
}

fn default_app_object() -> Value {
    serde_json::json!({
        "useWhitelist": false,
        "excludeSystemApps": true,
        "hideInstallationSource": false,
        "hideSystemInstallationSource": false,
        "excludeTargetInstallationSource": false,
        "invertActivityLaunchProtection": false,
        "excludeVoldIsolation": false,
        "restrictedZygotePermissions": [],
        "applyTemplates": [],
        "applyPresets": [],
        "applySettingTemplates": [],
        "applySettingsPresets": [],
        "extraSettings": { "settingsList": [] },
        "extraAppList": [],
        "extraOppositeAppList": []
    })
}

fn apply_patch(app: &mut Value, patch: &AppConfigPatch) -> Result<()> {
    if !app.is_object() {
        *app = default_app_object();
    }
    let object = app.as_object_mut().expect("object just ensured");
    let mut set_bool = |key: &str, value: &Option<bool>| {
        if let Some(value) = value {
            object.insert(key.to_string(), Value::Bool(*value));
        }
    };
    set_bool("useWhitelist", &patch.use_whitelist);
    set_bool("excludeSystemApps", &patch.exclude_system_apps);
    set_bool("hideInstallationSource", &patch.hide_installation_source);
    set_bool(
        "hideSystemInstallationSource",
        &patch.hide_system_installation_source,
    );
    set_bool(
        "excludeTargetInstallationSource",
        &patch.exclude_target_installation_source,
    );
    set_bool(
        "invertActivityLaunchProtection",
        &patch.invert_activity_launch_protection,
    );
    set_bool("excludeVoldIsolation", &patch.exclude_vold_isolation);
    let mut set_list = |key: &str, value: &Option<Vec<String>>| {
        if let Some(list) = value {
            object.insert(
                key.to_string(),
                Value::Array(list.iter().map(|s| Value::String(s.clone())).collect()),
            );
        }
    };
    set_list("applyTemplates", &patch.apply_templates);
    set_list("extraAppList", &patch.extra_app_list);
    set_list("extraOppositeAppList", &patch.extra_opposite_app_list);
    Ok(())
}

/// Read-modify-write the config: re-reads the file for every mutation so
/// edits made by the manager app since the UI last loaded are preserved.
fn mutate(
    sysroot: &Sysroot,
    module_installed: bool,
    change: impl FnOnce(&mut Value) -> Result<()>,
) -> Result<ConfigData> {
    let dir = writable_dir(sysroot, module_installed)?;
    let mut value = read_value(&dir)?;
    change(&mut value)?;
    {
        let object = value
            .as_object_mut()
            .ok_or_else(|| fail("config_invalid", "configuration is not a JSON object"))?;
        object
            .entry("configVersion".to_string())
            .or_insert_with(|| Value::from(EXPECTED_CONFIG_VERSION));
    }
    write(&dir, &value)?;
    Ok(view(&value))
}

pub fn scope_set(
    sysroot: &Sysroot,
    module_installed: bool,
    request: ScopeSetRequest,
) -> Result<ConfigData> {
    validate_package(&request.package)?;
    validate_packages(request.patch.extra_app_list.as_deref().unwrap_or(&[]))?;
    validate_packages(
        request
            .patch
            .extra_opposite_app_list
            .as_deref()
            .unwrap_or(&[]),
    )?;
    for name in request.patch.apply_templates.as_deref().unwrap_or(&[]) {
        validate_template_name(name)?;
    }
    mutate(sysroot, module_installed, |value| {
        if let Some(templates) = request.patch.apply_templates.as_deref() {
            for name in templates {
                ensure!(
                    value
                        .get("templates")
                        .and_then(Value::as_object)
                        .is_some_and(|map| map.contains_key(name)),
                    fail(
                        "invalid_input",
                        format!("unknown template referenced by scope update: {name}")
                    )
                );
            }
        }
        let scope = object_mut(value, "scope")?;
        let app = scope
            .entry(request.package.clone())
            .or_insert_with(default_app_object);
        apply_patch(app, &request.patch)
    })
}

pub fn scope_remove(
    sysroot: &Sysroot,
    module_installed: bool,
    package: &str,
) -> Result<ConfigData> {
    validate_package(package)?;
    mutate(sysroot, module_installed, |value| {
        if let Some(scope) = value.get_mut("scope").and_then(Value::as_object_mut) {
            scope.remove(package);
        }
        Ok(())
    })
}

pub fn template_set(
    sysroot: &Sysroot,
    module_installed: bool,
    request: TemplateSetRequest,
) -> Result<ConfigData> {
    validate_template_name(&request.name)?;
    validate_packages(&request.app_list)?;
    let name = request.name.trim().to_string();
    mutate(sysroot, module_installed, |value| {
        let templates = object_mut(value, "templates")?;
        templates.insert(
            name,
            serde_json::json!({
                "isWhitelist": request.is_whitelist,
                "appList": request.app_list,
            }),
        );
        Ok(())
    })
}

pub fn template_delete(
    sysroot: &Sysroot,
    module_installed: bool,
    name: &str,
) -> Result<ConfigData> {
    validate_template_name(name)?;
    let name = name.trim();
    mutate(sysroot, module_installed, |value| {
        if let Some(templates) = value.get_mut("templates").and_then(Value::as_object_mut) {
            templates.remove(name);
        }
        // Mirror upstream cleanRemnantsFromConfig: drop dangling references.
        if let Some(scope) = value.get_mut("scope").and_then(Value::as_object_mut) {
            for app in scope.values_mut() {
                if let Some(list) = app.get_mut("applyTemplates").and_then(Value::as_array_mut) {
                    list.retain(|item| item.as_str() != Some(name));
                }
            }
        }
        Ok(())
    })
}

pub fn settings_set(
    sysroot: &Sysroot,
    module_installed: bool,
    patch: SettingsPatch,
) -> Result<ConfigData> {
    if let Some(max_log_size) = patch.max_log_size {
        ensure!(
            (16..=4096).contains(&max_log_size),
            fail("invalid_input", "max_log_size must be between 16 and 4096")
        );
    }
    mutate(sysroot, module_installed, |value| {
        let object = value
            .as_object_mut()
            .ok_or_else(|| fail("config_invalid", "configuration is not a JSON object"))?;
        let mut set_bool = |key: &str, setting: &Option<bool>| {
            if let Some(setting) = setting {
                object.insert(key.to_string(), Value::Bool(*setting));
            }
        };
        set_bool("detailLog", &patch.detail_log);
        set_bool("errorOnlyLog", &patch.error_only_log);
        set_bool("forceMountData", &patch.force_mount_data);
        set_bool(
            "disableActivityLaunchProtection",
            &patch.disable_activity_launch_protection,
        );
        set_bool("altAppDataIsolation", &patch.alt_app_data_isolation);
        set_bool(
            "altVoldAppDataIsolation",
            &patch.alt_vold_app_data_isolation,
        );
        set_bool(
            "skipSystemAppDataIsolation",
            &patch.skip_system_app_data_isolation,
        );
        if let Some(max_log_size) = patch.max_log_size {
            object.insert("maxLogSize".to_string(), Value::from(max_log_size));
        }
        Ok(())
    })
}

pub fn restore_backup(sysroot: &Sysroot, module_installed: bool) -> Result<ConfigData> {
    let dir = writable_dir(sysroot, module_installed)?;
    let backup = backup_path(&dir);
    ensure!(
        backup.is_file(),
        fail(
            "backup_missing",
            "no previous HMA-OSS configuration backup exists"
        )
    );
    let text = fs::read_to_string(&backup).with_context(|| format!("read {}", backup.display()))?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| fail("config_invalid", format!("backup does not parse: {error}")))?;
    ensure!(
        value.is_object(),
        fail("config_invalid", "backup is not a JSON object")
    );
    write(&dir, &value)?;
    Ok(view(&value))
}

pub fn counts(value: &Value) -> (usize, usize, usize) {
    let len = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_object)
            .map_or(0, Map::len)
    };
    (len("scope"), len("templates"), len("settingsTemplates"))
}
