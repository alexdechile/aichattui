pub mod chat;
pub mod popups;

use tokio::sync::mpsc;

use crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEventKind};

use crate::log;
use crate::modes::WorkMode;
use crate::session;
use crate::state::{AppState, Message, SessionFile, TuiEvent};
use crate::ui;

pub use popups::{
    handle_btw_popup_key,
    handle_browser_key,
    handle_diff_key,
    handle_find_key,
    handle_image_path_key,
    handle_interview_key,
    handle_mode_popup_key,
    handle_model_popup_key,
    handle_new_session_key,
    handle_session_mode_key,
    handle_outside_write_key,
    handle_palette_key,
    handle_preview_key,
    handle_save_popup_key,
    handle_session_popup_key,
    handle_sudo_key,
    handle_tree_key,
    handle_wizard_key,
};

pub async fn handle_normal_key(key: crossterm::event::KeyEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) -> bool {
    if key.code != KeyCode::Esc {
        state.confirm_exit = false;
    }
    if key.code == KeyCode::Char('\x02') || (key.code == KeyCode::Char('b') && key.modifiers == KeyModifiers::CONTROL) {
        log::log(&format!("NORMAL_KEY: Ctrl+B, show_file_tree={}, tree_focused={}",
            state.tree.show, state.tree.focused));
        if state.tree.show {
            state.tree.focused = !state.tree.focused;
            log::log(&format!("NORMAL_KEY: toggle focus → tree_focused={}", state.tree.focused));
        } else {
            state.tree.show = true;
            state.tree.focused = true;
            state.tree.reload(&state.workspace);
            state.set_status("📁 File Tree: Ctrl+B enfocar, Esc cerrar", 4);
            log::log(&format!("NORMAL_KEY: open tree, {} entries", state.tree.entries.len()));
        }
        return false;
    }

    match key.code {
        KeyCode::Esc => {
            if state.editing_message_idx.is_some() {
                state.editing_message_idx = None;
                state.input.clear();
                state.cursor_position = 0;
                state.set_status("Edición cancelada.", 3);
                return false;
            }
            if state.confirm_exit {
                return true;
            }
            state.confirm_exit = true;
            state.set_status("Presiona Esc otra vez para salir", 3);
            return false;
        }
        KeyCode::F(1) => {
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
                tokio::spawn(async move { let r = crate::chat::compress_session(&model, &sname).await; let _ = tx_c.send(TuiEvent::CompressDone(r)); });
            } else { state.set_status("No hay mensajes.", 3); }
        }
        KeyCode::F(4) => { state.btw.show = true; state.btw.input.clear(); state.btw.response.clear(); state.btw.loading = false; state.btw.cursor = 0; }
        KeyCode::F(5) => { state.code_only = !state.code_only; state.set_status(&format!("Code: {}", if state.code_only { "ON" } else { "OFF" }), 3); }
        KeyCode::F(6) => { state.execute_mode = !state.execute_mode; state.set_status(&format!("Exec: {}", if state.execute_mode { "ON" } else { "OFF" }), 3); }
        KeyCode::F(7) => {
            state.session_list = session::list_sessions(); state.session.show = true; state.session.show_new_input = false;
            state.selected_popup_index = state.session_list.iter().position(|s| s.0 == state.active_session).unwrap_or(0);
        }
        KeyCode::F(8) => {
            if state.input.trim().is_empty() { state.set_status("Escribe un prompt primero.", 3); }
            else {
                let sug = crate::chat::suggest_model_for_prompt(state.input.trim(), &state.available_models);
                if let Some(m) = sug {
                    if m != state.active_model {
                        state.suggestion.model = m.clone();
                        let short = ui::shorten_model_name(&m);
                        state.suggestion.display = format!("💡 {}", short);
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
            let s = SessionFile { model: Some(state.active_model.clone()), mode: None, messages: Vec::new() };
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
        KeyCode::F(12) => {
            if !state.rag.indexing {
                state.rag.indexing = true;
                state.rag.chunk_count = 0;
                state.set_status("RAG: re-indexando workspace...", 5);
                let ws = state.workspace.clone();
                let rmodel = state.rag.model.clone();
                let rbase = state.rag.ollama_base.clone();
                let tx_c = tx.clone();
                tokio::spawn(async move {
                    crate::rag::index_workspace(&ws, &rmodel, &rbase, tx_c).await;
                });
            } else {
                state.set_status("RAG: ya está indexando.", 3);
            }
        }
        KeyCode::Char('v') if !state.preview_url.is_empty() => {
            let url = state.preview_url.clone();
            let _ = std::process::Command::new("xdg-open").arg(&url).spawn()
                .or_else(|_| std::process::Command::new("open").arg(&url).spawn());
            state.set_status("Abriendo navegador...", 3);
        }
        KeyCode::Char('f') if key.modifiers == KeyModifiers::CONTROL => {
            state.find.show = true;
            state.find.query.clear();
            state.find.cursor = 0;
            state.find.matches.clear();
            state.find.current_match = 0;
            state.set_status("🔍 Escribe para buscar en la conversación", 5);
        }
        KeyCode::Char('e') if key.modifiers == KeyModifiers::CONTROL => {
            let last_user = state.messages.iter().rposition(|m| m.role == "user");
            if let Some(idx) = last_user {
                let content = state.messages[idx].content.clone();
                state.input = content;
                state.cursor_position = state.input.chars().count();
                state.editing_message_idx = Some(idx);
                state.set_status("✏️ Editando mensaje... Enter para reenviar, Esc para cancelar", 10);
            } else {
                state.set_status("No hay mensaje para editar.", 3);
            }
        }
        KeyCode::Char('r') if key.modifiers == KeyModifiers::CONTROL => {
            if state.last_query.is_empty() {
                state.set_status("No hay consulta anterior para regenerar.", 3);
            } else if state.editing_message_idx.is_some() {
                state.editing_message_idx = None;
                state.set_status("Edición cancelada.", 3);
            } else {
                let last_user = state.messages.iter().rposition(|m| m.role == "user");
                if let Some(idx) = last_user {
                    state.messages.truncate(idx);
                    state.recalculate_tokens();
                    let query = state.last_query.clone();
                    state.set_status("🔄 Regenerando...", 10);
                    state.gather_md_context();
                    self::chat::send_enriched_prompt(state, tx, query, Vec::new());
                } else {
                    state.set_status("No hay consulta anterior.", 3);
                }
            }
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

            if let Some(edit_idx) = state.editing_message_idx.take() {
                if edit_idx < state.messages.len() {
                    state.messages.truncate(edit_idx);
                    state.recalculate_tokens();
                }
            }

            if let Some(mode_name) = query.strip_prefix("/mode ") {
                let mode_name = mode_name.trim().to_lowercase();
                for m in &crate::modes::ALL_MODES {
                    if m.label().to_lowercase() == mode_name {
                        state.switch_mode(*m);
                        state.input.clear(); state.cursor_position = 0;
                        return false;
                    }
                }
                state.set_status(&format!("Modo '{}' no válido.", mode_name), 4);
                return false;
            }

            // Shell command with ! prefix (works in any mode, explicit)
            if let Some(cmd) = query.strip_prefix('!') {
                let cmd = cmd.trim().to_string();
                if !cmd.is_empty() {
                    if cmd.starts_with("sudo ") {
                        state.push_history(query.clone());
                        state.messages.push(Message { role: "user".to_string(), content: format!("$ {}", cmd) });
                        state.input.clear();
                        state.cursor_position = 0;
                        state.sudo.show = true;
                        state.sudo.command = cmd;
                        state.sudo.password.clear();
                        state.sudo.cursor = 0;
                        state.set_status("Ingresa tu contraseña sudo", 10);
                    } else {
                        state.push_history(query.clone());
                        state.messages.push(Message { role: "user".to_string(), content: format!("$ {}", cmd) });
                        state.input.clear();
                        state.cursor_position = 0;
                        state.is_loading = true;
                        state.current_response.clear();
                        state.suggestion.display.clear();
                        state.recalculate_tokens();
                        state.shell.running = true;
                        let tx_c = tx.clone();
                        let ws = state.workspace.clone();
                        tokio::spawn(async move {
                            self::chat::run_shell_command(&cmd, &ws, &tx_c).await;
                        });
                    }
                }
                return false;
            }

            // Shell mode: all input is a command
            if state.active_mode == WorkMode::Shell {
                if query.starts_with("sudo ") {
                    state.push_history(query.clone());
                    state.messages.push(Message { role: "user".to_string(), content: format!("$ {}", query) });
                    state.input.clear();
                    state.cursor_position = 0;
                    state.sudo.show = true;
                    state.sudo.command = query;
                    state.sudo.password.clear();
                    state.sudo.cursor = 0;
                    state.set_status("Ingresa tu contraseña sudo", 10);
                } else {
                    state.push_history(query.clone());
                    state.messages.push(Message { role: "user".to_string(), content: format!("$ {}", query) });
                    state.input.clear();
                    state.cursor_position = 0;
                    state.is_loading = true;
                    state.current_response.clear();
                    state.suggestion.display.clear();
                    state.recalculate_tokens();
                    state.shell.running = true;
                    let tx_c = tx.clone();
                    let ws = state.workspace.clone();
                    tokio::spawn(async move {
                        self::chat::run_shell_command(&query, &ws, &tx_c).await;
                    });
                }
                return false;
            }

            if state.auto_detect {
                if let Some(suggested) = crate::modes::detect_intent(&query) {
                    if suggested != state.active_mode {
                        state.mode_suggestion = Some(suggested);
                        state.show_mode_popup = true;
                        state.set_status(&format!("{} Sugerencia: modo {}? Enter/yes, Esc/no", suggested.icon(), suggested.label()), 10);
                        return false;
                    }
                }
            }

            let questions = state.active_mode.interview_questions();
            if !questions.is_empty() && !state.interview.show {
                state.interview.questions = questions;
                state.interview.original_query = query.clone();
                state.interview.step = 0;
                state.interview.answers.clear();
                state.interview.selected_option = 0;
                state.interview.show = true;
                state.input.clear();
                state.cursor_position = 0;
                state.gather_md_context();
                state.set_status("Iniciando entrevista de clarificación...", 3);
                return false;
            }

            state.push_history(query.clone());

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

            state.gather_md_context();
            state.push_history(query.clone());
            state.last_query = query.clone();
            self::chat::send_enriched_prompt(state, tx, query, Vec::new());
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

pub fn switch_to_session(state: &mut AppState, name: &str) {
    let s = SessionFile { model: Some(state.active_model.clone()), mode: Some(state.active_mode.label().to_string()), messages: state.messages.clone() };
    let _ = session::save_session(&state.active_session, &s);
    state.active_session = name.to_string();
    state.reload_session_from_disk();
    state.scroll_offset = 0;
}

pub fn handle_mouse(mouse: crossterm::event::MouseEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) {
    match mouse.kind {
        MouseEventKind::ScrollUp => state.scroll_offset = state.scroll_offset.saturating_sub(2),
        MouseEventKind::ScrollDown => state.scroll_offset += 2,
        MouseEventKind::Down(MouseButton::Left) => {
            let col = mouse.column; let row = mouse.row;
            if state.show_model_popup {
                let ts = crossterm::terminal::size().unwrap_or((80, 24));
                let area = crate::ui::centered_rect(65, 50, ratatui::layout::Rect { x: 0, y: 0, width: ts.0, height: ts.1 });
                if col >= area.x && col < area.x + area.width && row >= area.y && row < area.y + area.height {
                    let list_y = area.y + 1;
                    let clicked = (row - list_y) as usize;
                    if clicked < state.available_models.len() {
                        state.selected_popup_index = clicked;
                        let model = state.available_models[clicked].clone();
                        state.active_model = model.clone();
                        let s = SessionFile { model: Some(state.active_model.clone()), mode: Some(state.active_mode.label().to_string()), messages: state.messages.clone() };
                        let _ = session::save_session(&state.active_session, &s);
                        state.set_status(&format!("Modelo: {}", ui::shorten_model_name(&state.active_model)), 3);
                        state.show_model_popup = false;
                    }
                } else { state.show_model_popup = false; }
                return;
            }
            if state.session.show || state.btw.show || state.palette.show || state.providers.show || state.wizard.show { return; }
            if let Ok(ts) = crossterm::terminal::size() {
                if row == ts.1 - 1 {
                    let buttons = ui::get_toolbar_buttons(&state.active_model, state.code_only, state.execute_mode, state.yolo_mode);
                    for btn in buttons {
                        if col >= btn.x && col < btn.x + btn.width {
                            let _ = tx.send(TuiEvent::Key(crossterm::event::KeyEvent::new(
                                match btn.id {
                                    crate::state::AppAction::SelectModel => KeyCode::F(2),
                                    crate::state::AppAction::Compress => KeyCode::F(3),
                                    crate::state::AppAction::Btw => KeyCode::F(4),
                                    crate::state::AppAction::CodeMode => KeyCode::F(5),
                                    crate::state::AppAction::ExecMode => KeyCode::F(6),
                                    crate::state::AppAction::SelectSession => KeyCode::F(7),
                                    crate::state::AppAction::SuggestModel => KeyCode::F(8),
                                    crate::state::AppAction::ClearSession => KeyCode::F(9),
                                    crate::state::AppAction::YoloMode => KeyCode::F(10),
                                    crate::state::AppAction::Exit => KeyCode::Esc,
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
