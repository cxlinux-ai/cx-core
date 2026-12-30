/*
Copyright (c) 2026 AI Venture Holdings LLC
Licensed under the Business Source License 1.1
You may not use this file except in compliance with the License.
*/
//! CX Terminal: Workspace snapshot management
//!
//! This module provides commands for saving, restoring, and managing
//! workspace snapshots. Snapshots capture the state of terminal sessions
//! including tabs, panes, and their contents.

use clap::Parser;

fn not_available(command: &str) -> anyhow::Result<()> {
    anyhow::bail!(
        "workspace snapshots are not available in this release; `{}` did nothing",
        command
    )
}

/// Command to save the current workspace as a snapshot.
///
/// Captures the current state of all tabs, panes, and their working
/// directories for later restoration.
///
/// # Examples
///
/// ```bash
/// cx-terminal save --name "my-workspace"
/// cx-terminal save --description "Working on feature X"
/// ```
#[derive(Debug, Parser, Clone)]
pub struct SaveCommand {
    /// Name for the snapshot
    #[arg(short, long)]
    pub name: Option<String>,

    /// Description of the snapshot
    #[arg(short, long)]
    pub description: Option<String>,
}

impl SaveCommand {
    /// Execute the save command to create a workspace snapshot.
    ///
    /// Not implemented yet: always returns an error, so scripts never mistake it
    /// for a completed operation.
    pub fn run(&self) -> anyhow::Result<()> {
        not_available("save")
    }
}

/// Command to restore a workspace from a saved snapshot.
///
/// Recreates the terminal session state from a previously saved snapshot,
/// including all tabs, panes, and working directories.
///
/// # Examples
///
/// ```bash
/// cx-terminal restore my-workspace
/// ```
#[derive(Debug, Parser, Clone)]
pub struct RestoreCommand {
    /// Name of the snapshot to restore
    pub name: String,
}

impl RestoreCommand {
    /// Execute the restore command to load a workspace snapshot.
    ///
    /// Not implemented yet: always returns an error, so scripts never mistake it
    /// for a completed operation.
    pub fn run(&self) -> anyhow::Result<()> {
        not_available("restore")
    }
}

/// Command to list and manage workspace snapshots.
///
/// Provides operations for viewing available snapshots and deleting
/// old or unwanted snapshots.
///
/// # Examples
///
/// ```bash
/// cx-terminal snapshots --list
/// cx-terminal snapshots --delete old-snapshot
/// ```
#[derive(Debug, Parser, Clone)]
pub struct SnapshotsCommand {
    /// List all snapshots
    #[arg(short, long)]
    pub list: bool,

    /// Delete a snapshot by name
    #[arg(short, long)]
    pub delete: Option<String>,
}

impl SnapshotsCommand {
    /// Execute the snapshots command to list or manage snapshots.
    ///
    /// Not implemented yet: always returns an error, so scripts never mistake it
    /// for a completed operation.
    pub fn run(&self) -> anyhow::Result<()> {
        not_available("snapshots")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_commands_fail_instead_of_reporting_success() {
        let save = SaveCommand {
            name: None,
            description: None,
        };
        let restore = RestoreCommand { name: "x".into() };
        let snapshots = SnapshotsCommand {
            list: true,
            delete: None,
        };
        assert!(save.run().is_err());
        assert!(restore.run().is_err());
        assert!(snapshots.run().is_err());
    }
}
