# Resumen del Proyecto — AIchat TUI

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
