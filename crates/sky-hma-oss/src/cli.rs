use std::io::{self, Read};

use anyhow::{Result, ensure};
use clap::{Args, Subcommand};
use serde::Deserialize;
use sky_core::{BoxFuture, ClapFeature, CommandResult, Context, FeatureInfo, IntoCommandResult};

use crate::{code_of, fail, service};

pub static FEATURE: ClapFeature<Command> = ClapFeature::new(
    FeatureInfo {
        id: "hma-oss",
        summary: "HMA-OSS app-list hiding: status, scoped apps, templates and settings",
        contract: 1,
    },
    dispatch,
)
.with_status(service::status_line);

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Installed/bundled state and live service work mode.
    Status,
    /// Installed user and system packages for the app pickers.
    Apps,
    /// The full typed configuration view.
    Config,
    /// Per-app hiding rules.
    Scope {
        #[command(subcommand)]
        command: ScopeCommand,
    },
    /// Named app-list templates.
    Template {
        #[command(subcommand)]
        command: TemplateCommand,
    },
    /// Named settings-replacement templates.
    SettingsTemplate {
        #[command(subcommand)]
        command: SettingsTemplateCommand,
    },
    /// Global HMA-OSS settings (partial, JSON on stdin).
    Settings(StdinArgs),
    /// Enable or disable the bundled HMA-OSS module itself (takes effect on reboot).
    Module {
        #[command(subcommand)]
        command: ModuleCommand,
    },
    /// Parsed runtime log entries with level filter.
    Logs {
        #[arg(long, default_value_t = 200)]
        lines: usize,
        #[arg(long, default_value_t = 0)]
        level: usize,
        #[arg(long, action = clap::ArgAction::Set, value_parser = clap::value_parser!(bool), default_value_t = true)]
        reverse: bool,
    },
    /// Rotate and clear the runtime log.
    LogsClear,
    /// Restore the configuration backup taken before the last write.
    RestoreBackup,
    /// Computed preset memberships and the settings presets.
    Presets,
    /// Hook catalog with current disabled state.
    Hooks,
    /// Remove rules and references for uninstalled apps.
    Prune,
    /// Reset the whole configuration to defaults (irreversible).
    ResetConfig,
    /// Delete the HMA-OSS data directory contents.
    CleanEnv,
    /// Export a filtered configuration JSON (JSON on stdin).
    BackupExport(StdinArgs),
    /// Import a configuration JSON with merge options (JSON on stdin).
    ConfigImport(StdinArgs),
    /// Per-app filter request statistics.
    Stats,
    /// Clear the recorded filter statistics.
    StatsClear,
    /// Conflicting legacy HMA modules and service health.
    Diagnose,
    /// Copy a conflicting module's configuration into ours.
    MigrateConflict { package: String },
    /// Uninstall a conflicting legacy HMA module.
    UninstallConflict { package: String },
    /// Android user ids that have a package installed.
    AppUsers { package: String },
    /// Force-stop and/or launch an app's main activity (JSON on stdin).
    AppLaunch(StdinArgs),
    /// All settings keys in a database (`global`, `secure`, `system`).
    SettingsKeys { database: String },
    /// Installed input method components.
    InputMethods,
}

#[derive(Debug, Subcommand)]
pub enum ScopeCommand {
    /// Create or merge one app's hiding rule (JSON on stdin).
    Set(StdinArgs),
    /// Remove one app's rule entirely.
    Remove { package: String },
    /// Replace or remove rules for many apps at once (JSON on stdin).
    BulkSet(StdinArgs),
}

#[derive(Debug, Subcommand)]
pub enum TemplateCommand {
    /// Create or replace one template (JSON on stdin, legacy shape).
    Set(StdinArgs),
    /// Create, rename, update and set applied apps in one write (JSON on stdin).
    Save(StdinArgs),
    /// Delete a template and references to it.
    Delete { name: String },
}

#[derive(Debug, Subcommand)]
pub enum SettingsTemplateCommand {
    /// Create, rename, update and set applied apps in one write (JSON on stdin).
    Save(StdinArgs),
    /// Delete a settings template and references to it.
    Delete { name: String },
}

#[derive(Debug, Subcommand)]
pub enum ModuleCommand {
    /// Set the module enabled state (`true`/`false`).
    SetEnabled {
        #[arg(action = clap::ArgAction::Set, value_parser = clap::value_parser!(bool))]
        enabled: bool,
    },
}

#[derive(Debug, Args, Clone)]
pub struct StdinArgs {
    #[arg(long = "stdin-json")]
    pub stdin_json: bool,
}

fn read_json<T: for<'a> Deserialize<'a>>(args: StdinArgs) -> Result<T> {
    read_json_sized(args, 1_048_576)
}

fn read_json_sized<T: for<'a> Deserialize<'a>>(args: StdinArgs, limit: usize) -> Result<T> {
    ensure!(
        args.stdin_json,
        fail("invalid_input", "JSON input required")
    );
    let mut bytes = Vec::new();
    io::stdin()
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= limit,
        fail("invalid_input", "JSON input exceeds limit")
    );
    serde_json::from_slice(&bytes).map_err(|e| fail("invalid_input", e.to_string()))
}

fn dispatch<'a>(command: Command, ctx: &'a Context) -> BoxFuture<'a, CommandResult> {
    Box::pin(async move {
        match command {
            Command::Status => service::status(ctx).into_command("hma-oss.status", code_of),
            Command::Apps => Ok::<_, anyhow::Error>(serde_json::json!({ "apps": service::apps() }))
                .into_command("hma-oss.apps", code_of),
            Command::Config => service::config_data(ctx).into_command("hma-oss.config", code_of),
            Command::Scope { command } => match command {
                ScopeCommand::Set(args) => read_json::<crate::model::ScopeSetRequest>(args)
                    .and_then(|request| service::scope_set(ctx, request))
                    .into_command("hma-oss.scope-set", code_of),
                ScopeCommand::Remove { package } => service::scope_remove(ctx, &package)
                    .into_command("hma-oss.scope-remove", code_of),
                ScopeCommand::BulkSet(args) => read_json::<crate::model::ScopeBulkRequest>(args)
                    .and_then(|request| {
                        service::scope_bulk_set(ctx, &request.packages, request.config)
                    })
                    .into_command("hma-oss.scope-bulk-set", code_of),
            },
            Command::Template { command } => match command {
                TemplateCommand::Set(args) => read_json::<crate::model::TemplateSetRequest>(args)
                    .and_then(|request| service::template_set(ctx, request))
                    .into_command("hma-oss.template-set", code_of),
                TemplateCommand::Save(args) => read_json::<crate::model::TemplateSaveRequest>(args)
                    .and_then(|request| service::template_save(ctx, request))
                    .into_command("hma-oss.template-save", code_of),
                TemplateCommand::Delete { name } => service::template_delete(ctx, &name)
                    .into_command("hma-oss.template-delete", code_of),
            },
            Command::SettingsTemplate { command } => match command {
                SettingsTemplateCommand::Save(args) => {
                    read_json::<crate::model::SettingsTemplateSaveRequest>(args)
                        .and_then(|request| service::settings_template_save(ctx, request))
                        .into_command("hma-oss.settings-template-save", code_of)
                }
                SettingsTemplateCommand::Delete { name } => {
                    service::settings_template_delete(ctx, &name)
                        .into_command("hma-oss.settings-template-delete", code_of)
                }
            },
            Command::Settings(args) => read_json::<crate::model::SettingsPatch>(args)
                .and_then(|patch| service::settings_set(ctx, patch))
                .into_command("hma-oss.settings", code_of),
            Command::Module { command } => match command {
                ModuleCommand::SetEnabled { enabled } => service::set_module_enabled(ctx, enabled)
                    .into_command("hma-oss.module-set-enabled", code_of),
            },
            Command::Logs {
                lines,
                level,
                reverse,
            } => service::logs(ctx, lines, level, reverse).into_command("hma-oss.logs", code_of),
            Command::LogsClear => Ok::<_, anyhow::Error>(serde_json::json!({ "cleared": true }))
                .and_then(|value| {
                    service::logs_clear(ctx)?;
                    Ok(value)
                })
                .into_command("hma-oss.logs-clear", code_of),
            Command::RestoreBackup => {
                service::restore_backup(ctx).into_command("hma-oss.restore-backup", code_of)
            }
            Command::Presets => service::presets_data(ctx).into_command("hma-oss.presets", code_of),
            Command::Hooks => service::hooks_data(ctx).into_command("hma-oss.hooks", code_of),
            Command::Prune => service::prune(ctx).into_command("hma-oss.prune", code_of),
            Command::ResetConfig => {
                service::reset(ctx).into_command("hma-oss.reset-config", code_of)
            }
            Command::CleanEnv => service::clean_env(ctx).into_command("hma-oss.clean-env", code_of),
            Command::BackupExport(args) => read_json::<crate::model::BackupExportRequest>(args)
                .and_then(|request| {
                    service::backup_export(ctx, request)
                        .map(|content| serde_json::json!({ "content": content }))
                })
                .into_command("hma-oss.backup-export", code_of),
            Command::ConfigImport(args) => {
                read_json_sized::<crate::model::ConfigImportRequest>(args, 5 * 1024 * 1024)
                    .and_then(|request| service::config_import(ctx, request))
                    .into_command("hma-oss.config-import", code_of)
            }
            Command::Stats => service::stats(ctx).into_command("hma-oss.stats", code_of),
            Command::StatsClear => {
                service::stats_clear(ctx).into_command("hma-oss.stats-clear", code_of)
            }
            Command::Diagnose => service::diagnose(ctx).into_command("hma-oss.diagnose", code_of),
            Command::MigrateConflict { package } => service::migrate_conflict(ctx, &package)
                .into_command("hma-oss.migrate-conflict", code_of),
            Command::UninstallConflict { package } => service::uninstall_conflict(&package)
                .map(|()| serde_json::json!({ "uninstalled": true }))
                .into_command("hma-oss.uninstall-conflict", code_of),
            Command::AppUsers { package } => service::app_users(&package)
                .map(|users| serde_json::json!({ "users": users }))
                .into_command("hma-oss.app-users", code_of),
            Command::AppLaunch(args) => read_json::<crate::model::AppLaunchRequest>(args)
                .and_then(|request| {
                    service::app_launch(&request.package, request.force_stop, request.user)
                })
                .map(|()| serde_json::json!({ "launched": true }))
                .into_command("hma-oss.app-launch", code_of),
            Command::SettingsKeys { database } => service::settings_keys(&database)
                .map(|keys| serde_json::json!({ "keys": keys }))
                .into_command("hma-oss.settings-keys", code_of),
            Command::InputMethods => {
                Ok::<_, anyhow::Error>(serde_json::json!({ "methods": service::input_methods() }))
                    .into_command("hma-oss.input-methods", code_of)
            }
        }
    })
}
