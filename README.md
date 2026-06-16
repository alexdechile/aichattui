# aichattui

Terminal UI (TUI) chat client for [aichat](https://github.com/sigoden/aichat). Multi-model AI chat with shell execution, file tree navigation, RAG context retrieval, session management, and code scaffolding — all in your terminal.

## Features

- **Multi-provider AI** — OpenAI, Anthropic, Google, Ollama, NVIDIA, DeepInfra, Hugging Face, OpenRouter, or any OpenAI-compatible API
- **Shell command execution** — `!comando` from any mode, or dedicated Shell mode (F11). Sudo passwords handled via secure popup
- **File tree sidebar** (Ctrl+B) — browse workspace, preview files, copy context to prompt
- **RAG context retrieval** — local embeddings via Ollama + SQLite, automatic workspace indexing
- **BTW (By The Way)** (F4) — parallel query without interrupting the main conversation
- **Session management** (F7) — save, load, switch sessions. F9 clears, F3 compresses via LLM
- **Code scaffolding** — multi-file scaffolding with syntax-highlighted diff preview before overwrite
- **Interview system** — optional mode-specific clarification questions with selectable options before sending prompts
- **Command palette** (Ctrl+P) — 15+ actions with live filter
- **Model emojis** — 🧠🛠️👁️🚀⚡🤖 visual indicators for model specialties
- **YOLO mode** (F10) — skip write-confirmation prompts
- **Live web preview** — start/stop local Python HTTP server from palette

## Controls

| Key | Action |
|-----|--------|
| F2 | Select model |
| F3 | Compress session |
| F4 | BTW — parallel query |
| F5 | Toggle code-only mode |
| F6 | Toggle exec mode |
| F7 | Session manager |
| F8 | Suggest model |
| F9 | Clear session |
| F11 | Cycle work modes |
| Ctrl+B | Toggle file tree |
| Ctrl+P | Command palette |
| ↑↓ | Prompt history |
| Ctrl+↑↓ / PgUp PgDn | Chat scroll |

## Installation

### Prerequisites

- [aichat](https://github.com/sigoden/aichat) ≥ 0.30.0 in `$PATH`
- Rust toolchain (1.80+)

### From source

```bash
git clone https://github.com/yourusername/aichattui.git
cd aichattui
cargo build --release
cp target/release/aichattui ~/.local/bin/
```

### Install script (auto-compile + desktop entry)

```bash
./install.sh
```

### Configure providers

Edit `~/.config/aichat/config.yaml` or use the **Add Provider** wizard (Ctrl+P → "Add Provider"):

```yaml
clients:
  - type: openai-compatible
    name: nvidia
    api_base: https://integrate.api.nvidia.com/v1
    api_key: nvapi-...
    models:
      - name: meta/llama-3.1-8b-instruct
```

Supported client types: `openai`, `anthropic`, `google`, `openrouter`, `openai-compatible`, `ollama`.

## Architecture

```
src/
├── main.rs              # Entry point, event loop, TUI init
├── state.rs             # AppState and all sub-state structs
├── ui.rs                # Ratatui rendering (all popups and widgets)
├── chat.rs              # AI backend (aichat), code blocks, image gen
├── config.rs            # Config YAML read/write, provider management
├── modes.rs             # WorkMode enum, interview questions, intent detection
├── handlers/
│   ├── mod.rs           # Key dispatch, normal/mouse key handling
│   ├── chat.rs          # Shell command execution, aichat streaming
│   └── popups.rs        # All popup key handlers
├── fs.rs                # File system utilities
├── session.rs           # Session save/load (YAML)
├── db.rs                # SQLite RAG database
├── rag.rs               # RAG indexing and search engine
└── log.rs               # Debug logging to file
```

### Event flow

```
User input → main event loop → TuiEvent::Key
  → Popup state check (sudo, btw, palette, etc.)
  → Normal mode → handle_normal_key()
  → Shell commands → run_shell_command()
  → AI queries → stream_aichat() → TuiEvent::ChatChunk / ChatDone
```

All async tasks communicate back to the main loop via `mpsc::UnboundedChannel<TuiEvent>`.

## Built with

- [ratatui](https://github.com/ratatui/ratatui) — TUI framework
- [crossterm](https://github.com/crossterm-io/crossterm) — terminal manipulation
- [tokio](https://github.com/tokio-rs/tokio) — async runtime
- [pulldown-cmark](https://github.com/raphlinus/pulldown-cmark) — markdown rendering
- [syntect](https://github.com/trishume/syntect) — syntax highlighting
- [rusqlite](https://github.com/rusqlite/rusqlite) — SQLite for RAG
- [serde_yaml](https://github.com/dtolnay/serde-yaml) — session & config persistence
- [aichat](https://github.com/sigoden/aichat) — AI backend provider gateway

## License

MIT
