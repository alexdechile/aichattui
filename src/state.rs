use std::time::{Duration, Instant};

use crate::chat::CodeBlock;
use crate::fs::FileEntry;
use crate::modes::WorkMode;
use similar::ChangeTag;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SessionFile {
    pub model: Option<String>,
    pub mode: Option<String>,
    pub messages: Vec<Message>,
}

pub enum TuiEvent {
    Key(crossterm::event::KeyEvent),
    Mouse(crossterm::event::MouseEvent),
    #[allow(dead_code)]
    Resize(u16, u16),
    ChatChunk(String),
    ChatDone(Result<(), String>),
    BtwChunk(String),
    BtwDone(Result<(), String>),
    CompressDone(Result<String, String>),
    ModelsUpdated(Vec<String>),
    RagProgress(String),
    RagDone(Result<usize, String>),
    ShellChunk(String),
    ShellPid(u32),
    ShellDone(Result<(), String>),
    Tick,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppAction {
    SelectModel,
    Compress,
    Btw,
    CodeMode,
    ExecMode,
    ClearSession,
    SelectSession,
    SuggestModel,
    YoloMode,
    Exit,
}

pub struct ToolbarButton {
    pub id: AppAction,
    pub label: String,
    pub x: u16,
    pub width: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteAction {
    SwitchModel,
    SwitchSession,
    AddProvider,
    ViewProviders,
    Compress,
    ClearSession,
    ToggleCode,
    ToggleExec,
    ToggleFileTree,
    ToggleYolo,
    SyncOllama,
    StartWebPreview,
    StopWebPreview,
    ToggleRag,
    ReindexRag,
    Help,
    Exit,
}

#[derive(Debug, Clone)]
pub struct PaletteItem {
    pub name: &'static str,
    pub desc: &'static str,
    pub action: PaletteAction,
}

pub static PALETTE_COMMANDS: &[PaletteItem] = &[
    PaletteItem { name: "Switch Model", desc: "Change active AI model", action: PaletteAction::SwitchModel },
    PaletteItem { name: "Switch Session", desc: "Change or create a session", action: PaletteAction::SwitchSession },
    PaletteItem { name: "Add Provider...", desc: "Configure a new AI provider", action: PaletteAction::AddProvider },
    PaletteItem { name: "View Providers", desc: "Browse providers and their models", action: PaletteAction::ViewProviders },
    PaletteItem { name: "Sync Ollama Models", desc: "Update config.yaml with all installed Ollama models", action: PaletteAction::SyncOllama },
    PaletteItem { name: "Compress Session", desc: "Summarize conversation to save tokens", action: PaletteAction::Compress },
    PaletteItem { name: "Clear Session", desc: "Delete all messages in current session", action: PaletteAction::ClearSession },
    PaletteItem { name: "Toggle Code Mode", desc: "Enable/disable code-only responses", action: PaletteAction::ToggleCode },
    PaletteItem { name: "Toggle Exec Mode", desc: "Enable/disable execution mode", action: PaletteAction::ToggleExec },
    PaletteItem { name: "Toggle File Tree", desc: "Show/hide file browser sidebar", action: PaletteAction::ToggleFileTree },
    PaletteItem { name: "Toggle YOLO Mode", desc: "Skip outside-workspace confirmation when saving", action: PaletteAction::ToggleYolo },
    PaletteItem { name: "Toggle RAG", desc: "Enable/disable semantic context retrieval", action: PaletteAction::ToggleRag },
    PaletteItem { name: "Re-index RAG", desc: "Re-scan and embed all workspace files", action: PaletteAction::ReindexRag },
    PaletteItem { name: "Start Web Preview", desc: "Start a local web server (Python)", action: PaletteAction::StartWebPreview },
    PaletteItem { name: "Stop Web Preview", desc: "Kill the local web server", action: PaletteAction::StopWebPreview },
    PaletteItem { name: "Help", desc: "Open help overlay", action: PaletteAction::Help },
    PaletteItem { name: "Exit", desc: "Close the TUI", action: PaletteAction::Exit },
];

#[derive(Debug, Clone)]
pub struct ProviderEntry {
    pub type_name: String,
    pub name: String,
    pub api_base: String,
    pub models: Vec<String>,
}

pub static WIZARD_TYPES: &[(&str, &str, &str, &str)] = &[
    ("openai", "OpenAI", "https://api.openai.com/v1", "gpt-4o,gpt-4o-mini"),
    ("anthropic", "Anthropic", "https://api.anthropic.com/v1", "claude-sonnet-4-20250514,claude-haiku-3-5-20250219"),
    ("google", "Google Gemini", "https://generativelanguage.googleapis.com/v1beta/openai/", "gemini-2.0-flash,gemini-2.5-flash-preview-04-17"),
    ("openrouter", "OpenRouter", "https://openrouter.ai/api/v1", "openrouter/auto"),
    ("openai-compatible", "OpenAI-compatible", "https://", "<model-name>"),
    ("openai-compatible", "Hugging Face", "https://router.huggingface.co/v1", "meta-llama/Llama-3.1-8B-Instruct,microsoft/Phi-3.5-mini-instruct,Qwen/Qwen2.5-7B-Instruct"),
    ("ollama", "Ollama", "http://localhost:11434/v1", "llama3.2"),
];

// ── Sub-structs ──

#[derive(Debug, Clone)]
pub struct InterviewOption {
    pub label: String,
    pub description: String,
    pub recommended: bool,
}

#[derive(Debug, Clone)]
pub struct InterviewQuestion {
    pub text: String,
    pub options: Vec<InterviewOption>,
}

pub struct InterviewState {
    pub show: bool,
    pub step: usize,
    pub answers: Vec<String>,
    pub questions: Vec<InterviewQuestion>,
    pub selected_option: usize,
    pub original_query: String,
    pub context: String,
    pub context_cache_ts: Option<Instant>,
}

impl InterviewState {
    pub fn reset(&mut self) {
        self.show = false;
        self.step = 0;
        self.answers.clear();
        self.questions.clear();
        self.selected_option = 0;
        self.original_query.clear();
    }

    pub fn is_context_fresh(&self) -> bool {
        self.context_cache_ts.map_or(false, |ts| ts.elapsed() < Duration::from_secs(60))
    }
}

pub struct DiffState {
    pub show: bool,
    pub path: String,
    pub new_content: String,
    pub changes: Vec<(ChangeTag, String)>,
}

pub struct BtwState {
    pub show: bool,
    pub input: String,
    pub cursor: usize,
    pub response: String,
    pub loading: bool,
}

impl BtwState {
    pub fn insert_char(&mut self, c: char) {
        let mut chars: Vec<char> = self.input.chars().collect();
        if self.cursor <= chars.len() {
            chars.insert(self.cursor, c);
            self.input = chars.into_iter().collect();
            self.cursor += 1;
        }
    }

    pub fn remove_char_left(&mut self) {
        if self.cursor > 0 {
            let mut chars: Vec<char> = self.input.chars().collect();
            chars.remove(self.cursor - 1);
            self.input = chars.into_iter().collect();
            self.cursor -= 1;
        }
    }
}

pub struct WizardState {
    pub show: bool,
    pub step: usize,
    pub type_idx: usize,
    pub name: String,
    pub api_base: String,
    pub api_key: String,
    pub models: String,
    pub input: String,
}

pub struct SessionPopupState {
    pub show: bool,
    pub show_new_input: bool,
    pub new_name: String,
    pub show_mode_select: bool,
    pub selected_mode: usize,
}

pub struct FileTreeState {
    pub show: bool,
    pub focused: bool,
    pub entries: Vec<FileEntry>,
    pub selected: usize,
    pub current_dir: String,
}

impl FileTreeState {
    pub fn reload(&mut self, workspace: &str) {
        self.current_dir = workspace.to_string();
        match crate::fs::list_directory(&self.current_dir) {
            Ok(entries) => self.entries = entries,
            Err(_) => {}
        }
        self.selected = 0;
    }

}

pub struct SaveState {
    pub show_popup: bool,
    pub blocks: Vec<CodeBlock>,
    pub selected: usize,
}

pub struct PreviewState {
    pub show: bool,
    pub content: String,
    pub path: String,
}

pub struct PaletteState {
    pub show: bool,
    pub filter: String,
    pub selected: usize,
    pub filtered: Vec<usize>,
}

impl PaletteState {
    pub fn update_filter(&mut self) {
        let lower = self.filter.to_lowercase();
        self.filtered = PALETTE_COMMANDS.iter()
            .enumerate()
            .filter(|(_, item)| {
                lower.is_empty() || item.name.to_lowercase().contains(&lower) || item.desc.to_lowercase().contains(&lower)
            })
            .map(|(i, _)| i)
            .collect();
        if self.selected >= self.filtered.len() {
            self.selected = self.filtered.len().saturating_sub(1);
        }
    }
}

pub struct BrowserState {
    pub show: bool,
    pub entries: Vec<ProviderEntry>,
    pub selected: usize,
}

pub struct SuggestionState {
    pub display: String,
    pub model: String,
}

pub struct RagState {
    pub enabled: bool,
    pub model: String,
    pub ollama_base: String,
    pub chunk_count: usize,
    pub indexing: bool,
    pub status: String,
}

pub struct SudoState {
    pub show: bool,
    pub command: String,
    pub password: String,
    pub cursor: usize,
}

pub struct ShellState {
    pub running: bool,
    pub pid: Option<u32>,
}

pub struct FindState {
    pub show: bool,
    pub query: String,
    pub cursor: usize,
    pub matches: Vec<(usize, usize, usize)>,
    pub current_match: usize,
}

// ── AppState ──

pub struct AppState {
    pub workspace: String,
    pub active_model: String,
    pub available_models: Vec<String>,
    pub tokens_consumed: usize,
    pub messages: Vec<Message>,
    pub input: String,
    pub cursor_position: usize,
    pub scroll_offset: usize,
    pub is_loading: bool,
    pub current_response: String,
    pub code_only: bool,
    pub execute_mode: bool,
    pub status_message: String,
    pub status_timer: Option<Instant>,
    pub selected_popup_index: usize,
    pub show_model_popup: bool,
    pub confirm_exit: bool,
    pub show_help: bool,
    pub yolo_mode: bool,
    pub pending_outside_write: Option<(String, String)>,
    pub message_history: Vec<String>,
    pub history_index: Option<usize>,
    pub active_mode: WorkMode,
    pub auto_detect: bool,
    pub mode_suggestion: Option<WorkMode>,
    pub show_mode_popup: bool,
    pub image_save_path: String,
    pub show_image_path_popup: bool,
    pub deepinfra_api_key: String,
    pub preview_server_pid: Option<u32>,
    pub preview_url: String,
    pub active_session: String,
    pub session_list: Vec<(String, Option<String>)>,
    pub editing_message_idx: Option<usize>,
    pub last_query: String,

    pub rag: RagState,
    pub shell: ShellState,
    pub sudo: SudoState,

    // Grouped sub-states
    pub interview: InterviewState,
    pub diff: DiffState,
    pub btw: BtwState,
    pub wizard: WizardState,
    pub session: SessionPopupState,
    pub tree: FileTreeState,
    pub save: SaveState,
    pub preview: PreviewState,
    pub palette: PaletteState,
    pub providers: BrowserState,
    pub suggestion: SuggestionState,
    pub find: FindState,
}

impl AppState {
    pub fn new(workspace: String, active_model: String, models: Vec<String>, active_session: String, sessions: Vec<(String, Option<String>)>) -> Self {
        let mut state = Self {
            workspace,
            active_model,
            available_models: models,
            tokens_consumed: 0,
            messages: Vec::new(),
            input: String::new(),
            cursor_position: 0,
            scroll_offset: 0,
            is_loading: false,
            current_response: String::new(),
            code_only: false,
            execute_mode: false,
            status_message: String::new(),
            status_timer: None,
            selected_popup_index: 0,
            show_model_popup: false,
            confirm_exit: false,
            show_help: false,
            yolo_mode: false,
            pending_outside_write: None,
            message_history: Vec::new(),
            history_index: None,
            active_mode: WorkMode::Text,
            auto_detect: true,
            mode_suggestion: None,
            show_mode_popup: false,
            image_save_path: String::new(),
            show_image_path_popup: false,
            deepinfra_api_key: String::new(),
            preview_server_pid: None,
            preview_url: String::new(),
            active_session,
            session_list: sessions,
            editing_message_idx: None,
            last_query: String::new(),

            interview: InterviewState {
                show: false,
                step: 0,
                answers: Vec::new(),
                questions: Vec::new(),
                selected_option: 0,
                original_query: String::new(),
                context: String::new(),
                context_cache_ts: None,
            },
            diff: DiffState {
                show: false,
                path: String::new(),
                new_content: String::new(),
                changes: Vec::new(),
            },
            btw: BtwState {
                show: false,
                input: String::new(),
                cursor: 0,
                response: String::new(),
                loading: false,
            },
            wizard: WizardState {
                show: false,
                step: 0,
                type_idx: 0,
                name: String::new(),
                api_base: String::new(),
                api_key: String::new(),
                models: String::new(),
                input: String::new(),
            },
            session: SessionPopupState {
                show: false,
                show_new_input: false,
                new_name: String::new(),
                show_mode_select: false,
                selected_mode: 0,
            },
            tree: FileTreeState {
                show: false,
                focused: false,
                entries: Vec::new(),
                selected: 0,
                current_dir: String::new(),
            },
            save: SaveState {
                show_popup: false,
                blocks: Vec::new(),
                selected: 0,
            },
            preview: PreviewState {
                show: false,
                content: String::new(),
                path: String::new(),
            },
            palette: PaletteState {
                show: false,
                filter: String::new(),
                selected: 0,
                filtered: (0..PALETTE_COMMANDS.len()).collect(),
            },
            providers: BrowserState {
                show: false,
                entries: Vec::new(),
                selected: 0,
            },
            rag: RagState {
                enabled: true,
                model: String::new(),
                ollama_base: "http://localhost:11434".to_string(),
                chunk_count: 0,
                indexing: false,
                status: String::new(),
            },
            shell: ShellState {
                running: false,
                pid: None,
            },
            sudo: SudoState {
                show: false,
                command: String::new(),
                password: String::new(),
                cursor: 0,
            },
            suggestion: SuggestionState {
                display: String::new(),
                model: String::new(),
            },
            find: FindState {
                show: false,
                query: String::new(),
                cursor: 0,
                matches: Vec::new(),
                current_match: 0,
            },
        };
        state.reload_session_from_disk();
        state
    }

    pub fn reload_session_from_disk(&mut self) {
        use crate::session;
        let session = session::load_session(&self.active_session);
        if let Some(ref m) = session.model {
            if m != "[auto]" {
                self.active_model = m.clone();
            }
        }
        if let Some(ref m) = session.mode {
            if let Some(mode) = crate::modes::WorkMode::from_label(m) {
                self.active_mode = mode;
            }
        }
        self.messages = session.messages;
        self.recalculate_tokens();
    }

    pub fn recalculate_tokens(&mut self) {
        let mut total_chars = 0;
        for msg in &self.messages {
            total_chars += msg.content.len();
        }
        self.tokens_consumed = (total_chars as f64 / 3.5).round() as usize;
    }

    pub fn insert_char(&mut self, c: char) {
        let mut chars: Vec<char> = self.input.chars().collect();
        if self.cursor_position <= chars.len() {
            chars.insert(self.cursor_position, c);
            self.input = chars.into_iter().collect();
            self.cursor_position += 1;
        }
    }

    pub fn remove_char_left(&mut self) {
        if self.cursor_position > 0 {
            let mut chars: Vec<char> = self.input.chars().collect();
            chars.remove(self.cursor_position - 1);
            self.input = chars.into_iter().collect();
            self.cursor_position -= 1;
        }
    }

    pub fn remove_char_right(&mut self) {
        let chars: Vec<char> = self.input.chars().collect();
        if self.cursor_position < chars.len() {
            let mut chars = chars;
            chars.remove(self.cursor_position);
            self.input = chars.into_iter().collect();
        }
    }

    pub fn open_palette(&mut self) {
        self.palette.show = true;
        self.palette.filter.clear();
        self.palette.selected = 0;
        self.palette.update_filter();
    }

    pub fn set_status(&mut self, msg: &str, duration_secs: u64) {
        self.status_message = msg.to_string();
        self.status_timer = Some(Instant::now() + Duration::from_secs(duration_secs));
    }

    pub fn check_status_timer(&mut self) {
        if let Some(timer) = self.status_timer {
            if Instant::now() > timer {
                self.status_message.clear();
                self.status_timer = None;
            }
        }
    }

    pub fn switch_mode(&mut self, mode: WorkMode) {
        self.active_mode = mode;
        let icon = mode.icon();
        let label = mode.label();
        self.set_status(&format!("{} Modo: {}", icon, label), 3);
    }

    pub fn push_history(&mut self, msg: String) {
        if msg.is_empty() { return; }
        if self.message_history.last().map_or(false, |last| *last == msg) { return; }
        self.message_history.push(msg);
        if self.message_history.len() > 50 { self.message_history.remove(0); }
        self.history_index = None;
    }

    pub fn gather_md_context(&mut self) {
        if self.interview.is_context_fresh() {
            return;
        }
        self.interview.context.clear();
        let mut context = String::new();
        if let Ok(entries) = crate::fs::list_directory(&self.workspace) {
            let mut md_files: Vec<String> = entries.iter()
                .filter(|e| !e.is_dir && e.name.to_lowercase().ends_with(".md"))
                .map(|e| e.path.clone())
                .collect();

            md_files.sort_by(|a, b| {
                let a_name = a.to_lowercase();
                let b_name = b.to_lowercase();
                let p = |s: &str| s.contains("readme") || s.contains("gemini") || s.contains("architecture") || s.contains("handover");
                let pa = p(&a_name);
                let pb = p(&b_name);
                if pa && !pb { std::cmp::Ordering::Less }
                else if !pa && pb { std::cmp::Ordering::Greater }
                else { a_name.cmp(&b_name) }
            });

            for path in md_files.into_iter().take(5) {
                if let Ok(content) = crate::fs::read_file(&path) {
                    let filename = std::path::Path::new(&path).file_name().unwrap_or_default().to_string_lossy();
                    context.push_str(&format!("\n--- Archivo: {} ---\n{}\n", filename, content));
                }
            }
        }
        self.interview.context = context;
        self.interview.context_cache_ts = Some(Instant::now());
    }

    pub fn stop_preview_server(&mut self) {
        if let Some(pid) = self.preview_server_pid.take() {
            let _ = std::process::Command::new("kill").arg(pid.to_string()).spawn();
            self.set_status("Servidor de preview detenido.", 3);
        }
        self.preview_url.clear();
    }
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::WorkMode;

    fn test_state() -> AppState {
        AppState::new(
            "/tmp/test".to_string(),
            "gpt-4o".to_string(),
            vec!["gpt-4o".to_string(), "claude".to_string()],
            "default".to_string(),
            vec![("default".to_string(), None), ("work".to_string(), None)],
        )
    }

    #[test]
    fn test_insert_char() {
        let mut s = test_state();
        s.insert_char('a');
        s.insert_char('b');
        assert_eq!(s.input, "ab");
        assert_eq!(s.cursor_position, 2);
    }

    #[test]
    fn test_insert_char_mid() {
        let mut s = test_state();
        s.input = "ac".to_string();
        s.cursor_position = 1;
        s.insert_char('b');
        assert_eq!(s.input, "abc");
        assert_eq!(s.cursor_position, 2);
    }

    #[test]
    fn test_remove_char_left() {
        let mut s = test_state();
        s.input = "abc".to_string();
        s.cursor_position = 3;
        s.remove_char_left();
        assert_eq!(s.input, "ab");
        assert_eq!(s.cursor_position, 2);
    }

    #[test]
    fn test_remove_char_left_at_start() {
        let mut s = test_state();
        s.input = "abc".to_string();
        s.cursor_position = 0;
        s.remove_char_left();
        assert_eq!(s.input, "abc");
    }

    #[test]
    fn test_remove_char_right() {
        let mut s = test_state();
        s.input = "abc".to_string();
        s.cursor_position = 1;
        s.remove_char_right();
        assert_eq!(s.input, "ac");
    }

    #[test]
    fn test_push_history() {
        let mut s = test_state();
        s.push_history("msg1".to_string());
        s.push_history("msg2".to_string());
        assert_eq!(s.message_history.len(), 2);
        assert_eq!(s.message_history[0], "msg1");
        assert_eq!(s.history_index, None);
    }

    #[test]
    fn test_push_history_dedup() {
        let mut s = test_state();
        s.push_history("same".to_string());
        s.push_history("same".to_string());
        assert_eq!(s.message_history.len(), 1);
    }

    #[test]
    fn test_push_history_empty() {
        let mut s = test_state();
        s.push_history("".to_string());
        assert!(s.message_history.is_empty());
    }

    #[test]
    fn test_recalculate_tokens() {
        let mut s = test_state();
        s.messages.push(Message { role: "user".to_string(), content: "hello".to_string() });
        s.recalculate_tokens();
        // 5 chars / 3.5 ≈ 1.43 → round → 1
        assert_eq!(s.tokens_consumed, 1);
    }

    #[test]
    fn test_recalculate_tokens_empty() {
        let mut s = test_state();
        s.recalculate_tokens();
        assert_eq!(s.tokens_consumed, 0);
    }

    #[test]
    fn test_open_palette() {
        let mut s = test_state();
        s.open_palette();
        assert!(s.palette.show);
        assert!(s.palette.filter.is_empty());
        assert_eq!(s.palette.selected, 0);
        assert!(!s.palette.filtered.is_empty());
    }

    #[test]
    fn test_switch_mode() {
        let mut s = test_state();
        s.switch_mode(WorkMode::Code);
        assert_eq!(s.active_mode, WorkMode::Code);
    }

    #[test]
    fn test_set_status_and_check() {
        let mut s = test_state();
        s.set_status("hello", 60);
        assert_eq!(s.status_message, "hello");
        assert!(s.status_timer.is_some());
        // timer not elapsed
        s.check_status_timer();
        assert_eq!(s.status_message, "hello");
    }

    #[test]
    fn test_interview_reset() {
        let mut iv = InterviewState {
            show: true, step: 5,
            answers: vec!["a".to_string()],
            questions: vec![InterviewQuestion { text: "q".to_string(), options: vec![] }],
            selected_option: 2,
            original_query: "test".to_string(),
            context: "ctx".to_string(),
            context_cache_ts: None,
        };
        iv.reset();
        assert!(!iv.show);
        assert_eq!(iv.step, 0);
        assert!(iv.answers.is_empty());
        assert_eq!(iv.selected_option, 0);
    }

    #[test]
    fn test_interview_is_context_fresh() {
        let mut iv = InterviewState {
            show: false, step: 0,
            answers: vec![], questions: vec![],
            selected_option: 0,
            original_query: String::new(),
            context: String::new(),
            context_cache_ts: None,
        };
        assert!(!iv.is_context_fresh());
        iv.context_cache_ts = Some(Instant::now());
        assert!(iv.is_context_fresh());
    }

    #[test]
    fn test_btw_insert_char() {
        let mut b = BtwState {
            show: false, input: String::new(), cursor: 0,
            response: String::new(), loading: false,
        };
        b.insert_char('x');
        assert_eq!(b.input, "x");
        assert_eq!(b.cursor, 1);
    }

    #[test]
    fn test_btw_remove_char_left() {
        let mut b = BtwState {
            show: false, input: "ab".to_string(), cursor: 2,
            response: String::new(), loading: false,
        };
        b.remove_char_left();
        assert_eq!(b.input, "a");
        assert_eq!(b.cursor, 1);
    }

    #[test]
    fn test_palette_update_filter_all() {
        let mut p = PaletteState {
            show: false, filter: String::new(),
            selected: 0, filtered: Vec::new(),
        };
        p.update_filter();
        assert_eq!(p.filtered.len(), PALETTE_COMMANDS.len());
    }

    #[test]
    fn test_palette_update_filter_partial() {
        let mut p = PaletteState {
            show: false, filter: "model".to_string(),
            selected: 0, filtered: Vec::new(),
        };
        p.update_filter();
        assert!(p.filtered.len() < PALETTE_COMMANDS.len());
        assert!(p.filtered.len() >= 2); // Switch Model + Switch Session
    }

    #[test]
    fn test_file_tree_reload() {
        let mut ft = FileTreeState {
            show: false, focused: false,
            entries: Vec::new(), selected: 0,
            current_dir: String::new(),
        };
        ft.reload("/tmp");
        assert_eq!(ft.current_dir, "/tmp");
        assert_eq!(ft.selected, 0);
    }

    #[test]
    fn test_stop_preview_server_none() {
        let mut s = test_state();
        s.stop_preview_server();
        assert!(s.preview_url.is_empty());
    }
}
