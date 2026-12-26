use anyhow::anyhow;
use clap::Parser;
use std::ffi::OsString;
use wezterm_client::client::Client;

mod activate_pane;
mod activate_pane_direction;
mod activate_tab;
mod adjust_pane_size;
mod get_pane_direction;
mod get_text;
mod kill_pane;
mod list;
mod list_clients;
mod move_pane_to_new_tab;
mod proxy;
mod rename_workspace;
mod send_text;
mod set_tab_title;
mod set_window_title;
mod spawn_command;
mod split_pane;
mod tls_creds;
mod zoom_pane;

// CX Terminal: AI-powered commands
pub mod ai;
pub mod ai_http;
pub mod ask;
pub mod ask_context;
pub mod ask_patterns;
pub mod ask_response;
pub mod command_sandbox;
pub mod daemon;
pub mod execution_safety;
pub mod install_intent;
pub mod license;
pub mod model_utils;
pub mod new;
pub mod ops;
pub mod package_guard;
pub mod shortcuts;
pub mod snapshot;

// CX Security: Vulnerability management
pub mod security;

// HRM AI: Premium agent management (optional feature)
#[cfg(feature = "hrm")]
pub mod fire;
#[cfg(feature = "hrm")]
pub mod hire;

#[derive(Debug, Parser, Clone, Copy)]
enum CliOutputFormatKind {
    #[command(name = "table", about = "multi line space separated table")]
    Table,
    #[command(name = "json", about = "JSON format")]
    Json,
}

impl std::str::FromStr for CliOutputFormatKind {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<CliOutputFormatKind, Self::Err> {
        match s {
            "json" => Ok(CliOutputFormatKind::Json),
            "table" => Ok(CliOutputFormatKind::Table),
            _ => Err(anyhow::anyhow!("unknown output format")),
        }
    }
}

#[derive(Debug, Parser, Clone, Copy)]
struct CliOutputFormat {
    /// Controls the output format.
    /// "table" and "json" are possible formats.
    #[arg(long = "format", default_value = "table")]
    format: CliOutputFormatKind,
}

#[derive(Debug, Parser, Clone)]
pub struct CliCommand {
    /// Don't automatically start the server
    #[arg(long = "no-auto-start")]
    no_auto_start: bool,

    /// Prefer connecting to a background mux server.
    /// The default is to prefer connecting to a running
    /// wezterm gui instance
    #[arg(long = "prefer-mux")]
    prefer_mux: bool,

    /// When connecting to a gui instance, if you started the
    /// gui with `--class SOMETHING`, you should also pass
    /// that same value here in order for the client to find
    /// the correct gui instance.
    #[arg(long = "class")]
    class: Option<String>,

    #[command(subcommand)]
    sub: CliSubCommand,
}

#[derive(Debug, Parser, Clone)]
enum CliSubCommand {
    #[command(name = "list", about = "list windows, tabs and panes")]
    List(list::ListCommand),

    #[command(name = "list-clients", about = "list clients")]
    ListClients(list_clients::ListClientsCommand),

    #[command(name = "proxy", about = "start rpc proxy pipe")]
    Proxy(proxy::ProxyCommand),

    #[command(name = "tlscreds", about = "obtain tls credentials")]
    TlsCreds(tls_creds::TlsCredsCommand),

    #[command(
        name = "move-pane-to-new-tab",
        rename_all = "kebab",
        about = "Move a pane into a new tab"
    )]
    MovePaneToNewTab(move_pane_to_new_tab::MovePaneToNewTab),

    #[command(
        name = "split-pane",
        rename_all = "kebab",
        trailing_var_arg = true,
        about = "split the current pane.
Outputs the pane-id for the newly created pane on success"
    )]
    SplitPane(split_pane::SplitPane),

    #[command(
        name = "spawn",
        trailing_var_arg = true,
        about = "Spawn a command into a new window or tab
Outputs the pane-id for the newly created pane on success"
    )]
    SpawnCommand(spawn_command::SpawnCommand),

    /// Send text to a pane as though it were pasted.
    /// If bracketed paste mode is enabled in the pane, then the
    /// text will be sent as a bracketed paste.
    #[command(name = "send-text", rename_all = "kebab")]
    SendText(send_text::SendText),

    /// Retrieves the textual content of a pane and output it to stdout
    #[command(name = "get-text", rename_all = "kebab")]
    GetText(get_text::GetText),

    /// Activate an adjacent pane in the specified direction.
    #[command(name = "activate-pane-direction", rename_all = "kebab")]
    ActivatePaneDirection(activate_pane_direction::ActivatePaneDirection),

    /// Determine the adjacent pane in the specified direction.
    ///
    /// Prints the pane id in that direction, or nothing if there
    /// is no pane in that direction.
    #[command(name = "get-pane-direction", rename_all = "kebab")]
    GetPaneDirection(get_pane_direction::GetPaneDirection),

    /// Kill a pane
    #[command(name = "kill-pane", rename_all = "kebab")]
    KillPane(kill_pane::KillPane),

    /// Activate (focus) a pane
    #[command(name = "activate-pane", rename_all = "kebab")]
    ActivatePane(activate_pane::ActivatePane),

    /// Adjust the size of a pane directionally
    #[command(name = "adjust-pane-size", rename_all = "kebab")]
    AdjustPaneSize(adjust_pane_size::CliAdjustPaneSize),

    /// Activate a tab
    #[command(name = "activate-tab", rename_all = "kebab")]
    ActivateTab(activate_tab::ActivateTab),

    /// Change the title of a tab
    #[command(name = "set-tab-title", rename_all = "kebab")]
    SetTabTitle(set_tab_title::SetTabTitle),

    /// Change the title of a window
    #[command(name = "set-window-title", rename_all = "kebab")]
    SetWindowTitle(set_window_title::SetWindowTitle),

    /// Rename a workspace
    #[command(name = "rename-workspace", rename_all = "kebab")]
    RenameWorkspace(rename_workspace::RenameWorkspace),

    /// Zoom, unzoom, or toggle zoom state
    #[command(name = "zoom-pane", rename_all = "kebab")]
    ZoomPane(zoom_pane::ZoomPane),

    // CX Terminal: AI-powered commands
    /// Manage AI models and settings
    #[command(name = "ai")]
    AI(ai::AICommand),

    /// Ask AI a question or request a task
    #[command(name = "ask", trailing_var_arg = true)]
    Ask(ask::AskCommand),

    /// Install packages using natural language
    #[command(name = "install", trailing_var_arg = true)]
    Install(shortcuts::InstallCommand),

    /// Setup or configure systems using natural language
    #[command(name = "setup", trailing_var_arg = true)]
    Setup(shortcuts::SetupCommand),

    /// Ask questions about the system
    #[command(name = "what", trailing_var_arg = true)]
    What(shortcuts::WhatCommand),

    /// Fix errors or problems using AI
    #[command(name = "fix", trailing_var_arg = true)]
    Fix(shortcuts::FixCommand),

    /// Explain a command, file, or concept
    #[command(name = "explain", trailing_var_arg = true)]
    Explain(shortcuts::ExplainCommand),

    /// Manage the CX daemon
    #[command(name = "daemon")]
    Daemon(daemon::DaemonCommand),

    /// Create a new project from a template
    #[command(name = "new")]
    New(new::NewCommand),

    /// Save current workspace as a snapshot
    #[command(name = "save", hide = true)]
    Save(snapshot::SaveCommand),

    /// Restore a workspace from a snapshot
    #[command(name = "restore", hide = true)]
    Restore(snapshot::RestoreCommand),

    /// List or manage snapshots
    #[command(name = "snapshots", hide = true)]
    Snapshots(snapshot::SnapshotsCommand),

    // CX License: License management
    /// Activate a CX Linux license key (canonical: `cx activate <LICENSE_KEY>`)
    #[command(name = "activate", about = "Activate a CX Linux license key")]
    Activate(ActivateCommand),

    /// License status and activation aliases
    #[command(
        name = "license",
        about = "Show license status (`cx license`) or activate (`cx license activate`, alias)"
    )]
    License(LicenseCommand),

    // CX Security: Vulnerability Management
    /// Security vulnerability scanning and patching
    #[command(name = "security", about = "Security vulnerability management")]
    Security(security::SecurityCommand),

    // HRM AI: Premium agent management commands
    /// Deploy an AI agent to a server (HRM AI premium feature)
    #[cfg(feature = "hrm")]
    #[command(name = "hire", about = "Deploy an AI agent (requires --features hrm)")]
    Hire(hire::HireCommand),

    /// Terminate an AI agent (HRM AI premium feature)
    #[cfg(feature = "hrm")]
    #[command(
        name = "fire",
        about = "Terminate an AI agent (requires --features hrm)"
    )]
    Fire(fire::FireCommand),
}

/// Command to activate a license key
#[derive(Debug, Parser, Clone)]
pub struct ActivateCommand {
    /// The license key to activate
    #[arg(help = "License key (e.g., CX-PRO-XXXX-XXXX-XXXX-XXXX)")]
    pub license_key: String,
}

impl ActivateCommand {
    pub async fn run(&self) -> anyhow::Result<()> {
        println!(
            "Activating license: {}...",
            license::mask_license_key(&self.license_key)
        );
        self.finish_activation(license::activate_license(&self.license_key).await)
            .await
    }

    #[cfg(test)]
    pub async fn run_with_server_base(&self, base: &str) -> anyhow::Result<()> {
        println!(
            "Activating license: {}...",
            license::mask_license_key(&self.license_key)
        );
        self.finish_activation(
            license::activate_license_with_server_base(&self.license_key, base).await,
        )
        .await
    }

    async fn finish_activation(
        &self,
        result: Result<license::LicenseInfo, String>,
    ) -> anyhow::Result<()> {
        match result {
            Ok(info) => {
                println!("\n✅ License activated successfully!\n");
                println!("  Tier: {}", info.tier);
                println!("  Email: {}", info.customer_email);
                if let Some(org) = info.organization {
                    println!("  Organization: {}", org);
                }
                println!("  Expires: {}", info.expires_at);
                println!("  Days remaining: {}", info.days_remaining);
                println!("  Systems: {}/{}", info.systems_used, info.systems_allowed);
                println!("\nFeatures: {}", info.features.join(", "));
                Ok(())
            }
            Err(e) => {
                eprintln!("\n❌ Activation failed: {}", e);
                Err(anyhow!(e))
            }
        }
    }
}

#[derive(Debug, Parser, Clone)]
pub struct LicenseCommand {
    #[command(subcommand)]
    sub: Option<LicenseSubCommand>,
}

#[derive(Debug, Parser, Clone)]
enum LicenseSubCommand {
    /// Show current license status (default when `cx license` has no subcommand)
    #[command(name = "status", about = "Show current license status")]
    Status,
    /// Activate a license key (alias for `cx activate`)
    #[command(
        name = "activate",
        about = "Activate a license key (alias for `cx activate`)"
    )]
    Activate(ActivateCommand),
}

impl LicenseCommand {
    pub async fn run(&self) -> anyhow::Result<()> {
        match &self.sub {
            Some(LicenseSubCommand::Activate(cmd)) => cmd.run().await,
            None | Some(LicenseSubCommand::Status) => print_license_status().await,
        }
    }
}

async fn print_license_status() -> anyhow::Result<()> {
    match license::check_license().await {
        Ok(info) => {
            println!("\n📄 CX Linux License Status\n");
            println!(
                "  License: {}",
                license::mask_license_key(&info.license_key)
            );
            println!("  Tier: {}", info.tier.to_uppercase());
            println!("  Email: {}", info.customer_email);
            if let Some(org) = info.organization {
                println!("  Organization: {}", org);
            }
            println!("  Expires: {}", info.expires_at);
            println!("  Days remaining: {}", info.days_remaining);
            println!("  Devices: {}/{}", info.systems_used, info.systems_allowed);
            println!(
                "  This device: {}",
                if info.device_activated {
                    "✅ Activated"
                } else {
                    "❌ Not activated"
                }
            );
            println!("\nFeatures: {}", info.features.join(", "));
            Ok(())
        }
        Err(e) => {
            eprintln!("\n❌ No valid license: {}", e);
            eprintln!("\nTo activate a license, run: {}", license::ACTIVATE_USAGE);
            Err(anyhow!(e))
        }
    }
}

async fn run_cli_async(opts: &crate::Opt, cli: CliCommand) -> anyhow::Result<()> {
    let mut ui = mux::connui::ConnectionUI::new_headless();
    let initial = true;

    let client = Client::new_default_unix_domain(
        initial,
        &mut ui,
        cli.no_auto_start,
        cli.prefer_mux,
        cli.class
            .as_deref()
            .unwrap_or(wezterm_gui_subcommands::DEFAULT_WINDOW_CLASS),
    )?;

    match cli.sub {
        CliSubCommand::ListClients(cmd) => cmd.run(client).await,
        CliSubCommand::List(cmd) => cmd.run(client).await,
        CliSubCommand::MovePaneToNewTab(cmd) => cmd.run(client).await,
        CliSubCommand::SplitPane(cmd) => cmd.run(client).await,
        CliSubCommand::SendText(cmd) => cmd.run(client).await,
        CliSubCommand::GetText(cmd) => cmd.run(client).await,
        CliSubCommand::SpawnCommand(cmd) => cmd.run(client, &crate::init_config(opts)?).await,
        CliSubCommand::Proxy(cmd) => cmd.run(client, &crate::init_config(opts)?).await,
        CliSubCommand::TlsCreds(cmd) => cmd.run(client).await,
        CliSubCommand::ActivatePaneDirection(cmd) => cmd.run(client).await,
        CliSubCommand::GetPaneDirection(cmd) => cmd.run(client).await,
        CliSubCommand::KillPane(cmd) => cmd.run(client).await,
        CliSubCommand::ActivatePane(cmd) => cmd.run(client).await,
        CliSubCommand::AdjustPaneSize(cmd) => cmd.run(client).await,
        CliSubCommand::ActivateTab(cmd) => cmd.run(client).await,
        CliSubCommand::SetTabTitle(cmd) => cmd.run(client).await,
        CliSubCommand::SetWindowTitle(cmd) => cmd.run(client).await,
        CliSubCommand::RenameWorkspace(cmd) => cmd.run(client).await,
        CliSubCommand::ZoomPane(cmd) => cmd.run(client).await,
        // CX Terminal: AI commands don't need the mux client
        CliSubCommand::AI(cmd) => {
            drop(client);
            cmd.run()
        }
        CliSubCommand::Ask(cmd) => {
            drop(client);
            cmd.run()
        }
        CliSubCommand::Install(cmd) => {
            drop(client);
            cmd.run()
        }
        CliSubCommand::Setup(cmd) => {
            drop(client);
            cmd.run()
        }
        CliSubCommand::What(cmd) => {
            drop(client);
            cmd.run()
        }
        CliSubCommand::Fix(cmd) => {
            drop(client);
            cmd.run()
        }
        CliSubCommand::Explain(cmd) => {
            drop(client);
            cmd.run()
        }
        CliSubCommand::Daemon(cmd) => {
            drop(client);
            cmd.run()
        }
        // CX Security commands don't need the mux client
        CliSubCommand::Security(cmd) => {
            drop(client);
            cmd.run()
        }
        // HRM AI commands don't need the mux client
        #[cfg(feature = "hrm")]
        CliSubCommand::Hire(cmd) => {
            drop(client);
            cmd.run()
        }
        #[cfg(feature = "hrm")]
        CliSubCommand::Fire(cmd) => {
            drop(client);
            cmd.run()
        }
        // Workspace snapshot commands (don't need mux client)
        CliSubCommand::New(cmd) => {
            drop(client);
            cmd.run()
        }
        CliSubCommand::Save(cmd) => {
            drop(client);
            cmd.run()
        }
        CliSubCommand::Restore(cmd) => {
            drop(client);
            cmd.run()
        }
        CliSubCommand::Snapshots(cmd) => {
            drop(client);
            cmd.run()
        }
        CliSubCommand::Activate(_) | CliSubCommand::License(_) => {
            unreachable!("license commands are handled in run_cli before run_cli_async")
        }
    }
}

pub fn run_cli(opts: &crate::Opt, cli: CliCommand) -> anyhow::Result<()> {
    match &cli.sub {
        CliSubCommand::Activate(cmd) => {
            return crate::runtime::block_on_async(cmd.clone().run());
        }
        CliSubCommand::License(cmd) => {
            return crate::runtime::block_on_async(cmd.clone().run());
        }
        _ => {}
    }

    let executor = promise::spawn::ScopedExecutor::new();
    match promise::spawn::block_on(executor.run(async move { run_cli_async(opts, cli).await })) {
        Ok(_) => Ok(()),
        Err(err) => crate::terminate_with_error(err),
    }
}

/// Test-only entry point so `run_cli` activate routing can be exercised with an injected server base.
#[cfg(test)]
pub(crate) fn run_cli_with_license_server_base(
    opts: &crate::Opt,
    cli: CliCommand,
    base: &str,
) -> anyhow::Result<()> {
    match &cli.sub {
        CliSubCommand::Activate(cmd) => {
            crate::runtime::block_on_async(cmd.clone().run_with_server_base(base))
        }
        _ => run_cli(opts, cli),
    }
}

pub fn resolve_relative_cwd(cwd: Option<OsString>) -> anyhow::Result<Option<String>> {
    match cwd {
        None => Ok(None),
        Some(cwd) => Ok(Some(
            std::env::current_dir()?
                .join(cwd)
                .to_str()
                .ok_or_else(|| anyhow!("path is not representable as String"))?
                .to_string(),
        )),
    }
}

#[cfg(test)]
mod license_cli_tests {
    use super::license::ENV_TEST_LOCK;
    use super::*;
    use std::sync::MutexGuard;

    struct EnvRestore {
        saved: Vec<(String, Option<String>)>,
    }

    impl EnvRestore {
        fn new() -> Self {
            Self { saved: Vec::new() }
        }

        fn set(&mut self, key: &str, value: &str) {
            self.saved.push((key.to_string(), std::env::var(key).ok()));
            std::env::set_var(key, value);
        }
    }

    impl Drop for EnvRestore {
        fn drop(&mut self) {
            for (key, value) in self.saved.drain(..) {
                match value {
                    Some(v) => std::env::set_var(&key, v),
                    None => std::env::remove_var(&key),
                }
            }
        }
    }

    fn env_test_guard() -> MutexGuard<'static, ()> {
        ENV_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[test]
    fn run_cli_activate_unreachable_server_reports_network_error() {
        let _guard = env_test_guard();
        let temp = tempfile::tempdir().unwrap();
        let mut env = EnvRestore::new();
        env.set("HOME", temp.path().to_str().unwrap());
        env.set("XDG_CONFIG_HOME", temp.path().join("cfg").to_str().unwrap());

        let opts = crate::Opt {
            skip_config: true,
            config_file: None,
            config_override: vec![],
            cmd: None,
        };
        let cli = CliCommand {
            no_auto_start: true,
            prefer_mux: false,
            class: None,
            sub: CliSubCommand::Activate(ActivateCommand {
                license_key: "CX-PRO-AAAA-BBBB-CCCC-DDDD".into(),
            }),
        };

        let err = run_cli_with_license_server_base(&opts, cli, "http://127.0.0.1:1").unwrap_err();
        assert!(err.to_string().contains("Network error"));
    }
}
