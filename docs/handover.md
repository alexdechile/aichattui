# AIchat TUI Layer — Architecture & Handover Documentation

## Current State

8 modules, ~2542 lines, 0 errors, 0 warnings. Compiles cleanly with `cargo build`.

### Module Structure
```
src/
  main.rs     → Event loop, 15+ key/mouse handlers, ~953 lines
  state.rs    → AppState, enums, PaletteAction, constants, history, ~392 lines
  ui.rs       → All render functions (9 popups, sidebar, toolbars), ~680 lines
  chat.rs     → aichat spawning, streaming decoder, model suggestion, code block parser, ~263 lines
  session.rs  → YAML load/save/list via ~/.config/aichat/sessions/, ~59 lines
  config.rs   → Provider reader/writer for config.yaml, ~105 lines
  fs.rs       → File tree browser, read/write, path utilities, ~56 lines
  log.rs      → File logging to /tmp/aichattui.log, panic hook, ~34 lines
```

### Key Features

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
- Filterable popup with 12 commands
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
| Ctrl+B | File tree toggle/focus |
| Ctrl+P | Command palette |
| ↑ / ↓ | Input history navigation |
| Ctrl+↑ / Ctrl+↓ | Chat scroll |
| PgUp / PgDn | Chat scroll (large steps) |
| Esc (×2) | Exit |

### Providers

#### NVIDIA NIM
- `~/.config/aichat/config.yaml` — `nvapi-...` key
- Models: `meta/llama-3.1-8b-instruct`, `deepseek-ai/deepseek-v4-flash`, `deepseek-ai/deepseek-v4-pro`, `microsoft/phi-4-mini-instruct`, `meta/llama-3.1-70b-instruct`, `meta/llama-3.3-70b-instruct`, `qwen/qwen3.5-397b-a17b`

#### DeepInfra
- `~/.config/aichat/config.yaml` — key in `~/Escritorio/.mira/listenv` as `DEEPINFRA_API_KEY`
- API base: `https://api.deepinfra.com/v1/openai`
- Coding models: `deepseek-ai/DeepSeek-V4-Flash`, `deepseek-ai/DeepSeek-V3.2`, `Qwen/Qwen2.5-72B-Instruct`, `meta-llama/Llama-3.3-70B-Instruct-Turbo`, `stepfun-ai/Step-3.5-Flash`
- Cheapest image gen: `black-forest-labs/FLUX-1-schnell` at $0.0005/image (via direct API, not aichat)

#### Ollama (local)
- `http://localhost:11434/v1`
- Models: `llama3.2`, `codegemma:2b`, `qwen3.6`, `nomic-embed-text`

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
System menu category: Utility;Development;AI;Chat;ConsoleOnly.

### Logging
- Writes to `/tmp/aichattui.log`
- Logs all render cycles, key events, tree navigation, save operations
- Panic hook writes crash info to log before default handler
- Delete log file to reset

### Recent Fixes
- **UTF-8 crash**: `wrap_lines()` used raw byte slicing causing panic on multi-byte chars (`í`). Fixed with `content.floor_char_boundary(byte_end)`
- **Session popup highlight**: now uses `selected_popup_index` per item instead of only for the "new session" row
- **Input history**: ↑/↓ now navigate sent messages instead of scrolling chat; Ctrl+↑/↓ takes over scroll
