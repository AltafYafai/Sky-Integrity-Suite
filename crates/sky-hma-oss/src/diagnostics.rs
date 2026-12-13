//! Logs and filter statistics, preset/hook catalogs, pruning and
//! reset, backup export/import, legacy-module migration, and app
//! launch/settings-key helpers shared by the WebUI screens.

use std::{collections::BTreeSet, fs, path::Path};

use anyhow::{Result, ensure};
use serde_json::Value;

use sky_core::{Context, fs as core_fs};
use sky_platform::{
    exec,
    packages::{self, PackageFilter},
};

use crate::{
    backup, config, fail,
    hooks_catalog::HOOK_CATALOG,
    model::{
        BackupExportRequest, ConfigData, ConfigImportRequest, DiagnoseData,
        EXPECTED_CONFIG_VERSION, HookView, LogEntry, LogsDataV2, PresetsData, PruneData, StatsData,
        StatsEntry,
    },
    presets,
    service::{config_data, installed, work_mode},
};

fn level_rank(level: &str) -> usize {
    match level.trim() {
        "DEBUG" | "VERBS" => 0,
        "INFO" => 1,
        "WARN" => 2,
        _ => 3,
    }
}

/// Parses `[ LEVEL] <date> (tag) message` entries (multi-line messages
/// belong to the preceding entry), mirroring the manager app's filter:
/// level 0 shows all, 1 hides debug, 2 hides info, 3 shows errors only.
fn parse_log_entries(text: &str) -> Vec<LogEntry> {
    let mut entries = Vec::new();
    let mut current: Option<(String, String, String, Vec<String>)> = None;
    for line in text.lines() {
        let parsed = line.strip_prefix('[').and_then(|rest| {
            let (level, rest) = rest.split_once(']')?;
            let rest = rest.trim_start();
            let (date, rest) = rest.strip_prefix('<')?.split_once('>')?;
            let (tag, message) = rest.trim_start().strip_prefix('(')?.split_once(')')?;
            Some((
                level.trim().to_string(),
                date.to_string(),
                tag.to_string(),
                message.trim_start().to_string(),
            ))
        });
        match parsed {
            Some((level, date, tag, first)) => {
                if let Some((level, date, tag, lines)) = current.take() {
                    entries.push(LogEntry {
                        level,
                        date,
                        tag,
                        message: lines.join("\n"),
                    });
                }
                current = Some((level, date, tag, vec![first]));
            }
            None => {
                if let Some((_, _, _, lines)) = &mut current {
                    lines.push(line.to_string());
                }
            }
        }
    }
    if let Some((level, date, tag, lines)) = current.take() {
        entries.push(LogEntry {
            level,
            date,
            tag,
            message: lines.join("\n"),
        });
    }
    entries
}

pub fn logs(ctx: &Context, lines: usize, level: usize, reverse: bool) -> Result<LogsDataV2> {
    let limit = lines.clamp(1, 2000);
    let Some(dir) = config::locate(&ctx.sysroot) else {
        return Ok(LogsDataV2 {
            entries: Vec::new(),
            total_entries: 0,
        });
    };
    let path = dir.join("log/runtime.log");
    let Ok(text) = fs::read_to_string(&path) else {
        return Ok(LogsDataV2 {
            entries: Vec::new(),
            total_entries: 0,
        });
    };
    let mut entries: Vec<LogEntry> = parse_log_entries(&text)
        .into_iter()
        .filter(|entry| level_rank(&entry.level) >= level.min(3))
        .collect();
    let total_entries = entries.len();
    entries = entries.split_off(entries.len().saturating_sub(limit));
    if reverse {
        entries.reverse();
    }
    Ok(LogsDataV2 {
        entries,
        total_entries,
    })
}

pub fn logs_clear(ctx: &Context) -> Result<()> {
    let Some(dir) = config::locate(&ctx.sysroot) else {
        return Ok(());
    };
    let log_dir = dir.join("log");
    let current = log_dir.join("runtime.log");
    let old = log_dir.join("old.log");
    if current.is_file() {
        let _ = fs::remove_file(&old);
        fs::rename(&current, &old)?;
    }
    fs::write(&current, b"")?;
    Ok(())
}

fn installed_set() -> BTreeSet<String> {
    packages::list(PackageFilter::All).into_iter().collect()
}

pub(crate) fn read_stats(dir: &Path) -> Result<StatsData> {
    let path = dir.join("filter_count.json");
    let Ok(text) = fs::read_to_string(&path) else {
        return Ok(StatsData {
            entries: Vec::new(),
            total: 0,
        });
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return Ok(StatsData {
            entries: Vec::new(),
            total: 0,
        });
    };
    let mut entries = Vec::new();
    if let Some(counts) = value.get("filterCounts").and_then(Value::as_object) {
        for (package_name, count) in counts {
            let get = |key: &str| count.get(key).and_then(Value::as_u64).unwrap_or(0);
            let entry = StatsEntry {
                package_name: package_name.clone(),
                package_manager: get("packageManagerCount"),
                activity_launch: get("activityLaunchCount"),
                installer: get("installerCount"),
                settings: get("settingsCount"),
                others: get("othersCount"),
                total: 0,
            };
            let total = entry.package_manager
                + entry.activity_launch
                + entry.installer
                + entry.settings
                + entry.others;
            entries.push(StatsEntry { total, ..entry });
        }
    }
    entries.sort_by(|a, b| {
        b.total
            .cmp(&a.total)
            .then_with(|| a.package_name.cmp(&b.package_name))
    });
    let total = entries.iter().map(|entry| entry.total).sum();
    Ok(StatsData { entries, total })
}

pub fn stats(ctx: &Context) -> Result<StatsData> {
    match config::locate(&ctx.sysroot) {
        Some(dir) => read_stats(&dir),
        None => Ok(StatsData {
            entries: Vec::new(),
            total: 0,
        }),
    }
}

pub fn stats_clear(ctx: &Context) -> Result<StatsData> {
    if let Some(dir) = config::locate(&ctx.sysroot) {
        core_fs::write_string_atomic(&dir.join("filter_count.json"), "{\"filterCounts\":{}}")?;
    }
    Ok(StatsData {
        entries: Vec::new(),
        total: 0,
    })
}

pub fn presets_data(ctx: &Context) -> Result<PresetsData> {
    let ignored: BTreeSet<String> = config_data(ctx)?
        .ignored_packages_for_presets
        .into_iter()
        .collect();
    Ok(presets::compute(&ignored))
}

pub fn hooks_data(ctx: &Context) -> Result<crate::model::HooksData> {
    let disabled: BTreeSet<(String, String, i64)> = config_data(ctx)?
        .disabled_hooks
        .iter()
        .map(|hook| {
            (
                hook.class_name.clone(),
                hook.method_name.clone(),
                hook.argument_count,
            )
        })
        .collect();
    let mut seen = BTreeSet::new();
    let mut hooks = Vec::new();
    for def in HOOK_CATALOG {
        let key = (
            def.class_name.to_string(),
            def.method_name.to_string(),
            def.argument_count,
        );
        if seen.insert(key.clone()) {
            hooks.push(HookView {
                disabled: disabled.contains(&key),
                class_name: def.class_name.to_string(),
                method_name: def.method_name.to_string(),
                argument_count: def.argument_count,
            });
        }
    }
    for hook in config_data(ctx)?.disabled_hooks {
        let key = (
            hook.class_name.clone(),
            hook.method_name.clone(),
            hook.argument_count,
        );
        if seen.insert(key) {
            hooks.push(HookView {
                class_name: hook.class_name,
                method_name: hook.method_name,
                argument_count: hook.argument_count,
                disabled: true,
            });
        }
    }
    fn short_name(name: &str) -> &str {
        name.rsplit('.').next().unwrap_or(name)
    }
    hooks.sort_by(|a, b| {
        short_name(&a.class_name)
            .cmp(short_name(&b.class_name))
            .then_with(|| a.method_name.cmp(&b.method_name))
    });
    Ok(crate::model::HooksData { hooks })
}

pub fn prune(ctx: &Context) -> Result<PruneData> {
    let dir = config::locate(&ctx.sysroot)
        .ok_or_else(|| fail("hma_not_installed", "HMA-OSS has no configuration to prune"))?;
    let mut value = config::read_value(&dir)?;
    let (removed_scope, removed_entries) = config::prune_value(&mut value, &installed_set());
    config::write(&dir, &value)?;
    Ok(PruneData {
        config: config::view(&value),
        removed_scope,
        removed_entries,
    })
}

pub fn reset(ctx: &Context) -> Result<ConfigData> {
    config::reset_config(&ctx.sysroot, installed(ctx))
}

pub fn clean_env(ctx: &Context) -> Result<crate::model::CleanEnvData> {
    let mut removed = Vec::new();
    for dir in config::locate_all(&ctx.sysroot) {
        fs::remove_dir_all(&dir)?;
        removed.push(ctx.sysroot.display_path(&dir));
    }
    Ok(crate::model::CleanEnvData {
        removed_dirs: removed,
    })
}

pub fn backup_export(ctx: &Context, request: BackupExportRequest) -> Result<String> {
    backup::export(&ctx.sysroot, &installed_set(), request)
}

pub fn config_import(ctx: &Context, request: ConfigImportRequest) -> Result<ConfigData> {
    backup::import(&ctx.sysroot, installed(ctx), &installed_set(), request)
}

pub fn scope_bulk_set(
    ctx: &Context,
    packages: &[String],
    config: Option<crate::model::AppConfigPatch>,
) -> Result<ConfigData> {
    config::scope_bulk_set(&ctx.sysroot, installed(ctx), packages, config)
}

pub fn template_save(
    ctx: &Context,
    request: crate::model::TemplateSaveRequest,
) -> Result<ConfigData> {
    config::template_save(&ctx.sysroot, installed(ctx), request)
}

pub fn settings_template_save(
    ctx: &Context,
    request: crate::model::SettingsTemplateSaveRequest,
) -> Result<ConfigData> {
    config::settings_template_save(&ctx.sysroot, installed(ctx), request)
}

pub fn settings_template_delete(ctx: &Context, name: &str) -> Result<ConfigData> {
    config::settings_template_delete(&ctx.sysroot, installed(ctx), name)
}

const CONFLICTED: [&str; 2] = ["com.tsng.hidemyapplist", "com.google.android.hmal"];

pub fn diagnose(ctx: &Context) -> Result<DiagnoseData> {
    let installed_packages = installed_set();
    let dir = config::locate(&ctx.sysroot);
    let (config_version, config_error) = match &dir {
        Some(dir) => match config::read_value(dir) {
            Ok(value) => (value.get("configVersion").and_then(Value::as_i64), None),
            Err(_) => (None, Some("unreadable")),
        },
        None => (None, None),
    };
    let _ = config_error;
    Ok(DiagnoseData {
        conflicts: CONFLICTED
            .iter()
            .filter(|pkg| installed_packages.contains(**pkg))
            .map(ToString::to_string)
            .collect(),
        work_mode: work_mode(dir.as_deref()),
        config_version,
        expected_config_version: EXPECTED_CONFIG_VERSION,
        data_dir: dir.as_deref().map(|dir| ctx.sysroot.display_path(dir)),
    })
}

pub fn migrate_conflict(ctx: &Context, package: &str) -> Result<ConfigData> {
    ensure!(
        CONFLICTED.contains(&package),
        fail(
            "invalid_input",
            format!("not a conflicting HMA module: {package}")
        )
    );
    let candidates = [
        ctx.sysroot
            .path("/data_mirror/data_ce/null/0")
            .join(package)
            .join("files/config.json"),
        ctx.sysroot
            .path("/data/data")
            .join(package)
            .join("files/config.json"),
    ];
    let source = candidates
        .iter()
        .find(|path| path.is_file())
        .ok_or_else(|| fail("backup_missing", "no legacy HMA configuration was found"))?;
    let text = fs::read_to_string(source)?;
    let value: Value = serde_json::from_str(&text).map_err(|error| {
        fail(
            "config_invalid",
            format!("legacy configuration is damaged: {error}"),
        )
    })?;
    ensure!(
        value.is_object(),
        fail("config_invalid", "legacy configuration is not an object")
    );
    let dir = config::writable_dir(&ctx.sysroot, installed(ctx))?;
    config::write(&dir, &value)?;
    Ok(config::view(&value))
}

pub fn uninstall_conflict(package: &str) -> Result<()> {
    ensure!(
        CONFLICTED.contains(&package),
        fail(
            "invalid_input",
            format!("not a conflicting HMA module: {package}")
        )
    );
    exec::stdout("pm", &["uninstall", package])?;
    Ok(())
}

pub fn app_users(package: &str) -> Result<Vec<u32>> {
    let output = exec::stdout("pm", &["list", "users"])?;
    let mut users = Vec::new();
    for line in output.lines() {
        // UserInfo{0:Owner:ce} / UserInfo{10:Secondary:...
        if let Some(id) = line
            .split("UserInfo{")
            .nth(1)
            .and_then(|rest| rest.split(':').next())
            .and_then(|id| id.trim().parse().ok())
        {
            users.push(id);
        }
    }
    if users.is_empty() {
        users.push(0);
    }
    let _ = package;
    Ok(users)
}

pub fn app_launch(package: &str, force_stop: bool, user: u32) -> Result<()> {
    use anyhow::Context as _;
    if force_stop {
        let _ = exec::stdout("am", &["force-stop", "--user", &user.to_string(), package]);
    }
    let resolved = exec::stdout(
        "cmd",
        &[
            "package",
            "resolve-activity",
            "--brief",
            "--user",
            &user.to_string(),
            package,
        ],
    )
    .with_context(|| format!("resolve launch activity for {package}"))?;
    let component = resolved
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| line.contains('/'))
        .ok_or_else(|| fail("invalid_input", format!("no launch activity for {package}")))?;
    exec::stdout(
        "am",
        &["start", "--user", &user.to_string(), "-n", component],
    )?;
    Ok(())
}

pub fn settings_keys(database: &str) -> Result<Vec<String>> {
    ensure!(
        ["global", "secure", "system"].contains(&database),
        fail(
            "invalid_input",
            format!("unknown settings database: {database}")
        )
    );
    let output = exec::stdout_or_empty("settings", &["list", database]);
    let mut keys: Vec<String> = output
        .lines()
        .filter_map(|line| line.split('=').next())
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(ToString::to_string)
        .collect();
    keys.sort();
    keys.dedup();
    Ok(keys)
}

pub fn input_methods() -> Vec<String> {
    let output = exec::stdout_or_empty(
        "cmd",
        &[
            "package",
            "query-activities",
            "--components",
            "-a",
            "android.view.InputMethod",
        ],
    );
    let mut methods: Vec<String> = output
        .lines()
        .map(str::trim)
        .filter(|line| line.contains('/') && !line.starts_with("Activity"))
        .filter_map(|line| line.split_whitespace().next())
        .filter(|line| line.contains('/'))
        .map(ToString::to_string)
        .collect();
    methods.sort();
    methods.dedup();
    methods
}
