use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap},
    Frame,
};
use crate::state::{AppAction, AppState, PALETTE_COMMANDS, ToolbarButton, WIZARD_TYPES};

pub fn shorten_model_name(name: &str) -> String {
    if name == "[auto]" {
        return "[auto]".to_string();
    }
    if name.len() > 25 {
        if let Some(slash_idx) = name.rfind('/') {
            name[slash_idx + 1..].to_string()
        } else if let Some(colon_idx) = name.rfind(':') {
            name[colon_idx + 1..].to_string()
        } else {
            format!("...{}", &name[name.len() - 22..])
        }
    } else {
        name.to_string()
    }
}

pub fn get_toolbar_buttons(active_model: &str, code_only: bool, exec_mode: bool, yolo_mode: bool) -> Vec<ToolbarButton> {
    let mut buttons = Vec::new();
    let mut current_x = 0;

    let labels = vec![
        (AppAction::SelectModel, format!("[F2 Model:{}]", shorten_model_name(active_model))),
        (AppAction::Compress, "[F3 Compress]".to_string()),
        (AppAction::Btw, "[F4 Btw]".to_string()),
        (AppAction::CodeMode, format!("[F5 Code:{}]", if code_only { "ON" } else { "OFF" })),
        (AppAction::ExecMode, format!("[F6 Exec:{}]", if exec_mode { "ON" } else { "OFF" })),
        (AppAction::SelectSession, "[F7 Sessions]".to_string()),
        (AppAction::SuggestModel, "[F8 Suggest]".to_string()),
        (AppAction::ClearSession, "[F9 Clear]".to_string()),
        (AppAction::YoloMode, format!("[F10 YOLO:{}]", if yolo_mode { "🔥" } else { "OFF" })),
        (AppAction::Exit, "[Esc Exit]".to_string()),
    ];

    for (id, label) in labels {
        let width = label.len() as u16;
        buttons.push(ToolbarButton { id, label, x: current_x, width });
        current_x += width + 1;
    }
    buttons
}

pub fn wrap_lines(lines: Vec<Line>, max_width: u16) -> Vec<Line> {
    let mut wrapped = Vec::new();
    let max_w = max_width as usize;
    if max_w == 0 { return lines; }
    for line in lines {
        let raw = line.to_string();
        let indent = if raw.starts_with("  ") { "  " } else { "" };
        let content = if !indent.is_empty() { &raw[2..] } else { &raw };
        let chunk_size = max_w.saturating_sub(indent.len());
        if chunk_size == 0 { wrapped.push(line); continue; }
        if content.len() <= chunk_size { wrapped.push(line); }
        else {
            let mut start = 0;
            while start < content.len() {
                let byte_end = (start + chunk_size).min(content.len());
                let end = content.floor_char_boundary(byte_end);
                if end == start { break; }
                wrapped.push(Line::from(vec![
                    Span::raw(indent.to_string()),
                    Span::raw(content[start..end].to_string()),
                ]));
                start = end;
            }
        }
    }
    wrapped
}

pub fn left_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let vert = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    let horiz = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(percent_x), Constraint::Percentage(100 - percent_x)])
        .split(vert[1]);
    horiz[0]
}

pub fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

pub fn render(frame: &mut Frame, state: &mut AppState) {
    let size = frame.area();
    crate::log::log(&format!("RENDER size={}x{} tree={} focus={} scroll={}",
        size.width, size.height, state.show_file_tree, state.tree_focused, state.scroll_offset));

    if state.show_file_tree {
        let main_split = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
            .split(size);
        render_file_tree(frame, state, main_split[0]);
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(5), Constraint::Length(3), Constraint::Length(1)])
            .split(main_split[1]);
        render_top_bar(frame, state, chunks[0]);
        render_chat(frame, state, chunks[1]);
        render_input(frame, state, chunks[2]);
        render_bottom_bar(frame, state, chunks[3]);
    } else {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(5), Constraint::Length(3), Constraint::Length(1)])
            .split(size);
        render_top_bar(frame, state, chunks[0]);
        render_chat(frame, state, chunks[1]);
        render_input(frame, state, chunks[2]);
        render_bottom_bar(frame, state, chunks[3]);
    }

    if state.show_model_popup { render_model_popup(frame, state, size); }
    if state.show_session_popup { render_session_popup(frame, state, size); }
    if state.show_btw_popup { render_btw_popup(frame, state, size); }
    if state.show_palette { render_palette(frame, state, size); }
    if state.show_provider_browser { render_provider_browser(frame, state, size); }
    if state.show_wizard { render_wizard(frame, state, size); }
    if state.show_save_popup { render_save_popup(frame, state, size); }
    if state.show_file_preview { render_file_preview(frame, state, size); }
    if state.pending_outside_write.is_some() { render_outside_write_popup(frame, state, size); }
    if state.show_mode_popup { render_mode_popup(frame, state, size); }
    if state.show_image_path_popup { render_image_path_popup(frame, state, size); }
    if state.show_help { render_help_popup(frame, state, size); }

    if state.show_btw_popup {
        let popup_area = centered_rect(70, 40, size);
        frame.set_cursor_position((popup_area.x + 3 + state.btw_cursor as u16, popup_area.y + 2));
    } else if state.show_session_popup && state.show_new_session_input {
        let popup_area = centered_rect(50, 50, size);
        frame.set_cursor_position((popup_area.x + 3 + state.new_session_name.len() as u16, popup_area.y + 2));
    } else if state.show_palette {
        let popup_area = centered_rect(60, 45, size);
        frame.set_cursor_position((popup_area.x + 2 + state.palette_filter.len() as u16, popup_area.y + 1));
    }
}

fn render_top_bar(frame: &mut Frame, state: &AppState, area: Rect) {
    let mode = state.active_mode;
    let mode_color = mode.color();
    let spans = vec![
        Span::styled(format!(" {} {} ", mode.icon(), mode.label()), Style::default().fg(Color::Black).bg(mode_color).add_modifier(Modifier::BOLD)),
        Span::raw("  "),
        Span::styled(" WORKSPACE: ", Style::default().fg(Color::White).bg(Color::Blue).add_modifier(Modifier::BOLD)),
        Span::styled(format!(" {} ", state.workspace), Style::default().fg(Color::White).bg(Color::DarkGray)),
        Span::raw("  "),
        Span::styled(" SESION: ", Style::default().fg(Color::Black).bg(Color::Green).add_modifier(Modifier::BOLD)),
        Span::styled(format!(" {} ", state.active_session), Style::default().fg(Color::White).bg(Color::DarkGray)),
        Span::raw("  "),
        Span::styled(" MODEL: ", Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Span::styled(format!(" {} ", shorten_model_name(&state.active_model)), Style::default().fg(Color::White).bg(Color::DarkGray)),
        Span::raw("  "),
        Span::styled(" TOKENS: ", Style::default().fg(Color::White).bg(Color::Magenta).add_modifier(Modifier::BOLD)),
        Span::styled(format!(" {} (est.) ", state.tokens_consumed), Style::default().fg(Color::White).bg(Color::DarkGray)),
        Span::raw("  "),
        Span::styled(" Ctrl+P ", Style::default().fg(Color::Black).bg(Color::Rgb(100, 100, 100)).add_modifier(Modifier::BOLD)),
    ];
    frame.render_widget(Paragraph::new(Line::from(spans)).style(Style::default().bg(Color::Reset)), area);
}

fn render_chat(frame: &mut Frame, state: &mut AppState, area: Rect) {
    let mut chat_lines = Vec::new();
    for msg in &state.messages {
        let role = if msg.role == "user" {
            Span::styled("● Usuario", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))
        } else {
            Span::styled("● Asistente", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        };
        chat_lines.push(Line::from(vec![role]));
        for line in msg.content.lines() {
            chat_lines.push(Line::from(vec![Span::raw("  "), Span::raw(line)]));
        }
        chat_lines.push(Line::from(""));
    }
    if state.is_loading {
        chat_lines.push(Line::from(vec![
            Span::styled("● Asistente", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::styled(" (generando...)", Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC)),
        ]));
        for line in state.current_response.lines() {
            chat_lines.push(Line::from(vec![Span::raw("  "), Span::raw(line)]));
        }
        chat_lines.push(Line::from(vec![Span::raw("  "), Span::styled("█", Style::default().fg(Color::Cyan))]));
        chat_lines.push(Line::from(""));
    }
    let inner_w = area.width.saturating_sub(2);
    let wrapped = wrap_lines(chat_lines, inner_w);
    let inner_h = area.height.saturating_sub(2) as usize;
    let max_scroll = wrapped.len().saturating_sub(inner_h);
    if state.scroll_offset > max_scroll { state.scroll_offset = max_scroll; }
    let visible = if wrapped.is_empty() { &[] } else {
        let end = std::cmp::min(state.scroll_offset + inner_h, wrapped.len());
        &wrapped[state.scroll_offset..end]
    };
    let pct = if max_scroll > 0 { (state.scroll_offset * 100) / max_scroll } else { 100 };
    let block = Block::default()
        .title(Span::styled(format!(" Conversación [Scroll: {}/{} - {}%] ", state.scroll_offset, max_scroll, pct),
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if state.is_loading { Color::Yellow } else { Color::DarkGray }));
    frame.render_widget(Paragraph::new(visible.to_vec()).block(block), area);
}

fn render_input(frame: &mut Frame, state: &mut AppState, area: Rect) {
    let title = if !state.status_message.is_empty() {
        format!(" [{}] ", state.status_message)
    } else if !state.model_suggestion.is_empty() {
        format!(" {} → presiona F2 para cambiar ", state.model_suggestion)
    } else {
        " Tu Mensaje (Enter enviar, Ctrl+P/F1, F2-F10, Ctrl+B árbol) ".to_string()
    };
    let block = Block::default()
        .title(Span::styled(title, Style::default().fg(Color::White).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if !state.status_message.is_empty() { Color::LightGreen } else { Color::Green }));
    frame.render_widget(Paragraph::new(state.input.as_str()).block(block), area);
    if !state.is_loading && !state.show_model_popup && !state.show_session_popup && !state.show_btw_popup && !state.show_palette && !state.show_provider_browser && !state.show_wizard && !state.show_save_popup && !state.show_file_preview && !(state.show_file_tree && state.tree_focused) {
        frame.set_cursor_position((area.x + 1 + state.cursor_position as u16, area.y + 1));
    }
}

fn render_bottom_bar(frame: &mut Frame, state: &AppState, area: Rect) {
    let buttons = get_toolbar_buttons(&state.active_model, state.code_only, state.execute_mode, state.yolo_mode);
    let mut spans = Vec::new();
    for btn in &buttons {
        let style = match btn.id {
            AppAction::SelectModel => Style::default().fg(Color::Yellow),
            AppAction::Compress => Style::default().fg(Color::Magenta),
            AppAction::Btw => Style::default().fg(Color::Green),
            AppAction::CodeMode if state.code_only => Style::default().fg(Color::Black).bg(Color::Cyan),
            AppAction::CodeMode => Style::default().fg(Color::Cyan),
            AppAction::ExecMode if state.execute_mode => Style::default().fg(Color::Black).bg(Color::LightRed),
            AppAction::ExecMode => Style::default().fg(Color::LightRed),
            AppAction::SelectSession => Style::default().fg(Color::Green),
            AppAction::SuggestModel => Style::default().fg(Color::Blue),
            AppAction::ClearSession => Style::default().fg(Color::Red),
            AppAction::YoloMode if state.yolo_mode => Style::default().fg(Color::Black).bg(Color::LightRed),
            AppAction::YoloMode => Style::default().fg(Color::LightRed),
            AppAction::Exit => Style::default().fg(Color::DarkGray),
        };
        spans.push(Span::styled(&btn.label, style));
        spans.push(Span::raw(" "));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)).style(Style::default().bg(Color::Reset)), area);
}

fn render_model_popup(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(65, 50, size);
    frame.render_widget(Clear, area);
    let items: Vec<ListItem> = state.available_models.iter().enumerate().map(|(i, m)| {
        let style = if i == state.selected_popup_index {
            Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)
        } else { Style::default().fg(Color::White) };
        ListItem::new(format!("  {}", m)).style(style)
    }).collect();
    let block = Block::default()
        .title(Span::styled(" Elegir Modelo (F2 / Esc cerrar) ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL).border_style(Style::default().fg(Color::Yellow));
    frame.render_widget(List::new(items).block(block), area);
}

fn render_session_popup(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(50, 50, size);
    frame.render_widget(Clear, area);
    if state.show_new_session_input {
        let mut c = Vec::new();
        c.push(Line::from(Span::styled(" Nombre de la nueva sesión:", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))));
        c.push(Line::from(""));
        c.push(Line::from(Span::raw(if state.new_session_name.is_empty() {
            " (escribe y Enter) ".to_string()
        } else { format!(" > {}", state.new_session_name) })));
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(" [Enter] crear  [Esc] cancelar", Style::default().fg(Color::DarkGray))));
        let block = Block::default()
            .title(Span::styled(" Nueva Sesión ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)))
            .borders(Borders::ALL).border_style(Style::default().fg(Color::Green));
        frame.render_widget(Paragraph::new(c).block(block), area);
        return;
    }
    let mut items: Vec<ListItem> = state.session_list.iter().enumerate().map(|(i, s)| {
        let prefix = if *s == state.active_session { " ▶" } else { "  " };
        let style = if i == state.selected_popup_index {
            Style::default().fg(Color::Black).bg(Color::White)
        } else if *s == state.active_session {
            Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)
        } else { Style::default().fg(Color::White) };
        ListItem::new(format!("{}{}", prefix, s)).style(style)
    }).collect();
    let new_style = if state.selected_popup_index == state.session_list.len() {
        Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)
    } else { Style::default().fg(Color::Yellow) };
    items.push(ListItem::new("  [+] Nueva sesión...".to_string()).style(new_style));
    let block = Block::default()
        .title(Span::styled(" Sesiones (F7 / Esc cerrar) ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL).border_style(Style::default().fg(Color::Green));
    frame.render_widget(List::new(items).block(block), area);
}

fn render_btw_popup(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(70, 40, size);
    frame.render_widget(Clear, area);
    let mut c = Vec::new();
    c.push(Line::from(Span::styled(" Consulta paralela (BTW):", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))));
    c.push(Line::from(""));
    let display = if !state.btw_loading {
        let mut chars: Vec<char> = state.btw_input.chars().collect();
        if state.btw_cursor < chars.len() { chars[state.btw_cursor] = '█'; }
        format!(" > {}", chars.into_iter().collect::<String>())
    } else { format!(" > {}", state.btw_input) };
    c.push(Line::from(Span::raw(display)));
    if state.btw_loading && !state.btw_response.is_empty() {
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(" Respuesta:", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))));
        for line in state.btw_response.lines() { c.push(Line::from(Span::raw(format!("  {}", line)))); }
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(" █ Generando...", Style::default().fg(Color::Green))));
    } else if !state.btw_response.is_empty() {
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(" Respuesta:", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))));
        for line in state.btw_response.lines() { c.push(Line::from(Span::raw(format!("  {}", line)))); }
    } else if !state.btw_loading {
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(" [Enter] enviar  [Esc] cerrar", Style::default().fg(Color::DarkGray))));
    }
    let block = Block::default()
        .title(Span::styled(" BTW - Consulta Paralela ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL).border_style(Style::default().fg(Color::Green));
    frame.render_widget(Paragraph::new(c).block(block), area);
}

fn render_palette(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(60, 45, size);
    frame.render_widget(Clear, area);
    let mut c = Vec::new();
    let filter_display = if state.palette_filter.is_empty() { " > ".to_string() } else { format!(" > {}", state.palette_filter) };
    c.push(Line::from(Span::styled(filter_display, Style::default().fg(Color::White).bg(Color::DarkGray))));
    c.push(Line::from(Span::styled(
        format!(" {} commands", state.palette_filtered.len()),
        Style::default().fg(Color::DarkGray),
    )));
    let max_visible = (area.height.saturating_sub(4)) as usize;
    let scroll_off = if state.palette_selected >= max_visible { state.palette_selected - max_visible + 1 } else { 0 };
    for (disp_i, &idx) in state.palette_filtered.iter().enumerate().skip(scroll_off).take(max_visible) {
        let item = &PALETTE_COMMANDS[idx];
        let is_sel = disp_i == state.palette_selected;
        let name_style = if is_sel {
            Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)
        } else { Style::default().fg(Color::White) };
        let desc_style = if is_sel {
            Style::default().fg(Color::Black).bg(Color::Yellow)
        } else { Style::default().fg(Color::DarkGray) };
        c.push(Line::from(vec![
            Span::styled(format!(" {}", item.name), name_style),
            Span::raw(" "),
            Span::styled(item.desc, desc_style),
        ]));
    }
    let block = Block::default()
        .title(Span::styled(" Command Palette (Ctrl+P) ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL).border_style(Style::default().fg(Color::Cyan));
    frame.render_widget(Paragraph::new(c).block(block), area);
}

fn render_provider_browser(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(65, 50, size);
    frame.render_widget(Clear, area);
    let mut c = Vec::new();
    let sel = state.browser_selected;
    if state.browser_providers.is_empty() {
        c.push(Line::from(Span::styled(" No hay providers configurados.", Style::default().fg(Color::White))));
        c.push(Line::from(Span::styled(" Usa Ctrl+P > \"Add Provider\" para agregar uno.", Style::default().fg(Color::DarkGray))));
    } else if sel < state.browser_providers.len() {
        let p = &state.browser_providers[sel];
        c.push(Line::from(Span::styled(format!(" Provider: {} ({})", p.name, p.type_name),
            Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))));
        c.push(Line::from(Span::styled(format!(" API Base: {}", p.api_base), Style::default().fg(Color::DarkGray))));
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(" Modelos:", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))));
        for m in &p.models {
            let style = Style::default().fg(Color::White);
            c.push(Line::from(Span::raw(format!("  - {}", m)).style(style)));
        }
    }
    c.push(Line::from(""));
    c.push(Line::from(Span::styled(" [Up/Down] navegar  [Esc] cerrar", Style::default().fg(Color::DarkGray))));
    let block = Block::default()
        .title(Span::styled(" Providers ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL).border_style(Style::default().fg(Color::Cyan));
    frame.render_widget(Paragraph::new(c).block(block), area);
}

fn render_wizard(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(70, 50, size);
    frame.render_widget(Clear, area);
    let mut c = Vec::new();
    c.push(Line::from(Span::styled(" Asistente: Agregar Provider ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))));
    c.push(Line::from(""));

    if state.wizard_step == 0 {
        c.push(Line::from(Span::styled(" Selecciona el tipo de provider:", Style::default().fg(Color::White))));
        c.push(Line::from(""));
        for (i, (_, label, _, _)) in WIZARD_TYPES.iter().enumerate() {
            let style = if i == state.wizard_type_idx {
                Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else { Style::default().fg(Color::White) };
            c.push(Line::from(Span::raw(format!("  {}", label)).style(style)));
        }
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(" [Up/Down] seleccionar  [Enter] siguiente  [Esc] cancelar", Style::default().fg(Color::DarkGray))));
    } else {
        let prompts = ["Nombre del provider:", "API Base URL:", "API Key:", "Modelos (separados por coma):"];
        let prompt_idx = state.wizard_step - 1;
        let values = [&state.wizard_name, &state.wizard_api_base, &state.wizard_api_key, &state.wizard_models];
        c.push(Line::from(Span::styled(format!(" Paso {}/4: {}", state.wizard_step, prompts[prompt_idx]),
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD))));
        c.push(Line::from(""));
        c.push(Line::from(Span::raw(format!(" > {}", state.wizard_input))));
        if state.wizard_input.is_empty() && prompt_idx < 4 {
            let def = values[prompt_idx];
            if !def.is_empty() {
                c.push(Line::from(Span::styled(format!(" (default: {})", def), Style::default().fg(Color::DarkGray))));
            }
        }
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(" [Enter] confirmar  [Esc] cancelar", Style::default().fg(Color::DarkGray))));
    }

    let block = Block::default()
        .borders(Borders::ALL).border_style(Style::default().fg(Color::Green));
    frame.render_widget(Paragraph::new(c).block(block), area);
}

fn render_file_tree(frame: &mut Frame, state: &AppState, area: Rect) {
    let border_style = if state.tree_focused {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let hint = if state.tree_focused {
        " ↑↓→←/Ent/Back/r"
    } else {
        " Ctrl+B foco"
    };
    let block = Block::default()
        .title(Span::styled(
            format!("{} {} {}", if state.tree_focused { "▶" } else { "📁" }, "Workspace", hint),
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_style(border_style);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines: Vec<Line> = Vec::new();
    for (i, entry) in state.file_tree_entries.iter().enumerate() {
        let selected = i == state.file_tree_selected && state.tree_focused;
        let prefix = if entry.is_dir { "📁 " } else { "  " };
        let display = if entry.is_dir {
            format!("{}/", entry.name)
        } else {
            entry.name.clone()
        };
        let style = if selected {
            Style::default().fg(Color::Black).bg(Color::Cyan)
        } else if entry.is_dir {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default().fg(Color::White)
        };
        lines.push(Line::from(Span::styled(format!("{}{}", prefix, display), style)));
    }
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(" (vacío)", Style::default().fg(Color::DarkGray))));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_save_popup(frame: &mut Frame, state: &AppState, size: Rect) {
    crate::log::log(&format!("RENDER save_popup blocks={} sel={}", state.pending_blocks.len(), state.save_selected));
    let area = centered_rect(65, 45, size);
    frame.render_widget(Clear, area);
    let mut c = Vec::new();
    c.push(Line::from(Span::styled(
        " Bloques de código detectados",
        Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
    )));
    c.push(Line::from(""));
    if state.pending_blocks.is_empty() {
        c.push(Line::from(Span::styled(" (sin bloques)", Style::default().fg(Color::DarkGray))));
    }
    for (i, block) in state.pending_blocks.iter().enumerate() {
        let sel = i == state.save_selected;
        let style = if sel {
            Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::White)
        };
        let lines = block.code.lines().count();
        let code_preview = block.code.lines().next().unwrap_or("");
        let preview = if code_preview.len() > 50 {
            format!("{}...", &code_preview[..50])
        } else {
            code_preview.to_string()
        };
        c.push(Line::from(vec![
            Span::styled(format!(" [{}] ", i + 1), style),
            Span::styled(format!("{} ({})", block.suggested_filename, block.language), style),
        ]));
        c.push(Line::from(Span::styled(
            format!("      {} líneas | {}", lines, preview),
            if sel {
                Style::default().fg(Color::Black).bg(Color::Yellow)
            } else {
                Style::default().fg(Color::DarkGray)
            },
        )));
        c.push(Line::from(""));
    }
    let total = state.pending_blocks.len();
    let hint = if total > 1 {
        " [s] guardar todos  [Enter] este  [↑↓]  [Esc] salir"
    } else {
        " [Enter] guardar  [↑↓] navegar  [Esc] salir"
    };
    c.push(Line::from(Span::styled(hint, Style::default().fg(Color::DarkGray))));
    let block = Block::default()
        .title(Span::styled(" Guardar Código ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Green));
    frame.render_widget(Paragraph::new(c).block(block), area);
}

fn render_file_preview(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(75, 75, size);
    frame.render_widget(Clear, area);

    let path_display = if state.preview_path.len() > 50 {
        format!("...{}", &state.preview_path[state.preview_path.len()-47..])
    } else {
        state.preview_path.clone()
    };

    let title = format!(" {} — [c] copiar [r] reemplazar [Esc]", path_display);
    let block = Block::default()
        .title(Span::styled(&title, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let inner_h = inner.height as usize;
    let max_content = inner_h;
    let total = state.preview_content.lines().count();
    let truncated = if total > max_content {
        let take = max_content.saturating_sub(1);
        let lines: Vec<&str> = state.preview_content.lines().take(take).collect();
        format!("{}\n↕ {} líneas total", lines.join("\n"), total)
    } else {
        state.preview_content.clone()
    };

    let content = Paragraph::new(truncated)
        .wrap(Wrap { trim: false })
        .style(Style::default().fg(Color::White));
    frame.render_widget(content, inner);
}

fn render_help_popup(frame: &mut Frame, _state: &AppState, size: Rect) {
    let area = left_rect(55, 88, size);
    frame.render_widget(Clear, area);
    let mut lines: Vec<Line> = Vec::new();

    macro_rules! h { ($s:expr) => { Span::styled($s, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)) }; }
    macro_rules! k { ($s:expr) => { Span::styled($s, Style::default().fg(Color::Cyan)) }; }
    macro_rules! d { ($s:expr) => { Span::styled($s, Style::default().fg(Color::White)) }; }
    macro_rules! m { ($s:expr) => { Span::styled($s, Style::default().fg(Color::DarkGray)) }; }

    lines.push(Line::from(vec![h!("  GENERAL"), m!("  (F1 / ? / Ctrl+P > Help)")]));
    lines.push(Line::from(vec![k!("  F1 / ?"), d!("  Abrir esta ayuda")]));
    lines.push(Line::from(vec![k!("  F11"), d!("  Cambiar modo de trabajo")]));
    lines.push(Line::from(vec![k!("  /mode <name>"), d!("  Cambiar modo desde input")]));
    lines.push(Line::from(vec![k!("  Ctrl+P"), d!("  Command palette")]));
    lines.push(Line::from(vec![k!("  Ctrl+B"), d!("  File tree sidebar")]));
    lines.push(Line::from(vec![k!("  Esc Esc"), d!("  Salir del TUI")]));
    lines.push(Line::from(Span::raw("")));

    lines.push(Line::from(h!("  CHAT")));
    lines.push(Line::from(vec![k!("  Enter"), d!("  Enviar mensaje")]));
    lines.push(Line::from(vec![k!("  ↑↓"), d!("  Historial de prompts")]));
    lines.push(Line::from(vec![k!("  Ctrl+↑↓ / PgUp/PgDn"), d!("  Scroll")]));
    lines.push(Line::from(vec![k!("  F2"), d!("  Cambiar modelo")]));
    lines.push(Line::from(vec![k!("  F3"), d!("  Comprimir sesión")]));
    lines.push(Line::from(vec![k!("  F4"), d!("  BTW — consulta paralela")]));
    lines.push(Line::from(vec![k!("  F5"), d!("  Toggle code-only")]));
    lines.push(Line::from(vec![k!("  F6"), d!("  Toggle exec mode")]));
    lines.push(Line::from(vec![k!("  F7"), d!("  Sesiones")]));
    lines.push(Line::from(vec![k!("  F8"), d!("  Sugerir modelo")]));
    lines.push(Line::from(vec![k!("  F9"), d!("  Limpiar sesión")]));
    lines.push(Line::from(Span::raw("")));

    lines.push(Line::from(h!("  FILE TREE (Ctrl+B)")));
    lines.push(Line::from(vec![k!("  ↑↓"), d!("  Navegar")]));
    lines.push(Line::from(vec![k!("  → / Enter"), d!("  Expandir dir / abrir archivo")]));
    lines.push(Line::from(vec![k!("  ← / Backspace"), d!("  Subir directorio")]));
    lines.push(Line::from(vec![k!("  r"), d!("  Refrescar listado")]));
    lines.push(Line::from(vec![k!("  Ctrl+B"), d!("  Cambiar foco árbol ↔ input")]));
    lines.push(Line::from(vec![k!("  Esc"), d!("  Cerrar árbol")]));
    lines.push(Line::from(Span::raw("")));

    lines.push(Line::from(h!("  PREVIEW / SAVE")));
    lines.push(Line::from(vec![k!("  c"), d!("  Copiar preview a input (contexto)")]));
    lines.push(Line::from(vec![k!("  r"), d!("  Reemplazar input con preview")]));
    lines.push(Line::from(vec![k!("  s"), d!("  Guardar todos los bloques")]));
    lines.push(Line::from(Span::raw("")));

    lines.push(Line::from(h!("  WORK MODES")));
    lines.push(Line::from(vec![k!("  ✍️ Text"), d!("  Conversación general (default)")]));
    lines.push(Line::from(vec![k!("  💻 Code"), d!("  Asistente de código con herramientas")]));
    lines.push(Line::from(vec![k!("  🌐 Web"), d!("  Diseñador web (HTML/CSS/JS)")]));
    lines.push(Line::from(vec![k!("  🔍 Research"), d!("  Investigación con web_search")]));
    lines.push(Line::from(vec![k!("  🎨 Image"), d!("  Generar imagen vía DeepInfra FLUX")]));
    lines.push(Line::from(Span::raw("")));

    lines.push(Line::from(h!("  INPUT HISTORY")));
    lines.push(Line::from(vec![k!("  ↑ / ↓"), d!("  Navegar historial de mensajes enviados")]));
    lines.push(Line::from(vec![k!("  Ctrl+↑ / Ctrl+↓"), d!("  Scroll de chat")]));

    let block = Block::default()
        .title(Span::styled(" Ayuda / Atajos ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));
    frame.render_widget(Clear, area);
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn render_mode_popup(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(55, 25, size);
    frame.render_widget(Clear, area);
    let mut c = Vec::new();
    if let Some(mode) = state.mode_suggestion {
        c.push(Line::from(vec![
            Span::styled(format!(" {} ", mode.icon()), Style::default().fg(mode.color()).add_modifier(Modifier::BOLD)),
            Span::styled(format!(" {} ", mode.label()), Style::default().fg(mode.color()).add_modifier(Modifier::BOLD)),
        ]));
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(
            format!(" Se detectó intención de '{}'. ¿Cambiar a este modo?", mode.label()),
            Style::default().fg(Color::White),
        )));
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(
            "  [Enter] Sí  [Esc] No",
            Style::default().fg(Color::DarkGray),
        )));
    }
    let block = Block::default()
        .title(Span::styled(" Sugerencia de Modo ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));
    frame.render_widget(Paragraph::new(c).block(block), area);
}

fn render_image_path_popup(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(60, 30, size);
    frame.render_widget(Clear, area);
    let mut c = Vec::new();
    c.push(Line::from(vec![
        Span::styled(" 🎨 ", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
        Span::styled(" Generar Imagen ", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
    ]));
    c.push(Line::from(""));
    c.push(Line::from(Span::styled(
        format!(" Prompt: {}", state.input.trim()),
        Style::default().fg(Color::White),
    )));
    c.push(Line::from(""));
    c.push(Line::from(Span::styled(
        format!(" Ruta: {}", state.image_save_path),
        Style::default().fg(Color::Cyan),
    )));
    c.push(Line::from(""));
    c.push(Line::from(Span::styled(
        "  [Enter] Confirmar y generar  [Esc] Cancelar",
        Style::default().fg(Color::DarkGray),
    )));
    let block = Block::default()
        .title(Span::styled(" Guardar Imagen ", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Magenta));
    frame.render_widget(Paragraph::new(c).block(block), area);
}

fn render_outside_write_popup(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(60, 35, size);
    frame.render_widget(Clear, area);
    let (ref path, _) = state.pending_outside_write.as_ref().unwrap();
    let mut c = Vec::new();
    c.push(Line::from(Span::styled(
        " ⚠ Ruta fuera del workspace",
        Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD),
    )));
    c.push(Line::from(""));
    c.push(Line::from(Span::styled(
        format!("  {}", path),
        Style::default().fg(Color::White),
    )));
    c.push(Line::from(Span::styled(
        "  Está fuera del workspace.",
        Style::default().fg(Color::DarkGray),
    )));
    c.push(Line::from(""));
    c.push(Line::from(Span::styled(
        "  [Enter] Sí, guardar  [y] YOLO (no preguntar más)  [Esc] Cancelar",
        Style::default().fg(Color::DarkGray),
    )));
    let block = Block::default()
        .title(Span::styled(" Confirmar escritura ", Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::LightRed));
    frame.render_widget(Paragraph::new(c).block(block), area);
}
