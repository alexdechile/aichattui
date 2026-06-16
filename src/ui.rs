use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap},
    Frame,
};
use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};
use syntect::highlighting::{ThemeSet, Theme};
use syntect::parsing::{SyntaxSet, SyntaxReference};
use syntect::easy::HighlightLines;
use std::sync::OnceLock;

use crate::modes::ALL_MODES;
use crate::state::{AppAction, AppState, PALETTE_COMMANDS, ToolbarButton, WIZARD_TYPES};
use similar::ChangeTag;

pub fn model_emoji(name: &str) -> &'static str {
    if name == "[auto]" {
        return "🤖";
    }
    let lower = name.to_lowercase();
    if lower.contains("r1") || lower.contains("qwq") || lower.contains("think") || lower.contains("reason") {
        "🧠"
    } else if lower.contains("coder") || lower.contains("code") {
        "🛠️"
    } else if lower.contains("vl") || lower.contains("vision") {
        "👁️"
    } else if lower.contains("pro") || lower.contains("70b") || lower.contains("235b") || lower.contains("397b") || lower.contains("turbo") {
        "🚀"
    } else if lower.contains("flash") || lower.contains("mini") || lower.contains("tiny") || lower.contains("small")
        || lower.contains("3b") || lower.contains("7b") || lower.contains("8b")
    {
        "⚡"
    } else {
        "🤖"
    }
}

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

fn syntect_theme() -> &'static Theme {
    static THEME: OnceLock<Theme> = OnceLock::new();
    THEME.get_or_init(|| {
        ThemeSet::load_defaults().themes["base16-ocean.dark"].clone()
    })
}

fn syntect_syntaxes() -> &'static SyntaxSet {
    static SS: OnceLock<SyntaxSet> = OnceLock::new();
    SS.get_or_init(SyntaxSet::load_defaults_newlines)
}

pub fn highlight_code(language: &str, code: &str, max_width: usize) -> Vec<Line<'static>> {
    let ss = syntect_syntaxes();
    let syntax: Option<&SyntaxReference> = if language.is_empty() {
        None
    } else {
        ss.find_syntax_by_token(language)
            .or_else(|| ss.find_syntax_by_extension(language))
            .or_else(|| ss.find_syntax_by_name(language))
    };
    let mut lines = Vec::new();

    if let Some(syn) = syntax {
        let theme = syntect_theme();
        let mut highlighter = HighlightLines::new(syn, theme);
        let fg = Style::default().fg(Color::DarkGray);
        lines.push(Line::from(Span::styled(format!("  ```{}", language), fg)));
        for line in code.lines() {
            let ranges = highlighter.highlight_line(line, ss).unwrap_or_default();
            let mut spans = Vec::new();
            for (style, text) in ranges {
                let sc = style.foreground;
                let mut s = Style::default().fg(Color::Rgb(sc.r, sc.g, sc.b));
                if style.font_style.contains(syntect::highlighting::FontStyle::BOLD) {
                    s = s.add_modifier(Modifier::BOLD);
                }
                if style.font_style.contains(syntect::highlighting::FontStyle::ITALIC) {
                    s = s.add_modifier(Modifier::ITALIC);
                }
                spans.push(Span::styled(text.to_string(), s));
            }
            let mut full = vec![Span::raw("  ")];
            full.extend(spans);
            lines.push(Line::from(full));
        }
        lines.push(Line::from(Span::styled("  ```", fg)));
    } else {
        let fg = Style::default().fg(Color::Cyan);
        if !language.is_empty() {
            lines.push(Line::from(Span::styled(format!("  ```{}", language), Style::default().fg(Color::DarkGray))));
        }
        for line in code.lines() {
            let truncated = if line.len() > max_width.saturating_sub(2) {
                let end = line.floor_char_boundary(max_width.saturating_sub(2));
                &line[..end]
            } else {
                line
            };
            lines.push(Line::from(vec![Span::raw("  "), Span::styled(truncated.to_string(), fg)]));
        }
        if !language.is_empty() {
            lines.push(Line::from(Span::styled("  ```", Style::default().fg(Color::DarkGray))));
        }
    }
    lines
}

fn render_markdown(text: &str, max_width: usize) -> Vec<Line<'static>> {
    if max_width < 4 {
        return vec![Line::from(Span::raw(text.to_string()))];
    }
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut current_spans: Vec<Span<'static>> = Vec::new();
    let mut current_len: usize = 0;
    let mut bold = false;
    let mut italic = false;
    let mut in_code_block = false;
    let mut code_block_lang: String = String::new();
    let mut code_block_content = String::new();

    macro_rules! flush_line {
        ($spans:expr, $len:expr, $out:expr) => {{
            if !$spans.is_empty() {
                $out.push(Line::from(std::mem::take($spans)));
                *$len = 0;
            }
        }};
    }

    macro_rules! push_span {
        ($spans:expr, $len:expr, $span:expr, $max:expr, $out:expr) => {{
            let sp = $span;
            let span_w = sp.content.len();
            if *$len + span_w <= $max {
                $spans.push(sp);
                *$len += span_w;
            } else if span_w > $max {
                flush_line!($spans, $len, $out);
                let txt = sp.content.to_string();
                let style = sp.style;
                let mut remaining = txt.as_str();
                while !remaining.is_empty() {
                    let end = std::cmp::min(remaining.len(), $max);
                    let end = remaining.floor_char_boundary(end);
                    if end == 0 { break; }
                    $spans.push(Span::styled(remaining[..end].to_string(), style.clone()));
                    *$len = end;
                    remaining = &remaining[end..];
                    if !remaining.is_empty() {
                        flush_line!($spans, $len, $out);
                    }
                }
            } else {
                flush_line!($spans, $len, $out);
                $spans.push(sp);
                *$len = span_w;
            }
        }};
    }

    let parser = Parser::new(text);
    for event in parser {
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {}
                Tag::Heading { level, .. } => {
                    use pulldown_cmark::HeadingLevel;
                    let color = match level {
                        HeadingLevel::H1 => Color::Yellow,
                        HeadingLevel::H2 => Color::Cyan,
                        HeadingLevel::H3 => Color::Green,
                        _ => Color::White,
                    };
                    let h = match level { HeadingLevel::H1 => 1, HeadingLevel::H2 => 2, HeadingLevel::H3 => 3, _ => 4 };
                    let prefix = format!("{} ", "#".repeat(h));
                    push_span!(&mut current_spans, &mut current_len,
                        Span::styled(prefix, Style::default().fg(color).add_modifier(Modifier::BOLD)),
                        max_width, &mut lines);
                }
                Tag::Emphasis => { italic = true; }
                Tag::Strong => { bold = true; }
                Tag::CodeBlock(kind) => {
                    in_code_block = true;
                    code_block_lang = match kind {
                        CodeBlockKind::Fenced(lang) => lang.to_string(),
                        CodeBlockKind::Indented => String::new(),
                    };
                    code_block_content.clear();
                    flush_line!(&mut current_spans, &mut current_len, &mut lines);
                }
                Tag::List(_) => {
                    flush_line!(&mut current_spans, &mut current_len, &mut lines);
                }
                Tag::Item => {
                    let mut s = Style::default();
                    if bold { s = s.add_modifier(Modifier::BOLD); }
                    if italic { s = s.add_modifier(Modifier::ITALIC); }
                    push_span!(&mut current_spans, &mut current_len,
                        Span::styled("  • ", s),
                        max_width, &mut lines);
                }
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph => {
                    flush_line!(&mut current_spans, &mut current_len, &mut lines);
                }
                TagEnd::Heading(_) => {
                    flush_line!(&mut current_spans, &mut current_len, &mut lines);
                }
                TagEnd::Emphasis => { italic = false; }
                TagEnd::Strong => { bold = false; }
                TagEnd::CodeBlock => {
                    in_code_block = false;
                    for hl_line in highlight_code(&code_block_lang, &code_block_content, max_width) {
                        lines.push(hl_line);
                    }
                }
                TagEnd::List(_) => {}
                TagEnd::Item => {
                    flush_line!(&mut current_spans, &mut current_len, &mut lines);
                }
                _ => {}
            },
            Event::Text(txt) => {
                if in_code_block {
                    code_block_content.push_str(&txt);
                } else {
                    let mut s = Style::default();
                    if bold { s = s.add_modifier(Modifier::BOLD); }
                    if italic { s = s.add_modifier(Modifier::ITALIC); }
                    push_span!(&mut current_spans, &mut current_len,
                        Span::styled(txt.to_string(), s),
                        max_width, &mut lines);
                }
            }
            Event::Code(txt) => {
                push_span!(&mut current_spans, &mut current_len,
                    Span::styled(txt.to_string(), Style::default().fg(Color::Yellow).bg(Color::Rgb(60, 60, 60))),
                    max_width, &mut lines);
            }
            Event::SoftBreak => {
                push_span!(&mut current_spans, &mut current_len,
                    Span::raw(" "),
                    max_width, &mut lines);
            }
            Event::HardBreak => {
                flush_line!(&mut current_spans, &mut current_len, &mut lines);
            }
            _ => {}
        }
    }
    flush_line!(&mut current_spans, &mut current_len, &mut lines);
    lines
}

pub fn get_toolbar_buttons(active_model: &str, code_only: bool, exec_mode: bool, yolo_mode: bool) -> Vec<ToolbarButton> {
    let mut buttons = Vec::new();
    let mut current_x = 0;

    let labels = vec![
        (AppAction::SelectModel, format!("[F2 Model:{} {}]", model_emoji(active_model), shorten_model_name(active_model))),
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
        size.width, size.height, state.tree.show, state.tree.focused, state.scroll_offset));

    if state.tree.show {
        let main_split = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
            .split(size);
        render_file_tree(frame, state, main_split[0]);
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(5), Constraint::Length(5), Constraint::Length(1)])
            .split(main_split[1]);
        render_top_bar(frame, state, chunks[0]);
        render_chat(frame, state, chunks[1]);
        render_input(frame, state, chunks[2]);
        render_bottom_bar(frame, state, chunks[3]);
    } else {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(5), Constraint::Length(5), Constraint::Length(1)])
            .split(size);
        render_top_bar(frame, state, chunks[0]);
        render_chat(frame, state, chunks[1]);
        render_input(frame, state, chunks[2]);
        render_bottom_bar(frame, state, chunks[3]);
    }

    if state.show_model_popup { render_model_popup(frame, state, size); }
    if state.session.show { render_session_popup(frame, state, size); }
    if state.btw.show { render_btw_popup(frame, state, size); }
    if state.palette.show { render_palette(frame, state, size); }
    if state.providers.show { render_provider_browser(frame, state, size); }
    if state.wizard.show { render_wizard(frame, state, size); }
    if state.save.show_popup { render_save_popup(frame, state, size); }
    if state.preview.show { render_file_preview(frame, state, size); }
    if state.pending_outside_write.is_some() { render_outside_write_popup(frame, state, size); }
    if state.show_mode_popup { render_mode_popup(frame, state, size); }
    if state.show_image_path_popup { render_image_path_popup(frame, state, size); }
    if state.show_help { render_help_popup(frame, state, size); }
    if state.interview.show { render_interview_popup(frame, state, size); }
    if state.diff.show { render_diff_popup(frame, state, size); }
    if state.sudo.show { render_sudo_popup(frame, state, size); }
    if state.find.show { render_find_popup(frame, state, size); }

    if state.sudo.show {
        let popup_area = centered_rect(60, 25, size);
        frame.set_cursor_position((popup_area.x + 3 + state.sudo.cursor as u16, popup_area.y + 3));
    } else if state.btw.show {
        let popup_area = centered_rect(70, 40, size);
        frame.set_cursor_position((popup_area.x + 3 + state.btw.cursor as u16, popup_area.y + 2));
    } else if state.session.show && state.session.show_new_input {
        let popup_area = centered_rect(50, 50, size);
        frame.set_cursor_position((popup_area.x + 3 + state.session.new_name.len() as u16, popup_area.y + 2));
    } else if state.palette.show {
        let popup_area = centered_rect(60, 45, size);
        frame.set_cursor_position((popup_area.x + 2 + state.palette.filter.len() as u16, popup_area.y + 1));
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
        Span::styled(format!(" {} {} ", model_emoji(&state.active_model), shorten_model_name(&state.active_model)), Style::default().fg(Color::White).bg(Color::DarkGray)),
        Span::raw("  "),
        Span::styled(" TOKENS: ", Style::default().fg(Color::White).bg(Color::Magenta).add_modifier(Modifier::BOLD)),
        Span::styled(format!(" {} (est.) ", state.tokens_consumed), Style::default().fg(Color::White).bg(Color::DarkGray)),
        Span::raw("  "),
    ];

    let mut spans = spans;

    if state.rag.enabled && state.rag.chunk_count > 0 {
        let rag_color = if state.rag.indexing { Color::Yellow } else { Color::Rgb(100, 200, 100) };
        spans.push(Span::styled(" RAG: ", Style::default().fg(Color::Black).bg(rag_color).add_modifier(Modifier::BOLD)));
        spans.push(Span::styled(format!(" {} ", state.rag.chunk_count), Style::default().fg(Color::White).bg(Color::DarkGray)));
        spans.push(Span::raw("  "));
    } else if state.rag.indexing {
        spans.push(Span::styled(" RAG: ", Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)));
        spans.push(Span::styled(" indexando... ", Style::default().fg(Color::White).bg(Color::DarkGray)));
        spans.push(Span::raw("  "));
    }

    if !state.preview_url.is_empty() {
        spans.push(Span::styled(" PREVIEW: ", Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)));
        spans.push(Span::styled(format!(" {} ", state.preview_url), Style::default().fg(Color::White).bg(Color::DarkGray)));
        spans.push(Span::raw("  "));
    }
    if state.shell.running {
        spans.push(Span::styled(" ⎈ ", Style::default().fg(Color::Black).bg(Color::Rgb(0, 200, 200)).add_modifier(Modifier::BOLD)));
        spans.push(Span::styled(" RUN ", Style::default().fg(Color::White).bg(Color::DarkGray)));
        spans.push(Span::raw("  "));
    }
    spans.push(Span::styled(" Ctrl+P ", Style::default().fg(Color::Black).bg(Color::Rgb(100, 100, 100)).add_modifier(Modifier::BOLD)));

    frame.render_widget(Paragraph::new(Line::from(spans)).style(Style::default().bg(Color::Reset)), area);
}

fn render_chat(frame: &mut Frame, state: &mut AppState, area: Rect) {
    let mut chat_lines = Vec::new();
    let inner_w = area.width.saturating_sub(4) as usize;

    for msg in &state.messages {
        let role = if msg.role == "user" {
            Span::styled("● Usuario", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))
        } else {
            Span::styled("● Asistente", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        };
        chat_lines.push(Line::from(vec![role]));
        for line in render_markdown(&msg.content, inner_w) {
            chat_lines.push(line);
        }
        chat_lines.push(Line::from(""));
    }
    if state.is_loading {
        chat_lines.push(Line::from(vec![
            Span::styled("● Asistente", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::styled(" (generando...)", Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC)),
        ]));
        for line in render_markdown(&state.current_response, inner_w) {
            chat_lines.push(line);
        }
        chat_lines.push(Line::from(vec![Span::raw("  "), Span::styled("█", Style::default().fg(Color::Cyan))]));
        chat_lines.push(Line::from(""));
    }
    if state.find.show && !state.find.query.is_empty() {
        let q = state.find.query.to_lowercase();
        let mut highlighted = Vec::new();
        for line in chat_lines {
            let txt = line.to_string();
            if txt.to_lowercase().contains(&q) {
                let spans = highlight_text(&txt, &state.find.query);
                highlighted.push(Line::from(spans));
            } else {
                highlighted.push(line);
            }
        }
        chat_lines = highlighted;
    }
    let inner_w_u16 = area.width.saturating_sub(2);
    let wrapped = wrap_lines(chat_lines, inner_w_u16);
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
    let title = if state.editing_message_idx.is_some() {
        " ✏️ Editando mensaje (Enter reenviar, Esc cancelar) ".to_string()
    } else if !state.status_message.is_empty() {
        format!(" [{}] ", state.status_message)
    } else if !state.suggestion.display.is_empty() {
        format!(" {} → presiona F2 para cambiar ", state.suggestion.display)
    } else {
        " Tu Mensaje (Enter enviar, Ctrl+P/F1, Ctrl+E editar, Ctrl+R regenerar) ".to_string()
    };
    let block = Block::default()
        .title(Span::styled(title, Style::default().fg(Color::White).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if !state.status_message.is_empty() { Color::LightGreen } else { Color::Green }));
    frame.render_widget(Paragraph::new(state.input.as_str()).block(block).wrap(Wrap { trim: false }), area);
    if !state.is_loading && !state.show_model_popup && !state.session.show && !state.btw.show && !state.palette.show && !state.providers.show && !state.wizard.show && !state.save.show_popup && !state.preview.show && !(state.tree.show && state.tree.focused) {
        let inner_width = (area.width.saturating_sub(2)).max(1) as usize;
        let inner_height = area.height.saturating_sub(2) as usize;
        let vis_row = state.cursor_position / inner_width;
        let vis_col = state.cursor_position % inner_width;
        let clamped_row = vis_row.min(inner_height.saturating_sub(1));
        frame.set_cursor_position((
            area.x + 1 + vis_col as u16,
            area.y + 1 + clamped_row as u16,
        ));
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
    let area = centered_rect(75, 50, size);
    frame.render_widget(Clear, area);
    let inner_h = (area.height.max(3) - 2) as usize;
    let total = state.available_models.len();
    let sel = state.selected_popup_index;
    let scroll = if sel < inner_h / 2 { 0 } else { sel - inner_h / 2 }.min(total.saturating_sub(inner_h));
    let items: Vec<ListItem> = state.available_models.iter().enumerate().skip(scroll).take(inner_h).map(|(orig_i, m)| {
        let style = if orig_i == sel {
            Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)
        } else { Style::default().fg(Color::White) };
        ListItem::new(format!(" {} {}", model_emoji(m), m)).style(style)
    }).collect();
    let block = Block::default()
        .title(Span::styled(" Elegir Modelo (F2 / Esc cerrar) ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL).border_style(Style::default().fg(Color::Yellow));
    frame.render_widget(List::new(items).block(block), area);
}

fn render_session_popup(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(50, 50, size);
    frame.render_widget(Clear, area);
    if state.session.show_mode_select {
        let area = centered_rect(60, 55, size);
        frame.render_widget(Clear, area);
        let mut c = Vec::new();
        c.push(Line::from(Span::styled(" ¿Qué vas a hacer en esta sesión?", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))));
        c.push(Line::from(""));
        for (i, m) in ALL_MODES.iter().enumerate() {
            let selected = i == state.session.selected_mode;
            let arrow = if selected { "▶" } else { " " };
            let (label_style, desc_style) = if selected {
                (Style::default().fg(m.color()).bg(Color::White).add_modifier(Modifier::BOLD),
                 Style::default().fg(Color::DarkGray).bg(Color::White))
            } else {
                (Style::default().fg(m.color()),
                 Style::default().fg(Color::DarkGray))
            };
            let line = Line::from(vec![
                Span::styled(format!(" {}  {}  {}", arrow, m.icon(), m.label()), label_style),
                Span::styled(format!("  — {}", m.short_desc()), desc_style),
            ]);
            c.push(line);
        }
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(" [Enter] seleccionar  [Esc] cancelar", Style::default().fg(Color::DarkGray))));
        let block = Block::default()
            .title(Span::styled(" Tipo de sesión ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)))
            .borders(Borders::ALL).border_style(Style::default().fg(Color::Green));
        frame.render_widget(Paragraph::new(c).block(block), area);
        return;
    }
    if state.session.show_new_input {
        let mut c = Vec::new();
        c.push(Line::from(Span::styled(" Nombre de la nueva sesión:", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))));
        c.push(Line::from(""));
        c.push(Line::from(Span::raw(if state.input.is_empty() {
            " (escribe y Enter) ".to_string()
        } else { format!(" > {}", state.input) })));
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(" [Enter] continuar  [Esc] cancelar", Style::default().fg(Color::DarkGray))));
        let block = Block::default()
            .title(Span::styled(" Nueva Sesión ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)))
            .borders(Borders::ALL).border_style(Style::default().fg(Color::Green));
        frame.render_widget(Paragraph::new(c).block(block), area);
        return;
    }
    let mut items: Vec<ListItem> = state.session_list.iter().enumerate().map(|(i, (name, mode))| {
        let mode_icon = mode.as_ref().and_then(|m| crate::modes::WorkMode::from_label(m)).map(|m| m.icon()).unwrap_or(" ");
        let prefix = if *name == state.active_session { " ▶" } else { "  " };
        let style = if i == state.selected_popup_index {
            Style::default().fg(Color::Black).bg(Color::White)
        } else if *name == state.active_session {
            Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)
        } else { Style::default().fg(Color::White) };
        ListItem::new(format!("{}{} {}", prefix, mode_icon, name)).style(style)
    }).collect();
    let new_style = if state.selected_popup_index == state.session_list.len() {
        Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)
    } else { Style::default().fg(Color::Yellow) };
    items.push(ListItem::new("  [+] Nueva sesión...".to_string()).style(new_style));
    let block = Block::default()
        .title(Span::styled(" Sesiones (F7/Esc cerrar | Del borrar | R recuperar) ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL).border_style(Style::default().fg(Color::Green));
    frame.render_widget(List::new(items).block(block), area);
}

fn render_btw_popup(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(70, 40, size);
    frame.render_widget(Clear, area);
    let mut c = Vec::new();
    c.push(Line::from(Span::styled(" Consulta paralela (BTW):", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))));
    c.push(Line::from(""));
    let display = if !state.btw.loading {
        let mut chars: Vec<char> = state.btw.input.chars().collect();
        if state.btw.cursor < chars.len() { chars[state.btw.cursor] = '█'; }
        format!(" > {}", chars.into_iter().collect::<String>())
    } else { format!(" > {}", state.btw.input) };
    c.push(Line::from(Span::raw(display)));
    if state.btw.loading && !state.btw.response.is_empty() {
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(" Respuesta:", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))));
        for line in state.btw.response.lines() { c.push(Line::from(Span::raw(format!("  {}", line)))); }
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(" █ Generando...", Style::default().fg(Color::Green))));
    } else if !state.btw.response.is_empty() {
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(" Respuesta:", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))));
        for line in state.btw.response.lines() { c.push(Line::from(Span::raw(format!("  {}", line)))); }
    } else if !state.btw.loading {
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
    let filter_display = if state.palette.filter.is_empty() { " > ".to_string() } else { format!(" > {}", state.palette.filter) };
    c.push(Line::from(Span::styled(filter_display, Style::default().fg(Color::White).bg(Color::DarkGray))));
    c.push(Line::from(Span::styled(
        format!(" {} commands", state.palette.filtered.len()),
        Style::default().fg(Color::DarkGray),
    )));
    let max_visible = (area.height.saturating_sub(4)) as usize;
    let scroll_off = if state.palette.selected >= max_visible { state.palette.selected - max_visible + 1 } else { 0 };
    for (disp_i, &idx) in state.palette.filtered.iter().enumerate().skip(scroll_off).take(max_visible) {
        let item = &PALETTE_COMMANDS[idx];
        let is_sel = disp_i == state.palette.selected;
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
    let sel = state.providers.selected;
    if state.providers.entries.is_empty() {
        c.push(Line::from(Span::styled(" No hay providers configurados.", Style::default().fg(Color::White))));
        c.push(Line::from(Span::styled(" Usa Ctrl+P > \"Add Provider\" para agregar uno.", Style::default().fg(Color::DarkGray))));
    } else if sel < state.providers.entries.len() {
        let p = &state.providers.entries[sel];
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

    if state.wizard.step == 0 {
        c.push(Line::from(Span::styled(" Selecciona el tipo de provider:", Style::default().fg(Color::White))));
        c.push(Line::from(""));
        for (i, (_, label, _, _)) in WIZARD_TYPES.iter().enumerate() {
            let style = if i == state.wizard.type_idx {
                Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else { Style::default().fg(Color::White) };
            c.push(Line::from(Span::raw(format!("  {}", label)).style(style)));
        }
        c.push(Line::from(""));
        c.push(Line::from(Span::styled(" [Up/Down] seleccionar  [Enter] siguiente  [Esc] cancelar", Style::default().fg(Color::DarkGray))));
    } else {
        let prompts = ["Nombre del provider:", "API Base URL:", "API Key:", "Modelos (separados por coma):"];
        let prompt_idx = state.wizard.step - 1;
        let values = [&state.wizard.name, &state.wizard.api_base, &state.wizard.api_key, &state.wizard.models];
        c.push(Line::from(Span::styled(format!(" Paso {}/4: {}", state.wizard.step, prompts[prompt_idx]),
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD))));
        c.push(Line::from(""));
        c.push(Line::from(Span::raw(format!(" > {}", state.wizard.input))));
        if state.wizard.input.is_empty() && prompt_idx < 4 {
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
    let border_style = if state.tree.focused {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let hint = if state.tree.focused {
        " ↑↓→←/Ent/Back/r"
    } else {
        " Ctrl+B foco"
    };
    let block = Block::default()
        .title(Span::styled(
            format!("{} {} {}", if state.tree.focused { "▶" } else { "📁" }, "Workspace", hint),
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_style(border_style);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines: Vec<Line> = Vec::new();
    for (i, entry) in state.tree.entries.iter().enumerate() {
        let selected = i == state.tree.selected && state.tree.focused;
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
    crate::log::log(&format!("RENDER save_popup blocks={} sel={}", state.save.blocks.len(), state.save.selected));
    let area = centered_rect(65, 45, size);
    frame.render_widget(Clear, area);
    let mut c = Vec::new();
    c.push(Line::from(Span::styled(
        " Bloques de código detectados",
        Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
    )));
    c.push(Line::from(""));
    if state.save.blocks.is_empty() {
        c.push(Line::from(Span::styled(" (sin bloques)", Style::default().fg(Color::DarkGray))));
    }
    for (i, block) in state.save.blocks.iter().enumerate() {
        let sel = i == state.save.selected;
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
    let total = state.save.blocks.len();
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

    let path_display = if state.preview.path.len() > 50 {
        format!("...{}", &state.preview.path[state.preview.path.len()-47..])
    } else {
        state.preview.path.clone()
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
    let total = state.preview.content.lines().count();
    let truncated = if total > max_content {
        let take = max_content.saturating_sub(1);
        let lines: Vec<&str> = state.preview.content.lines().take(take).collect();
        format!("{}\n↕ {} líneas total", lines.join("\n"), total)
    } else {
        state.preview.content.clone()
    };

    let content = Paragraph::new(truncated)
        .wrap(Wrap { trim: false })
        .style(Style::default().fg(Color::White));
    frame.render_widget(content, inner);
}

fn render_help_popup(frame: &mut Frame, _state: &AppState, size: Rect) {
    let area = left_rect(60, 95, size);
    frame.render_widget(Clear, area);
    let mut lines: Vec<Line> = Vec::new();

    macro_rules! h { ($s:expr) => { Span::styled($s, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)) }; }
    macro_rules! k { ($s:expr) => { Span::styled($s, Style::default().fg(Color::Cyan)) }; }
    macro_rules! d { ($s:expr) => { Span::styled($s, Style::default().fg(Color::White)) }; }
    macro_rules! m { ($s:expr) => { Span::styled($s, Style::default().fg(Color::DarkGray)) }; }

    lines.push(Line::from(vec![h!("  GENERAL"), m!("  (F1 / Ctrl+P)" )]));
    lines.push(Line::from(vec![k!("  F1"), d!("  Abrir esta ayuda")]));
    lines.push(Line::from(vec![k!("  F11"), d!("  Cambiar modo de trabajo")]));
    lines.push(Line::from(vec![k!("  /mode <name>"), d!("  Cambiar modo desde input")]));
    lines.push(Line::from(vec![k!("  Ctrl+P"), d!("  Command palette (modelo, sesión, provider…)" )]));
    lines.push(Line::from(vec![k!("  Ctrl+B"), d!("  File tree sidebar")]));
    lines.push(Line::from(vec![k!("  Ctrl+E"), d!("  Editar último mensaje")]));
    lines.push(Line::from(vec![k!("  Ctrl+R"), d!("  Regenerar última respuesta")]));
    lines.push(Line::from(vec![k!("  Ctrl+F"), d!("  Buscar en conversación")]));
    lines.push(Line::from(vec![k!("  Esc Esc"), d!("  Salir del TUI")]));
    lines.push(Line::from(Span::raw("")));

    lines.push(Line::from(h!("  CHAT")));
    lines.push(Line::from(vec![k!("  Enter"), d!("  Enviar mensaje")]));
    lines.push(Line::from(vec![k!("  ↑↓"), d!("  Historial de prompts")]));
    lines.push(Line::from(vec![k!("  PgUp/PgDn"), d!("  Scroll vertical")]));
    lines.push(Line::from(vec![k!("  F2"), d!("  Cambiar modelo activo")]));
    lines.push(Line::from(vec![k!("  F3"), d!("  Comprimir sesión (ahorra tokens)" )]));
    lines.push(Line::from(vec![k!("  F4"), d!("  BTW — consulta paralela sin contexto")]));
    lines.push(Line::from(vec![k!("  F5"), d!("  Toggle code-only")]));
    lines.push(Line::from(vec![k!("  F6"), d!("  Toggle exec mode")]));
    lines.push(Line::from(vec![k!("  F7"), d!("  Seleccionar / crear sesión")]));
    lines.push(Line::from(vec![k!("  F8"), d!("  Sugerir modelo según prompt")]));
    lines.push(Line::from(vec![k!("  F9"), d!("  Limpiar sesión actual")]));
    lines.push(Line::from(vec![k!("  F10"), d!("  Toggle YOLO mode (salir sin confirmar)" )]));
    lines.push(Line::from(Span::raw("")));

    lines.push(Line::from(h!("  SHELL / COMMANDOS")));
    lines.push(Line::from(vec![k!("  !comando"), d!("  Ejecutar comando shell desde cualquier modo")]));
    lines.push(Line::from(vec![k!("  F11 → Shell"), d!("  Modo Shell: todo input es un comando")]));
    lines.push(Line::from(vec![k!("  Esc (run)"), d!("  Cancelar comando en ejecución")]));
    lines.push(Line::from(Span::raw("")));

    lines.push(Line::from(h!("  ENTREVISTA DE CONTEXTO")));
    lines.push(Line::from(vec![m!("  Al enviar un prompt, el assistant detecta")]));
    lines.push(Line::from(vec![m!("  archivos .md del proyecto y hace preguntas")]));
    lines.push(Line::from(vec![k!("  Enter"), d!("  Responder / avanzar")]));
    lines.push(Line::from(vec![k!("  Esc"), d!("  Saltar entrevista y enviar igual")]));
    lines.push(Line::from(Span::raw("")));

    lines.push(Line::from(h!("  FILE TREE (Ctrl+B)")));
    lines.push(Line::from(vec![k!("  ↑↓"), d!("  Navegar")]));
    lines.push(Line::from(vec![k!("  Enter"), d!("  Abrir archivo / expandir directorio")]));
    lines.push(Line::from(vec![k!("  Backspace"), d!("  Subir un nivel")]));
    lines.push(Line::from(vec![k!("  Ctrl+B"), d!("  Cambiar foco árbol ↔ input")]));
    lines.push(Line::from(vec![k!("  Esc"), d!("  Cerrar árbol")]));
    lines.push(Line::from(Span::raw("")));

    lines.push(Line::from(h!("  COMMAND PALETTE (Ctrl+P)")));
    lines.push(Line::from(vec![d!("  Switch Model        F2")]));
    lines.push(Line::from(vec![d!("  Switch Session      F7")]));
    lines.push(Line::from(vec![d!("  Add Provider        —")]));
    lines.push(Line::from(vec![d!("  View Providers      —")]));
    lines.push(Line::from(vec![d!("  Compress Session    F3")]));
    lines.push(Line::from(vec![d!("  Clear Session       F9")]));
    lines.push(Line::from(vec![d!("  Toggle Code/Exec    F5/F6")]));
    lines.push(Line::from(vec![d!("  Toggle YOLO         F10")]));
    lines.push(Line::from(vec![d!("  Start/Stop Preview  —")]));
    lines.push(Line::from(Span::raw("")));

    lines.push(Line::from(h!("  FLUJOS DE TRABAJO")));
    lines.push(Line::from(vec![h!("  Code review rápido:"), m!("  F5 → pegar código → Enter")]));
    lines.push(Line::from(vec![h!("  Bugfix con contexto:"), m!("  describir bug → responder entrevista → solución contextual")]));
    lines.push(Line::from(vec![h!("  BTW paralelo:"), m!("  F4 → consulta corta → Esc para volver al chat principal")]));
    lines.push(Line::from(vec![h!("  Multi-modelo:"), m!("  F7 crear sesión por modelo, alternar con F2")]));
    lines.push(Line::from(vec![h!("  Image gen:"), m!("  F11 hasta Image, o /mode image → prompt")]));
    lines.push(Line::from(vec![h!("  Guardar bloques:"), m!("  s en preview → seleccionar bloque → Enter para escribir")]));
    lines.push(Line::from(vec![h!("  Research:"), m!("  F11 → Research → preguntar con web_search automática")]));
    lines.push(Line::from(vec![h!("  YOLO mode:"), m!("  F10 ON → escribir fuera del workspace sin confirmar")]));
    lines.push(Line::from(Span::raw("")));

    lines.push(Line::from(h!("  WORK MODES (F11 o /mode)")));
    lines.push(Line::from(vec![k!("  ✍️ Text"), d!("  Conversación general (default)")]));
    lines.push(Line::from(vec![k!("  💻 Code"), d!("  Código con herramientas")]));
    lines.push(Line::from(vec![k!("  🌐 Web"), d!("  Diseño web (HTML/CSS/JS)")]));
    lines.push(Line::from(vec![k!("  🔍 Research"), d!("  Investigación con web_search")]));
    lines.push(Line::from(vec![k!("  🎨 Image"), d!("  Generar imagen (DeepInfra FLUX)" )]));
    lines.push(Line::from(vec![k!("  ⎈ Shell"), d!("  Ejecutar comandos shell inline" )]));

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

fn render_interview_popup(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(65, 45, size);
    frame.render_widget(Clear, area);
    let mut c = Vec::new();

    let total = state.interview.questions.len();
    let step = state.interview.step;

    c.push(Line::from(vec![
        Span::styled(format!(" {} ", state.active_mode.icon()), Style::default().fg(state.active_mode.color()).add_modifier(Modifier::BOLD)),
        Span::styled(format!(" Asistente de {} ", state.active_mode.label()), Style::default().fg(state.active_mode.color()).add_modifier(Modifier::BOLD)),
    ]));
    c.push(Line::from(""));

    if step < total {
        let question = &state.interview.questions[step];
        c.push(Line::from(Span::styled(format!(" Paso {} de {}:", step + 1, total), Style::default().fg(Color::Cyan))));
        c.push(Line::from(Span::styled(format!("  {}", question.text), Style::default().fg(Color::White).add_modifier(Modifier::BOLD))));
        c.push(Line::from(""));

        if question.options.is_empty() {
            c.push(Line::from(Span::styled(format!(" > {}", state.input), Style::default().fg(Color::Yellow))));
            c.push(Line::from(""));
            c.push(Line::from(Span::styled(" Escribe y presiona Enter", Style::default().fg(Color::DarkGray))));
        } else {
            for (i, option) in question.options.iter().enumerate() {
                let selected = i == state.interview.selected_option;
                let prefix = if selected { " ▶" } else { "  " };
                let marker = if option.recommended { " ★" } else { "" };
                let label = format!("{}{}. {}{}", prefix, i + 1, option.label, marker);
                let style = if selected {
                    Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)
                } else if option.recommended {
                    Style::default().fg(Color::Green)
                } else {
                    Style::default().fg(Color::White)
                };
                c.push(Line::from(Span::styled(label, style)));
                if !option.description.is_empty() {
                    let desc_style = if selected {
                        Style::default().fg(Color::Black).bg(Color::Yellow)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    };
                    c.push(Line::from(Span::styled(format!("     {}", option.description), desc_style)));
                }
            }
            c.push(Line::from(""));
            c.push(Line::from(Span::styled(" [↑↓] navegar  [Enter] seleccionar", Style::default().fg(Color::DarkGray))));
        }
    }

    c.push(Line::from(""));
    c.push(Line::from(Span::styled(" [Esc] Saltar entrevista y enviar", Style::default().fg(Color::DarkGray))));

    let block = Block::default()
        .title(Span::styled(" Clarificación de Tarea ", Style::default().fg(state.active_mode.color()).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(state.active_mode.color()));
    frame.render_widget(Paragraph::new(c).block(block), area);

    if step < total && state.interview.questions[step].options.is_empty() {
        frame.set_cursor_position((area.x + 4 + state.cursor_position as u16, area.y + 4));
    }
}

fn render_diff_popup(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(80, 80, size);
    frame.render_widget(Clear, area);

    let mut lines = Vec::new();
    lines.push(Line::from(vec![
        Span::styled(" 🔍 Revisar Cambios (Diff) ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Span::styled(format!(" Archivo: {}", state.diff.path), Style::default().fg(Color::DarkGray)),
    ]));
    lines.push(Line::from(""));

    for (tag, text) in &state.diff.changes {
        let (prefix, style) = match tag {
            ChangeTag::Delete => ("-", Style::default().fg(Color::Red)),
            ChangeTag::Insert => ("+", Style::default().fg(Color::Green)),
            ChangeTag::Equal => (" ", Style::default().fg(Color::Gray)),
        };
        for line in text.lines() {
            lines.push(Line::from(vec![
                Span::styled(format!("{} ", prefix), style.add_modifier(Modifier::BOLD)),
                Span::styled(line, style),
            ]));
        }
    }

    let block = Block::default()
        .title(Span::styled(" [Enter] Aplicar cambios  [Esc] Cancelar ", Style::default().fg(Color::Yellow)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));

    frame.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: false }), area);
}

fn render_find_popup(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(60, 25, size);
    frame.render_widget(Clear, area);
    let mut c = Vec::new();
    c.push(Line::from(Span::styled(" 🔍 Buscar en conversación", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))));
    c.push(Line::from(""));
    let display = if !state.find.matches.is_empty() {
        format!(" > {}  (coincidencia {} de {})", state.find.query, state.find.current_match + 1, state.find.matches.len())
    } else if !state.find.query.is_empty() {
        format!(" > {}  (sin resultados)", state.find.query)
    } else {
        " > ".to_string()
    };
    c.push(Line::from(Span::styled(display, Style::default().fg(Color::White))));
    c.push(Line::from(""));
    if !state.find.query.is_empty() && state.find.matches.is_empty() {
        c.push(Line::from(Span::styled(" No se encontraron coincidencias", Style::default().fg(Color::DarkGray))));
        c.push(Line::from(""));
    }
    c.push(Line::from(Span::styled(" [Enter/↓] siguiente  [↑] anterior  [Esc] cerrar", Style::default().fg(Color::DarkGray))));
    let block = Block::default()
        .title(Span::styled(" Find (Ctrl+F) ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));
    frame.render_widget(Paragraph::new(c).block(block), area);
    let inner_x = area.x + 3 + state.find.cursor as u16;
    frame.set_cursor_position((inner_x, area.y + 2));
}

fn highlight_text(content: &str, query: &str) -> Vec<Span<'static>> {
    let q = query.to_lowercase();
    let lower = content.to_lowercase();
    let mut spans = Vec::new();
    let mut start = 0;
    while let Some(pos) = lower[start..].find(&q) {
        let abs_pos = start + pos;
        if abs_pos > start {
            spans.push(Span::raw(content[start..abs_pos].to_string()));
        }
        let end = abs_pos + q.len();
        spans.push(Span::styled(content[abs_pos..end].to_string(),
            Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)));
        start = end;
    }
    if start < content.len() {
        spans.push(Span::raw(content[start..].to_string()));
    }
    if spans.is_empty() {
        spans.push(Span::raw(content.to_string()));
    }
    spans
}

fn render_sudo_popup(frame: &mut Frame, state: &AppState, size: Rect) {
    let area = centered_rect(60, 25, size);
    frame.render_widget(Clear, area);
    let mut c = Vec::new();
    c.push(Line::from(Span::styled(
        " 🔐 Se requiere contraseña sudo",
        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
    )));
    c.push(Line::from(""));
    c.push(Line::from(Span::styled(
        format!(" Comando: {}", state.sudo.command),
        Style::default().fg(Color::Cyan),
    )));
    c.push(Line::from(""));
    let masked: String = state.sudo.password.chars().map(|_| '•').collect();
    c.push(Line::from(vec![
        Span::styled(" Contraseña: ", Style::default().fg(Color::White)),
        Span::styled(masked, Style::default().fg(Color::Green)),
    ]));
    c.push(Line::from(""));
    c.push(Line::from(Span::styled(
        " [Enter] ejecutar  [Esc] cancelar",
        Style::default().fg(Color::DarkGray),
    )));
    let block = Block::default()
        .title(Span::styled(" Sudo ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));
    frame.render_widget(Paragraph::new(c).block(block), area);
}
