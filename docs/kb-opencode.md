# kb-opencode — opencode CLI

**Fuentes:** opencode.ai (documentación oficial), repositorio opencode

## ¿Qué es opencode?

Opencode es un asistente de ingeniería de software que opera desde la terminal. Interpreta tareas, navega el codebase, edita archivos, ejecuta comandos y escribe código. Está potenciado por modelos de lenguaje y un sistema de herramientas (tools) y habilidades (skills).

## Skills

Los skills son instrucciones especializadas que se cargan cuando una tarea coincide con su dominio. Se definen en archivos `.md` y se listan en el system prompt. Ejemplos de skills disponibles en este entorno:

- `agents-sdk` — Construir AI agents con Cloudflare Agents SDK
- `cloudflare` — Plataforma Cloudflare (Workers, KV, D1, R2, etc.)
- `cloudflare-email-service` — Envío/recepción de emails con Cloudflare
- `customize-opencode` — Configuración de opencode (opencode.json, .opencode/)
- `jumpseller-manager` — Gestión de productos en Jumpseller API
- `laudus-api` — Integración con API REST de Laudus ERP
- `laudus-web-automation` — Automatización headless de Laudus vía Puppeteer
- `sandbox-sdk` — Ejecución de código en sandbox seguro
- `scrapling-official` — Web scraping con bypass anti-bot
- `telegram-messenger` — Envío de mensajes a Telegram
- `web-perf` — Análisis de rendimiento web (Core Web Vitals)
- `whatsapp-messenger` — Envío de mensajes a WhatsApp
- `workers-best-practices` — Best practices para Cloudflare Workers
- `wrangler` — CLI de Cloudflare Workers (deploy, config)
- `yield-guardian` — Gestor de inversiones Chile (APV, FFMM)

## Tools principales

| Tool | Descripción |
|---|---|
| `Bash` | Ejecuta comandos shell con timeout y directorio configurable |
| `Read` | Lee archivos del filesystem, con soporte de offset/limit |
| `Write` | Escribe archivos nuevos |
| `Edit` | Edita archivos existentes (buscar y reemplazar texto exacto) |
| `Glob` | Búsqueda de archivos por patrón glob |
| `Grep` | Búsqueda de contenido con regex |
| `WebSearch` | Búsqueda web en tiempo real |
| `WebFetch` | Obtiene contenido de URLs |
| `Task` | Lanza subagentes para tareas complejas o multi-step |
| `Question` | Pregunta al usuario opciones/preferencias |
| `Todowrite` | Mantiene lista de tareas estructuradas |

## Configuración (`opencode.json`)

```json
{
  "model": "claude-sonnet-4-20250514",
  "temperature": 0,
  "max_tokens": 64000,
  "skills": {
    "enabled": true,
    "auto_load": true
  }
}
```

Archivo de configuración en `~/.config/opencode/opencode.json` o en la raíz del proyecto.

## Subagentes

Opencode puede lanzar subagentes vía `Task` tool con distintos perfiles:

- **`explore`**: Búsqueda rápida en codebase (find, grep, entender estructura)
- **`general`**: Tareas multi-step complejas que requieren investigación y ejecución

## MCP (Model Context Protocol)

Soporte para servidores MCP que exponen herramientas adicionales al modelo. Configuración en `opencode.json`:

```json
{
  "mcp_servers": {
    "my-server": {
      "command": "python",
      "args": ["mcp_server.py"],
      "env": { "KEY": "value" }
    }
  }
}
```

## Buenas prácticas

1. **Un solo archivo por tool call** — No mezclar cambios
2. **Preferir Read antes de Edit** — Siempre leer el archivo antes de editarlo
3. **Parallel tool calls** — Múltiples operaciones independientes en paralelo
4. **Usar todo list** — Para tareas con 3+ pasos, usar Todowrite
5. **Verificar compilación** — Siempre correr `cargo check`/`npm run build` después de cambios

## Anti-patrones

- ❌ Editar sin leer primero el archivo
- ❌ Generar URLs o supuestos recursos externos sin verificar
- ❌ Agregar comentarios explicativos de código nuevo (solo si se pide)
- ❌ Crear archivos de documentación (`*.md`) sin pedido explícito
- ❌ Commitear sin que el usuario lo pida explícitamente
