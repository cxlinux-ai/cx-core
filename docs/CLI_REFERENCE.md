# CX CLI Command Reference

Complete reference for CX Terminal's AI-powered CLI commands.

## AI Commands

### `cx ask`

AI-powered command interface. Asks questions, generates commands, and optionally executes them.

```bash
cx ask "how do I install docker"          # Get AI answer
cx ask --do "install nginx"               # Generate and execute commands
cx ask --local "explain this error"       # Use local AI model only
cx ask --format json "list open ports"    # JSON output
echo "error log" | cx ask --do "fix this" # Pipe input
```

**Flags:**
| Flag | Short | Description |
|------|-------|-------------|
| `--execute` | `-d` | Run the suggested commands after a `[y/N]` confirmation (alias: `--do`) |
| `--yes` | `-y` | Skip the confirmation; ignored without `-d` |
| `--local` | | Use local AI model only (Mistral 7B) |
| `--format` | `-f` | Output format: `text` (default) or `json` |
| `--verbose` | `-v` | Verbose output |

**Smart routing:** `cx ask` detects intent and routes to CX primitives when possible:
- `cx ask "create a python project"` → `cx new python <name>`
- `cx ask "list templates"` → `cx new --list`

---

### `cx install`

Install packages or software using natural language. Shows the command and changes nothing unless you add `-d`.

```bash
cx install nginx               # Preview only
cx install -d nginx            # Simulate with apt-get -s, then ask [y/N]
cx install -d -y nginx         # Run without asking
```

**Flags:** `--execute (-d)`, `--yes (-y)`, `--local`, `--verbose (-v)`

---

### `cx setup`

Setup or configure systems using natural language. Previews by default, like `cx install`.

```bash
cx setup "ssh key for github"
cx setup -d "firewall with ufw"
cx setup shell                 # Let `cx fix` see the last failed command (bash, zsh)
cx setup shell --remove        # Undo that
```

**Flags:** `--execute (-d)`, `--yes (-y)`, `--local`, `--verbose (-v)`

---

### `cx fix`

Fix errors or problems using AI. Reads the last error automatically if no argument provided.

```bash
cx fix                              # Fix last command's error
cx fix "permission denied on /var"
cx fix -d "broken apt packages"     # Offer to run the fix
```

**Flags:** `--execute (-d)`, `--yes (-y)`, `--local`, `--verbose (-v)`

**Without an argument:** after `cx setup shell`, your shell records the last failed command and its exit code in `~/.cx/last_error` (readable only by you). The command's output is not recorded, so pass the message yourself when it matters.

---

### `cx explain`

Explain a command, file, or concept.

```bash
cx explain "what does chmod 755 do"
cx explain iptables
cx explain --format json "systemd services"
```

**Flags:** `--format (-f)`, `--local`, `--verbose (-v)`

---

### `cx what`

Ask questions about the system. Shortcut for `cx ask` without execution.

```bash
cx what "is my disk usage"
cx what "ports are open"
cx what "version of python is installed"
```

**Flags:** `--format (-f)`, `--local`, `--verbose (-v)`

---

## Workspace Commands

### `cx new`

Scaffold a new project from a template.

```bash
cx new python my-project
cx new react my-app
cx new rust my-cli
```

**Available templates:** `python`, `rust`, `node`, `react`, `nextjs`, `fastapi`, `go`, `docker`

---

## Quick Blocks

With the [CX shell integration](INSTALL.md#install-shell-integration) for Bash or Zsh loaded, these commands scaffold a project. Add a name to choose the folder, for example `/python my-app`.

| Command | Description |
|---------|-------------|
| `/python` | Python environment setup |
| `/node` | Node.js project scaffold |
| `/react` | React app boilerplate |
| `/nextjs` | Next.js app setup |
| `/api` | FastAPI starter |
| `/docker` | Dockerfile + compose template |
| `/go` | Go project setup |
| `/rust` | Rust project setup |
| `/db` | SQLite setup |
| `/help` | List available quick blocks |

---

## Keyboard Shortcuts

| Shortcut | Action |
|----------|--------|
| `Ctrl+Space` | Open the system dashboard (`Esc` closes it) |

Every other shortcut follows the terminal's defaults. Run `cx show-keys` to list the ones active on your machine.

---

## AI Provider Configuration

`cx` tries these in order and uses the first that answers:

1. The CX daemon, if it is running (`/run/user/<uid>/cx/daemon.sock` or `/var/run/cx/daemon.sock`)
2. The local model, after `cx ai download`
3. Claude, when `ANTHROPIC_API_KEY` is set (`CX_CLAUDE_MODEL` chooses the model)
4. Ollama, when `OLLAMA_HOST` is set (`OLLAMA_MODEL` chooses the model)

With `--local`, no cloud service is contacted.

---

## Tool System

When using `cx ask`, the AI can call built-in tools:

| Tool | Description |
|------|-------------|
| `kb_lookup(app, query)` | Look up application documentation |
| `troubleshoot(service, error?, symptoms?)` | Diagnose system issues |
| `search_packages(query, source?)` | Search apt/snap/pip packages |
| `get_system_info(type, target?)` | Get system status info |
| `read_logs(source, service?, path?, lines?)` | Read log files |

---

*CX Linux v0.3.2 · [cxlinux.com](https://cxlinux.com) · [GitHub](https://github.com/cxlinux-ai/cx-core)*
