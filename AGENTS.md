# Agents

## Project Overview
`aichattui` is a terminal UI (TUI) chat application that uses `aichat` as its AI backend. Built with Rust, ratatui, crossterm, and tokio. Provides an interactive chat interface with shell command execution, file tree navigation, RAG context retrieval, session management, and multi-provider AI support.

## Build Commands
```bash
# Development build (fast, unoptimized)
cargo build

# Release build (optimized)
cargo build --release

# Check compilation without building
cargo check

# Run tests
cargo test

# Run single test
cargo test test_name

# Install to ~/.local/bin/
cp target/debug/aichattui ~/.local/bin/
```

## Project Structure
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
│   ├── chat.rs          # shell command execution, aichat streaming
│   └── popups.rs        # All popup key handlers
├── fs.rs                # File system utilities
├── session.rs           # Session save/load (YAML)
├── db.rs                # SQLite RAG database
├── rag.rs               # RAG indexing and search engine
└── log.rs               # Debug logging to file
```

## Code Style

### Naming
- **Structs/Enums**: PascalCase (`AppState`, `WorkMode`, `TuiEvent`)
- **Functions/vars**: snake_case (`run_shell_command`, `send_enriched_prompt`)
- **Modules**: snake_case, single word (`chat.rs`, `state.rs`, `handlers/`)
- **Constants**: UPPER_SNAKE_CASE (`PALETTE_COMMANDS`, `WIZARD_TYPES`)

### Conventions
- **No unwrap() in production code** — use pattern matching or `?` operator
- **UTF-8 safety**: Always use `floor_char_boundary` when slicing strings
- **Async**: Use tokio for all async operations (spawn, process, IO)
- **Events**: Use `mpsc::UnboundedChannel<TuiEvent>` for all cross-task communication
- **State**: All mutable state in `AppState`, render reads state immutably
- **Popups**: Follow the pattern: state field → render function → event handler

### Imports
```rust
// Standard library
use std::process::Stdio;
use std::time::{Duration, Instant};

// External crates
use ratatui::{layout::{Constraint, Direction, Layout, Rect}, ...};
use tokio::sync::mpsc;
use crossterm::event::{KeyCode, KeyModifiers};

// Internal modules
use crate::state::{AppState, Message, TuiEvent};
use crate::modes::WorkMode;
```

### Event Flow
1. User input → `main.rs` event loop → `TuiEvent::Key`
2. Popup state check (sudo, btw, palette, etc.)
3. Normal mode → `handle_normal_key()` in `handlers/mod.rs`
4. Shell commands → `run_shell_command()` in `handlers/chat.rs`
5. AI queries → `stream_aichat()` → `TuiEvent::ChatChunk` / `TuiEvent::ChatDone`

## Sudo Password Popup
- Commands starting with `sudo` (via `!` prefix or Shell mode) trigger a password popup
- Password is hidden with `••••` characters
- Sent to `sudo -S` via stdin pipe
- `SudoState` in `state.rs`, rendered in `ui.rs::render_sudo_popup()`, handled in `popups.rs::handle_sudo_key()`

## RAG System
- SQLite database at `~/.config/aichattui/rag.db`
- Uses Ollama embeddings for vector search
- Chunking: 100 lines per chunk, 20 lines overlap
- Cosine similarity search with custom implementation
- Context injected into prompts as `### CONTEXTO RECUPERADO (RAG) ###`

## Aichat Config Updates (Critical)
- **Archivo destino**: `~/.config/aichat/config.yaml` — NO crear `code.yaml` ni `code.yml` local
- **Nunca devolver la config como bloque de código YAML** — el "Save Code Popup" lo guardaría en el workspace, no donde corresponde
- **Workflow correcto** para actualizar modelos/providers:
  - Usar `src/config.rs::update_provider_models(name, &models)` para actualizar modelos de un provider existente
  - Usar `src/config.rs::add_provider(type, name, api_base, api_key, models_str)` para agregar un nuevo provider
  - Leer providers existentes con `read_providers()` y analizarlos antes de modificar
- Si necesitas escribir YAML directamente, usar `serde_yaml` y escribir a `~/.config/aichat/config.yaml` con `std::fs::write`
- La función `suggest_filename()` en `chat.rs` detecta automáticamente bloques YAML con estructura de aichat (`clients:`, `- name:`) y redirige al path correcto

## Hugging Face Inference Providers
- HF tiene un gateway unificado OpenAI-compatible en `https://router.huggingface.co/v1`
- Se configura como `type: openai-compatible` en aichat config.yaml
- **Inference Providers**: Acceso a 200+ modelos de 19 providers (Groq, Together, DeepInfra, Fireworks, etc.)
  - Free tier: $0.10/mes en créditos (suficiente para modelos chicos <8B)
  - PRO ($9/mes): $2/mes en créditos
- **Serverless Inference API** (`api-inference.huggingface.co/models/{id}`):
  - Gratis para modelos <10B (~300 req/hora)
  - NO es OpenAI-compatible — no funciona directo con aichat
- La API key de HF está en `~/Escritorio/.mira/listenv` (línea 64)
- Modelos recomendados para free tier: `meta-llama/Llama-3.1-8B-Instruct`, `microsoft/Phi-3.5-mini-instruct`, `Qwen/Qwen2.5-7B-Instruct`
- Ver `src/state.rs::WIZARD_TYPES` — "Hugging Face" es un preset en el wizard

## Model Emoji System
- `src/ui.rs::model_emoji()` asigna un emoji según la especialidad del modelo:
  - **🧠** Razonamiento: `R1`, `QwQ`, `Think`, `Reason`
  - **🛠️** Código: `Coder`, `Code`
  - **👁️** Visión: `VL`, `Vision`
  - **🚀** Grandes: `Pro`, `70B+`, `Turbo`
  - **⚡** Ligeros/rápidos: `Flash`, `Mini`, `3/7/8B`
  - **🤖** General/default
- Se muestra en: popup de modelos, toolbar (`[F2 Model:⚡ nombre]`) y header (`MODEL: ⚡ nombre`)

## Common Issues
- **Compilation errors**: Run `cargo check` first for fast feedback
- **aichat not found**: Ensure aichat is installed and in PATH
- **OTP WhatsApp fails**: Check `wacli` is authenticated and not locked (use `--lock-wait 10s`)
- **RAG no results**: Ensure Ollama is running with the embedding model pulled
