# AIchat TUI Layer — Architecture & Handover Documentation

## Current State

9 modules + 2 new (db, rag) + 5 KBs (docs/), ~4500 lines, 0 errors, 0 warnings. Compiles cleanly.

### Module Structure
```
src/
  main.rs     → Event loop, 20+ key/mouse handlers, ~1284 lines
  state.rs    → AppState, enums, PaletteAction, constants, history, RagState, InterviewQuestion/Option, ~530 lines
  ui.rs       → All render functions (11 popups, sidebar, toolbars), RAG indicator, ~870 lines
  chat.rs     → aichat spawning, streaming decoder, model suggestion, code block parser, ~340 lines
  modes.rs    → Work modes (8), interview questions, intent detection, system prompts + KB refs, ~220 lines
  session.rs  → YAML load/save/list via ~/.config/aichat/sessions/, ~59 lines
  config.rs   → Provider reader/writer, get_ollama_base, get_embedding_model, ~140 lines
  fs.rs       → File tree browser, read/write, path utilities, ~56 lines
  log.rs      → File logging to /tmp/aichattui.log, panic hook, ~34 lines
  db.rs       → SQLite persistent storage for RAG chunks (rusqlite), ~150 lines
  rag.rs      → Chunking, embedding via Ollama, cosine similarity, workspace indexer, ~220 lines
```
### Knowledge Bases (docs/)
5 KB files auto-ingested as context for Docker, Linux, Android, Opencode modes.

### Key Features

#### RAG + Knowledge Bases (NEW)
- **RAG engine**: Embedding-based semantic search via Ollama. Indexes workspace files into SQLite (`~/.config/aichattui/rag.db`). Chunk size 100 lines / 20 overlap. Cosine similarity search, top-5 fragments.
- **KB auto-ingestion**: 5 knowledge base files in `docs/` (kb-docker, kb-linux, kb-android, kb-opencode, knowledge-base) automatically read and injected as context.
- **Enriched Prompting**: Concatenates MD Context + RAG Context + Interview Answers + User Query.

#### Shell Command Execution (NEW)
- Any input starting with `!` executes as a shell command via `bash -c` in any mode.
- **Shell mode** (F11, 9th mode): all non-empty input is a shell command.
- stdout + stderr stream live into the chat as assistant messages.
- Exit code shown on completion (only if non-zero).
- **Cancel with Esc**: kills the child process (SIGTERM), clears response.
- **`⎈ RUN` indicator** in top bar when a command is executing.
- Output is persisted in the session (user shows `$ command`, assistant shows output).
- `cd` handled transparently (future: change workspace dir).

#### Interview with Options (NEW)
- Clarification questions now support **predefined options** (like opencode's `Question` tool).
- When a question has options (`InterviewQuestion.options`), it renders as a selectable list (↑↓ navigate, Enter select) instead of a text input.
- Recommended option marked with `★` (star) and highlighted in green.
- Questions without options fall back to free-text input (e.g. "What's the purpose of this page?").
- Types: `InterviewQuestion` (text + options), `InterviewOption` (label, description, recommended) in `state.rs`.
- Helpers `q()` and `opt()` in `modes.rs` for ergonomic construction.
- All 6 work modes with interviews now use options for most questions (Docker, Android, Linux, Code, Web). Mixed interviews (text + options) are supported.

#### Engineering Tools
- **Scaffolding**: Code block parser detects paths like ```rust:src/main.rs and creates full directory structures automatically.
- **Surgical Diff View**: Uses `similar` crate to show line-by-line changes (`+`/`-`) before overwriting existing files.
- **Live Web Preview**: Integrated Python server (port 8080) for `Web` mode. Tecla `v` opens the browser instantly.

#### Work Modes (F11) — 9 modes
- **✍️ Text**: Standard chat.
- **💻 Code**: Expert coding assistant with tool support.
- **🌐 Web**: Expert web designer with live preview and scaffolding.
- **🔍 Research**: Investigates via `web_search`.
- **🎨 Image**: Generates images via DeepInfra FLUX (requires API key).
- **🐳 Docker**: Docker/container specialist. References kb-docker.md. Multi-stage, compose, security.
- **📱 Android**: Kotlin + Jetpack Compose specialist. References kb-android.md. MVVM, Hilt, Material 3.
- **🐧 Linux**: Linux administration specialist. References kb-linux.md. systemd, bash, permissions.
- **⎈ Shell**: Execute shell commands inline. `!` prefix or Shell mode. Output streams to chat.

#### Input History (↑/↓)
- Every sent message is stored in `state.message_history` (max 50, deduped)
- `↑`: navigates back in history, `↓`: forward, clears input when past newest
- `history_index: Option<usize>` tracks position; typing/bksp resets to `None`
- `push_history()` in AppState (no duplicates, capped at 50)
- Ctrl+↑/↓ and PgUp/PgDn + mouse scroll still scroll the chat view

#### Session Popup Navigation
- `render_session_popup()` now uses `selected_popup_index` to highlight each item
- Active session shows `▶` prefix + green; selected (hovered) item shows white-on-black
- Fixed: previously the index was only used for "[+] Nueva sesión..." row

#### Chat & Sessions
- Messages streamed via `Utf8StreamDecoder` with live rendering
- Sessions stored as YAML in `~/.config/aichat/sessions/` (aichat native format)
- Each session remembers its model (`model` field in YAML)
- `[auto]` model delegates to aichat's default
- Session compress (F3) replaces history with LLM summary
- Session delete (Delete/D in popup) — cannot delete active session

#### BTW Parallel Query (F4)
- Overlay popup for independent query while main chat stays active
- Uses `{session}_btw` session file
- Response merges as `↳ [BTW] ...` into main session
- Esc cancels mid-stream

#### Code Block Save (auto popup)
- `chat.rs:extract_code_blocks()` detects ``` blocks in assistant responses
- Suggests filenames from comments (`// path`) or language extension
- Save popup: Enter saves selected, `s` saves all, ↑↓ navigates
- Path guard + YOLO mode (F10 / `y` in popup)

#### File Tree Sidebar (Ctrl+B)
- Left panel (30% width) showing workspace directory listing
- Navigation: ↑↓, →/Enter expands dir or opens preview, ←/Backspace parent
- `r` refreshes listing
- Ctrl+B toggles focus between tree and input
- File preview: wrapped content (uses `floor_char_boundary` for UTF-8 safety)

#### Help Overlay (F1 / ?)
- Left-aligned popup with all keyboard shortcuts categorized
- Esc or F1 closes

#### Provider Management
- Browser (Ctrl+P > View Providers): reads config.yaml, shows type/name/api_base/models
- Wizard (Ctrl+P > Add Provider): multi-step setup for 6 provider types

#### Command Palette (Ctrl+P)
- Filterable popup with 14 commands
- Supports mouse click outside to close

#### Safety
- **Double Esc to exit**: first press shows "Press Esc again", second exits
- **Write guard**: popup confirmation for paths outside workspace
- **YOLO mode toggle**: disables write guard (F10 or Ctrl+P > Toggle YOLO)

### Key Bindings
| Key | Function |
|---|---|
| F1 / ? | Help overlay |
| F2 | Model selector |
| F3 | Compress session |
| F4 | BTW parallel query |
| F5 | Toggle code-only |
| F6 | Toggle exec mode |
| F7 | Session manager |
| F8 | Model suggestion |
| F9 | Clear session |
| F10 | Toggle YOLO mode |
| F11 | Cycle Work Modes (→Text→Code→Web→Research→Image→Docker→Android→Linux→Shell→) |
| F12 | Re-index RAG (re-scan + embed workspace) |
| Ctrl+B | File tree toggle/focus |
| Ctrl+P | Command palette |
| ↑ / ↓ | Input history navigation |
| Ctrl+↑ / Ctrl+↓ | Chat scroll |
| PgUp / PgDn | Chat scroll (large steps) |
| **v** | Open Web Preview (if active) |
| **!command** | Execute shell command inline (any mode) |
| **Esc (shell)** | Cancel running shell command |
| Esc (×2) | Exit |

### Providers

#### NVIDIA NIM
- `~/.config/aichat/config.yaml` — `nvapi-...` key
- Models: `meta/llama-3.1-8b-instruct`, `deepseek-ai/deepseek-v4-flash`, `deepseek-ai/deepseek-v4-pro`, `microsoft/phi-4-mini-instruct`, `meta/llama-3.1-70b-instruct`, `meta/llama-3.1-70b-instruct`, `meta/llama-3.3-70b-instruct`, `qwen/qwen3.5-397b-a17b`

#### DeepInfra
- `~/.config/aichat/config.yaml` — key in `~/Escritorio/.mira/listenv` as `DEEPINFRA_API_KEY`
- API base: `https://api.deepinfra.com/v1/openai`
- Image gen: `black-forest-labs/FLUX-1-schnell`

#### Ollama (local)
- `http://localhost:11434/v1`
- Models: `llama3.2`, `codegemma:2b`, `qwen3.6`, `nomic-embed-text`, `qwen3-embedding`
- RAG embedding: auto-detects models with "embed" in name. Default: `qwen3-embedding`

### aichat Interaction
- `aichat --list-models` → model list
- `aichat --info` → default model
- Session queries via `tokio::process::Command` with `--save-session`
- `-m`, `-c`, `-e` flags passed as configured

### Installation
```bash
./install.sh   # builds release, copies to ~/.local/bin, creates .desktop + icon
```

Desktop entry at `~/.local/share/applications/aichattui.desktop` with `Terminal=true`.

### Logging
- Writes to `/tmp/aichattui.log`
- Logs all render cycles, key events, tree navigation, save operations
- Panic hook writes crash info to log before default handler
- Delete log file to reset

### Recent Fixes
- **UTF-8 crash**: `wrap_lines()` used raw byte slicing causing panic on multi-byte chars (`í`). Fixed with `content.floor_char_boundary(byte_end)`
- **Session popup highlight**: now uses `selected_popup_index` per item instead of only for the "new session" row
- **Input history**: ↑/↓ now navigate sent messages instead of scrolling chat; Ctrl+↑/↓ takes over scroll
- **Surgical Diff**: Pre-save check to prevent accidental overwrites.
