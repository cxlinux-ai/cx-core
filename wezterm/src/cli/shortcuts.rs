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
use std::io::{self, Write};
use std::process::Command;

use super::ask::AskCommand;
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

        if handle_install_intent(&query, self.auto_confirm, false)? {
            return Ok(());
        }

        let query = format!("install {}", query);

        let ask = AskCommand {
            query: vec![query],
            execute: self.execute,
            auto_confirm: self.auto_confirm,
            local_only: self.local_only,
            format: "text".to_string(),
            verbose: self.verbose,
        };

        ask.run()
    }
}

/// Setup or configure systems using natural language
#[derive(Debug, Parser, Clone)]
pub struct SetupCommand {
    /// What to setup (natural language description)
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
        if self.description.len() == 1 && self.description[0] == "shell" {
            return self.setup_shell();
        }

        let query = self.description.join(" ");

        if handle_install_intent(&query, self.auto_confirm, false)? {
            return Ok(());
        }

        let query = format!("setup {}", query);

        let ask = AskCommand {
            query: vec![query],
            execute: self.execute,
            auto_confirm: self.auto_confirm,
            local_only: self.local_only,
            format: "text".to_string(),
            verbose: self.verbose,
        };

        ask.run()
    }

    fn setup_shell(&self) -> Result<()> {
        let home = std::env::var("HOME").unwrap_or_default();
        if home.is_empty() {
            anyhow::bail!("HOME environment variable not set");
        }
        let cx_dir = std::path::Path::new(&home).join(".cx");
        let shell_dir = cx_dir.join("shell");
        std::fs::create_dir_all(&shell_dir)?;

        let bash_script = shell_dir.join("bash_integration.sh");
        let zsh_script = shell_dir.join("zsh_integration.sh");

        // We embed the script contents here so they are available in the binary
        let bash_content = include_str!("../../../assets/shell/bash_integration.sh");
        let zsh_content = include_str!("../../../assets/shell/zsh_integration.sh");

        std::fs::write(&bash_script, bash_content)?;
        std::fs::write(&zsh_script, zsh_content)?;

        // Update .bashrc
        self.update_rc_file(&home, ".bashrc", &bash_script)?;
        // Update .zshrc
        self.update_rc_file(&home, ".zshrc", &zsh_script)?;

        println!("\n✅ CX Terminal shell integration installed!");
        println!(
            "The integration will capture errors and allow 'cx fix' to read them automatically."
        );
        println!("\nTo activate now, run:");
        println!("  source ~/.bashrc  # if using Bash");
        println!("  source ~/.zshrc   # if using Zsh");

        Ok(())
    }

    fn update_rc_file(
        &self,
        home: &str,
        rc_name: &str,
        script_path: &std::path::Path,
    ) -> Result<()> {
        let rc_path = std::path::Path::new(home).join(rc_name);
        if !rc_path.exists() {
            return Ok(()); // Skip if shell is not present
        }

        let content = std::fs::read_to_string(&rc_path)?;
        let source_line = format!(
            "source ~/.cx/shell/{}",
            script_path.file_name().unwrap().to_str().unwrap()
        );

        if content.contains(&source_line) {
            println!("  ℹ️ Shell integration already present in {}", rc_name);
            return Ok(());
        }

        let mut file = std::fs::OpenOptions::new().append(true).open(&rc_path)?;

        writeln!(file, "\n# CX Terminal Shell Integration")?;
        writeln!(file, "{}", source_line)?;
        println!("  ✅ Added integration to {}", rc_name);

        Ok(())
    }
}

fn handle_install_intent(
    description: &str,
    auto_confirm: bool,
    handle_unknown: bool,
) -> Result<bool> {
    let plan = resolve_install_intent(description);

    match plan.status {
        InstallPlanStatus::Ready => {
            print_install_plan(&plan);
            if let Some(command) = plan.apt_command(auto_confirm) {
                println!("Command: {}", command);

                if auto_confirm || confirm_install()? {
                    let mut command = Command::new("sudo");
                    command.arg("apt").arg("install");
                    if auto_confirm {
                        command.arg("-y");
                    }
                    command.args(&plan.packages);

                    let status = command.status()?;

                    if !status.success() {
                        eprintln!("Command failed with exit code: {:?}", status.code());
                    }
                } else {
                    eprintln!("Cancelled.");
                }
            }
            Ok(true)
        }
        InstallPlanStatus::NeedsClarification => {
            print_install_plan(&plan);
            println!("Please clarify what you want installed before I run a command.");
            Ok(true)
        }
        InstallPlanStatus::Unknown if handle_unknown => {
            print_install_plan(&plan);
            println!("I do not know a safe package set for that request yet.");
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

fn confirm_install() -> Result<bool> {
    eprint!("Install these packages now? [y/N] ");
    io::stderr().flush()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;

    Ok(input.trim().eq_ignore_ascii_case("y"))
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
        };

        ask.run()
    }

    fn read_last_error(&self) -> Result<String> {
        let home = std::env::var("HOME").unwrap_or_default();
        let error_file = std::path::Path::new(&home).join(".cx").join("last_error");

        if error_file.exists() {
            let content = std::fs::read_to_string(&error_file)?;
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
        };

        ask.run()
    }
}
