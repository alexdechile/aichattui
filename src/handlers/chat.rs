use std::process::Stdio;

use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::mpsc;

use crate::chat;
use crate::state::{AppState, Message, TuiEvent};

pub async fn stream_aichat(
    query: &str,
    model: &str,
    session_name: &str,
    code_only: bool,
    execute_mode: bool,
    system_prompt: &str,
    tx: &mpsc::UnboundedSender<TuiEvent>,
    make_chunk: fn(String) -> TuiEvent,
    make_done: fn(Result<(), String>) -> TuiEvent,
) {
    let args = chat::build_aichat_args(query, model, session_name, code_only, execute_mode, system_prompt);
    match Command::new("aichat").args(&args).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
        Ok(mut child) => {
            if let Some(mut r) = child.stdout.take() {
                let mut buf = [0u8; 1024];
                let mut dec = chat::Utf8StreamDecoder::new();
                loop {
                    match r.read(&mut buf).await {
                        Ok(0) => break,
                        Ok(n) => {
                            let t = dec.decode(&buf[..n]);
                            if !t.is_empty() { let _ = tx.send(make_chunk(t)); }
                        }
                        Err(_) => break,
                    }
                }
                let rest = dec.flush();
                if !rest.is_empty() { let _ = tx.send(make_chunk(rest)); }
            }
            let result = match child.wait().await {
                Ok(s) if s.success() => Ok(()),
                Ok(s) => Err(format!("exit: {:?}", s.code())),
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(make_done(result));
        }
        Err(e) => {
            let _ = tx.send(make_done(Err(e.to_string())));
        }
    }
}

pub fn send_enriched_prompt(state: &mut AppState, tx: &mpsc::UnboundedSender<TuiEvent>, original_query: String, answers: Vec<String>) {
    let md_context = state.interview.context.clone();
    let questions = state.interview.questions.clone();
    let has_rag = state.rag.enabled && state.rag.chunk_count > 0;
    let rag_model = state.rag.model.clone();
    let rag_ollama_base = state.rag.ollama_base.clone();
    let raw_query = original_query.clone();

    state.messages.push(Message { role: "user".to_string(), content: raw_query.clone() });
    state.input.clear();
    state.cursor_position = 0;
    state.is_loading = true;
    state.current_response.clear();
    state.suggestion.display.clear();
    state.recalculate_tokens();

    let tx_c = tx.clone();
    let model = state.active_model.clone();
    let sname = state.active_session.clone();
    let code = state.code_only;
    let exec = state.execute_mode;
    let system_prompt = state.active_mode.system_prompt().to_string();

    tokio::spawn(async move {
        let mut final_prompt = String::new();

        // 1. MD context (existing behavior)
        if !md_context.is_empty() {
            final_prompt.push_str("### CONTEXTO DEL PROYECTO (Archivos .md detectados) ###\n");
            final_prompt.push_str(&md_context);
            final_prompt.push_str("\n#####################################################\n\n");
        }

        // 2. RAG context
        if has_rag {
            match crate::rag::search(&raw_query, &rag_model, &rag_ollama_base, 5).await {
                Ok(results) if !results.is_empty() => {
                    final_prompt.push_str("### CONTEXTO RECUPERADO (RAG) ###\n");
                    for r in &results {
                        let rel = r.similarity;
                        final_prompt.push_str(&format!(
                            "--- {} (relevancia: {:.2}) ---\n{}\n\n",
                            r.file_path, rel, r.content
                        ));
                    }
                    final_prompt.push_str("################################\n\n");
                }
                _ => {}
            }
        }

        // 3. Interview answers
        if !answers.is_empty() {
            final_prompt.push_str("### DETALLES DE CLARIFICACIÓN ###\n");
            for (i, ans) in answers.iter().enumerate() {
                let q = &questions[i];
                final_prompt.push_str(&format!("P: {}\nR: {}\n", q.text, ans));
            }
            final_prompt.push_str("#################################\n\n");
        }

        // 4. Original query
        final_prompt.push_str(&raw_query);

        stream_aichat(&final_prompt, &model, &sname, code, exec, &system_prompt, &tx_c, TuiEvent::ChatChunk, TuiEvent::ChatDone).await;
    });
}

pub async fn run_shell_command(
    command: &str,
    workspace: &str,
    tx: &mpsc::UnboundedSender<TuiEvent>,
) {
    let mut child = match Command::new("bash")
        .arg("-c")
        .arg(command)
        .current_dir(workspace)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(TuiEvent::ShellDone(Err(e.to_string())));
            return;
        }
    };

    let pid = child.id().unwrap_or(0);
    let _ = tx.send(TuiEvent::ShellPid(pid));

    let mut buf = [0u8; 4096];

    // Read stdout
    if let Some(mut r) = child.stdout.take() {
        loop {
            match r.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => {
                    let s = String::from_utf8_lossy(&buf[..n]).to_string();
                    let _ = tx.send(TuiEvent::ShellChunk(s));
                }
                Err(_) => break,
            }
        }
    }

    // Read stderr
    if let Some(mut r) = child.stderr.take() {
        loop {
            match r.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => {
                    let s = String::from_utf8_lossy(&buf[..n]).to_string();
                    let _ = tx.send(TuiEvent::ShellChunk(s));
                }
                Err(_) => break,
            }
        }
    }

    let status = child.wait().await;
    match status {
        Ok(s) => {
            if let Some(code) = s.code() {
                if code != 0 {
                    let _ = tx.send(TuiEvent::ShellChunk(format!("\n⎈ Exit: {}", code)));
                }
            }
            let _ = tx.send(TuiEvent::ShellDone(Ok(())));
        }
        Err(e) => {
            let _ = tx.send(TuiEvent::ShellDone(Err(e.to_string())));
        }
    }
}

pub async fn run_shell_command_with_sudo(
    command: &str,
    password: &str,
    workspace: &str,
    tx: &mpsc::UnboundedSender<TuiEvent>,
) {
    // Extract the actual command after "sudo "
    let actual_cmd = command.strip_prefix("sudo ").unwrap_or(command);
    let full_cmd = format!("sudo -S {}", actual_cmd);

    let mut child = match Command::new("bash")
        .arg("-c")
        .arg(&full_cmd)
        .current_dir(workspace)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(TuiEvent::ShellDone(Err(e.to_string())));
            return;
        }
    };

    // Write password to stdin and close
    if let Some(mut stdin) = child.stdin.take() {
        use tokio::io::AsyncWriteExt;
        let _ = stdin.write_all(format!("{}\n", password).as_bytes()).await;
        let _ = stdin.shutdown().await;
    }

    let pid = child.id().unwrap_or(0);
    let _ = tx.send(TuiEvent::ShellPid(pid));

    let mut buf = [0u8; 4096];

    if let Some(mut r) = child.stdout.take() {
        loop {
            match r.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => {
                    let s = String::from_utf8_lossy(&buf[..n]).to_string();
                    let _ = tx.send(TuiEvent::ShellChunk(s));
                }
                Err(_) => break,
            }
        }
    }

    if let Some(mut r) = child.stderr.take() {
        loop {
            match r.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => {
                    let s = String::from_utf8_lossy(&buf[..n]).to_string();
                    let _ = tx.send(TuiEvent::ShellChunk(s));
                }
                Err(_) => break,
            }
        }
    }

    let status = child.wait().await;
    match status {
        Ok(s) => {
            if let Some(code) = s.code() {
                if code != 0 {
                    let _ = tx.send(TuiEvent::ShellChunk(format!("\n⎈ Exit: {}", code)));
                }
            }
            let _ = tx.send(TuiEvent::ShellDone(Ok(())));
        }
        Err(e) => {
            let _ = tx.send(TuiEvent::ShellDone(Err(e.to_string())));
        }
    }
}
