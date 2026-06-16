use tokio::sync::mpsc;

use crossterm::event::{KeyCode, KeyModifiers};

use crate::chat;
use crate::config;
use crate::fs;
use crate::modes::{ALL_MODES, WorkMode};
use crate::state::{AppState, Message, TuiEvent, PaletteAction, PALETTE_COMMANDS, WIZARD_TYPES};
use crate::ui;

use super::chat::{send_enriched_prompt, stream_aichat};

pub fn handle_interview_key(key: crossterm::event::KeyEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) {
    let has_options = state.interview.step < state.interview.questions.len()
        && !state.interview.questions[state.interview.step].options.is_empty();

    match key.code {
        KeyCode::Esc => {
            let query = state.interview.original_query.clone();
            state.last_query = query.clone();
            send_enriched_prompt(state, tx, query, Vec::new());
            state.interview.reset();
        }
        KeyCode::Up if has_options => {
            if state.interview.selected_option > 0 {
                state.interview.selected_option -= 1;
            }
        }
        KeyCode::Down if has_options => {
            let q = &state.interview.questions[state.interview.step];
            if state.interview.selected_option + 1 < q.options.len() {
                state.interview.selected_option += 1;
            }
        }
        KeyCode::Enter if has_options => {
            let question = &state.interview.questions[state.interview.step];
            let opt = &question.options[state.interview.selected_option];
            state.interview.answers.push(opt.label.clone());
            state.interview.step += 1;
            state.interview.selected_option = 0;

            if state.interview.step >= state.interview.questions.len() {
                let query = state.interview.original_query.clone();
                let answers = state.interview.answers.clone();
                state.last_query = query.clone();
                send_enriched_prompt(state, tx, query, answers);
                state.interview.reset();
            }
        }
        KeyCode::Enter => {
            let answer = state.input.trim().to_string();
            state.interview.answers.push(if answer.is_empty() { "No especificado".to_string() } else { answer });
            state.input.clear();
            state.cursor_position = 0;
            state.interview.step += 1;
            state.interview.selected_option = 0;

            if state.interview.step >= state.interview.questions.len() {
                let query = state.interview.original_query.clone();
                let answers = state.interview.answers.clone();
                state.last_query = query.clone();
                send_enriched_prompt(state, tx, query, answers);
                state.interview.reset();
            }
        }
        KeyCode::Backspace if !has_options => state.remove_char_left(),
        KeyCode::Delete if !has_options => state.remove_char_right(),
        KeyCode::Left if !has_options && state.cursor_position > 0 => { state.cursor_position -= 1; }
        KeyCode::Right if !has_options && state.cursor_position < state.input.chars().count() => { state.cursor_position += 1; }
        KeyCode::Char(c) if !has_options => state.insert_char(c),
        _ => {}
    }
}

pub fn handle_model_popup_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    match key.code {
        KeyCode::Esc | KeyCode::F(2) => state.show_model_popup = false,
        KeyCode::Up => {
            if state.selected_popup_index > 0 { state.selected_popup_index -= 1; }
        }
        KeyCode::Down => {
            if state.selected_popup_index < state.available_models.len().saturating_sub(1) { state.selected_popup_index += 1; }
        }
        KeyCode::Enter => {
            let model = state.available_models[state.selected_popup_index].clone();
            state.active_model = model.clone();
            let s = crate::state::SessionFile { model: Some(state.active_model.clone()), mode: Some(state.active_mode.label().to_string()), messages: state.messages.clone() };
            let _ = crate::session::save_session(&state.active_session, &s);
            state.set_status(&format!("Modelo: {}", ui::shorten_model_name(&state.active_model)), 3);
            state.show_model_popup = false;
        }
        _ => {}
    }
}

pub fn handle_session_popup_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    match key.code {
        KeyCode::Esc | KeyCode::F(7) => state.session.show = false,
        KeyCode::Up => {
            if state.session.show_new_input {
                if state.selected_popup_index > 0 { state.selected_popup_index -= 1; }
            } else {
                state.selected_popup_index = state.session_list.len().saturating_sub(1);
                state.session.show_new_input = true;
            }
        }
        KeyCode::Down => {
            if state.session.show_new_input {
                if !state.session_list.is_empty() { state.selected_popup_index = 0; state.session.show_new_input = false; }
            } else if state.selected_popup_index < state.session_list.len().saturating_sub(1) {
                state.selected_popup_index += 1;
            } else { state.session.show_new_input = true; }
        }
        KeyCode::Enter => {
            if state.session.show_new_input {
                let name = state.input.trim().to_string();
                if name.is_empty() { return; }
                state.active_session = name.trim().to_lowercase().replace(' ', "_");
                state.reload_session_from_disk(); state.scroll_offset = 0; state.session.show = false;
                state.input.clear(); state.cursor_position = 0;
                state.set_status(&format!("Sesión: {}", state.active_session), 3);
            } else {
                let name = state.session_list[state.selected_popup_index].0.clone();
                super::switch_to_session(state, &name);
                state.session.show = false;
                state.set_status(&format!("Sesión: {}", name), 3);
            }
        }
        KeyCode::Delete => {
            if state.session.show_new_input { return; }
            if state.selected_popup_index >= state.session_list.len() { return; }
            let name = state.session_list[state.selected_popup_index].0.clone();
            match crate::session::delete_session(&name) {
                Ok(()) => {
                    state.set_status(&format!("Sesión borrada: {}", name), 3);
                    state.session_list = crate::session::list_sessions();
                    if state.selected_popup_index >= state.session_list.len() {
                        state.selected_popup_index = state.session_list.len().saturating_sub(1);
                    }
                }
                Err(e) => state.set_status(&e, 4),
            }
        }
        KeyCode::Char(c) => {
            if state.session.show_new_input { state.insert_char(c); return; }
            match c.to_ascii_lowercase() {
                'r' => {
                    if state.selected_popup_index >= state.session_list.len() { return; }
                    let name = state.session_list[state.selected_popup_index].0.clone();
                    match crate::session::repair_session(&name) {
                        Ok(()) => {
                            state.set_status(&format!("Sesión recuperada: {}", name), 3);
                            state.session_list = crate::session::list_sessions();
                            if name == state.active_session {
                                state.reload_session_from_disk();
                                state.scroll_offset = 0;
                            }
                        }
                        Err(e) => state.set_status(&e, 4),
                    }
                }
                _ => {}
            }
        }
        KeyCode::Backspace => { if state.session.show_new_input { state.remove_char_left(); } }
        _ => {}
    }
}

pub fn handle_new_session_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    match key.code {
        KeyCode::Esc => { state.session.show = false; }
        KeyCode::Enter => {
            let name = state.input.trim().to_string();
            if name.is_empty() { return; }
            state.active_session = name.trim().to_lowercase().replace(' ', "_");
            state.reload_session_from_disk(); state.scroll_offset = 0;
            state.input.clear(); state.cursor_position = 0;
            state.session.show_new_input = false;
            state.session.show_mode_select = true;
            state.session.selected_mode = ALL_MODES.iter().position(|m| *m == state.active_mode).unwrap_or(0);
        }
        KeyCode::Backspace => state.remove_char_left(),
        KeyCode::Char(c) => state.insert_char(c),
        _ => {}
    }
}

pub fn handle_session_mode_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    match key.code {
        KeyCode::Esc => { state.session.show_mode_select = false; state.session.show = false; }
        KeyCode::Up => {
            if state.session.selected_mode > 0 {
                state.session.selected_mode -= 1;
            } else {
                state.session.selected_mode = ALL_MODES.len() - 1;
            }
        }
        KeyCode::Down => {
            if state.session.selected_mode < ALL_MODES.len() - 1 {
                state.session.selected_mode += 1;
            } else {
                state.session.selected_mode = 0;
            }
        }
        KeyCode::Enter => {
            let mode = ALL_MODES[state.session.selected_mode];
            state.switch_mode(mode);
            let s = crate::state::SessionFile {
                model: Some(state.active_model.clone()),
                mode: Some(mode.label().to_string()),
                messages: state.messages.clone(),
            };
            let _ = crate::session::save_session(&state.active_session, &s);
            state.set_status(&format!("Sesión: {}  Modo: {}", state.active_session, mode.label()), 3);
            state.session.show_mode_select = false;
            state.session.show = false;
        }
        _ => {}
    }
}

pub fn handle_mode_popup_key(key: crossterm::event::KeyEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) {
    match key.code {
        KeyCode::Esc => {
            state.show_mode_popup = false;
            state.mode_suggestion = None;
            let query = state.input.trim().to_string();
            if query.is_empty() { return; }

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
                return;
            }

            state.push_history(query.clone());

            if state.active_mode == WorkMode::Image {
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

            state.gather_md_context();
            state.last_query = query.clone();
            state.push_history(query.clone());
            send_enriched_prompt(state, tx, query, Vec::new());
        }
        KeyCode::Enter => {
            state.show_mode_popup = false;
            if let Some(suggested) = state.mode_suggestion.take() {
                state.switch_mode(suggested);
                let query = state.input.trim().to_string();
                if query.is_empty() { return; }
                state.last_query = query.clone();
                state.gather_md_context();
                send_enriched_prompt(state, tx, query, Vec::new());
            }
        }
        _ => {}
    }
}

pub fn handle_image_path_key(key: crossterm::event::KeyEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) {
    match key.code {
        KeyCode::Esc => { state.show_image_path_popup = false; }
        KeyCode::Enter => {
            let path = state.image_save_path.clone();
            let query = state.input.trim().to_string();
            if query.is_empty() { state.show_image_path_popup = false; return; }

            state.show_image_path_popup = false;
            state.push_history(query.clone());
            state.messages.push(Message { role: "user".to_string(), content: query.clone() });
            state.input.clear(); state.cursor_position = 0; state.is_loading = true; state.current_response.clear(); state.recalculate_tokens(); state.suggestion.display.clear();

            let deepinfra_key = state.deepinfra_api_key.clone();
            let tx_c = tx.clone();
            tokio::spawn(async move {
                match chat::generate_image(&query, &deepinfra_key, &path).await {
                    Ok(p) => {
                        let _ = tx_c.send(TuiEvent::ChatChunk(format!("🎨 Imagen generada: `{}`\n", p)));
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

pub fn handle_btw_popup_key(key: crossterm::event::KeyEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) {
    match key.code {
        KeyCode::Esc => {
            state.btw.show = false; state.btw.loading = false;
            state.btw.input.clear(); state.btw.response.clear(); state.btw.cursor = 0;
        }
        KeyCode::Enter => {
            let query = state.btw.input.trim().to_string();
            if !query.is_empty() && !state.btw.loading {
                state.btw.loading = true; state.btw.response.clear();
                let tx_c = tx.clone();
                let model = state.active_model.clone();
                let sname = state.active_session.clone();
                let code = state.code_only; let exec = state.execute_mode;
                tokio::spawn(async move {
                    stream_aichat(&query, &model, &format!("{}_btw", sname), code, exec, "btw", &tx_c, TuiEvent::BtwChunk, TuiEvent::BtwDone).await;
                });
            }
        }
        KeyCode::Backspace => state.btw.remove_char_left(),
        KeyCode::Delete => { let mut cs: Vec<char> = state.btw.input.chars().collect(); if state.btw.cursor < cs.len() { cs.remove(state.btw.cursor); state.btw.input = cs.into_iter().collect(); } }
        KeyCode::Left => { if state.btw.cursor > 0 { state.btw.cursor -= 1; } }
        KeyCode::Right => { if state.btw.cursor < state.btw.input.chars().count() { state.btw.cursor += 1; } }
        KeyCode::Home => state.btw.cursor = 0,
        KeyCode::End => state.btw.cursor = state.btw.input.chars().count(),
        KeyCode::Char(c) => state.btw.insert_char(c),
        _ => {}
    }
}

pub fn handle_palette_key(key: crossterm::event::KeyEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) {
    match key.code {
        KeyCode::Esc => { state.palette.show = false; }
        KeyCode::Char(c) => {
            if c as u8 == 0x10 { state.palette.show = false; return; }
            state.palette.filter.push(c);
            state.palette.update_filter();
        }
        KeyCode::Backspace => { state.palette.filter.pop(); state.palette.update_filter(); }
        KeyCode::Up => {
            if state.palette.selected > 0 { state.palette.selected -= 1; }
        }
        KeyCode::Down => {
            if state.palette.selected < state.palette.filtered.len().saturating_sub(1) { state.palette.selected += 1; }
        }
        KeyCode::Enter => {
            if state.palette.filtered.is_empty() { return; }
            let idx = state.palette.filtered[state.palette.selected];
            let action = &PALETTE_COMMANDS[idx].action;
            state.palette.show = false;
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
            state.session_list = crate::session::list_sessions();
            state.session.show = true;
            state.session.show_new_input = false;
            state.selected_popup_index = state.session_list.iter().position(|s| s.0 == state.active_session).unwrap_or(0);
        }
        PaletteAction::AddProvider => {
            state.wizard.show = true;
            state.wizard.step = 0;
            state.wizard.type_idx = 0;
            state.wizard.input.clear();
            state.wizard.name.clear();
            state.wizard.api_base.clear();
            state.wizard.api_key.clear();
            state.wizard.models.clear();
        }
        PaletteAction::ViewProviders => {
            state.providers.entries = config::read_providers();
            state.providers.show = true;
            state.providers.selected = 0;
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
            let s = crate::state::SessionFile { model: Some(state.active_model.clone()), mode: None, messages: Vec::new() };
            if crate::session::save_session(&state.active_session, &s).is_ok() {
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
        PaletteAction::SyncOllama => {
            match config::sync_ollama_models() {
                Ok(count) => {
                    state.set_status(&format!("Sync OK: {} modelos actualizados.", count), 5);
                    let tx_c = tx.clone();
                    tokio::spawn(async move {
                        let models = crate::chat::fetch_models().await;
                        let _ = tx_c.send(TuiEvent::ModelsUpdated(models));
                    });
                }
                Err(e) => {
                    state.set_status(&format!("Error Sync: {}", e), 5);
                }
            }
        }
        PaletteAction::ToggleYolo => {
            state.yolo_mode = !state.yolo_mode;
            let msg = if state.yolo_mode { "🔥 YOLO mode ON" } else { "YOLO mode OFF" };
            state.set_status(msg, 4);
        }
        PaletteAction::StartWebPreview => {
            if state.preview_server_pid.is_some() {
                state.set_status("El servidor ya está corriendo.", 3);
            } else {
                let workspace = state.workspace.clone();
                match std::process::Command::new("python3")
                    .arg("-m")
                    .arg("http.server")
                    .arg("8080")
                    .current_dir(&workspace)
                    .spawn() {
                    Ok(child) => {
                        state.preview_server_pid = Some(child.id());
                        state.preview_url = "http://localhost:8080".to_string();
                        state.set_status("✓ Servidor Preview iniciado en puerto 8080.", 4);
                    }
                    Err(e) => state.set_status(&format!("Error iniciando servidor: {}", e), 5),
                }
            }
        }
        PaletteAction::StopWebPreview => {
            state.stop_preview_server();
        }
        PaletteAction::ToggleRag => {
            state.rag.enabled = !state.rag.enabled;
            let msg = if state.rag.enabled { "RAG activado" } else { "RAG desactivado" };
            state.set_status(msg, 4);
        }
        PaletteAction::ReindexRag => {
            if state.rag.indexing {
                state.set_status("RAG: ya está indexando.", 3);
            } else {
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
            }
        }
        PaletteAction::ToggleFileTree => {
            state.tree.show = !state.tree.show;
            if state.tree.show {
                state.tree.focused = true;
                state.tree.reload(&state.workspace);
                state.set_status("📁 File Tree abierto.", 3);
            } else {
                state.tree.focused = false;
            }
        }
        PaletteAction::Help => {
            state.show_help = true;
        }
        PaletteAction::Exit => {
            let _ = tx.send(TuiEvent::Key(crossterm::event::KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)));
        }
    }
}

pub fn handle_wizard_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    match key.code {
        KeyCode::Esc => { state.wizard.show = false; }
        KeyCode::Up if state.wizard.step == 0 => {
            state.wizard.type_idx = if state.wizard.type_idx > 0 { state.wizard.type_idx - 1 } else { WIZARD_TYPES.len() - 1 };
        }
        KeyCode::Down if state.wizard.step == 0 => {
            state.wizard.type_idx = if state.wizard.type_idx < WIZARD_TYPES.len() - 1 { state.wizard.type_idx + 1 } else { 0 };
        }
        KeyCode::Enter => {
            if state.wizard.step == 0 {
                let (type_key, _label, base, models) = WIZARD_TYPES[state.wizard.type_idx];
                state.wizard.name = type_key.to_string();
                state.wizard.api_base = base.to_string();
                state.wizard.models = models.to_string();
                state.wizard.api_key.clear();
                state.wizard.input.clear();
                state.wizard.step = 1;
            } else if state.wizard.step <= 4 {
                let input = std::mem::take(&mut state.wizard.input);
                let val = if input.is_empty() {
                    match state.wizard.step - 1 {
                        0 => state.wizard.name.clone(),
                        1 => state.wizard.api_base.clone(),
                        2 => state.wizard.api_key.clone(),
                        3 => state.wizard.models.clone(),
                        _ => String::new(),
                    }
                } else { input.trim().to_string() };

                match state.wizard.step - 1 {
                    0 => state.wizard.name = val,
                    1 => state.wizard.api_base = val,
                    2 => state.wizard.api_key = val,
                    3 => state.wizard.models = val,
                    _ => {}
                }

                if state.wizard.step == 4 {
                    match config::add_provider(
                        &WIZARD_TYPES[state.wizard.type_idx].0,
                        &state.wizard.name,
                        &state.wizard.api_base,
                        &state.wizard.api_key,
                        &state.wizard.models,
                    ) {
                        Ok(()) => { state.set_status(&format!("Provider '{}' agregado!", state.wizard.name), 4); }
                        Err(e) => { state.set_status(&format!("Error: {}", e), 5); }
                    }
                    state.wizard.show = false;
                } else {
                    state.wizard.step += 1;
                    state.wizard.input.clear();
                }
            }
        }
        KeyCode::Backspace => { state.wizard.input.pop(); }
        KeyCode::Char(c) => state.wizard.input.push(c),
        _ => {}
    }
}

pub fn handle_browser_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    match key.code {
        KeyCode::Esc => { state.providers.show = false; }
        KeyCode::Up => {
            if state.providers.selected > 0 { state.providers.selected -= 1; }
        }
        KeyCode::Down => {
            if state.providers.selected < state.providers.entries.len().saturating_sub(1) { state.providers.selected += 1; }
        }
        KeyCode::Enter => {
            if state.providers.selected < state.providers.entries.len() {
                let provider = &state.providers.entries[state.providers.selected];
                state.set_status(&format!("Seleccionado: {} ({})", provider.name, provider.api_base), 5);
            }
        }
        _ => {}
    }
}

pub fn handle_save_popup_key(key: crossterm::event::KeyEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) {
    match key.code {
        KeyCode::Esc => { state.save.show_popup = false; }
        KeyCode::Up => {
            if state.save.selected > 0 { state.save.selected -= 1; }
        }
        KeyCode::Down => {
            if state.save.selected < state.save.blocks.len().saturating_sub(1) { state.save.selected += 1; }
        }
        KeyCode::Enter => {
            if state.save.selected < state.save.blocks.len() {
                let block = &state.save.blocks[state.save.selected];
                let path = block.suggested_filename.clone();
                let content = block.code.clone();
                let full = if path.starts_with('/') { path } else { format!("{}/{}", state.workspace, path) };
                match fs::write_file(&full, &content) {
                    Ok(_) => {
                        state.set_status(&format!("✓ Guardado: {}", full), 3);
                        let config_path = config::get_config_path().to_string_lossy().to_string();
                        if full == config_path || full.ends_with("/config.yaml") {
                            let tx_c = tx.clone();
                            tokio::spawn(async move {
                                let models = crate::chat::fetch_models().await;
                                let _ = tx_c.send(TuiEvent::ModelsUpdated(models));
                            });
                        }
                    }
                    Err(e) => state.set_status(&format!("Error: {}", e), 5),
                }
            }
        }
        _ => {}
    }
}

pub fn handle_outside_write_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    match key.code {
        KeyCode::Esc => { state.pending_outside_write = None; }
        KeyCode::Enter => {
            if let Some((path, content)) = state.pending_outside_write.take() {
                match fs::write_file(&path, &content) {
                    Ok(_) => state.set_status(&format!("✓ Guardado fuera del workspace: {}", path), 3),
                    Err(e) => state.set_status(&format!("Error: {}", e), 5),
                }
            }
        }
        _ => {}
    }
}

pub fn handle_tree_key(key: crossterm::event::KeyEvent, state: &mut AppState, _tx: &mpsc::UnboundedSender<TuiEvent>) {
    match key.code {
        KeyCode::Esc => { state.tree.show = false; state.tree.focused = false; }
        KeyCode::Enter => {
            let path = if state.tree.selected < state.tree.entries.len() {
                state.tree.entries[state.tree.selected].path.clone()
            } else { String::new() };
            if path.is_empty() { return; }
            let is_dir = state.tree.entries[..]
                .iter()
                .find(|e| e.path == path)
                .map_or(false, |e| e.is_dir);
            if is_dir {
                state.tree.reload(&path);
            } else {
                if let Ok(content) = fs::read_file(&path) {
                    state.preview.content = content;
                    state.preview.path = path;
                    state.preview.show = true;
                }
            }
        }
        KeyCode::Backspace => {
            let parent = std::path::Path::new(&state.workspace).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let current = state.tree.current_dir.clone();
            if current != state.workspace && !current.is_empty() {
                if let Some(p) = std::path::Path::new(&current).parent() {
                    state.tree.reload(&p.to_string_lossy());
                }
            } else {
                state.tree.reload(&parent);
            }
        }
        KeyCode::Char(c) => {
            if c == '\x02' || c == 'b' {
                state.tree.focused = !state.tree.focused;
                return;
            }
        }
        KeyCode::BackTab => {
            state.tree.focused = false;
        }
        KeyCode::Up => {
            if state.tree.selected > 0 { state.tree.selected -= 1; }
        }
        KeyCode::Down => {
            if state.tree.selected + 1 < state.tree.entries.len() { state.tree.selected += 1; }
        }
        KeyCode::Home => { if !state.tree.entries.is_empty() { state.tree.selected = 0; } }
        KeyCode::End => { let len = state.tree.entries.len(); if len > 0 { state.tree.selected = len - 1; } }
        _ => {}
    }
}

pub fn handle_preview_key(key: crossterm::event::KeyEvent, state: &mut AppState, _tx: &mpsc::UnboundedSender<TuiEvent>) {
    match key.code {
        KeyCode::Esc => { state.preview.show = false; state.preview.content.clear(); state.preview.path.clear(); }
        _ => {}
    }
}

pub fn handle_diff_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    match key.code {
        KeyCode::Esc => { state.diff.show = false; state.diff.path.clear(); state.diff.new_content.clear(); state.diff.changes.clear(); }
        _ => {}
    }
}

fn update_find_matches(state: &mut AppState) {
    state.find.matches.clear();
    let q = state.find.query.to_lowercase();
    if q.is_empty() { return; }
    for (msg_i, msg) in state.messages.iter().enumerate() {
        let lower = msg.content.to_lowercase();
        let mut start = 0;
        while let Some(pos) = lower[start..].find(&q) {
            let abs_pos = start + pos;
            let end = abs_pos + q.len();
            state.find.matches.push((msg_i, abs_pos, end));
            start = end;
        }
    }
    state.find.current_match = 0;
}

pub fn handle_find_key(key: crossterm::event::KeyEvent, state: &mut AppState) {
    match key.code {
        KeyCode::Esc => {
            state.find.show = false;
            state.find.query.clear();
            state.find.matches.clear();
        }
        KeyCode::Enter | KeyCode::Down => {
            if !state.find.matches.is_empty() {
                state.find.current_match = (state.find.current_match + 1) % state.find.matches.len();
                let (msg_idx, _, _) = state.find.matches[state.find.current_match];
                let mut line_count = 0;
                for i in 0..msg_idx {
                    line_count += state.messages[i].content.lines().count() + 2;
                }
                state.scroll_offset = line_count.saturating_sub(5);
            }
        }
        KeyCode::Up => {
            if !state.find.matches.is_empty() {
                if state.find.current_match == 0 {
                    state.find.current_match = state.find.matches.len() - 1;
                } else {
                    state.find.current_match -= 1;
                }
                let (msg_idx, _, _) = state.find.matches[state.find.current_match];
                let mut line_count = 0;
                for i in 0..msg_idx {
                    line_count += state.messages[i].content.lines().count() + 2;
                }
                state.scroll_offset = line_count.saturating_sub(5);
            }
        }
        KeyCode::Backspace => {
            if state.find.cursor > 0 {
                let mut cs: Vec<char> = state.find.query.chars().collect();
                cs.remove(state.find.cursor - 1);
                state.find.query = cs.into_iter().collect();
                state.find.cursor -= 1;
                update_find_matches(state);
            }
        }
        KeyCode::Delete => {
            let mut cs: Vec<char> = state.find.query.chars().collect();
            if state.find.cursor < cs.len() {
                cs.remove(state.find.cursor);
                state.find.query = cs.into_iter().collect();
                update_find_matches(state);
            }
        }
        KeyCode::Left => {
            if state.find.cursor > 0 { state.find.cursor -= 1; }
        }
        KeyCode::Right => {
            if state.find.cursor < state.find.query.chars().count() { state.find.cursor += 1; }
        }
        KeyCode::Home => state.find.cursor = 0,
        KeyCode::End => state.find.cursor = state.find.query.chars().count(),
        KeyCode::Char(c) => {
            let mut cs: Vec<char> = state.find.query.chars().collect();
            if state.find.cursor <= cs.len() {
                cs.insert(state.find.cursor, c);
                state.find.query = cs.into_iter().collect();
                state.find.cursor += 1;
                update_find_matches(state);
            }
        }
        _ => {}
    }
}

pub fn handle_sudo_key(key: crossterm::event::KeyEvent, state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>) {
    match key.code {
        KeyCode::Esc => {
            state.sudo.show = false;
            state.sudo.password.clear();
            state.sudo.cursor = 0;
        }
        KeyCode::Enter => {
            let cmd = state.sudo.command.clone();
            let pwd = state.sudo.password.clone();
            state.sudo.show = false;
            state.sudo.password.clear();
            state.sudo.cursor = 0;

            state.is_loading = true;
            state.current_response.clear();
            state.suggestion.display.clear();
            state.shell.running = true;
            let tx_c = tx.clone();
            let ws = state.workspace.clone();
            tokio::spawn(async move {
                super::chat::run_shell_command_with_sudo(&cmd, &pwd, &ws, &tx_c).await;
            });
        }
        KeyCode::Backspace => {
            if state.sudo.cursor > 0 {
                let mut chars: Vec<char> = state.sudo.password.chars().collect();
                chars.remove(state.sudo.cursor - 1);
                state.sudo.password = chars.into_iter().collect();
                state.sudo.cursor -= 1;
            }
        }
        KeyCode::Delete => {
            let mut chars: Vec<char> = state.sudo.password.chars().collect();
            if state.sudo.cursor < chars.len() {
                chars.remove(state.sudo.cursor);
                state.sudo.password = chars.into_iter().collect();
            }
        }
        KeyCode::Left => {
            if state.sudo.cursor > 0 { state.sudo.cursor -= 1; }
        }
        KeyCode::Right => {
            if state.sudo.cursor < state.sudo.password.chars().count() { state.sudo.cursor += 1; }
        }
        KeyCode::Home => state.sudo.cursor = 0,
        KeyCode::End => state.sudo.cursor = state.sudo.password.chars().count(),
        KeyCode::Char(c) => {
            let mut chars: Vec<char> = state.sudo.password.chars().collect();
            if state.sudo.cursor <= chars.len() {
                chars.insert(state.sudo.cursor, c);
                state.sudo.password = chars.into_iter().collect();
                state.sudo.cursor += 1;
            }
        }
        _ => {}
    }
}
