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
    /// Global HMA-OSS settings (partial, JSON on stdin).
    Settings(StdinArgs),
    /// Enable or disable the bundled HMA-OSS module itself (takes effect on reboot).
    Module {
        #[command(subcommand)]
        command: ModuleCommand,
    },
    /// Tail of the HMA-OSS runtime log.
    Logs {
        #[arg(long, default_value_t = 200)]
        lines: usize,
    },
    /// Restore the configuration backup taken before the last write.
    RestoreBackup,
}

#[derive(Debug, Subcommand)]
pub enum ScopeCommand {
    /// Create or merge one app's hiding rule (JSON on stdin).
    Set(StdinArgs),
    /// Remove one app's rule entirely.
    Remove { package: String },
}

#[derive(Debug, Subcommand)]
pub enum TemplateCommand {
    /// Create or replace one template (JSON on stdin).
    Set(StdinArgs),
    /// Delete a template and references to it.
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
    ensure!(
        args.stdin_json,
        fail("invalid_input", "JSON input required")
    );
    let mut bytes = Vec::new();
    io::stdin().take(1_048_577).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 1_048_576,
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
            },
            Command::Template { command } => match command {
                TemplateCommand::Set(args) => read_json::<crate::model::TemplateSetRequest>(args)
                    .and_then(|request| service::template_set(ctx, request))
                    .into_command("hma-oss.template-set", code_of),
                TemplateCommand::Delete { name } => service::template_delete(ctx, &name)
                    .into_command("hma-oss.template-delete", code_of),
            },
            Command::Settings(args) => read_json::<crate::model::SettingsPatch>(args)
                .and_then(|patch| service::settings_set(ctx, patch))
                .into_command("hma-oss.settings", code_of),
            Command::Module { command } => match command {
                ModuleCommand::SetEnabled { enabled } => service::set_module_enabled(ctx, enabled)
                    .into_command("hma-oss.module-set-enabled", code_of),
            },
            Command::Logs { lines } => {
                service::logs(ctx, lines).into_command("hma-oss.logs", code_of)
            }
            Command::RestoreBackup => {
                service::restore_backup(ctx).into_command("hma-oss.restore-backup", code_of)
            }
        }
    })
}
