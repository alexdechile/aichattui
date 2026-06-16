mod state;
mod session;
mod chat;
mod ui;
mod config;
mod fs;
mod log;
mod modes;
mod handlers;
mod db;
mod rag;

use std::io;
use std::time::Duration;

use tokio::sync::mpsc;

use ratatui::{backend::CrosstermBackend, Terminal};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};

use state::{AppState, Message, SessionFile, TuiEvent};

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

    // Initialize RAG
    state.rag.model = config::get_embedding_model().unwrap_or_else(|| "nomic-embed-text".to_string());
    state.rag.ollama_base = config::get_ollama_base().unwrap_or_else(|| "http://localhost:11434".to_string());
    let has_rag_db = db::open_db().ok().map(|conn| db::count_chunks(&conn).unwrap_or(0)).unwrap_or(0);
    state.rag.chunk_count = has_rag_db;

    state.set_status("¡TUI cargada! Ctrl+P para comandos.", 4);

    let (tx, mut rx) = mpsc::unbounded_channel::<TuiEvent>();

    // Start background RAG indexing if no chunks exist
    if has_rag_db == 0 {
        let ws = state.workspace.clone();
        let rmodel = state.rag.model.clone();
        let rbase = state.rag.ollama_base.clone();
        let tx_rag = tx.clone();
        state.rag.indexing = true;
        tokio::spawn(async move {
            rag::index_workspace(&ws, &rmodel, &rbase, tx_rag).await;
        });
    }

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
                        handlers::handle_outside_write_key(key, &mut state);
                    } else if state.palette.show {
                        handlers::handle_palette_key(key, &mut state, &tx);
                    } else if state.wizard.show {
                        handlers::handle_wizard_key(key, &mut state);
                    } else if state.providers.show {
                        handlers::handle_browser_key(key, &mut state);
                    } else if state.save.show_popup {
                        handlers::handle_save_popup_key(key, &mut state, &tx);
                    } else if state.preview.show {
                        handlers::handle_preview_key(key, &mut state, &tx);
                    } else if state.show_model_popup {
                        handlers::handle_model_popup_key(key, &mut state);
                    } else if state.show_mode_popup {
                        handlers::handle_mode_popup_key(key, &mut state, &tx);
                    } else if state.show_image_path_popup {
                        handlers::handle_image_path_key(key, &mut state, &tx);
                    } else if state.interview.show {
                        handlers::handle_interview_key(key, &mut state, &tx);
                    } else if state.diff.show {
                        handlers::handle_diff_key(key, &mut state);
                    } else if state.session.show && state.session.show_mode_select {
                        handlers::handle_session_mode_key(key, &mut state);
                    } else if state.session.show && state.session.show_new_input {
                        handlers::handle_new_session_key(key, &mut state);
                    } else if state.session.show {
                        handlers::handle_session_popup_key(key, &mut state);
                    } else if state.sudo.show {
                        handlers::handle_sudo_key(key, &mut state, &tx);
                    } else if state.find.show {
                        handlers::handle_find_key(key, &mut state);
                    } else if state.btw.show {
                        handlers::handle_btw_popup_key(key, &mut state, &tx);
                    } else if state.tree.show && state.tree.focused {
                        log::log(&format!("TREE_KEY {:?}", key.code));
                        handlers::handle_tree_key(key, &mut state, &tx);
                    } else if state.is_loading {
                        if key.code == KeyCode::Esc {
                            if state.shell.running {
                                if let Some(pid) = state.shell.pid {
                                    let _ = std::process::Command::new("kill").arg("-TERM").arg(pid.to_string()).spawn();
                                }
                                state.shell.running = false;
                                state.shell.pid = None;
                            }
                            state.is_loading = false;
                            state.current_response.clear();
                            state.set_status("Cancelado.", 3);
                        }
                    } else {
                        if handlers::handle_normal_key(key, &mut state, &tx).await { break; }
                    }
                }
                TuiEvent::Mouse(mouse) => handlers::handle_mouse(mouse, &mut state, &tx),
                TuiEvent::ChatChunk(chunk) => { state.current_response.push_str(&chunk); state.scroll_offset = 99999; }
                TuiEvent::ChatDone(res) => {
                    state.is_loading = false;
                    match res {
                        Ok(()) => {
                            state.reload_session_from_disk();
                            let response = std::mem::take(&mut state.current_response);
                            let blocks = chat::extract_code_blocks(&response);
                            if !blocks.is_empty() {
                                state.save.blocks = blocks;
                                state.save.selected = 0;
                                state.save.show_popup = true;
                                state.set_status(&format!("{} bloques de código detectados. Enter para guardar.", state.save.blocks.len()), 5);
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
                TuiEvent::BtwChunk(chunk) => state.btw.response.push_str(&chunk),
                TuiEvent::BtwDone(res) => {
                    state.btw.loading = false;
                    match res {
                        Ok(()) => {
                            let response = std::mem::take(&mut state.btw.response);
                            state.messages.push(Message { role: "assistant".to_string(), content: format!("↳ [BTW] {}", response) });
                            let s = SessionFile { model: Some(state.active_model.clone()), mode: Some(state.active_mode.label().to_string()), messages: state.messages.clone() };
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
                                mode: None,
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
                TuiEvent::RagProgress(msg) => {
                    state.rag.status = msg.clone();
                    state.rag.indexing = true;
                    state.set_status(&msg, 5);
                }
                TuiEvent::RagDone(Ok(count)) => {
                    state.rag.indexing = false;
                    state.rag.chunk_count = count;
                    if count > 0 {
                        state.set_status(&format!("RAG: {} fragmentos indexados con {}", count, state.rag.model), 5);
                        state.rag.status = format!("{} fragmentos", count);
                    } else {
                        state.set_status("RAG: no se indexaron fragmentos (¿Ollama corriendo?).", 5);
                        state.rag.status = "sin datos".to_string();
                    }
                    state.rag.indexing = false;
                }
                TuiEvent::RagDone(Err(e)) => {
                    state.rag.indexing = false;
                    state.rag.status = format!("error: {}", e);
                    state.set_status(&format!("RAG error: {}", e), 5);
                }
                TuiEvent::ModelsUpdated(models) => {
                    state.available_models = models;
                    state.set_status("Lista de modelos actualizada.", 3);
                }
                TuiEvent::ShellChunk(chunk) => {
                    state.current_response.push_str(&chunk);
                    state.scroll_offset = 99999;
                }
                TuiEvent::ShellPid(pid) => {
                    state.shell.pid = Some(pid);
                }
                TuiEvent::ShellDone(res) => {
                    state.shell.running = false;
                    state.shell.pid = None;
                    state.is_loading = false;
                    match res {
                        Ok(()) => {
                            let response = std::mem::take(&mut state.current_response);
                            state.messages.push(Message { role: "assistant".to_string(), content: response });
                            let s = SessionFile { model: Some(state.active_model.clone()), mode: Some(state.active_mode.label().to_string()), messages: state.messages.clone() };
                            let _ = session::save_session(&state.active_session, &s);
                            state.recalculate_tokens();
                            state.set_status("⎈ Comando completado.", 3);
                        }
                        Err(e) => {
                            state.current_response.clear();
                            state.set_status(&format!("⎈ Error: {}", e), 5);
                        }
                    }
                    state.scroll_offset = 99999;
                }
            }
        } else { break; }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    terminal.show_cursor()?;
    Ok(())
}


