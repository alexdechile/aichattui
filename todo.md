# Todo

## Implementadas ✓
- [x] Renderizado Markdown en chat (negritas, itálicas, código inline, headings, listas)
- [x] Syntax highlighting en code blocks (syntect, tema base16-ocean.dark)
- [x] Editar y reenviar último mensaje (Ctrl+E)
- [x] Regenerar última respuesta (Ctrl+R)
- [x] Búsqueda en conversación con resaltado (Ctrl+F)

## Backlog — Prioridad Media
- [ ] Exportar sesión a Markdown/HTML
- [ ] Renombrar y eliminar sesiones desde la UI
- [ ] Editar archivos desde el preview (abrir en $EDITOR)
- [ ] Crear/eliminar archivos desde el file tree
- [ ] Notificaciones desktop cuando el AI termina (notify-send)

## 🔗 Integración Comerza CRM (MCP)
Plan completo en `AGENTS.md` del CRM (`/home/alexdechile/apps/comerza-crm/`).
- [ ] **Fase 0**: Crear MCP Server Node.js (`crm-mcp-server/`) con tools: query_postgres, search_products, radiography, run_processor, etc.
- [ ] **Fase 1**: Surface tool calls en la TUI (chat.rs detectar, ui.rs renderizar, state.rs ToolCall struct)
- [ ] **Fase 2**: CRM Work Mode (modes.rs, system prompt + AGENTS.md, entrevista, RAG workspace)

## Backlog — Baja Prioridad
- [ ] Tema/configuración de colores personalizable
- [ ] Búsqueda cross-session (texto en todas las sesiones)
- [ ] Integración git (status, diff, commit desde la app)
- [ ] Soporte MCP (mostrar tools de aichat en la UI)
- [ ] Scroll virtual para conversaciones muy largas
- [ ] Selección selectiva de qué archivos incluir en RAG
- [ ] Copy to clipboard (xclip/wl-clipboard)
- [ ] Atajo para saltar al final del chat
- [ ] Autosave periódico de sesión
- [ ] Vista dividida side-by-side
- [ ] Panel redimensionable (tree 30% fijo hoy)
