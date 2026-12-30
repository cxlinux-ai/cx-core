# CX Terminal - Project Scope

## What is CX Terminal?

CX Terminal is an **AI-native terminal emulator** built on WezTerm, specifically designed as the primary interface for CX Linux. It is written in Rust and focuses on providing an enhanced terminal experience with AI integration.

## Architecture

- **Language**: Rust (2018 edition)
- **Base**: Fork of WezTerm terminal emulator
- **License**: BSL 1.1 for CX additions, MIT for WezTerm base
- **AI Integration**: The `cx` command-line tool (a side panel is in development)
- **IPC**: Secure Unix socket communication with cx-daemon

## What this repository ships

- `cx-terminal`, also installed as `cx`: the command-line tool (`cx ask`, `cx install`, `cx new`, `cx activate`, …)
- `cx-terminal-gui`: the terminal emulator
- `cx-mux-server`: the multiplexer server

## What is not in this repository

- The Python version of the tool (`cx wizard`, `cx config`), which has been retired
- Distribution images and the APT repository contents (`cx-distro`, `packages`)
- The website (`cx-web`)

## Repository Contents

### Core Components
- `wezterm-gui/src/` - Terminal emulator GUI (Rust)
- `wezterm-gui/src/ai/` - AI panel integration
- `wezterm-gui/src/agents/` - CX agent system
- `wezterm-gui/src/blocks/` - Command blocks system
- `wezterm-gui/src/voice/` - Voice input scaffolding, not connected to the app
- `wezterm/src/cli/` - The `cx` command-line tool
- `shell-integration/` - Shell integration scripts
- `config/src/` - Configuration and Lua bindings

### Build System
- `Cargo.toml` - Rust package configuration
- `.github/workflows/` - CI/CD pipelines
- `ci/` - Build and deployment scripts

### Documentation
- `docs/` - Project documentation
- `README.md` - Project overview
- `CONTRIBUTING.md` - Contribution guidelines
- `LICENSE.md` - License information

## Issue Management

GitHub issues should relate to:
- Terminal emulator functionality
- AI panel features
- The `cx` command-line tool
- Build system problems
- Documentation updates
- WezTerm integration bugs

Issues about distribution images or package publishing belong in `cx-distro` or `packages`.
