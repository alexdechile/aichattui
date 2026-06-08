#![allow(dead_code)]

mod state;
mod session;
mod chat;
mod ui;
mod config;
mod fs;
mod log;
mod modes;

use std::io;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::mpsc;

use ratatui::{backend::CrosstermBackend, Terminal};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyModifiers, MouseButton, MouseEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};

use state::{AppState, Message, SessionFile, TuiEvent, PaletteAction, PALETTE_COMMANDS, WIZARD_TYPES, resolve_save_path, is_outside_workspace};
use modes::WorkMode;

fn get_session_file_name(s: &str) -> String {
    s.trim().to_lowercase().replace(' ', "_")
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    log::log_init();
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let available_models = chat::fetch_models().await;
    let default_model = chat::fetch_default_model().await;
    let workspace = std::env::current_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "/home/alexdechile/proyectos/aichattui".to_string());

    let session_list = session::list_sessions();
    let active_session = "aichattui_session".to_string();

    let model_for_state = if !available_models.is_empty() && available_models[0] != "[auto]" {
        available_models[0].clone()
    } else {
        default_model
    };

    let mut state = AppState::new(workspace, model_for_state, available_models, active_session, session_list);
    state.deepinfra_api_key = config::get_deepinfra_api_key().unwrap_or_default();
    state.set_status("¡TUI cargada! Ctrl+P para comandos.", 4);

    let (tx, mut rx) = mpsc::unbounded_channel::<TuiEvent>();

    let tx_clone = tx.clone();
    std::thread::spawn(move || {
        loop {
            if event::poll(Duration::from_millis(50)).unwrap_or(false) {
                match event::read() {
                    Ok(Event::Key(key)) => { let _ = tx_clone.send(TuiEvent::Key(key)); }
                    Ok(Event::Mouse(mouse)) => { let _ = tx_clone.send(TuiEvent::Mouse(mouse)); }
                    Ok(Event::Resize(w, h)) => { let _ = tx_clone.send(TuiEvent::Resize(w, h)); }
                    _ => {}
                }
            } else {
                let _ = tx_clone.send(TuiEvent::Tick);
            }
        }
    });

    loop {
        terminal.draw(|f| ui::render(f, &mut state))?;

        if let Some(event) = rx.recv().await {
            match event {
                TuiEvent::Tick => state.check_status_timer(),
                TuiEvent::Resize(_, _) => {}
                TuiEvent::Key(key) => {
                    if state.show_help {
                        if key.code == KeyCode::Esc || key.code == KeyCode::F(1) {
                            state.show_help = false;
                        }
                    } else if state.pending_outside_write.is_some() {
                        handle_outside_write_key(key, &mut state);
                    } else if state.show_palette {
                        handle_palette_key(key, &mut state, &tx);
                    } else if state.show_wizard {
                        handle_wizard_key(key, &mut state);
                    } else if state.show_provider_browser {
                        handle_browser_key(key, &mut state);
                    } else if state.show_save_popup {
                        handle_save_popup_key(key, &mut state, &tx);
                    } else if state.show_file_preview {
                        handle_preview_key(key, &mut state, &tx);
                    } else if state.show_model_popup {
                        handle_model_popup_key(key, &mut state);
                    } else if state.show_mode_popup {
                        handle_mode_popup_key(key, &mut state, &tx);
                    } else if state.show_image_path_popup {
                        handle_image_path_key(key, &mut state, &tx);
                    } else if state.show_session_popup && state.show_new_session_input {
                        handle_new_session_key(key, &mut state);
                    } else if state.show_session_popup {
                        handle_session_popup_key(key, &mut state);
                    } else if state.show_btw_popup {
                        handle_btw_popup_key(key, &mut state, &tx);
                    } else if state.show_file_tree && state.tree_focused {
                        log::log(&format!("TREE_KEY {:?}", key.code));
                        handle_tree_key(key, &mut state, &tx);
                    } else if state.is_loading {
                        if key.code == KeyCode::Esc { state.is_loading = false; state.set_status("Cancelado.", 3); }
                    } else {
                        if handle_normal_key(key, &mut state, &tx).await { break; }
                    }
                }
                TuiEvent::Mouse(mouse) => handle_mouse(mouse, &mut state, &tx),
                TuiEvent::ChatChunk(chunk) => { state.current_response.push_str(&chunk); state.scroll_offset = 99999; }
                TuiEvent::ChatDone(res) => {
                    state.is_loading = false;
                    match res {
                        Ok(()) => {
                            state.reload_session_from_disk();
                            let response = std::mem::take(&mut state.current_response);
                            let blocks = chat::extract_code_blocks(&response);
                            if !blocks.is_empty() {
                                state.pending_blocks = blocks;
                                state.save_selected = 0;
                                state.show_save_popup = true;
                                state.set_status(&format!("{} bloques de código detectados. Enter para guardar.", state.pending_blocks.len()), 5);
                            } else {
                                state.set_status("Respuesta recibida.", 3);
                            }
                        }
                        Err(e) => {
                            state.current_response.clear();
                            state.set_status(&format!("Error: {}", e), 5);
                        }
                    }
                    state.scroll_offset = 99999;
                }
                TuiEvent::BtwChunk(chunk) => state.btw_response.push_str(&chunk),
                TuiEvent::BtwDone(res) => {
                    state.btw_loading = false;
                    match res {
                        Ok(()) => {
                            let response = std::mem::take(&mut state.btw_response);
                            state.messages.push(Message { role: "assistant".to_string(), content: format!("↳ [BTW] {}", response) });
                            let s = SessionFile { model: Some(state.active_model.clone()), messages: state.messages.clone() };
                            let _ = session::save_session(&state.active_session, &s);
                            state.recalculate_tokens();
                            state.set_status("BTW recibido y guardado.", 3);
                        }
                        Err(e) => state.set_status(&format!("Error BTW: {}", e), 5),
                    }
                }
                TuiEvent::CompressDone(res) => {
                    state.is_loading = false;
                    match res {
                        Ok(summary) => {
                            let session = SessionFile {
                                model: Some(state.active_model.clone()),
                                messages: vec![Message { role: "assistant".to_string(), content: format!("Resumen:\n{}", summary) }],
                            };
                            if session::save_session(&state.active_session, &session).is_ok() {
                                state.reload_session_from_disk(); state.scroll_offset = 0;
                                state.set_status("¡Comprimido!", 4);
                            } else { state.set_status("Error al comprimir.", 4); }
                        }
                        Err(e) => state.set_status(&format!("Error: {}", e), 5),
                    }
                }
            }
        } else { break; }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    terminal.show_cursor()?;
    Ok(())
}

// ── Event Handlers ──

fn handle_model_popup_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    match key.code {
        KeyCode::Esc | KeyCode::F(2) => state.show_model_popup = false,
        KeyCode::Up => {
            state.selected_popup_index = if state.selected_popup_index > 0 {
                state.selected_popup_index - 1
            } else { state.available_models.len().saturating_sub(1) };
        }
        KeyCode::Down => {
            state.selected_popup_index = if state.selected_popup_index < state.available_models.len().saturating_sub(1) {
                state.selected_popup_index + 1
            } else { 0 };
        }
        KeyCode::Enter => {
            if !state.available_models.is_empty() {
                let model = state.available_models[state.selected_popup_index].clone();
                state.active_model = model.clone();
                let s = SessionFile { model: Some(state.active_model.clone()), messages: state.messages.clone() };
                let _ = session::save_session(&state.active_session, &s);
                let msg = if model == "[auto]" { "Modelo: auto (aichat decide)".to_string() } else { format!("Modelo: {}", ui::shorten_model_name(&model)) };
                state.set_status(&msg, 3);
            }
            state.show_model_popup = false;
        }
        _ => {}
    }
}

fn handle_session_popup_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    match key.code {
        KeyCode::Esc | KeyCode::F(7) => state.show_session_popup = false,
        KeyCode::Up => {
            let max = state.session_list.len();
            state.selected_popup_index = if state.selected_popup_index > 0 { state.selected_popup_index - 1 } else { max };
        }
        KeyCode::Down => {
            let max = state.session_list.len();
            state.selected_popup_index = if state.selected_popup_index < max { state.selected_popup_index + 1 } else { 0 };
        }
        KeyCode::Enter => {
            let max = state.session_list.len();
            if state.session_list.is_empty() || state.selected_popup_index == max {
                state.show_new_session_input = true; state.new_session_name.clear();
            } else if state.selected_popup_index < state.session_list.len() {
                let name = state.session_list[state.selected_popup_index].clone();
                switch_to_session(state, &name);
                state.show_session_popup = false;
            }
        }
        KeyCode::Delete | KeyCode::Char('d') => {
            let max = state.session_list.len();
            if state.session_list.is_empty() || state.selected_popup_index >= max { return; }
            let name = state.session_list[state.selected_popup_index].clone();
            if name == state.active_session {
                state.set_status("No puedes eliminar la sesión activa.", 4);
                return;
            }
            let path = session::get_session_path(&name);
            if std::fs::remove_file(&path).is_ok() {
                state.session_list = session::list_sessions();
                if state.selected_popup_index >= state.session_list.len() {
                    state.selected_popup_index = state.session_list.len().saturating_sub(1);
                }
                state.set_status(&format!("Sesión '{}' eliminada.", name), 3);
            } else {
                state.set_status(&format!("Error al eliminar '{}'.", name), 3);
            }
        }
        _ => {}
    }
}

fn handle_new_session_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    match key.code {
        KeyCode::Esc => { state.show_new_session_input = false; state.new_session_name.clear(); }
        KeyCode::Enter => {
            let name = get_session_file_name(&state.new_session_name);
            if !name.is_empty() {
                let s = SessionFile { model: Some(state.active_model.clone()), messages: Vec::new() };
                let _ = session::save_session(&name, &s);
                state.session_list = session::list_sessions();
                switch_to_session(state, &name);
                state.show_new_session_input = false; state.show_session_popup = false;
                state.set_status(&format!("Nueva sesión: {}", name), 3);
            }
        }
        KeyCode::Backspace => { state.new_session_name.pop(); }
        KeyCode::Char(c) => state.new_session_name.push(c),
        _ => {}
    }
}

fn handle_mode_popup_key(key: crossterm::event::KeyEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) {
    match key.code {
        KeyCode::Esc => {
            state.show_mode_popup = false;
            state.mode_suggestion = None;
        }
        KeyCode::Enter => {
            if let Some(suggested) = state.mode_suggestion.take() {
                state.switch_mode(suggested);
                state.show_mode_popup = false;
                // Re-envía el mensaje actual en el nuevo modo
                let query = state.input.trim().to_string();
                if !query.is_empty() {
                    state.push_history(query.clone());
                    // Si es Image, pedir ruta
                    if suggested == WorkMode::Image {
                        if state.deepinfra_api_key.is_empty() {
                            state.set_status("No hay API key de DeepInfra configurada.", 4);
                            return;
                        }
                        state.image_save_path = format!("{}/outputs/image_{}.png",
                            state.workspace,
                            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs());
                        state.show_image_path_popup = true;
                        return;
                    }
                    state.messages.push(Message { role: "user".to_string(), content: query.clone() });
                    state.input.clear(); state.cursor_position = 0; state.is_loading = true; state.current_response.clear(); state.recalculate_tokens(); state.model_suggestion.clear();
                    let tx_c = tx.clone(); let model = state.active_model.clone(); let sname = state.active_session.clone(); let code = state.code_only; let exec = state.execute_mode;
                    let system_prompt = suggested.system_prompt().to_string();
                    tokio::spawn(async move {
                        let args = chat::build_aichat_args(&query, &model, &sname, code, exec, &system_prompt);
                        match tokio::process::Command::new("aichat").args(&args).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
                            Ok(mut child) => {
                                if let Some(mut r) = child.stdout.take() {
                                    let mut buf = [0u8; 1024]; let mut dec = chat::Utf8StreamDecoder::new();
                                    loop { match r.read(&mut buf).await { Ok(0) => break, Ok(n) => { let t = dec.decode(&buf[..n]); if !t.is_empty() { let _ = tx_c.send(TuiEvent::ChatChunk(t)); } } Err(_) => break, } }
                                    let rest = dec.flush(); if !rest.is_empty() { let _ = tx_c.send(TuiEvent::ChatChunk(rest)); }
                                }
                                match child.wait().await { Ok(s) if s.success() => { let _ = tx_c.send(TuiEvent::ChatDone(Ok(()))); } Ok(s) => { let _ = tx_c.send(TuiEvent::ChatDone(Err(format!("exit: {:?}", s.code())))); } Err(e) => { let _ = tx_c.send(TuiEvent::ChatDone(Err(e.to_string()))); } }
                            }
                            Err(e) => { let _ = tx_c.send(TuiEvent::ChatDone(Err(e.to_string()))); }
                        }
                    });
                }
            }
        }
        _ => {}
    }
}

fn handle_image_path_key(key: crossterm::event::KeyEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) {
    match key.code {
        KeyCode::Esc => {
            state.show_image_path_popup = false;
        }
        KeyCode::Enter => {
            let path = state.image_save_path.clone();
            let query = state.input.trim().to_string();
            if query.is_empty() { state.show_image_path_popup = false; return; }

            state.show_image_path_popup = false;
            state.push_history(query.clone());
            state.messages.push(Message { role: "user".to_string(), content: query.clone() });
            state.input.clear(); state.cursor_position = 0; state.is_loading = true; state.current_response.clear(); state.recalculate_tokens(); state.model_suggestion.clear();

            let deepinfra_key = state.deepinfra_api_key.clone();
            let tx_c = tx.clone();
            tokio::spawn(async move {
                match chat::generate_image(&query, &deepinfra_key, &path).await {
                    Ok(p) => {
                        let _ = tx_c.send(TuiEvent::ChatChunk(
                            format!("🎨 Imagen generada: `{}`\n", p)));
                        let _ = tx_c.send(TuiEvent::ChatDone(Ok(())));
                    }
                    Err(e) => {
                        let _ = tx_c.send(TuiEvent::ChatChunk(format!("Error: {}\n", e)));
                        let _ = tx_c.send(TuiEvent::ChatDone(Ok(())));
                    }
                }
            });
        }
        _ => {}
    }
}

fn handle_btw_popup_key(key: crossterm::event::KeyEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) {
    match key.code {
        KeyCode::Esc => {
            state.show_btw_popup = false; state.btw_loading = false;
            state.btw_input.clear(); state.btw_response.clear(); state.btw_cursor = 0;
        }
        KeyCode::Enter => {
            let query = state.btw_input.trim().to_string();
            if !query.is_empty() && !state.btw_loading {
                state.btw_loading = true; state.btw_response.clear();
                let tx_c = tx.clone();
                let model = state.active_model.clone();
                let sname = state.active_session.clone();
                let code = state.code_only; let exec = state.execute_mode;
                tokio::spawn(async move {
                    let args = chat::build_aichat_args(&query, &model, &format!("{}_btw", sname), code, exec, "btw");
                    match Command::new("aichat").args(&args).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
                        Ok(mut child) => {
                            if let Some(mut r) = child.stdout.take() {
                                let mut buf = [0u8; 1024]; let mut dec = chat::Utf8StreamDecoder::new();
                                loop { match r.read(&mut buf).await { Ok(0) => break, Ok(n) => { let t = dec.decode(&buf[..n]); if !t.is_empty() { let _ = tx_c.send(TuiEvent::BtwChunk(t)); } } Err(_) => break, } }
                                let rest = dec.flush(); if !rest.is_empty() { let _ = tx_c.send(TuiEvent::BtwChunk(rest)); }
                            }
                            match child.wait().await { Ok(s) if s.success() => { let _ = tx_c.send(TuiEvent::BtwDone(Ok(()))); } Ok(s) => { let _ = tx_c.send(TuiEvent::BtwDone(Err(format!("exit: {:?}", s.code())))); } Err(e) => { let _ = tx_c.send(TuiEvent::BtwDone(Err(e.to_string()))); } }
                        }
                        Err(e) => { let _ = tx_c.send(TuiEvent::BtwDone(Err(e.to_string()))); }
                    }
                });
            }
        }
        KeyCode::Backspace => state.btw_remove_char_left(),
        KeyCode::Delete => { let mut cs: Vec<char> = state.btw_input.chars().collect(); if state.btw_cursor < cs.len() { cs.remove(state.btw_cursor); state.btw_input = cs.into_iter().collect(); } }
        KeyCode::Left => { if state.btw_cursor > 0 { state.btw_cursor -= 1; } }
        KeyCode::Right => { if state.btw_cursor < state.btw_input.chars().count() { state.btw_cursor += 1; } }
        KeyCode::Home => state.btw_cursor = 0,
        KeyCode::End => state.btw_cursor = state.btw_input.chars().count(),
        KeyCode::Char(c) => state.btw_insert_char(c),
        _ => {}
    }
}

fn handle_palette_key(key: crossterm::event::KeyEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) {
    match key.code {
        KeyCode::Esc => { state.show_palette = false; }
        KeyCode::Char(c) => {
            if c as u8 == 0x10 { state.show_palette = false; return; } // Ctrl+P to close
            state.palette_filter.push(c);
            state.update_palette_filter();
        }
        KeyCode::Backspace => { state.palette_filter.pop(); state.update_palette_filter(); }
        KeyCode::Up => {
            if state.palette_selected > 0 { state.palette_selected -= 1; }
        }
        KeyCode::Down => {
            if state.palette_selected < state.palette_filtered.len().saturating_sub(1) { state.palette_selected += 1; }
        }
        KeyCode::Enter => {
            if state.palette_filtered.is_empty() { return; }
            let idx = state.palette_filtered[state.palette_selected];
            let action = &PALETTE_COMMANDS[idx].action;
            state.show_palette = false;
            execute_palette_action(state, tx, action);
        }
        _ => {}
    }
}

fn execute_palette_action(state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>, action: &PaletteAction) {
    match action {
        PaletteAction::SwitchModel => {
            state.show_model_popup = true;
            state.selected_popup_index = state.available_models.iter().position(|m| m == &state.active_model).unwrap_or(0);
        }
        PaletteAction::SwitchSession => {
            state.session_list = session::list_sessions();
            state.show_session_popup = true;
            state.show_new_session_input = false;
            state.selected_popup_index = state.session_list.iter().position(|s| s == &state.active_session).unwrap_or(0);
        }
        PaletteAction::AddProvider => {
            state.show_wizard = true;
            state.wizard_step = 0;
            state.wizard_type_idx = 0;
            state.wizard_input.clear();
            state.wizard_name.clear();
            state.wizard_api_base.clear();
            state.wizard_api_key.clear();
            state.wizard_models.clear();
        }
        PaletteAction::ViewProviders => {
            state.browser_providers = config::read_providers();
            state.show_provider_browser = true;
            state.browser_selected = 0;
        }
        PaletteAction::Compress => {
            if !state.messages.is_empty() {
                state.is_loading = true;
                state.set_status("Comprimiendo...", 10);
                let tx_c = tx.clone();
                let model = state.active_model.clone();
                let sname = state.active_session.clone();
                tokio::spawn(async move { let r = chat::compress_session(&model, &sname).await; let _ = tx_c.send(TuiEvent::CompressDone(r)); });
            } else { state.set_status("No hay mensajes.", 3); }
        }
        PaletteAction::ClearSession => {
            let s = SessionFile { model: Some(state.active_model.clone()), messages: Vec::new() };
            if session::save_session(&state.active_session, &s).is_ok() {
                state.messages.clear(); state.recalculate_tokens(); state.scroll_offset = 0;
                state.set_status("Sesión borrada.", 3);
            } else { state.set_status("Error al borrar.", 3); }
        }
        PaletteAction::ToggleCode => {
            state.code_only = !state.code_only;
            state.set_status(&format!("Code: {}", if state.code_only { "ON" } else { "OFF" }), 3);
        }
        PaletteAction::ToggleExec => {
            state.execute_mode = !state.execute_mode;
            state.set_status(&format!("Exec: {}", if state.execute_mode { "ON" } else { "OFF" }), 3);
        }
        PaletteAction::ToggleYolo => {
            state.yolo_mode = !state.yolo_mode;
            let msg = if state.yolo_mode { "🔥 YOLO mode ON" } else { "YOLO mode OFF" };
            state.set_status(msg, 4);
        }
        PaletteAction::ToggleFileTree => {
            state.show_file_tree = !state.show_file_tree;
            if state.show_file_tree {
                state.tree_focused = true;
                state.reload_file_tree();
                state.set_status("📁 File Tree abierto.", 3);
            } else {
                state.tree_focused = false;
            }
        }
        PaletteAction::Help => {
            state.show_help = true;
        }
        PaletteAction::Exit => {
            // Will be handled by sending Esc to the main loop
            let _ = tx.send(TuiEvent::Key(event::KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)));
        }
    }
}

fn handle_wizard_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    match key.code {
        KeyCode::Esc => { state.show_wizard = false; }
        KeyCode::Up if state.wizard_step == 0 => {
            state.wizard_type_idx = if state.wizard_type_idx > 0 { state.wizard_type_idx - 1 } else { WIZARD_TYPES.len() - 1 };
        }
        KeyCode::Down if state.wizard_step == 0 => {
            state.wizard_type_idx = if state.wizard_type_idx < WIZARD_TYPES.len() - 1 { state.wizard_type_idx + 1 } else { 0 };
        }
        KeyCode::Enter => {
            if state.wizard_step == 0 {
                let (type_key, _label, base, models) = WIZARD_TYPES[state.wizard_type_idx];
                state.wizard_name = type_key.to_string();
                state.wizard_api_base = base.to_string();
                state.wizard_models = models.to_string();
                state.wizard_api_key.clear();
                state.wizard_input.clear();
                state.wizard_step = 1;
            } else if state.wizard_step <= 4 {
                let input = std::mem::take(&mut state.wizard_input);
                let val = if input.is_empty() {
                    match state.wizard_step - 1 {
                        0 => state.wizard_name.clone(),
                        1 => state.wizard_api_base.clone(),
                        2 => state.wizard_api_key.clone(),
                        3 => state.wizard_models.clone(),
                        _ => String::new(),
                    }
                } else { input.trim().to_string() };

                match state.wizard_step - 1 {
                    0 => state.wizard_name = val,
                    1 => state.wizard_api_base = val,
                    2 => state.wizard_api_key = val,
                    3 => state.wizard_models = val,
                    _ => {}
                }

                if state.wizard_step == 4 {
                    // Save to config
                    match config::add_provider(
                        &WIZARD_TYPES[state.wizard_type_idx].0,
                        &state.wizard_name,
                        &state.wizard_api_base,
                        &state.wizard_api_key,
                        &state.wizard_models,
                    ) {
                        Ok(()) => { state.set_status(&format!("Provider '{}' agregado!", state.wizard_name), 4); }
                        Err(e) => { state.set_status(&format!("Error: {}", e), 5); }
                    }
                    state.show_wizard = false;
                } else {
                    state.wizard_step += 1;
                    state.wizard_input.clear();
                }
            }
        }
        KeyCode::Backspace => { state.wizard_input.pop(); }
        KeyCode::Char(c) => state.wizard_input.push(c),
        _ => {}
    }
}

fn handle_browser_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    match key.code {
        KeyCode::Esc => state.show_provider_browser = false,
        KeyCode::Up => { if state.browser_selected > 0 { state.browser_selected -= 1; } }
        KeyCode::Down => { if state.browser_selected < state.browser_providers.len().saturating_sub(1) { state.browser_selected += 1; } }
        _ => {}
    }
}

fn do_save_block(state: &mut AppState, full_path: &str, code: &str) {
    match fs::write_file(full_path, code) {
        Ok(()) => {
            let short = full_path.trim_start_matches(&state.workspace).trim_start_matches('/');
            log::log(&format!("SAVE: saved OK: {}", short));
            state.set_status(&format!("✓ Guardado: {}", short), 4);
            state.pending_blocks.remove(state.save_selected);
            if state.pending_blocks.is_empty() {
                state.show_save_popup = false;
            } else if state.save_selected >= state.pending_blocks.len() {
                state.save_selected = state.pending_blocks.len().saturating_sub(1);
            }
        }
        Err(e) => {
            log::log(&format!("SAVE: error: {}", e));
            state.set_status(&format!("Error: {}", e), 5);
        }
    }
}

fn handle_save_popup_key(key: crossterm::event::KeyEvent, state: &mut AppState, _tx: &mpsc::UnboundedSender<TuiEvent>) {
    log::log(&format!("SAVE_POPUP: key={:?}, blocks={}, sel={}", key.code, state.pending_blocks.len(), state.save_selected));
    match key.code {
        KeyCode::Esc => {
            log::log("SAVE_POPUP: Esc → close");
            state.show_save_popup = false;
            state.pending_blocks.clear();
        }
        KeyCode::Up => {
            if state.save_selected > 0 {
                state.save_selected -= 1;
            } else {
                state.save_selected = state.pending_blocks.len().saturating_sub(1);
            }
        }
        KeyCode::Down => {
            if state.save_selected < state.pending_blocks.len().saturating_sub(1) {
                state.save_selected += 1;
            } else {
                state.save_selected = 0;
            }
        }
        KeyCode::Char('s') => {
            if state.pending_blocks.is_empty() { return; }
            if !state.yolo_mode {
                let has_outside = state.pending_blocks.iter().any(|b| {
                    let fp = resolve_save_path(&state.workspace, &b.suggested_filename);
                    is_outside_workspace(&fp, &state.workspace)
                });
                if has_outside {
                    state.set_status("Hay rutas fuera del workspace. Usa YOLO mode o guarda una por una.", 5);
                    return;
                }
            }
            let blocks = std::mem::take(&mut state.pending_blocks);
            let mut saved = 0usize;
            let mut errors = Vec::new();
            for block in &blocks {
                let fp = resolve_save_path(&state.workspace, &block.suggested_filename);
                match fs::write_file(&fp, &block.code) {
                    Ok(()) => saved += 1,
                    Err(e) => errors.push(format!("{}: {}", block.suggested_filename, e)),
                }
            }
            state.show_save_popup = false;
            let msg = if errors.is_empty() {
                format!("✓ {} bloques guardados", saved)
            } else {
                format!("✓ {} guardados, {} errores", saved, errors.len())
            };
            state.set_status(&msg, 5);
            log::log(&format!("SAVE_POPUP: save_all: {} saved, {} errors", saved, errors.len()));
        }
        KeyCode::Enter => {
            if state.pending_blocks.is_empty() { return; }
            if state.save_selected >= state.pending_blocks.len() { return; }
            let block = state.pending_blocks[state.save_selected].clone();
            let full_path = resolve_save_path(&state.workspace, &block.suggested_filename);
            log::log(&format!("SAVE_POPUP: Enter on '{}' → '{}'", block.suggested_filename, full_path));

            if !state.yolo_mode && is_outside_workspace(&full_path, &state.workspace) {
                log::log("SAVE_POPUP: outside workspace, asking confirmation");
                state.pending_outside_write = Some((full_path, block.code.clone()));
                state.show_save_popup = false;
                return;
            }

            do_save_block(state, &full_path, &block.code);
        }
        _ => {}
    }
}

fn handle_outside_write_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    log::log(&format!("OUTSIDE_WRITE: key={:?}", key.code));
    match key.code {
        KeyCode::Esc => {
            state.pending_outside_write = None;
            state.set_status("Escritura cancelada.", 3);
            // reopen save popup if blocks remain
            if !state.pending_blocks.is_empty() {
                state.show_save_popup = true;
            }
        }
        KeyCode::Enter => {
            if let Some((path, content)) = state.pending_outside_write.take() {
                log::log(&format!("OUTSIDE_WRITE: confirmed write to {}", path));
                state.show_save_popup = true;
                do_save_block(state, &path, &content);
            }
        }
        KeyCode::Char('y') => {
            // YOLO: turn on yolo mode and write
            state.yolo_mode = true;
            state.set_status("🔥 YOLO mode ON", 4);
            if let Some((path, content)) = state.pending_outside_write.take() {
                log::log(&format!("OUTSIDE_WRITE: YOLO write to {}", path));
                state.show_save_popup = true;
                do_save_block(state, &path, &content);
            }
        }
        _ => {}
    }
}

fn handle_tree_key(key: crossterm::event::KeyEvent, state: &mut AppState, _tx: &mpsc::UnboundedSender<TuiEvent>) {
    log::log(&format!("TREE_HANDLER: key={:?}, entries={}, selected={}, dir={}",
        key.code, state.file_tree_entries.len(), state.file_tree_selected, state.file_tree_current_dir));
    match key.code {
        KeyCode::Esc => {
            log::log("TREE: Esc → close");
            state.show_file_tree = false;
            state.tree_focused = false;
        }
        KeyCode::Up => {
            if state.file_tree_selected > 0 {
                state.file_tree_selected -= 1;
            }
        }
        KeyCode::Down => {
            if state.file_tree_selected < state.file_tree_entries.len().saturating_sub(1) {
                state.file_tree_selected += 1;
            }
        }
        KeyCode::Enter => {
            if state.file_tree_entries.is_empty() { return; }
            let entry = &state.file_tree_entries[state.file_tree_selected].clone();
            log::log(&format!("TREE: Enter on '{}' dir={}", entry.name, entry.is_dir));
            if entry.is_dir {
                state.file_tree_current_dir = entry.path.clone();
                state.reload_file_tree_from_current();
            } else {
                match fs::read_file(&entry.path) {
                    Ok(content) => {
                        log::log(&format!("TREE: preview '{}' ({} chars)", entry.path, content.len()));
                        state.preview_content = content;
                        state.preview_path = entry.path.clone();
                        state.show_file_preview = true;
                    }
                    Err(e) => {
                        log::log(&format!("TREE: read error '{}': {}", entry.path, e));
                        state.set_status(&e, 3);
                    }
                }
            }
        }
        KeyCode::Backspace => {
            let parent = fs::parent_dir(&state.file_tree_current_dir);
            log::log(&format!("TREE: Backspace from '{}' to '{}'", state.file_tree_current_dir, parent));
            if parent != state.file_tree_current_dir
                && parent.starts_with(&state.workspace)
            {
                state.file_tree_current_dir = parent;
                state.reload_file_tree_from_current();
            }
        }
        KeyCode::Char(c) if c == 'h' => {
            let parent = fs::parent_dir(&state.file_tree_current_dir);
            if parent != state.file_tree_current_dir
                && parent.starts_with(&state.workspace)
            {
                state.file_tree_current_dir = parent;
                state.reload_file_tree_from_current();
            }
        }
        KeyCode::Char('r') => {
            log::log("TREE: refresh");
            state.reload_file_tree_from_current();
            state.set_status("Árbol actualizado.", 2);
        }
        KeyCode::Char(c) if c == 'l' || c == '\r' => {
            if state.file_tree_entries.is_empty() { return; }
            let entry = &state.file_tree_entries[state.file_tree_selected].clone();
            if entry.is_dir {
                state.file_tree_current_dir = entry.path.clone();
                state.reload_file_tree_from_current();
            } else {
                match fs::read_file(&entry.path) {
                    Ok(content) => {
                        state.preview_content = content;
                        state.preview_path = entry.path.clone();
                        state.show_file_preview = true;
                    }
                    Err(e) => state.set_status(&e, 3),
                }
            }
        }
        KeyCode::Char(c) if c == '\x02' || (c == 'b' && key.modifiers == KeyModifiers::CONTROL) => {
            state.tree_focused = false;
        }
        _ => {}
    }
}

fn handle_preview_key(key: crossterm::event::KeyEvent, state: &mut AppState, _tx: &mpsc::UnboundedSender<TuiEvent>) {
    match key.code {
        KeyCode::Esc => {
            state.show_file_preview = false;
            state.preview_content.clear();
            state.preview_path.clear();
        }
        KeyCode::Char('c') => {
            // Copy content to input as context
            let content = state.preview_content.clone();
            if !state.input.is_empty() {
                state.input.push_str("\n\n");
            }
            state.input.push_str(&content);
            state.cursor_position = state.input.chars().count();
            state.show_file_preview = false;
            state.set_status("✓ Contenido copiado al input.", 3);
        }
        KeyCode::Char('r') => {
            // Replace input content
            state.input = state.preview_content.clone();
            state.cursor_position = state.input.chars().count();
            state.show_file_preview = false;
            state.set_status("✓ Input reemplazado.", 3);
        }
        _ => {}
    }
}

async fn handle_normal_key(key: crossterm::event::KeyEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) -> bool {
    // Reset exit guard on any non-Esc key
    if key.code != KeyCode::Esc {
        state.confirm_exit = false;
    }
    // Check for Ctrl+B (file tree toggle/focus) before Esc to avoid intercepting Esc
    if key.code == KeyCode::Char('\x02') || (key.code == KeyCode::Char('b') && key.modifiers == KeyModifiers::CONTROL) {
        log::log(&format!("NORMAL_KEY: Ctrl+B, show_file_tree={}, tree_focused={}",
            state.show_file_tree, state.tree_focused));
        if state.show_file_tree {
            state.tree_focused = !state.tree_focused;
            log::log(&format!("NORMAL_KEY: toggle focus → tree_focused={}", state.tree_focused));
        } else {
            state.show_file_tree = true;
            state.tree_focused = true;
            state.reload_file_tree();
            state.set_status("📁 File Tree: Ctrl+B enfocar, Esc cerrar", 4);
            log::log(&format!("NORMAL_KEY: open tree, {} entries", state.file_tree_entries.len()));
        }
        return false;
    }

    match key.code {
        KeyCode::Esc => {
            if state.confirm_exit {
                return true;
            }
            state.confirm_exit = true;
            state.set_status("Presiona Esc otra vez para salir", 3);
            return false;
        }
        KeyCode::F(1) | KeyCode::Char('?') => {
            state.show_help = true;
            return false;
        }
        KeyCode::F(2) => {
            state.show_model_popup = true;
            state.selected_popup_index = state.available_models.iter().position(|m| m == &state.active_model).unwrap_or(0);
        }
        KeyCode::F(3) => {
            if !state.messages.is_empty() {
                state.is_loading = true; state.set_status("Comprimiendo...", 10);
                let tx_c = tx.clone(); let model = state.active_model.clone(); let sname = state.active_session.clone();
                tokio::spawn(async move { let r = chat::compress_session(&model, &sname).await; let _ = tx_c.send(TuiEvent::CompressDone(r)); });
            } else { state.set_status("No hay mensajes.", 3); }
        }
        KeyCode::F(4) => { state.show_btw_popup = true; state.btw_input.clear(); state.btw_response.clear(); state.btw_loading = false; state.btw_cursor = 0; }
        KeyCode::F(5) => { state.code_only = !state.code_only; state.set_status(&format!("Code: {}", if state.code_only { "ON" } else { "OFF" }), 3); }
        KeyCode::F(6) => { state.execute_mode = !state.execute_mode; state.set_status(&format!("Exec: {}", if state.execute_mode { "ON" } else { "OFF" }), 3); }
        KeyCode::F(7) => {
            state.session_list = session::list_sessions(); state.show_session_popup = true; state.show_new_session_input = false;
            state.selected_popup_index = state.session_list.iter().position(|s| s == &state.active_session).unwrap_or(0);
        }
        KeyCode::F(8) => {
            if state.input.trim().is_empty() { state.set_status("Escribe un prompt primero.", 3); }
            else {
                let sug = chat::suggest_model_for_prompt(state.input.trim(), &state.available_models);
                if let Some(m) = sug {
                    if m != state.active_model {
                        state.suggested_model = m.clone();
                        let short = ui::shorten_model_name(&m);
                        state.model_suggestion = format!("💡 {}", short);
                        state.set_status(&format!("💡 Sugerencia: {}", short), 5);
                    } else {
                        state.set_status("✓ El modelo actual es adecuado.", 3);
                    }
                } else {
                    state.set_status("Sin sugerencia específica.", 3);
                }
            }
        }
        KeyCode::F(9) => {
            let s = SessionFile { model: Some(state.active_model.clone()), messages: Vec::new() };
            if session::save_session(&state.active_session, &s).is_ok() { state.messages.clear(); state.recalculate_tokens(); state.scroll_offset = 0; state.set_status("Sesión borrada.", 3); }
            else { state.set_status("Error al borrar.", 3); }
        }
        KeyCode::F(10) => {
            state.yolo_mode = !state.yolo_mode;
            state.set_status(if state.yolo_mode { "🔥 YOLO mode ON" } else { "YOLO mode OFF" }, 4);
        }
        KeyCode::F(11) => {
            let new_mode = state.active_mode.next();
            state.switch_mode(new_mode);
        }
        KeyCode::Char(c) => {
            if c == '\x10' || (c == 'p' && key.modifiers == KeyModifiers::CONTROL) {
                state.open_palette();
            } else {
                state.history_index = None;
                state.insert_char(c);
            }
        }
        KeyCode::Enter => {
            let query = state.input.trim().to_string();
            if query.is_empty() { return false; }

            // Comando /mode
            if let Some(mode_name) = query.strip_prefix("/mode ") {
                let mode_name = mode_name.trim().to_lowercase();
                for m in &modes::ALL_MODES {
                    if m.label().to_lowercase() == mode_name {
                        state.switch_mode(*m);
                        state.input.clear(); state.cursor_position = 0;
                        return false;
                    }
                }
                state.set_status(&format!("Modo '{}' no válido. Usa: /mode text|code|web|research|image", mode_name), 4);
                return false;
            }

            // Auto-detección de modo
            if state.auto_detect {
                if let Some(suggested) = modes::detect_intent(&query) {
                    if suggested != state.active_mode {
                        state.mode_suggestion = Some(suggested);
                        state.show_mode_popup = true;
                        state.set_status(&format!("{} Sugerencia: modo {}? Enter/yes, Esc/no", suggested.icon(), suggested.label()), 10);
                        return false;
                    }
                }
            }

            state.push_history(query.clone());

            // Image mode — no pasa por aichat
            if state.active_mode == WorkMode::Image {
                if state.deepinfra_api_key.is_empty() {
                    state.set_status("No hay API key de DeepInfra configurada.", 4);
                    return false;
                }
                state.image_save_path = format!("{}/outputs/image_{}.png",
                    state.workspace,
                    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs());
                state.show_image_path_popup = true;
                return false;
            }

            // Modo normal → enviar a aichat
            state.messages.push(Message { role: "user".to_string(), content: query.clone() });
            state.input.clear(); state.cursor_position = 0; state.is_loading = true; state.current_response.clear(); state.recalculate_tokens(); state.model_suggestion.clear();
            let tx_c = tx.clone(); let model = state.active_model.clone(); let sname = state.active_session.clone(); let code = state.code_only; let exec = state.execute_mode;
            let system_prompt = state.active_mode.system_prompt().to_string();
            tokio::spawn(async move {
                let args = chat::build_aichat_args(&query, &model, &sname, code, exec, &system_prompt);
                match Command::new("aichat").args(&args).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
                    Ok(mut child) => {
                        if let Some(mut r) = child.stdout.take() {
                            let mut buf = [0u8; 1024]; let mut dec = chat::Utf8StreamDecoder::new();
                            loop { match r.read(&mut buf).await { Ok(0) => break, Ok(n) => { let t = dec.decode(&buf[..n]); if !t.is_empty() { let _ = tx_c.send(TuiEvent::ChatChunk(t)); } } Err(_) => break, } }
                            let rest = dec.flush(); if !rest.is_empty() { let _ = tx_c.send(TuiEvent::ChatChunk(rest)); }
                        }
                        match child.wait().await { Ok(s) if s.success() => { let _ = tx_c.send(TuiEvent::ChatDone(Ok(()))); } Ok(s) => { let _ = tx_c.send(TuiEvent::ChatDone(Err(format!("exit: {:?}", s.code())))); } Err(e) => { let _ = tx_c.send(TuiEvent::ChatDone(Err(e.to_string()))); } }
                    }
                    Err(e) => { let _ = tx_c.send(TuiEvent::ChatDone(Err(e.to_string()))); }
                }
            });
        }
        KeyCode::Backspace => { state.history_index = None; state.remove_char_left(); }
        KeyCode::Delete => state.remove_char_right(),
        KeyCode::Left => { if state.cursor_position > 0 { state.cursor_position -= 1; } }
        KeyCode::Right => { if state.cursor_position < state.input.chars().count() { state.cursor_position += 1; } }
        KeyCode::Home => state.cursor_position = 0,
        KeyCode::End => state.cursor_position = state.input.chars().count(),
        KeyCode::Up if key.modifiers == KeyModifiers::CONTROL => {
            if state.scroll_offset > 0 { state.scroll_offset -= 1; }
        }
        KeyCode::Down if key.modifiers == KeyModifiers::CONTROL => {
            state.scroll_offset += 1;
        }
        KeyCode::Up => {
            if state.message_history.is_empty() { return false; }
            state.history_index = match state.history_index {
                None => Some(state.message_history.len() - 1),
                Some(0) => Some(0),
                Some(i) => Some(i - 1),
            };
            if let Some(idx) = state.history_index {
                state.input = state.message_history[idx].clone();
                state.cursor_position = state.input.chars().count();
            }
        }
        KeyCode::Down => {
            match state.history_index {
                Some(i) if i + 1 < state.message_history.len() => {
                    state.history_index = Some(i + 1);
                    state.input = state.message_history[i + 1].clone();
                    state.cursor_position = state.input.chars().count();
                }
                _ => {
                    state.history_index = None;
                    state.input.clear();
                    state.cursor_position = 0;
                }
            }
        }
        KeyCode::PageUp => state.scroll_offset = state.scroll_offset.saturating_sub(10),
        KeyCode::PageDown => state.scroll_offset += 10,
        _ => {}
    }
    false
}

fn switch_to_session(state: &mut AppState, name: &str) {
    let s = SessionFile { model: Some(state.active_model.clone()), messages: state.messages.clone() };
    let _ = session::save_session(&state.active_session, &s);
    state.active_session = name.to_string();
    state.reload_session_from_disk();
    state.scroll_offset = 0;
}

fn handle_mouse(mouse: crossterm::event::MouseEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) {
    match mouse.kind {
        MouseEventKind::ScrollUp => state.scroll_offset = state.scroll_offset.saturating_sub(2),
        MouseEventKind::ScrollDown => state.scroll_offset += 2,
        MouseEventKind::Down(MouseButton::Left) => {
            let col = mouse.column; let row = mouse.row;
            if state.show_model_popup {
                let ts = crossterm::terminal::size().unwrap_or((80, 24));
                let area = ui::centered_rect(65, 50, ratatui::layout::Rect { x: 0, y: 0, width: ts.0, height: ts.1 });
                if col >= area.x && col < area.x + area.width && row >= area.y && row < area.y + area.height {
                    let list_y = area.y + 1;
                    let clicked = (row - list_y) as usize;
                    if clicked < state.available_models.len() {
                        state.selected_popup_index = clicked;
                        let model = state.available_models[clicked].clone();
                        state.active_model = model.clone();
                        let s = SessionFile { model: Some(state.active_model.clone()), messages: state.messages.clone() };
                        let _ = session::save_session(&state.active_session, &s);
                        state.set_status(&format!("Modelo: {}", ui::shorten_model_name(&state.active_model)), 3);
                        state.show_model_popup = false;
                    }
                } else { state.show_model_popup = false; }
                return;
            }
            if state.show_session_popup || state.show_btw_popup || state.show_palette || state.show_provider_browser || state.show_wizard { return; }
            if let Ok(ts) = crossterm::terminal::size() {
                if row == ts.1 - 1 {
                    let buttons = ui::get_toolbar_buttons(&state.active_model, state.code_only, state.execute_mode, state.yolo_mode);
                    for btn in buttons {
                        if col >= btn.x && col < btn.x + btn.width {
                            let _ = tx.send(TuiEvent::Key(event::KeyEvent::new(
                                match btn.id {
                                    state::AppAction::SelectModel => KeyCode::F(2),
                                    state::AppAction::Compress => KeyCode::F(3),
                                    state::AppAction::Btw => KeyCode::F(4),
                                    state::AppAction::CodeMode => KeyCode::F(5),
                                    state::AppAction::ExecMode => KeyCode::F(6),
                                    state::AppAction::SelectSession => KeyCode::F(7),
                                    state::AppAction::SuggestModel => KeyCode::F(8),
                                    state::AppAction::ClearSession => KeyCode::F(9),
                                    state::AppAction::YoloMode => KeyCode::F(10),
                                    state::AppAction::Exit => KeyCode::Esc,
                                },
                                KeyModifiers::NONE)));
                            break;
                        }
                    }
                }
            }
        }
        _ => {}
    }
}
