use std::collections::BTreeSet;

use anyhow::{Result, ensure};
use serde_json::{Map, Value};

use sky_core::Sysroot;

use crate::{
    config, fail,
    model::{BackupExportRequest, ConfigData, ConfigImportRequest, EXPECTED_CONFIG_VERSION},
};

const NO_SETTINGS_VERSION: i64 = -100;

fn filter_keys(map: &mut Map<String, Value>, keep: &Option<Vec<String>>) {
    if let Some(keep) = keep {
        let keep: BTreeSet<&str> = keep.iter().map(String::as_str).collect();
        map.retain(|name, _| keep.contains(name.as_str()));
    }
}

fn filtered_copy(
    source: &Value,
    apps: &Option<Vec<String>>,
    templates: &Option<Vec<String>>,
    settings_templates: &Option<Vec<String>>,
) -> Value {
    let mut copy = source.clone();
    if let Some(object) = copy.as_object_mut() {
        if let Some(scope) = object.get_mut("scope").and_then(Value::as_object_mut) {
            filter_keys(scope, apps);
        }
        if let Some(map) = object.get_mut("templates").and_then(Value::as_object_mut) {
            filter_keys(map, templates);
        }
        if let Some(map) = object
            .get_mut("settingsTemplates")
            .and_then(Value::as_object_mut)
        {
            filter_keys(map, settings_templates);
        }
    }
    copy
}

pub fn export(
    sysroot: &Sysroot,
    installed: &BTreeSet<String>,
    request: BackupExportRequest,
) -> Result<String> {
    let dir = config::locate(sysroot).ok_or_else(|| {
        fail(
            "hma_not_installed",
            "HMA-OSS has no configuration to export yet",
        )
    })?;
    let mut value = config::read_value(&dir)?;
    value = filtered_copy(
        &value,
        &request.apps,
        &request.templates,
        &request.settings_templates,
    );
    if request.trim {
        config::prune_value(&mut value, installed);
    }
    config::clean_remnants(&mut value);
    crate::view::normalize_gids(&mut value);
    if !request.include_settings {
        let object = value.as_object_mut().expect("config object");
        let scope = object.remove("scope").unwrap_or_default();
        let templates = object.remove("templates").unwrap_or_default();
        let settings_templates = object.remove("settingsTemplates").unwrap_or_default();
        let mut slim = Map::new();
        slim.insert("configVersion".into(), Value::from(NO_SETTINGS_VERSION));
        slim.insert("templates".into(), templates);
        slim.insert("settingsTemplates".into(), settings_templates);
        slim.insert("scope".into(), scope);
        value = Value::Object(slim);
    }
    Ok(serde_json::to_string_pretty(&value)?)
}

fn put_if_absent(target: &mut Map<String, Value>, source: &Value, key: &str) {
    if let Some(source_map) = source.get(key).and_then(Value::as_object) {
        let slot = target
            .entry(key.to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !slot.is_object() {
            *slot = Value::Object(Map::new());
        }
        let slot = slot.as_object_mut().expect("object just ensured");
        for (name, entry) in source_map {
            slot.entry(name.clone()).or_insert_with(|| entry.clone());
        }
    }
}

pub fn import(
    sysroot: &Sysroot,
    module_installed: bool,
    installed: &BTreeSet<String>,
    request: ConfigImportRequest,
) -> Result<ConfigData> {
    ensure!(
        request.content.len() <= 4 * 1024 * 1024,
        fail("invalid_input", "import exceeds limit")
    );
    let parsed: Value = serde_json::from_str(&request.content).map_err(|error| {
        fail(
            "invalid_input",
            format!("imported configuration is damaged: {error}"),
        )
    })?;
    ensure!(
        parsed.is_object(),
        fail(
            "invalid_input",
            "imported configuration is not a JSON object"
        )
    );
    let mut imported = filtered_copy(
        &parsed,
        &request.apps,
        &request.templates,
        &request.settings_templates,
    );
    if request.trim {
        config::prune_value(&mut imported, installed);
    }
    let imported_version = imported
        .get("configVersion")
        .and_then(Value::as_i64)
        .unwrap_or(0);

    let dir = config::writable_dir(sysroot, module_installed)?;
    let mut current = config::read_value(&dir)?;

    // Append mode per category: current entries the import lacks survive.
    if !request.overwrite_apps
        || !request.overwrite_templates
        || !request.overwrite_settings_templates
    {
        let imported_object = imported.as_object_mut().expect("imported object");
        if !request.overwrite_apps {
            put_if_absent(imported_object, &current, "scope");
        }
        if !request.overwrite_templates {
            put_if_absent(imported_object, &current, "templates");
        }
        if !request.overwrite_settings_templates {
            put_if_absent(imported_object, &current, "settingsTemplates");
        }
    }

    let merged = if !request.include_settings || imported_version == NO_SETTINGS_VERSION {
        if let (Some(current_object), Some(imported_object)) =
            (current.as_object_mut(), imported.as_object())
        {
            for key in ["scope", "templates", "settingsTemplates"] {
                match imported_object.get(key) {
                    Some(value) => {
                        current_object.insert(key.to_string(), value.clone());
                    }
                    None => {
                        current_object.insert(key.to_string(), Value::Object(Map::new()));
                    }
                }
            }
        }
        current
    } else {
        imported
    };

    let object = merged
        .as_object()
        .ok_or_else(|| fail("config_invalid", "merged configuration is not an object"))?;
    let mut merged = merged.clone();
    let _ = object;
    merged.as_object_mut().expect("object checked").insert(
        "configVersion".to_string(),
        Value::from(EXPECTED_CONFIG_VERSION),
    );
    config::write(&dir, &merged)?;
    Ok(config::view(&merged))
}
