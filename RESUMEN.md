# Resumen del Proyecto — AIchat TUI

## Domingo 07 de Junio de 2026
- Rust + ratatui + crossterm + tokio. `aichat` 0.30.0 como backend.
- Sesiones en `~/.config/aichat/sessions/*.yaml` (formato nativo).
- Refactor: `main.rs` monolítico → `state.rs`, `session.rs`, `chat.rs`, `ui.rs`, `config.rs`, `fs.rs`, `log.rs`.
- Compilación limpia: 0 errores, 0 warnings, ~2146 líneas total.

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
| F7 | Gestor de sesiones (listar, crear, cambiar, **eliminar**) |
| F8 | Sugerencia de modelo (heurística 0 tokens) |
| F9 | Limpiar sesión |
| F10 | **YOLO mode** — salta confirmación al escribir fuera del workspace |
| Ctrl+B | File tree sidebar (navegación ↑↓→←, preview, copiar contexto) |
| Ctrl+P | Command palette con filtro en vivo |

### Diálogos
- **BTW popup**: input + streaming, Esc cancela, se fusiona como `↳ [BTW]` a la sesión
- **Command Palette**: 11 comandos filtrables
- **Provider Browser**: lista providers desde config.yaml
- **Provider Wizard**: asistente 5 pasos (OpenAI, Anthropic, Google, OpenRouter, OpenAI-compatible, Ollama)
- **Save Code Popup**: al detectar bloques ``` en respuesta, permite guardar uno por uno o todos (`s`)
- **File Preview**: contenido con wrap, `c` copia a input, `r` reemplaza input
- **Outside Write Guard**: popup de confirmación si el path está fuera del workspace

### File Tree (Ctrl+B)
- Sidebar 30% con listado del workspace
- Navegación: ↑↓, →/Enter expande/abre, ←/Backspace sube, `r` refresh
- Ctrl+B togglea foco árbol ↔ input, Esc cierra
- Enter en archivo → preview popup con wrap

### Guardián de escritura
- Path dentro del workspace → guarda directo
- Path fuera → popup: `[Enter]` sí, `[y]` YOLO, `[Esc]` cancelar
- YOLO mode (F10) salta la confirmación

### Seguridad
- **Doble Esc** para salir (primero muestra confirmación)
- Confirmación al escribir fuera del workspace
- No permite eliminar la sesión activa
- No borra archivos existentes sin previo aviso

### Instalación
- `./install.sh`: compila release, copia a `~/.local/bin/`, genera icono PNG 128×128, crea `.desktop` entry
- El menú del sistema lanza `aichattui` en la terminal por defecto (`Terminal=true`)
