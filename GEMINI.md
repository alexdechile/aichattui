# Gemini CLI — aichattui Project Mandates

Este archivo contiene las directrices de ingeniería y convenciones para el desarrollo de `aichattui`.

## Arquitectura de la Aplicación
- **Motor de IA:** Utiliza `aichat` como backend a través de comandos de sistema.
- **TUI:** Construida con `ratatui` y `crossterm`.
- **Async:** Utiliza `tokio` para el bucle de eventos y procesos en segundo plano.

## Convenciones de Código
- **Seguridad UTF-8:** Siempre usar `floor_char_boundary` al hacer slicing de cadenas para evitar pánicos con caracteres multi-byte.
- **Flujo de Guardado:** Seguir el protocolo:
    1. Verificar si el archivo existe (`fs::file_exists`).
    2. Si existe y no es modo YOLO, mostrar `Diff View`.
    3. Si está fuera del workspace, pedir confirmación (Write Guard).
- **Modos de Trabajo:** Cualquier lógica de intención o preguntas de clarificación debe ir en `src/modes.rs`.

## Shell Command Execution
- Cualquier input que empiece con `!` se ejecuta como comando shell en cualquier modo.
- Modo Shell (F11, noveno modo): todo input es un comando.
- La ejecución usa `bash -c <comando>` con `tokio::process::Command`.
- stdout + stderr se leen secuencialmente y se envían como `ShellChunk` events.
- El PID se almacena en `state.shell.pid` para cancelación con Esc.
- El proceso se mata con `kill -TERM <pid>` al presionar Esc.
- El output se guarda en la sesión como mensaje assistant.
- Implementado en `src/handlers/chat.rs::run_shell_command()`.

## Entrevista con Opciones (Selector)
- Las preguntas de clarificación ahora pueden tener opciones predefinidas (`InterviewQuestion.options`).
- Cuando una pregunta tiene opciones, se renderiza como una lista seleccionable (↑↓ + Enter) en lugar de campo de texto libre.
- La opción recomendada se marca con `★` (estrella) y se resalta en verde.
- Las opciones se definen en `modes.rs` con la función helper `opt(label, desc, recommended)`.
- Preguntas sin opciones (como "¿Cuál es el propósito?") siguen usando texto libre como antes.

## Funcionalidades de Ingeniería
- **Scaffolding:** El extractor de bloques de código en `src/chat.rs` soporta el formato ` ```lenguaje:ruta/al/archivo `.
- **Live Preview:** El servidor de preview web se lanza vía Python (`http.server`) y se controla desde la paleta de comandos.
- **Asistente de Codificación:** Antes de enviar prompts, se realiza la entrevista de clarificación con opciones seleccionables definidas en `modes.rs`.

## Registro de Cambios
- Mantener siempre actualizado `RESUMEN.md` con las novedades de cada sesión, siguiendo el formato de fecha descendente (lo más nuevo arriba).
