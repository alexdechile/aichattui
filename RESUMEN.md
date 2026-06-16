# Resumen del Proyecto — AIchat TUI

## Lunes 16 de Junio de 2026

### Hugging Face Inference Providers + Model Emojis

- **Nuevo preset en WIZARD_TYPES**: "Hugging Face" agregado al wizard de Add Provider con API base `https://router.huggingface.co/v1` y 3 modelos preconfigurados para free tier.
- **Provider configurado**: `huggingface` agregado a `~/.config/aichat/config.yaml` con API key de `~/.mira/listenv`. Modelos: `meta-llama/Llama-3.1-8B-Instruct`, `microsoft/Phi-3.5-mini-instruct`, `Qwen/Qwen2.5-7B-Instruct`.
- **Model Emoji System**: Nueva función `model_emoji()` en `src/ui.rs:18` que asigna emoji según especialidad: 🧠 razonamiento, 🛠️ código, 👁️ visión, 🚀 grande, ⚡ rápido/chico, 🤖 default.
- **UI actualizada**: Emojis visibles en el popup de modelos, toolbar (`[F2 Model:⚡ nombre]`) y header (`MODEL: ⚡ nombre`).
- **Documentación**: AGENTS.md actualizado con secciones de HF Inference Providers y Model Emoji System.

## Viernes 12 de Junio de 2026

### Input Multi-línea con Wrap
- **Input expandido**: El área de entrada aumentó de 3 a 5 líneas de altura (`Constraint::Length(3)` → `Length(5)`), dando 3 líneas visibles de texto en vez de 1.
- **Wrap automático**: `Paragraph` del input ahora usa `.wrap(Wrap { trim: false })` — texto largo se envuelve a la siguiente línea en vez de desbordarse invisiblemente.
- **Cursor adaptativo**: La posición del cursor se calcula como `(cursor_position / inner_width, cursor_position % inner_width)` para seguir correctamente el texto envuelto.
- **Archivos**: `src/ui.rs` — layout constraints, Wrap en `render_input`, cálculo de cursor visual.

## Miércoles 10 de Junio de 2026

### Sudo Password Popup
- **`!sudo <comando>`**: Cuando un comando shell empieza con `sudo` (vía `!` o modo Shell), en vez de ejecutarlo directo, abre un popup pidiendo la contraseña.
- **Input enmascarado**: Los caracteres se muestran como `••••` para seguridad visual.
- **Ejecución con `sudo -S`**: La contraseña se pipea por stdin a `sudo -S`, que es el método estándar para sudo headless.
- **Cancelación**: Esc cierra el popup sin ejecutar, limpia la contraseña de memoria.
- **Estados**: `SudoState` en `state.rs` con `show`, `command`, `password`, `cursor`. Render en `render_sudo_popup()`. Handler dedicado `handle_sudo_key()` en popups.
- **Navegación completa**: ← → Home End para moverse en el campo, Backspace/Delete para borrar.

### Shell Command Execution Inline

- **`!comando`**: Cualquier input que empiece con `!` se ejecuta como comando shell desde cualquier modo. El output se transmite en vivo al chat.
- **Modo Shell**: Nuevo modo (F11, ciclo de 9 modos) donde todo input es un comando shell. Ideal para sesiones de terminal.
- **Streaming en vivo**: stdout y stderr se leen secuencialmente y se muestran como mensaje de assistant. Código de salida mostrado al final (solo si != 0).
- **Cancelación**: Esc mata el proceso hijo con SIGTERM y limpia la respuesta.
- **Indicador `⎈ RUN`**: Barra superior muestra el icono de ancla en cyan cuando hay un comando corriendo.
- **Persistencia**: El comando y su output se guardan en la sesión como mensajes user/assistant.
- **Ejecución**: `bash -c <comando>` en el directorio del workspace. `kill_on_drop(true)` para limpieza automática.

### Entrevista con Opciones Seleccionables

- **Selector de opciones (↑↓ + Enter)**: Las preguntas de clarificación ahora pueden presentar opciones predefinidas. El usuario navega con ↑↓ y selecciona con Enter, en vez de escribir texto libre.
- **Recomendación visual**: La opción recomendada se marca con `★` y se resalta en verde. Al seleccionarla, se envía su label como respuesta.
- **Modos con opciones**: Todos los modos que tenían entrevista ahora tienen opciones concretas: Docker (lenguaje, compose, base), Android (Compose/XML, API level, red), Linux (distro, propósito, init), Code (rápido/escalable, tests), Web (estilo, framework).
- **Preguntas mixtas**: Una entrevista puede combinar preguntas con opciones y preguntas de texto libre. Ej: Web modo tiene "propósito" (texto) + "estilo" (opciones) + "framework" (opciones).
- **Tipos nuevos**: `InterviewQuestion` y `InterviewOption` en `state.rs`. Helpers `q()` y `opt()` en `modes.rs`.
- **Tests**: 35 tests pasan, 0 warnings.

## Martes 09 de Junio de 2026

### Implementación RAG + Knowledge Bases

- **RAG Engine**: Nuevo módulo `rag.rs` + `db.rs` que indexa el workspace completo con embeddings vía Ollama. Chunking 100 líneas / 20 overlap, almacenamiento persistente en SQLite (`~/.config/aichattui/rag.db`), búsqueda por similitud coseno. Se integra en el pipeline de prompts como `### CONTEXTO RECUPERADO (RAG) ###`.
- **Knowledge Bases**: 5 archivos MD en `docs/` creados con conocimiento curado de Docker, Linux, Android y opencode. Sirven doble propósito: documentación y contexto inyectado al LLM.
- **Modos especializados**: Agregados `Docker`, `Android` y `Linux` a `WorkMode` (ahora 8 modos). Cada uno con system prompt detallado, entrevista de clarificación, icono y detección de intención.
- **Atajos**: F12 para re-indexar RAG. Palette commands: "Toggle RAG", "Re-index RAG".
- **UI**: Indicador `RAG: N fragmentos` en la barra superior.
- **Sincronización de Ollama**: Implementado comando "Sync Ollama Models" en la paleta para detectar y agregar automáticamente todos los modelos instalados localmente a `config.yaml`.
- **Actualización Dinámica de Modelos**: La lista de modelos se refresca en caliente tras el sync, sin necesidad de reiniciar la TUI.
- **Acceso Directo a YOLO Mode**: Agregado el comando de YOLO mode a la paleta para mejorar la visibilidad de la función (además del atajo F10).
- **Asistente de Codificación Inteligente**: Implementado flujo de clarificación proactiva para modos `Web` y `Code`.
- **Ingesta de Contexto MD**: Escaneo automático de archivos `.md` del workspace para alimentar al LLM.
- **Scaffolding Multi-archivo**: Soporte para crear estructuras de carpetas completas mediante bloques de código con rutas (` ```rust:src/main.rs `).
- **Vista de Diff Quirúrgico**: Antes de sobrescribir un archivo, la app muestra un popup con las diferencias (`+`/`-`) para revisión manual.
- **Live Web Preview**: 
    - Comando para iniciar servidor web local (Python) desde la paleta.
    - Tecla rápida `v` para abrir el preview instantáneamente en el navegador.
- **Documentación**: Actualizada la ayuda (F1) con los nuevos atajos y comandos de ingeniería.

## Domingo 07 de Junio de 2026
- Rust + ratatui + crossterm + tokio. `aichat` 0.30.0 como backend.
- Sesiones en `~/.config/aichat/sessions/*.yaml` (formato nativo).
- Refactor: `main.rs` monolítico → 8 módulos.
- Compilación limpia: 0 errores, 0 warnings, ~2542 líneas.

## Features actuales

### Toolbars
- **Superior**: workspace, sesión activa, modelo, tokens estimados, indicador Ctrl+P
- **Inferior**: botones clickeables F2-F10 + Esc Exit

### Acciones rápidas
| Tecla | Acción |
|---|---|
| F1 / ? | Help overlay (panel izquierdo, todos los atajos) |
| F2 | Seleccionar modelo (`[auto]` delega en aichat) |
| F3 | Comprimir sesión (resumen vía LLM) |
| F4 | BTW — consulta paralela sin interrumpir |
| F5 | Toggle code-only mode |
| F6 | Toggle exec mode (`-e`) |
| F7 | Gestor de sesiones (listar, crear, cambiar, eliminar) |
| F8 | Sugerencia de modelo (heurística 0 tokens) |
| F9 | Limpiar sesión |
| F10 | **YOLO mode** — salta confirmación al escribir fuera del workspace |
| Ctrl+B | File tree sidebar (navegación, preview, copiar contexto) |
| Ctrl+P | Command palette con filtro en vivo |
| **↑ / ↓** | **Historial de prompts** (mensajes enviados) |
| Ctrl+↑ / Ctrl+↓ | Scroll de chat |
| PgUp / PgDn | Scroll de chat (pasos grandes) |

### Diálogos
- **BTW popup**: input + streaming, Esc cancela, se fusiona como `↳ [BTW]` a la sesión
- **Command Palette**: 11 comandos filtrables
- **Provider Browser**: lista providers desde config.yaml
- **Provider Wizard**: asistente 5 pasos (OpenAI, Anthropic, Google, OpenRouter, OpenAI-compatible, Ollama)
- **Save Code Popup**: al detectar bloques ```, Enter guarda uno, `s` todos, ↑↓ navega
- **File Preview**: contenido con wrap, `c` copia a input, `r` reemplaza input
- **Outside Write Guard**: popup si el path está fuera del workspace
- **Historial de prompts**: ↑↓ recorre los últimos 50 mensajes enviados
- **Entrevista con opciones**: Cuando la pregunta tiene opciones predefinidas, se navega con ↑↓ y se selecciona con Enter. La opción recomendada (★) se resalta en verde. Preguntas sin opciones usan texto libre.

### File Tree (Ctrl+B)
- Sidebar 30% con listado del workspace
- Navegación: ↑↓, →/Enter expande/abre, ←/Backspace sube, `r` refresh
- Ctrl+B togglea foco árbol ↔ input, Esc cierra
- Enter en archivo → preview popup con wrap (fix UTF-8 multi-byte)

### Guardián de escritura
- Path dentro del workspace → guarda directo
- Path fuera → popup: `[Enter]` sí, `[y]` YOLO, `[Esc]` cancelar
- YOLO mode (F10) salta la confirmación

### Seguridad
- **Doble Esc** para salir (primero muestra confirmación)
- Confirmación al escribir fuera del workspace
- No permite eliminar la sesión activa
- No borra archivos existentes sin previo aviso

### Providers configurados
| Provider | API Base | API Key |
|---|---|---|
| **NVIDIA NIM** | `integrate.api.nvidia.com/v1` | `nvapi-...` en config.yaml |
| **DeepInfra** | `api.deepinfra.com/v1/openai` | `jWbuz...` en `~/Escritorio/.mira/listenv` |
| **Ollama** | `localhost:11434/v1` | local |

Modelos NVIDIA: llama-3.1-8b/70b, llama-3.3-70b, deepseek-v4-flash/pro, phi-4-mini, qwen3.5-397b
Modelos DeepInfra: DeepSeek-V4-Flash, DeepSeek-V3.2, Qwen2.5-72B, Llama-3.3-70B-Turbo, Step-3.5-Flash

### Instalación
- `./install.sh`: compila release, copia a `~/.local/bin/`, genera icono PNG 128×128, crea `.desktop` entry
- El menú del sistema lanza `aichattui` en la terminal por defecto (`Terminal=true`)
