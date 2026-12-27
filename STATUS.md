# CX Terminal: release status

The working document for the next release of `cx` and CX Terminal: what it has to do,
how we know it does, and what is left. Update it in the same pull request as the change
it describes. Product detail lives in [docs/PRD.md](docs/PRD.md), code layout in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), and repository boundaries in
[docs/PROJECT_SCOPE.md](docs/PROJECT_SCOPE.md).

## Product

**Vision.** Ask Linux for what you need in plain language, see exactly what would happen,
and stay in control of whether it does.

**For** Linux developers, system administrators, and Python and AI/ML engineers on
Debian and Ubuntu.

**Problems it solves.** Remembering package names and commands, running a suggested
command without knowing its effect, and undoing it afterwards.

## Launch scope

| # | User journey | Commands |
|---|---|---|
| J1 | Install from the APT repository and open the terminal | `apt install cx-terminal`, app icon, `cx` |
| J2 | Ask a question, see the command, choose to run it | `cx ask`, `cx what`, `cx explain`, `cx ask -d` |
| J3 | Install packages with a preview, confirmation and undo | `cx install`, `cx setup`, `cx undo` |
| J4 | Get help with a command that failed | `cx setup shell`, `cx fix` |
| J5 | Start a project from a template | `cx new` |
| J6 | Activate a paid license and keep it active | `cx activate`, `cx license status` |
| J7 | Work in the GPU terminal, with a system dashboard | app window, Ctrl+Space |

**Not in this release**

- Workspace snapshots (`save`, `restore`, `snapshots`): not implemented, tracked in #709. The commands are hidden and exit with an error.
- AI side panel in the terminal window: the code exists, but no key or menu opens it and nothing draws it. Tracked in #723.
- Command blocks drawn around output: tracked, but nothing appears on screen yet. See [docs/BLOCKS_STATUS.md](docs/BLOCKS_STATUS.md).
- Voice input: the module is a placeholder that nothing calls, tracked in #724.
- Workflow learning: the module exists but nothing calls it.
- A bootable ISO: tracked in #702 and built from `cx-distro`.
- APT packages for Debian 12, Ubuntu 22.04 and other architectures.

## Constraints

- Local AI is used first when a model is installed. `--local` never contacts a cloud service.
- Nothing suggested by AI runs without `-d` and a confirmation. Package changes go through `wezterm/src/cli/package_guard.rs`.
- The published package targets Ubuntu 24.04 (glibc 2.39) on amd64.
- CX additions are BSL 1.1; the WezTerm base stays MIT.

**Needs a maintainer's approval:** merging to `main`, pushing a `v*` tag, publishing to
the APT repository, and any change to pricing, license terms or the license server.

## Configuration

| Variable | Purpose |
|---|---|
| `ANTHROPIC_API_KEY` | Enables Claude |
| `CX_CLAUDE_MODEL` | Claude model to use (default `claude-sonnet-5-6`) |
| `OLLAMA_HOST`, `OLLAMA_MODEL` | Enables Ollama and chooses its model |
| `CX_DISABLE_SANDBOX` | Runs confirmed commands without firejail or bubblewrap |

## Acceptance criteria

A release candidate needs every row to pass on the commit being released.

| # | Criterion | How to check | State |
|---|---|---|---|
| 1 | The `.deb` installs and provides `cx`, `cx-terminal`, `cx-terminal-gui` and `cx-mux-server` | `bash ci/deploy.sh`, `dpkg -i`, `cx --version` | Pass in an Ubuntu 24.04 build container. Not run on a clean machine or from the APT repository |
| 2 | The terminal opens from its icon with no license, on the free Core tier | Launch `cx` with an empty home folder | Pass under Xvfb. Not run on a physical display |
| 3 | Nothing runs without `-d` and a yes; no input never counts as yes | `cargo test -p cx-terminal`, `demo/safety-demo.sh` | Pass |
| 4 | A confirmed command runs in the sandbox and can write to the folder it was started in, and nowhere else under home | `demo/safety-demo.sh`, `cx ask -d -y "create a rust project called demo"` | Pass with bubblewrap. Not run with firejail, or on an Ubuntu desktop where AppArmor restricts bubblewrap |
| 5 | A package install is previewed, confirmed, recorded and undone | `CX_GUARD_E2E=1 cargo test -p cx-terminal real_apt -- --ignored` (installs and removes `hello`) | Pass |
| 6 | `cx setup shell` records the last failed command for `cx fix` | Install it, run a failing command, read `~/.cx/last_error` | Pass in bash and zsh. The AI answer itself is row 9 |
| 7 | `cx new` creates each listed template | `cargo test -p cx-terminal`, `cx new go demo` | Pass |
| 8 | A license activates, survives a reboot and follows a renewal | Activate a test key, reboot, `cx license status`; renew and reopen the terminal | Not run: needs a test key. Unit tests pin the device ID and the renewal handling |
| 9 | Each AI backend answers, and a failure names its cause | `cx ask` with a local model, with `ANTHROPIC_API_KEY`, with `OLLAMA_HOST` | Failures pass (rejected key, missing model). A real answer has not been run on any backend |
| 10 | The dashboard (Ctrl+Space) shows CPU, memory and the folder's git state, and its actions type working commands | Open it in a git repository | Pass under Xvfb |
| 11 | The mux server starts and serves panes | `cx-mux-server --daemonize`, `cx cli --prefer-mux list` | Pass locally. Remote hosts still look for `wezterm`, see the backlog |
| 12 | Format, unit tests and the release build are clean | The commands below | Pass: 93, 206 and 8 tests |
| 13 | CI is green on the commit being released | The pull request's checks | Open |
| 14 | Keyboard-only use, contrast and screen-reader behaviour | Manual review | Not assessed |

## Verification commands

```bash
cargo fmt --all -- --check
cargo test -p cx-terminal
cargo test -p cx-terminal-gui
cargo test -p config
bash -n assets/shell/bash_integration.sh && zsh -n assets/shell/zsh_integration.sh
cargo build --release -p cx-terminal -p cx-terminal-gui -p wezterm-mux-server -p strip-ansi-escapes
bash ci/deploy.sh        # builds the .deb
demo/safety-demo.sh      # preview, run, audit and undo, in a temporary home
```

## Backlog, in priority order

1. Publish a package built from this branch. The package in the APT repository today cannot open the terminal from its icon and has no `cx` command.
2. Run rows 1, 2, 4, 8 and 9 on a clean Ubuntu 24.04 desktop with a test license and a real AI backend.
3. Decide what `cx ask -d` should do on Ubuntu desktops, where bubblewrap is blocked until an AppArmor profile is loaded. Today it stops and explains; see [docs/safety/CLAIMS_VERIFICATION.md](docs/safety/CLAIMS_VERIFICATION.md).
4. A paid license that has expired or fails validation stops the terminal from opening. Decide whether it should fall back to Core.
5. Devices activated before the device ID was made stable may need `cx activate` again. How the license server treats a changed ID is not verified from this repository.
6. Remote multiplexing runs `wezterm` on the remote host (`wezterm-client/src/domain.rs`, `wezterm-client/src/client.rs`).
7. Flags placed after a request (`cx ask "…" -d`) are read as part of the request and ignored.
8. Ctrl+Space opens the dashboard but does not close it; Esc does.
9. Everything under "Not in this release".

## Checkpoint

Last checked on `500de0e8` plus the demo fix, 2026-12-27, in an Ubuntu 24.04 container.
The free Core tier needs no license key; paid features still do. Next: rows 13, 8 and 9,
then backlog item 1.

## Release and rollback

1. Merge with green CI, then build the package on Ubuntu 24.04 with `ci/deploy.sh`.
2. Install the `.deb` on a clean Ubuntu 24.04 machine: `cx --version`, open the app icon, activate a test license, reboot, and run `cx license status`.
3. Publish through the `packages` repository, then run the `APT Install Smoke Test` workflow.

To roll back, restore the previous `Packages` index and `Release` files in the
`packages` repository. The earlier `.deb` stays in the pool, so users return to it with
`sudo apt install --allow-downgrades cx-terminal=<version>`.
