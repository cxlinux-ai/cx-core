/*
Copyright (c) 2026 AI Venture Holdings LLC
Licensed under the Business Source License 1.1
You may not use this file except in compliance with the License.
*/
//! CX Terminal: Shortcut commands
//!
//! Simplified aliases for common AI-powered operations:
//! - cx install <description> -> cx ask "install <description>" (preview; use --execute to run)
//! - cx setup <description>   -> cx ask "setup <description>"
//! - cx what <question>       -> cx ask "what <question>"
//! - cx fix <error>           -> cx ask "fix <error>"
//! - cx explain <thing>       -> cx ask "explain <thing>"

use anyhow::Result;
use clap::Parser;
use std::io::Write;
use std::path::Path;

use super::ask::AskCommand;
use super::execution_safety::effective_auto_confirm;
use super::install_intent::{resolve_install_intent, InstallPlan, InstallPlanStatus};

/// Install packages or software using natural language
#[derive(Debug, Parser, Clone)]
pub struct InstallCommand {
    /// What to install (natural language description)
    #[arg(trailing_var_arg = true, required = true)]
    pub description: Vec<String>,

    /// Run suggested commands after dry-run preview (same as `cx ask --execute`)
    #[arg(long = "execute", short = 'd', visible_alias = "do")]
    pub execute: bool,

    /// Skip confirmation after `--execute` (requires `-d`; ignored without it)
    #[arg(long = "yes", short = 'y')]
    pub auto_confirm: bool,

    /// Use local AI only
    #[arg(long = "local")]
    pub local_only: bool,

    /// Verbose output
    #[arg(long = "verbose", short = 'v')]
    pub verbose: bool,
}

impl InstallCommand {
    pub fn run(&self) -> Result<()> {
        let query = self.description.join(" ");

        let ask = AskCommand {
            query: vec![format!("install {}", query)],
            execute: self.execute,
            auto_confirm: self.auto_confirm,
            local_only: self.local_only,
            format: "text".to_string(),
            verbose: self.verbose,
            confirm_hosted: false,
        };

        if handle_install_intent(&query, &ask)? {
            return Ok(());
        }
        ask.run()
    }
}

/// Setup or configure systems using natural language
#[derive(Debug, Parser, Clone)]
pub struct SetupCommand {
    /// What to setup (natural language description)
    /// (`shell` installs the shell integration; `shell --remove` removes it)
    #[arg(trailing_var_arg = true, required = true)]
    pub description: Vec<String>,

    #[arg(long = "execute", short = 'd', visible_alias = "do")]
    pub execute: bool,

    #[arg(long = "yes", short = 'y')]
    pub auto_confirm: bool,

    /// Use local AI only
    #[arg(long = "local")]
    pub local_only: bool,

    /// Verbose output
    #[arg(long = "verbose", short = 'v')]
    pub verbose: bool,
}

impl SetupCommand {
    pub fn run(&self) -> Result<()> {
        let words: Vec<&str> = self.description.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["shell"] => return self.setup_shell(),
            ["shell", "--remove"] => return remove_shell_integration(&home_dir()?),
            _ => {}
        }

        let query = self.description.join(" ");

        let ask = AskCommand {
            query: vec![format!("setup {}", query)],
            execute: self.execute,
            auto_confirm: self.auto_confirm,
            local_only: self.local_only,
            format: "text".to_string(),
            verbose: self.verbose,
            confirm_hosted: false,
        };

        if handle_install_intent(&query, &ask)? {
            return Ok(());
        }
        ask.run()
    }

    fn setup_shell(&self) -> Result<()> {
        install_shell_integration(&home_dir()?)
    }
}

/// Startup file, script name and script for each supported shell. The scripts are
/// embedded so the installed binary does not depend on the source tree.
const SHELL_INTEGRATIONS: [(&str, &str, &str); 2] = [
    (
        ".bashrc",
        "bash_integration.sh",
        include_str!("../../../assets/shell/bash_integration.sh"),
    ),
    (
        ".zshrc",
        "zsh_integration.sh",
        include_str!("../../../assets/shell/zsh_integration.sh"),
    ),
];
const SHELL_INTEGRATION_MARKER: &str = "# CX Terminal Shell Integration";

fn home_dir() -> Result<std::path::PathBuf> {
    match std::env::var_os("HOME") {
        Some(home) if !home.is_empty() => Ok(home.into()),
        _ => anyhow::bail!("HOME environment variable not set"),
    }
}

fn install_shell_integration(home: &Path) -> Result<()> {
    let shell_dir = home.join(".cx").join("shell");
    std::fs::create_dir_all(&shell_dir)?;

    let mut configured = Vec::new();
    for (rc_name, script_name, script) in SHELL_INTEGRATIONS {
        std::fs::write(shell_dir.join(script_name), script)?;

        let rc_path = home.join(rc_name);
        if !rc_path.exists() {
            continue; // Shell not in use
        }
        let script_ref = format!("~/.cx/shell/{}", script_name);
        if std::fs::read_to_string(&rc_path)?.contains(&script_ref) {
            println!("  Shell integration already present in {}", rc_name);
        } else {
            let mut file = std::fs::OpenOptions::new().append(true).open(&rc_path)?;
            writeln!(file, "\n{}", SHELL_INTEGRATION_MARKER)?;
            // Guarded: `cx clean-local-data` deletes ~/.cx, and new shells must
            // still start cleanly after that.
            writeln!(file, "[ ! -f {0} ] || source {0}", script_ref)?;
            println!("  Added integration to {}", rc_name);
        }
        configured.push(rc_name);
    }

    if configured.is_empty() {
        anyhow::bail!(
            "no ~/.bashrc or ~/.zshrc found, so nothing was enabled. Create one and run this again"
        );
    }

    println!("\n✅ CX Terminal shell integration installed!");
    println!("When a command fails, `cx fix` knows which command it was and its exit code.");
    println!("\nTo activate it in this shell, run:");
    for rc_name in configured {
        println!("  source ~/{}", rc_name);
    }
    println!("\nTo remove it: cx setup shell --remove");
    Ok(())
}

fn remove_shell_integration(home: &Path) -> Result<()> {
    for (rc_name, script_name, _) in SHELL_INTEGRATIONS {
        let script_ref = format!("~/.cx/shell/{}", script_name);
        let rc_path = home.join(rc_name);
        if rc_path.exists() {
            let content = std::fs::read_to_string(&rc_path)?;
            // Only the lines `cx setup shell` writes, now or in earlier versions.
            let ours = [
                SHELL_INTEGRATION_MARKER.to_string(),
                format!("[ ! -f {0} ] || source {0}", script_ref),
                format!("source {}", script_ref),
            ];
            let kept: String = content
                .split_inclusive('\n')
                // Unindented only: an indented copy sits inside a block the user wrote.
                .filter(|line| !ours.iter().any(|our| our == line.trim_end()))
                .collect();
            if kept != content {
                std::fs::write(&rc_path, &kept)?;
                println!("  Removed integration from {}", rc_name);
            }
            if kept.contains(&script_ref) {
                println!(
                    "  {} still mentions {} in lines cx did not write; remove them by hand",
                    rc_name, script_ref
                );
            }
        }
        let script_path = home.join(".cx").join("shell").join(script_name);
        if script_path.exists() {
            std::fs::remove_file(script_path)?;
        }
    }
    println!("Shell integration removed. Shells that are already open keep it until they exit.");
    Ok(())
}

/// Answer a request that matches a built-in package profile. Returns false when none
/// matches, so the caller asks the AI instead.
///
/// CX Terminal: the command goes through the same path as every other suggestion:
/// preview by default, `apt-get -s` simulation, confirmation and an undo record.
fn handle_install_intent(description: &str, ask: &AskCommand) -> Result<bool> {
    let plan = resolve_install_intent(description);

    match plan.status {
        InstallPlanStatus::Ready => {
            print_install_plan(&plan);
            // `-y` belongs to apt only when `cx` itself was told to skip the prompt.
            let auto = effective_auto_confirm(ask.execute, ask.auto_confirm);
            if let Some(command) = plan.apt_command(auto) {
                ask.warn_if_yes_is_ignored();
                let response = serde_json::json!({
                    "status": "install_plan",
                    "command": command,
                });
                ask.handle_response(&response.to_string())?;
            }
            Ok(true)
        }
        InstallPlanStatus::NeedsClarification => {
            print_install_plan(&plan);
            println!("Please clarify what you want installed before I run a command.");
            Ok(true)
        }
        InstallPlanStatus::Unknown => Ok(false),
    }
}

fn print_install_plan(plan: &InstallPlan) {
    for line in plan.summary_lines() {
        println!("{}", line);
    }
}

/// Ask questions about the system
#[derive(Debug, Parser, Clone)]
pub struct WhatCommand {
    /// Question about the system
    #[arg(trailing_var_arg = true, required = true)]
    pub question: Vec<String>,

    /// Output format: text, json
    #[arg(long = "format", short = 'f', default_value = "text")]
    pub format: String,

    /// Use local AI only
    #[arg(long = "local")]
    pub local_only: bool,

    /// Verbose output
    #[arg(long = "verbose", short = 'v')]
    pub verbose: bool,
}

impl WhatCommand {
    pub fn run(&self) -> Result<()> {
        let query = format!("what {}", self.question.join(" "));

        let ask = AskCommand {
            query: vec![query],
            execute: false,
            auto_confirm: false,
            local_only: self.local_only,
            format: self.format.clone(),
            verbose: self.verbose,
            confirm_hosted: false,
        };

        ask.run()
    }
}

/// Fix errors or problems using AI
#[derive(Debug, Parser, Clone)]
pub struct FixCommand {
    /// Error message or problem description (reads last error if omitted)
    #[arg(trailing_var_arg = true)]
    pub error: Vec<String>,

    #[arg(long = "execute", short = 'd', visible_alias = "do")]
    pub execute: bool,

    #[arg(long = "yes", short = 'y')]
    pub auto_confirm: bool,

    /// Use local AI only
    #[arg(long = "local")]
    pub local_only: bool,

    /// Verbose output
    #[arg(long = "verbose", short = 'v')]
    pub verbose: bool,
}

impl FixCommand {
    pub fn run(&self) -> Result<()> {
        let error_text = if self.error.is_empty() {
            // Try to read last error from shell integration
            self.read_last_error()?
        } else {
            self.error.join(" ")
        };

        if error_text.is_empty() {
            anyhow::bail!("No error to fix. Run a command first or provide an error message.");
        }

        let query = format!("fix this error: {}", error_text);

        let ask = AskCommand {
            query: vec![query],
            execute: self.execute,
            auto_confirm: self.auto_confirm,
            local_only: self.local_only,
            format: "text".to_string(),
            verbose: self.verbose,
            confirm_hosted: false,
        };

        ask.run_ai()
    }

    fn read_last_error(&self) -> Result<String> {
        let home = std::env::var("HOME").unwrap_or_default();
        let error_file = std::path::Path::new(&home).join(".cx").join("last_error");

        if error_file.exists() {
            // A command line can hold bytes that are not valid UTF-8
            let content = String::from_utf8_lossy(&std::fs::read(&error_file)?).into_owned();
            // Clear the file after reading
            let _ = std::fs::write(&error_file, "");
            Ok(content.trim().to_string())
        } else {
            Ok(String::new())
        }
    }
}

/// Explain a command, file, or concept
#[derive(Debug, Parser, Clone)]
pub struct ExplainCommand {
    /// What to explain
    #[arg(trailing_var_arg = true, required = true)]
    pub subject: Vec<String>,

    /// Output format: text, json
    #[arg(long = "format", short = 'f', default_value = "text")]
    pub format: String,

    /// Use local AI only
    #[arg(long = "local")]
    pub local_only: bool,

    /// Verbose output
    #[arg(long = "verbose", short = 'v')]
    pub verbose: bool,
}

impl ExplainCommand {
    pub fn run(&self) -> Result<()> {
        let query = format!("explain {}", self.subject.join(" "));

        let ask = AskCommand {
            query: vec![query],
            execute: false,
            auto_confirm: false,
            local_only: self.local_only,
            format: self.format.clone(),
            verbose: self.verbose,
            confirm_hosted: false,
        };

        ask.run_ai()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_integration_installs_once_and_removes_cleanly() {
        let home = tempfile::tempdir().unwrap();
        let rc = home.path().join(".bashrc");
        std::fs::write(&rc, "alias ll='ls -l'\n").unwrap();

        install_shell_integration(home.path()).unwrap();
        install_shell_integration(home.path()).unwrap();
        let installed = std::fs::read_to_string(&rc).unwrap();
        assert_eq!(installed.matches(SHELL_INTEGRATION_MARKER).count(), 1);
        assert!(!home.path().join(".zshrc").exists());

        remove_shell_integration(home.path()).unwrap();
        assert_eq!(
            std::fs::read_to_string(&rc).unwrap().trim_end(),
            "alias ll='ls -l'"
        );
        assert!(!home.path().join(".cx/shell/bash_integration.sh").exists());
    }

    #[test]
    fn removal_leaves_lines_it_did_not_write() {
        let home = tempfile::tempdir().unwrap();
        let rc = home.path().join(".bashrc");
        let custom = "if [ -f ~/.cx/shell/bash_integration.sh ]; then\n  . ~/.cx/shell/bash_integration.sh\nfi\n";
        std::fs::write(
            &rc,
            format!("{}source ~/.cx/shell/bash_integration.sh\n", custom),
        )
        .unwrap();
        remove_shell_integration(home.path()).unwrap();
        assert_eq!(std::fs::read_to_string(&rc).unwrap(), custom);

        let custom = "if [ -f ~/.cx/shell/bash_integration.sh ]; then\n  source ~/.cx/shell/bash_integration.sh\nfi\n";
        std::fs::write(&rc, custom).unwrap();
        remove_shell_integration(home.path()).unwrap();
        assert_eq!(std::fs::read_to_string(&rc).unwrap(), custom);
    }

    #[test]
    fn shell_integration_without_a_startup_file_is_an_error() {
        let home = tempfile::tempdir().unwrap();
        assert!(install_shell_integration(home.path()).is_err());
    }
}
