# Architecture & Design — aichattui

## High-Level Architecture

```
┌──────────────────────────────────────────────────┐
│                    main.rs                        │
│  ┌──────────┐  ┌────────────┐  ┌──────────────┐  │
│  │  Event    │  │  TUI Init  │  │  Components  │  │
│  │  Loop     │──│ (ratatui)  │  │  (widgets)   │  │
│  └────┬─────┘  └────────────┘  └──────────────┘  │
│       │                                           │
│       ▼                                           │
│  ┌────────────────────────────────────────────┐   │
│  │           handlers/                        │   │
│  │  ┌──────────┐ ┌──────────┐ ┌────────────┐  │   │
│  │  │  mod.rs  │ │ chat.rs  │ │ popups.rs  │  │   │
│  │  │ (dispatch)│ │ (shell,  │ │ (sudo,     │  │   │
│  │  │          │ │ stream)  │ │ palette..) │  │   │
│  │  └──────────┘ └──────────┘ └────────────┘  │   │
│  └────────────────────────────────────────────┘   │
│                                                   │
│  ┌──────────┐ ┌──────────┐ ┌──────────┐          │
│  │ state.rs │ │  ui.rs   │ │ modes.rs │          │
│  │ (data)   │ │ (render) │ │ (work    │          │
│  │          │ │          │ │  models) │          │
│  └──────────┘ └──────────┘ └──────────┘          │
│                                                   │
│  ┌──────────┐ ┌──────────┐ ┌──────────┐          │
│  │ chat.rs  │ │ config.rs│ │ rag.rs   │          │
│  │ (AI +    │ │ (YAML +  │ │ (embedd  │          │
│  │ blocks)  │ │ wizard)  │ │ search)  │          │
│  └──────────┘ └──────────┘ └──────────┘          │
└──────────────────────────────────────────────────┘
```

## Data Flow

### Normal Chat Flow
```
Input → main event loop → handle_normal_key() → is AI query?
  ├── No → mode-specific handler (shell, !cmd, etc.)
  └── Yes → send_enriched_prompt() → stream_aichat()
       → TuiEvent::ChatChunk → render appends to last assistant msg
       → TuiEvent::ChatDone → save to session
```

### Shell Command Flow
```
"!ls -la" or Shell mode → run_shell_command()
  → tokio::process::Command("bash", ["-c", cmd])
  → TuiEvent::ShellChunk → render streaming output
  → TuiEvent::ShellDone (with exit code) → save to session
```

### Sudo Flow
```
"!sudo systemctl restart ..." → detect "sudo" prefix
  → show SudoPopup → user enters password (masked)
  → run_shell_command_with_sudo()
  → sudo -S via stdin pipe
  → streaming output + exit code
```

### Interview Flow
```
Mode switch (F11 cycle or palette) → detect_intent() → walk interview questions
  → question has options? → render SelectableList (↑↓ + Enter)
  → question is text? → render TextInput
  → answers collected → build system prompt → send to LLM
```

### RAG Flow
```
Toggle RAG on → next AI query:
  1. Encode query via Ollama embeddings → vector
  2. Cosine similarity search in SQLite → top N chunks
  3. Inject as context in prompt prefix
```

## State Architecture

`AppState` is the single source of truth, organized in sub-structs:

```rust
AppState {
    session: Session          // Active session: messages, mode, model
    sessions: Vec<String>     // Available session filenames
    config: Config            // Providers, models, preferences
    work_mode: WorkMode       // Current mode (Chat, Docker, Android, Linux, Code, Web, YOLO, Shell, Image)
    interview: InterviewState  // Clarification flow: questions, phase, answer buffer
    shell: ShellState         // Shell: pid, output buffer, running flag
    sudo: SudoState           // Sudo: show, command, password, cursor
    btw: BtwState             // BTW parallel query: input, streaming, done
    palette: PaletteState     // Command palette: filtered list, selected index
    save_code: SaveCodeState  // Save code popup: blocks, selected index
    file_tree: FileTreeState  // File browser: entries, selected, expanded
    file_preview: FilePreview // File content preview
    write_guard: WriteGuard   // Outside-workspace write confirmation
    diff: DiffView            // Code diff before overwrite
    scroll: ScrollState       // Chat scroll offset
    input: InputState         // Input buffer, cursor position
    history: HistoryState     // Prompt history (last 50)
    compress: CompressState   // Session compression
    rag: RagState             // RAG enabled, fragment count
    session_manager: SessionManager // List/switch sessions
    provider_wizard: ProviderWizard // Add provider flow
    provider_browser: ProviderBrowser // List providers
    help: HelpState           // Help overlay
    exit: ExitConfirm         // Double-Esc exit
}
```

## Module Responsibilities

| Module | Lines | Responsibility |
|---|---|---|
| `state.rs` | 874 | All state structs, enums, `TuiEvent` enum |
| `ui.rs` | 1305 | All rendering: chat area, input bar, toolbars, popups |
| `main.rs` | 276 | App lifecycle: startup, event loop, shutdown |
| `chat.rs` | 462 | aichat backend, code block extraction, image gen |
| `handlers/mod.rs` | 377 | Keyboard dispatch, mouse, paste, resize |
| `handlers/popups.rs` | 672 | All popup keyboard handlers |
| `handlers/chat.rs` | 270 | Shell command exec, aichat streaming |
| `modes.rs` | 305 | Work modes, interview questions, intent |
| `config.rs` | 227 | YAML config read/write, provider CRUD |
| `rag.rs` | 300 | RAG indexing, search, embedding |
| `db.rs` | 132 | SQLite operations for RAG |
| `session.rs` | 62 | Session save/load (YAML format) |
| `fs.rs` | 44 | File system helpers |
| `log.rs` | 34 | Debug logging |

## Key Design Decisions

### Why not use an async AI SDK?
We shell out to `aichat` CLI instead of using a native Rust AI SDK. This gives us access to 40+ provider configs, automatic model negotiation, and tool-use for free. The cost is parsing stdout and losing streaming granularity.

### Why `sudo -S` instead of `pkexec` or `su -c`?
TUI raw mode cannot support terminal password prompts from subprocesses. `sudo -S` accepts the password via stdin, which we pipe from a masked input popup. This keeps the TUI responsive and avoids terminal mode conflicts.

### Why custom RAG instead of a library?
200+ line implementation with SQLite + cosine similarity gives us full control over chunking, indexing, and search without external dependencies. Embeddings via Ollama keep everything local.

### Why YAML for sessions instead of JSON?
`aichat` uses YAML natively, and we piggyback on its session parser. Saves us from writing our own format and keeps compatibility with the CLI tool.

## Threading Model

```
┌──────────────────────────────────────────────────┐
│               main thread (tokio)                 │
│  ┌────────────┐  ┌────────────┐  ┌────────────┐  │
│  │ Terminal   │  │ Event      │  │ Tui Render │  │
│  │ (raw mode) │  │ Stream     │  │ (ratatui)  │  │
│  └────────────┘  └─────┬──────┘  └────────────┘  │
│                        │                          │
│          ┌─────────────▼──────────────┐           │
│          │     mpsc::UnboundedChannel │           │
│          │     <TuiEvent>             │           │
│          └─────────────┬──────────────┘           │
│                        │                          │
│          ┌─────────────▼──────────────┐           │
│          │   Event Loop (select!)     │           │
│          │   - Key events             │           │
│          │   - Chat chunks            │           │
│          │   - Shell output           │           │
│          │   - Timer ticks            │           │
│          └────────────────────────────┘           │
│                                                   │
│  Spawned tasks:                                   │
│  ┌────────────┐ ┌────────────┐ ┌──────────────┐  │
│  │ stream_    │ │ shell_     │ │ compress_    │  │
│  │ aichat()   │ │ command()  │ │ session()    │  │
│  └────────────┘ └────────────┘ └──────────────┘  │
│  ┌────────────┐ ┌────────────┐                    │
│  │ rag_index  │ │ (future)   │                    │
│  │ _workspace │ │ providers  │                    │
│  └────────────┘ └────────────┘                    │
└──────────────────────────────────────────────────┘
```

All spawned tasks send `TuiEvent` variants back to the main event loop via the `mpsc` channel. The event loop uses `tokio::select!` to handle multiple sources concurrently.

## Flow Diagrams

### Session Lifecycle
```
Startup → load config.yaml → list sessions → load last session
  → render initial state → event loop
  ↓
User sends message → append to session.messages
  → AI responds → append response → auto-save to YAML
  ↓
Switch session (F7) → save current → load selected
  → render new session
  ↓
Clean session (F9) → clear messages → save empty session
  ↓
Exit (Esc+Esc) → save current → reset terminal → exit(0)
```

### Popup Stack
Popups are rendered in priority order. Only one popup is active at a time:
1. `ExitConfirm` (highest priority when `show`)
2. `DiffView`
3. `WriteGuard`
4. `SudoPopup`
5. `BTW`
6. `CommandPalette`
7. `FilePreview`
8. `SaveCode`
9. `Interview` (options or text input)
10. `Help`
11. `ProviderWizard`
12. `ProviderBrowser`
13. `SessionManager`

Each popup captures keyboard focus via its own `handle_*_key()` function in `handlers/popups.rs`.
