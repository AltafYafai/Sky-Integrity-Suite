//! Typed read view of the stored HMA-OSS configuration object.

use serde_json::Value;

use crate::{
    config::{bool_at, string_list},
    model::{AppConfigView, ConfigData, TemplateView},
};

fn replacement_list(template: Option<&Value>) -> Vec<crate::model::ReplacementView> {
    template
        .and_then(|template| template.get("settingsList"))
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|item| {
                    let name = item.get("name").and_then(Value::as_str)?;
                    Some(crate::model::ReplacementView {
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
                        connect_to_hook: bool_at(item, "connectToHook", false),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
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
        extra_settings: replacement_list(value.get("extraSettings")),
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
            data.settings_templates
                .insert(name.clone(), replacement_list(Some(template)));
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
        .map(|list| {
            list.iter()
                .filter_map(|item| {
                    Some(crate::model::HookItem {
                        class_name: item.get("className")?.as_str()?.to_string(),
                        method_name: item.get("methodName")?.as_str()?.to_string(),
                        argument_count: item
                            .get("argumentCount")
                            .and_then(Value::as_i64)
                            .unwrap_or(-1),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    data
}
