//! Template/settings-template saves, bulk scope writes, pruning and
//! remnant cleanup: the operations that rewrite cross-references
//! between scope entries, templates and settings templates.

use std::{fs, path::PathBuf};

use anyhow::{Result, ensure};
use serde_json::{Map, Value};

use sky_core::Sysroot;

use crate::{
    config::{
        DATA_PREFIX, apply_patch, default_app_object, mutate, object_mut, replacements_value,
        validate_package, validate_packages, validate_replacements, validate_template_name, view,
        writable_dir, write,
    },
    fail,
    model::{ConfigData, EXPECTED_CONFIG_VERSION},
};

fn string_array_mut<'a>(app: &'a mut Value, key: &str) -> &'a mut Vec<Value> {
    let object = app.as_object_mut().expect("app objects are ensured");
    let slot = object
        .entry(key.to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    if !slot.is_array() {
        *slot = Value::Array(Vec::new());
    }
    slot.as_array_mut().expect("array just ensured")
}

fn scope_object_mut(value: &mut Value) -> Result<&mut Map<String, Value>> {
    object_mut(value, "scope")
}

fn rename_template_refs(scope: &mut Map<String, Value>, key: &str, old: &str, new: &str) {
    for app in scope.values_mut() {
        let list = string_array_mut(app, key);
        for item in list.iter_mut() {
            if item.as_str() == Some(old) {
                *item = Value::String(new.to_string());
            }
        }
    }
}

fn sync_applied(
    scope: &mut Map<String, Value>,
    key: &str,
    name: &str,
    applied: &std::collections::BTreeSet<&str>,
) {
    for (package, app) in scope.iter_mut() {
        let list = string_array_mut(app, key);
        if applied.contains(package.as_str()) {
            if !list.iter().any(|item| item.as_str() == Some(name)) {
                list.push(Value::String(name.to_string()));
            }
        } else {
            list.retain(|item| item.as_str() != Some(name));
        }
    }
}

pub fn scope_bulk_set(
    sysroot: &Sysroot,
    module_installed: bool,
    packages: &[String],
    config: Option<crate::model::AppConfigPatch>,
) -> Result<ConfigData> {
    for package in packages {
        validate_package(package)?;
    }
    // Build the replacement object once: Kotlin defaults overlaid with
    // every field the wizard editor produced.
    let prepared = match &config {
        Some(patch) => {
            let mut merged = default_app_object();
            apply_patch(&mut merged, patch)?;
            Some(merged)
        }
        None => None,
    };
    mutate(sysroot, module_installed, |value| {
        if let Some(app) = &prepared {
            for key in ["applyTemplates", "applySettingTemplates"] {
                let map_key = if key == "applyTemplates" {
                    "templates"
                } else {
                    "settingsTemplates"
                };
                if let Some(refs) = app.get(key).and_then(Value::as_array) {
                    for reference in refs.iter().filter_map(Value::as_str) {
                        ensure!(
                            value
                                .get(map_key)
                                .and_then(Value::as_object)
                                .is_some_and(|map| map.contains_key(reference)),
                            fail(
                                "invalid_input",
                                format!("unknown template referenced by bulk update: {reference}")
                            )
                        );
                    }
                }
            }
        }
        let scope = scope_object_mut(value)?;
        for package in packages {
            match &prepared {
                Some(app) => {
                    scope.insert(package.clone(), app.clone());
                }
                None => {
                    scope.remove(package);
                }
            }
        }
        Ok(())
    })
}

pub fn template_save(
    sysroot: &Sysroot,
    module_installed: bool,
    request: crate::model::TemplateSaveRequest,
) -> Result<ConfigData> {
    validate_template_name(&request.name)?;
    validate_packages(&request.app_list)?;
    for package in &request.applied_packages {
        validate_package(package)?;
    }
    let name = request.name.trim().to_string();
    let old_name = request
        .old_name
        .as_deref()
        .map(str::trim)
        .filter(|old| !old.is_empty() && *old != name)
        .map(ToString::to_string);
    mutate(sysroot, module_installed, |value| {
        {
            let templates = object_mut(value, "templates")?;
            if let Some(old) = &old_name {
                ensure!(
                    templates.contains_key(old),
                    fail(
                        "invalid_input",
                        format!("template to rename not found: {old}")
                    )
                );
                ensure!(
                    !templates.contains_key(&name),
                    fail("invalid_input", format!("template already exists: {name}"))
                );
                let entry = templates.remove(old).expect("checked above");
                templates.insert(name.clone(), entry);
            } else if request.old_name.is_none() {
                ensure!(
                    !templates.contains_key(&name),
                    fail("invalid_input", format!("template already exists: {name}"))
                );
            }
            templates.insert(
                name.clone(),
                serde_json::json!({
                    "isWhitelist": request.is_whitelist,
                    "appList": request.app_list,
                }),
            );
        }
        if let Some(old) = &old_name {
            let scope = scope_object_mut(value)?;
            rename_template_refs(scope, "applyTemplates", old, &name);
        }
        let applied: std::collections::BTreeSet<&str> = request
            .applied_packages
            .iter()
            .map(String::as_str)
            .collect();
        let scope = scope_object_mut(value)?;
        sync_applied(scope, "applyTemplates", &name, &applied);
        Ok(())
    })
}

pub fn settings_template_save(
    sysroot: &Sysroot,
    module_installed: bool,
    request: crate::model::SettingsTemplateSaveRequest,
) -> Result<ConfigData> {
    validate_template_name(&request.name)?;
    validate_replacements(&request.items)?;
    for package in &request.applied_packages {
        validate_package(package)?;
    }
    let name = request.name.trim().to_string();
    let old_name = request
        .old_name
        .as_deref()
        .map(str::trim)
        .filter(|old| !old.is_empty() && *old != name)
        .map(ToString::to_string);
    mutate(sysroot, module_installed, |value| {
        {
            let templates = object_mut(value, "settingsTemplates")?;
            if let Some(old) = &old_name {
                ensure!(
                    templates.contains_key(old),
                    fail(
                        "invalid_input",
                        format!("settings template to rename not found: {old}")
                    )
                );
                ensure!(
                    !templates.contains_key(&name),
                    fail(
                        "invalid_input",
                        format!("settings template already exists: {name}")
                    )
                );
                let entry = templates.remove(old).expect("checked above");
                templates.insert(name.clone(), entry);
            } else if request.old_name.is_none() {
                ensure!(
                    !templates.contains_key(&name),
                    fail(
                        "invalid_input",
                        format!("settings template already exists: {name}")
                    )
                );
            }
            templates.insert(
                name.clone(),
                serde_json::json!({ "settingsList": replacements_value(&request.items) }),
            );
        }
        if let Some(old) = &old_name {
            let scope = scope_object_mut(value)?;
            rename_template_refs(scope, "applySettingTemplates", old, &name);
        }
        let applied: std::collections::BTreeSet<&str> = request
            .applied_packages
            .iter()
            .map(String::as_str)
            .collect();
        let scope = scope_object_mut(value)?;
        sync_applied(scope, "applySettingTemplates", &name, &applied);
        Ok(())
    })
}

pub fn settings_template_delete(
    sysroot: &Sysroot,
    module_installed: bool,
    name: &str,
) -> Result<ConfigData> {
    validate_template_name(name)?;
    let name = name.trim();
    mutate(sysroot, module_installed, |value| {
        if let Some(templates) = value
            .get_mut("settingsTemplates")
            .and_then(Value::as_object_mut)
        {
            templates.remove(name);
        }
        if let Some(scope) = value.get_mut("scope").and_then(Value::as_object_mut) {
            for app in scope.values_mut() {
                if let Some(list) = app
                    .get_mut("applySettingTemplates")
                    .and_then(Value::as_array_mut)
                {
                    list.retain(|item| item.as_str() != Some(name));
                }
            }
        }
        Ok(())
    })
}

/// Removes scope entries and list references for packages that are no
/// longer installed. Returns (removed scope entries, removed references).
pub fn prune_value(
    value: &mut Value,
    installed: &std::collections::BTreeSet<String>,
) -> (usize, usize) {
    let mut removed_scope = 0;
    let mut removed_refs = 0;
    if let Some(scope) = value.get_mut("scope").and_then(Value::as_object_mut) {
        let before = scope.len();
        scope.retain(|package, _| installed.contains(package));
        removed_scope = before - scope.len();
        for app in scope.values_mut() {
            for key in ["extraAppList", "extraOppositeAppList"] {
                if let Some(list) = app.get_mut(key).and_then(Value::as_array_mut) {
                    let before = list.len();
                    list.retain(|item| item.as_str().is_some_and(|pkg| installed.contains(pkg)));
                    removed_refs += before - list.len();
                }
            }
        }
    }
    if let Some(templates) = value.get_mut("templates").and_then(Value::as_object_mut) {
        for template in templates.values_mut() {
            if let Some(list) = template.get_mut("appList").and_then(Value::as_array_mut) {
                let before = list.len();
                list.retain(|item| item.as_str().is_some_and(|pkg| installed.contains(pkg)));
                removed_refs += before - list.len();
            }
        }
    }
    (removed_scope, removed_refs)
}

/// Mirrors upstream `cleanRemnantsFromConfig`: empty templates are
/// dropped and dangling template/preset references removed.
pub fn clean_remnants(value: &mut Value) {
    fn retain_nonempty(map: &mut Map<String, Value>, list_key: &str) {
        map.retain(|_, template| {
            template
                .get(list_key)
                .and_then(Value::as_array)
                .is_some_and(|list| !list.is_empty())
        });
    }
    if let Some(templates) = value.get_mut("templates").and_then(Value::as_object_mut) {
        retain_nonempty(templates, "appList");
    }
    if let Some(templates) = value
        .get_mut("settingsTemplates")
        .and_then(Value::as_object_mut)
    {
        retain_nonempty(templates, "settingsList");
    }
    let template_names: std::collections::BTreeSet<String> = value
        .get("templates")
        .and_then(Value::as_object)
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default();
    let setting_names: std::collections::BTreeSet<String> = value
        .get("settingsTemplates")
        .and_then(Value::as_object)
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default();
    fn clean_app_refs(
        app: &mut Value,
        template_names: &std::collections::BTreeSet<String>,
        setting_names: &std::collections::BTreeSet<String>,
    ) {
        for (key, allowed) in [
            ("applyTemplates", template_names),
            ("applySettingTemplates", setting_names),
        ] {
            if let Some(list) = app.get_mut(key).and_then(Value::as_array_mut) {
                list.retain(|item| item.as_str().is_some_and(|name| allowed.contains(name)));
            }
        }
        for (key, allowed) in [
            ("applyPresets", crate::presets::APP_PRESET_NAMES.as_slice()),
            (
                "applySettingsPresets",
                crate::presets::SETTINGS_PRESET_NAMES.as_slice(),
            ),
        ] {
            if let Some(list) = app.get_mut(key).and_then(Value::as_array_mut) {
                list.retain(|item| item.as_str().is_some_and(|name| allowed.contains(&name)));
            }
        }
    }
    if let Some(scope) = value.get_mut("scope").and_then(Value::as_object_mut) {
        for app in scope.values_mut() {
            clean_app_refs(app, &template_names, &setting_names);
        }
    }
    if let Some(default) = value
        .get_mut("defaultConfig")
        .filter(|default| default.is_object())
    {
        clean_app_refs(default, &template_names, &setting_names);
    }
}

pub fn reset_config(sysroot: &Sysroot, module_installed: bool) -> Result<ConfigData> {
    let dir = writable_dir(sysroot, module_installed)?;
    let value = serde_json::json!({ "configVersion": EXPECTED_CONFIG_VERSION });
    write(&dir, &value)?;
    Ok(view(&value))
}

pub fn locate_all(sysroot: &Sysroot) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for base in ["/data/misc", "/data/system"] {
        if let Ok(entries) = fs::read_dir(sysroot.path(base)) {
            for entry in entries.filter_map(Result::ok) {
                let path = entry.path();
                if path.is_dir()
                    && path
                        .file_name()
                        .is_some_and(|name| name.to_string_lossy().starts_with(DATA_PREFIX))
                {
                    dirs.push(path);
                }
            }
        }
    }
    dirs
}
