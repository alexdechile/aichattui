# Sistema de Knowledge Bases — aichattui

Este directorio contiene Knowledge Bases (KB) curados para los modos especializados de aichattui. Son tanto documentación para el desarrollador como contexto inyectable al LLM.

## Índice

| Archivo | Modo | Dominio |
|---|---|---|
| `kb-docker.md` | Docker | Contenedores, Dockerfile, Compose, redes, volúmenes |
| `kb-linux.md` | Linux | Administración, bash, systemd, kernel, permisos |
| `kb-android.md` | Android | Desarrollo Kotlin, Jetpack Compose, Gradle, Material 3 |
| `kb-opencode.md` | Opencode | Skills, tools, subagents, MCP, configuración |

## Cómo funciona

1. aichattui lee hasta 5 archivos `.md` del workspace y los inyecta como contexto al LLM
2. Los KBs con prefijo `kb-` tienen prioridad porque contienen nombres de dominio
3. Cuando se usa un modo especializado (Docker, Linux, Android, Opencode), su system prompt dice explícitamente "consulta los KBs disponibles en el contexto del proyecto"
4. Los modos también activan preguntas de clarificación con opciones seleccionables (↑↓ + Enter) para refinar la consulta
5. Cada pregunta puede tener opciones predefinidas con una recomendación marcada con ★

## Convenciones para contribuir KBs

- **Fuentes oficiales primero**: docs.docker.com > blogs > foros
- **Anti-patrones**: incluir siempre lo que NO hacer
- **Ejemplos cortos**: máximo 15 líneas, van al grano
- **Comandos esenciales**: tabla con comando, descripción, ejemplo
- **Reglas**: numbered list de reglas del oficio
