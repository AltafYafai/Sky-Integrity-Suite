use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// `CONFIG_VERSION` of the bundled HMA-OSS release (oss-179,
/// `components/hma-oss/build.gradle.kts`). Bump together with the pin.
pub const EXPECTED_CONFIG_VERSION: i64 = 95;
pub const MODULE_ID: &str = "hma_oss_zygisk";
pub const MANAGER_PACKAGE: &str = "org.frknkrc44.hma_oss";

#[derive(Debug, Clone, Serialize)]
pub struct ModuleState {
    pub installed: bool,
    pub enabled: bool,
    pub pending_update: bool,
    pub version: Option<String>,
    pub version_code: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusData {
    pub module: ModuleState,
    /// Bundled HMA-OSS tag from `hma-oss/build.json` in our own module dir.
    pub bundled_version: Option<String>,
    /// Device path of the HMA data directory, when the service created one.
    pub data_dir: Option<String>,
    pub config_present: bool,
    pub config_error: Option<String>,
    pub config_version: Option<i64>,
    pub expected_config_version: i64,
    /// `ok`, `no_hooks`, `loading`, `crashed` or `unknown` (status.json workMode).
    pub work_mode: String,
    pub manager_installed: bool,
    pub scoped_apps: usize,
    pub templates: usize,
    pub settings_templates: usize,
    pub backup_present: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct AppData {
    pub package_name: String,
    pub system: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConfigData {
    pub config_version: Option<i64>,
    pub detail_log: bool,
    pub error_only_log: bool,
    pub max_log_size: u32,
    pub force_mount_data: bool,
    pub disable_activity_launch_protection: bool,
    pub alt_app_data_isolation: bool,
    pub alt_vold_app_data_isolation: bool,
    pub skip_system_app_data_isolation: bool,
    pub default_config: Option<AppConfigView>,
    pub ignored_packages_for_presets: Vec<String>,
    pub templates: BTreeMap<String, TemplateView>,
    pub settings_templates: BTreeMap<String, Vec<ReplacementView>>,
    pub scope: BTreeMap<String, AppConfigView>,
    pub disabled_hooks: usize,
}

impl Default for ConfigData {
    fn default() -> Self {
        Self {
            config_version: None,
            detail_log: false,
            error_only_log: false,
            max_log_size: 512,
            force_mount_data: true,
            disable_activity_launch_protection: false,
            alt_app_data_isolation: false,
            alt_vold_app_data_isolation: false,
            skip_system_app_data_isolation: true,
            default_config: None,
            ignored_packages_for_presets: Vec::new(),
            templates: BTreeMap::new(),
            settings_templates: BTreeMap::new(),
            scope: BTreeMap::new(),
            disabled_hooks: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateView {
    pub is_whitelist: bool,
    pub app_list: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReplacementView {
    pub name: String,
    pub value: Option<String>,
    pub database: String,
}

/// Typed view of one Kotlin `JsonConfig.AppConfig`. Fields this UI does not
/// edit (`extra_settings`, presets, restricted permissions) pass through so
/// round-tripping a patch never drops them.
#[derive(Debug, Clone, Serialize)]
pub struct AppConfigView {
    pub use_whitelist: bool,
    pub exclude_system_apps: bool,
    pub hide_installation_source: bool,
    pub hide_system_installation_source: bool,
    pub exclude_target_installation_source: bool,
    pub invert_activity_launch_protection: bool,
    pub exclude_vold_isolation: bool,
    pub restricted_zygote_permissions: Vec<String>,
    pub apply_templates: Vec<String>,
    pub apply_presets: Vec<String>,
    pub apply_setting_templates: Vec<String>,
    pub apply_settings_presets: Vec<String>,
    pub extra_settings: Value,
    pub extra_app_list: Vec<String>,
    pub extra_opposite_app_list: Vec<String>,
}

impl Default for AppConfigView {
    fn default() -> Self {
        Self {
            use_whitelist: false,
            exclude_system_apps: true,
            hide_installation_source: false,
            hide_system_installation_source: false,
            exclude_target_installation_source: false,
            invert_activity_launch_protection: false,
            exclude_vold_isolation: false,
            restricted_zygote_permissions: Vec::new(),
            apply_templates: Vec::new(),
            apply_presets: Vec::new(),
            apply_setting_templates: Vec::new(),
            apply_settings_presets: Vec::new(),
            extra_settings: Value::Object(Default::default()),
            extra_app_list: Vec::new(),
            extra_opposite_app_list: Vec::new(),
        }
    }
}

/// Partial per-app edit. Only fields present in the request are written;
/// everything else in the stored object (including unknown future fields)
/// is preserved.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AppConfigPatch {
    pub use_whitelist: Option<bool>,
    pub exclude_system_apps: Option<bool>,
    pub hide_installation_source: Option<bool>,
    pub hide_system_installation_source: Option<bool>,
    pub exclude_target_installation_source: Option<bool>,
    pub invert_activity_launch_protection: Option<bool>,
    pub exclude_vold_isolation: Option<bool>,
    pub apply_templates: Option<Vec<String>>,
    pub extra_app_list: Option<Vec<String>>,
    pub extra_opposite_app_list: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScopeSetRequest {
    pub package: String,
    pub patch: AppConfigPatch,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TemplateSetRequest {
    pub name: String,
    pub is_whitelist: bool,
    pub app_list: Vec<String>,
}

/// Partial global-settings edit; only present fields are written.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SettingsPatch {
    pub detail_log: Option<bool>,
    pub error_only_log: Option<bool>,
    pub max_log_size: Option<u32>,
    pub force_mount_data: Option<bool>,
    pub disable_activity_launch_protection: Option<bool>,
    pub alt_app_data_isolation: Option<bool>,
    pub alt_vold_app_data_isolation: Option<bool>,
    pub skip_system_app_data_isolation: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModuleToggleData {
    pub module: ModuleState,
    pub reboot_required: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogsData {
    pub lines: Vec<String>,
    pub total_lines: usize,
}
