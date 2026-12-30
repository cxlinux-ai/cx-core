/*
Copyright (c) 2026 AI Venture Holdings LLC
Licensed under the Business Source License 1.1
*/

//! Run shell snippets from `cx ask` inside an optional OS sandbox when available.

use anyhow::{Context, Result};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

/// Which sandbox wrapper was selected (if any).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxBackend {
    Firejail,
    Bubblewrap,
    /// Neither `firejail` nor `bwrap` is on PATH — caller must warn before running on host.
    None,
}

/// Resolve sandbox backend once per process (PATH is static for our purposes).
pub fn detect_sandbox_backend() -> SandboxBackend {
    if path_exists_executable("firejail") {
        SandboxBackend::Firejail
    } else if path_exists_executable("bwrap") {
        SandboxBackend::Bubblewrap
    } else {
        SandboxBackend::None
    }
}

fn path_exists_executable(name: &str) -> bool {
    let paths = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&paths).any(|dir| {
        let candidate = dir.join(name);
        candidate.is_file() && is_executable(&candidate)
    })
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .map(|m| m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// Human-readable label for audit logs and stderr.
pub fn sandbox_backend_label(backend: SandboxBackend) -> &'static str {
    match backend {
        SandboxBackend::Firejail => "firejail",
        SandboxBackend::Bubblewrap => "bubblewrap",
        SandboxBackend::None => "none",
    }
}

/// Detect if a command requires privileged package manager operations that cannot run in sandbox.
/// These commands should bypass the sandbox after explicit user confirmation.
fn is_privileged_package_command(command: &str) -> bool {
    let cmd = command.trim();

    // Check for sudo followed by package manager commands
    if cmd.starts_with("sudo ") {
        let after_sudo = &cmd[5..].trim_start();
        return after_sudo.starts_with("apt ")
            || after_sudo.starts_with("apt-get ")
            || after_sudo.starts_with("dpkg ")
            || after_sudo.starts_with("snap ");
    }

    false
}

/// Run `command` under a sandbox when possible; otherwise run on the host after emitting a warning.
pub fn run_sandboxed_shell(command: &str) -> Result<ExitStatus> {
    run_sandboxed_shell_in(command, None)
}

/// Run `command` in `cwd` when provided (undo uses the original working directory).
pub fn run_sandboxed_shell_in(command: &str, cwd: Option<&Path>) -> Result<ExitStatus> {
    if std::env::var_os("CX_DISABLE_SANDBOX").is_some() {
        eprintln!("WARNING: CX_DISABLE_SANDBOX is set; running on host without sandbox.");
        return run_host_shell_in(command, cwd);
    }

    // Privileged package manager commands cannot run inside sandbox due to:
    // - firejail: --caps.drop=all denies sudo
    // - bwrap: --unshare-all sets no-new-privileges flag, blocking sudo
    // These commands run on the host after explicit confirmation.
    if is_privileged_package_command(command) {
        eprintln!("NOTE: Privileged package manager command detected.");
        eprintln!("      This command will run on the HOST (not sandboxed) after confirmation.");
        return run_host_shell_in(command, cwd);
    }

    let backend = detect_sandbox_backend();
    match backend {
        SandboxBackend::Firejail => run_firejail_in(command, cwd),
        SandboxBackend::Bubblewrap => run_bubblewrap_in(command, cwd),
        SandboxBackend::None => {
            eprintln!("WARNING: Neither firejail nor bubblewrap (bwrap) was found on PATH.");
            eprintln!(
                "         Command will run on the host without a sandbox. Install firejail or bubblewrap for isolation."
            );
            run_host_shell_in(command, cwd)
        }
    }
}

fn apply_cwd(cmd: &mut Command, cwd: Option<&Path>) -> Result<()> {
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    Ok(())
}

fn run_host_shell_in(command: &str, cwd: Option<&Path>) -> Result<ExitStatus> {
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(command);
    apply_cwd(&mut cmd, cwd)?;
    cmd.status().context("failed to run shell command on host")
}

/// Conservative firejail profile: private tmp, no network, drop caps, then user command.
/// Working directory is inherited through apply_cwd (firejail preserves the host cwd by default).
fn run_firejail_in(command: &str, cwd: Option<&Path>) -> Result<ExitStatus> {
    eprintln!("(sandbox: firejail — private-tmp, net=none, caps dropped)");

    // Resolve the working directory for validation
    let working_dir = if let Some(dir) = cwd {
        dir.to_path_buf()
    } else {
        std::env::current_dir().context("failed to get current directory")?
    };

    if !working_dir.exists() {
        anyhow::bail!(
            "Working directory does not exist: {}. Cannot create safe sandbox.",
            working_dir.display()
        );
    }

    let mut cmd = Command::new("firejail");
    cmd.args([
        "--quiet",
        "--private-tmp",
        "--net=none",
        "--caps.drop=all",
        "--",
        "sh",
        "-c",
        command,
    ]);
    apply_cwd(&mut cmd, Some(&working_dir))?;
    cmd.status().context("firejail failed to start")
}

/// The bubblewrap mounts, parents before children: bubblewrap applies them in order and a
/// later mount hides whatever an earlier one put below it. The working directory is writable
/// even when it is inside HOME (read-only) or /tmp (private).
fn bubblewrap_mounts(working_dir: &Path, home: Option<&Path>) -> Result<Vec<String>> {
    let mut mounts: Vec<(&str, &Path)> = ["/usr", "/bin", "/lib", "/lib64", "/etc", "/sbin"]
        .iter()
        .map(|dir| ("--ro-bind", Path::new(*dir)))
        .filter(|(_, dir)| dir.exists())
        .collect();
    mounts.push(("--tmpfs", Path::new("/tmp")));
    if let Some(home) = home.filter(|home| home.exists() && *home != working_dir) {
        mounts.push(("--ro-bind", home));
    }
    mounts.push(("--bind", working_dir));
    // Stable: for the same path, the working directory stays last and wins.
    mounts.sort_by_key(|(_, dir)| dir.components().count());

    let mut args = Vec::new();
    for (kind, dir) in mounts {
        let dir = dir.to_str().context("path is not valid UTF-8")?.to_string();
        args.push(kind.to_string());
        if kind != "--tmpfs" {
            args.push(dir.clone());
        }
        args.push(dir);
    }
    Ok(args)
}

/// Whether bubblewrap can create a sandbox on this system. Some distributions install it but
/// block the user namespaces it needs.
fn bubblewrap_works() -> bool {
    Command::new("bwrap")
        .args(["--ro-bind", "/", "/", "--unshare-all", "--", "true"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// Minimal bubblewrap: read-only system roots, private /tmp, no network, no new privileges.
/// Binds the current working directory as read-write and HOME as read-only.
fn run_bubblewrap_in(command: &str, cwd: Option<&Path>) -> Result<ExitStatus> {
    // Resolve the working directory
    let working_dir = if let Some(dir) = cwd {
        dir.to_path_buf()
    } else {
        std::env::current_dir().context("failed to get current directory")?
    };
    if !working_dir.exists() {
        anyhow::bail!(
            "Working directory does not exist: {}. Cannot create safe sandbox.",
            working_dir.display()
        );
    }

    if !bubblewrap_works() {
        anyhow::bail!(
            "bubblewrap (bwrap) is installed but this system does not let it create a sandbox, \
             so nothing was run. On Ubuntu 24.04 and later, AppArmor blocks it by default; see \
             the sandbox section of docs/safety/CLAIMS_VERIFICATION.md. You can also copy the \
             command shown above and run it yourself."
        );
    }

    // Started in the home folder itself, the home folder is the writable folder.
    if dirs::home_dir().as_deref() == Some(working_dir.as_path()) {
        eprintln!("(sandbox: bubblewrap — this folder, your home folder, is writable; no network)");
    } else {
        eprintln!("(sandbox: bubblewrap — this folder writable, home read-only, no network)");
    }

    let mut cmd = Command::new("bwrap");
    cmd.args(bubblewrap_mounts(
        &working_dir,
        dirs::home_dir().as_deref(),
    )?);
    cmd.args([
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--die-with-parent",
        "--unshare-all",
        "--chdir",
        working_dir
            .to_str()
            .context("cwd path is not valid UTF-8")?,
        "--",
        "sh",
        "-c",
        command,
    ]);

    apply_cwd(&mut cmd, Some(&working_dir))?;
    cmd.status().context("bubblewrap failed to start")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_label_strings() {
        assert_eq!(sandbox_backend_label(SandboxBackend::Firejail), "firejail");
        assert_eq!(sandbox_backend_label(SandboxBackend::None), "none");
    }

    fn mount_position(args: &[String], kind: &str, dir: &str) -> usize {
        args.windows(2)
            .position(|pair| pair[0] == kind && pair[1] == dir)
            .unwrap_or_else(|| panic!("no {} {} in {:?}", kind, dir, args))
    }

    #[test]
    fn project_inside_home_or_tmp_is_mounted_last() {
        let home = tempfile::tempdir().unwrap();
        let project = home.path().join("project");
        let args = bubblewrap_mounts(&project, Some(home.path())).unwrap();
        let writable = mount_position(&args, "--bind", project.to_str().unwrap());
        assert!(writable > mount_position(&args, "--ro-bind", home.path().to_str().unwrap()));
        assert!(writable > mount_position(&args, "--tmpfs", "/tmp"));
    }

    #[test]
    fn home_stays_read_only_when_working_above_it() {
        let above = tempfile::tempdir().unwrap();
        let home = above.path().join("user");
        std::fs::create_dir(&home).unwrap();
        let args = bubblewrap_mounts(above.path(), Some(&home)).unwrap();
        assert!(
            mount_position(&args, "--ro-bind", home.to_str().unwrap())
                > mount_position(&args, "--bind", above.path().to_str().unwrap())
        );
    }

    #[test]
    fn detect_does_not_panic() {
        let _ = detect_sandbox_backend();
    }

    #[test]
    fn privileged_package_commands_detected() {
        assert!(is_privileged_package_command("sudo apt install docker"));
        assert!(is_privileged_package_command("sudo apt-get install hello"));
        assert!(is_privileged_package_command("sudo dpkg -i package.deb"));
        assert!(is_privileged_package_command("sudo snap install code"));
        assert!(is_privileged_package_command("sudo apt update"));
    }

    #[test]
    fn non_privileged_commands_not_detected() {
        assert!(!is_privileged_package_command("apt-cache search hello"));
        assert!(!is_privileged_package_command("which apt"));
        assert!(!is_privileged_package_command("echo 'sudo apt install'"));
        assert!(!is_privileged_package_command("ls -la"));
        assert!(!is_privileged_package_command(
            "sudo systemctl restart docker"
        ));
    }

    #[test]
    fn privileged_requires_sudo_prefix() {
        // Without sudo, these should not be treated as privileged
        assert!(!is_privileged_package_command("apt install hello"));
        assert!(!is_privileged_package_command("apt-get update"));
    }
}
