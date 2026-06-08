use std::time::{Duration, Instant};

use crate::chat::CodeBlock;
use crate::fs::FileEntry;
use crate::modes::WorkMode;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SessionFile {
    pub model: Option<String>,
    pub messages: Vec<Message>,
}

pub enum TuiEvent {
    Key(crossterm::event::KeyEvent),
    Mouse(crossterm::event::MouseEvent),
    Resize(u16, u16),
    ChatChunk(String),
    ChatDone(Result<(), String>),
    BtwChunk(String),
    BtwDone(Result<(), String>),
    CompressDone(Result<String, String>),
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
    PaletteItem { name: "Compress Session", desc: "Summarize conversation to save tokens", action: PaletteAction::Compress },
    PaletteItem { name: "Clear Session", desc: "Delete all messages in current session", action: PaletteAction::ClearSession },
    PaletteItem { name: "Toggle Code Mode", desc: "Enable/disable code-only responses", action: PaletteAction::ToggleCode },
    PaletteItem { name: "Toggle Exec Mode", desc: "Enable/disable execution mode", action: PaletteAction::ToggleExec },
    PaletteItem { name: "Toggle File Tree", desc: "Show/hide file browser sidebar", action: PaletteAction::ToggleFileTree },
    PaletteItem { name: "Toggle YOLO Mode", desc: "Skip outside-workspace confirmation when saving", action: PaletteAction::ToggleYolo },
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
    ("ollama", "Ollama", "http://localhost:11434/v1", "llama3.2"),
];

pub struct AppState {
    pub workspace: String,
    pub active_model: String,
    pub available_models: Vec<String>,
    pub tokens_consumed: usize,
    pub messages: Vec<Message>,
    pub input: String,
    pub cursor_position: usize,
    pub scroll_offset: usize,
    pub show_model_popup: bool,
    pub selected_popup_index: usize,
    pub is_loading: bool,
    pub current_response: String,
    pub code_only: bool,
    pub execute_mode: bool,
    pub status_message: String,
    pub status_timer: Option<Instant>,
    // BTW parallel
    pub show_btw_popup: bool,
    pub btw_input: String,
    pub btw_cursor: usize,
    pub btw_response: String,
    pub btw_loading: bool,
    // Sessions
    pub active_session: String,
    pub session_list: Vec<String>,
    pub show_session_popup: bool,
    pub session_popup_index: usize,
    pub show_new_session_input: bool,
    pub new_session_name: String,
    // Model suggestion
    pub model_suggestion: String,
    pub suggested_model: String,
    // Command Palette
    pub show_palette: bool,
    pub palette_filter: String,
    pub palette_selected: usize,
    pub palette_filtered: Vec<usize>,
    // Provider Browser
    pub show_provider_browser: bool,
    pub browser_providers: Vec<ProviderEntry>,
    pub browser_selected: usize,
    // Provider Wizard
    pub show_wizard: bool,
    pub wizard_step: usize,
    pub wizard_type_idx: usize,
    pub wizard_name: String,
    pub wizard_api_base: String,
    pub wizard_api_key: String,
    pub wizard_models: String,
    pub wizard_input: String,
    // File Tree sidebar
    pub show_file_tree: bool,
    pub tree_focused: bool,
    pub file_tree_entries: Vec<FileEntry>,
    pub file_tree_selected: usize,
    pub file_tree_current_dir: String,
    // Save code blocks popup
    pub show_save_popup: bool,
    pub pending_blocks: Vec<CodeBlock>,
    pub save_selected: usize,
    // File preview popup
    pub show_file_preview: bool,
    pub preview_content: String,
    pub preview_path: String,
    // Esc guard
    pub confirm_exit: bool,
    // Help overlay
    pub show_help: bool,
    // YOLO mode — skip outside-workspace confirmation
    pub yolo_mode: bool,
    // Outside-workspace write pending confirmation
    pub pending_outside_write: Option<(String, String)>,
    // Input history (sent messages, up to 50)
    pub message_history: Vec<String>,
    pub history_index: Option<usize>,
    // Work modes
    pub active_mode: WorkMode,
    pub auto_detect: bool,
    pub mode_suggestion: Option<WorkMode>,
    pub show_mode_popup: bool,
    pub image_save_path: String,
    pub show_image_path_popup: bool,
    // DeepInfra API key for image generation
    pub deepinfra_api_key: String,
}

impl AppState {
    pub fn new(workspace: String, active_model: String, models: Vec<String>, active_session: String, sessions: Vec<String>) -> Self {
        let mut state = Self {
            file_tree_current_dir: workspace.clone(),
            workspace,
            active_model,
            available_models: models,
            tokens_consumed: 0,
            messages: Vec::new(),
            input: String::new(),
            cursor_position: 0,
            scroll_offset: 0,
            show_model_popup: false,
            selected_popup_index: 0,
            is_loading: false,
            current_response: String::new(),
            code_only: false,
            execute_mode: false,
            status_message: String::new(),
            status_timer: None,
            show_btw_popup: false,
            btw_input: String::new(),
            btw_cursor: 0,
            btw_response: String::new(),
            btw_loading: false,
            active_session,
            session_list: sessions,
            show_session_popup: false,
            session_popup_index: 0,
            show_new_session_input: false,
            new_session_name: String::new(),
            model_suggestion: String::new(),
            suggested_model: String::new(),
            show_palette: false,
            palette_filter: String::new(),
            palette_selected: 0,
            palette_filtered: (0..PALETTE_COMMANDS.len()).collect(),
            show_provider_browser: false,
            browser_providers: Vec::new(),
            browser_selected: 0,
            show_wizard: false,
            wizard_step: 0,
            wizard_type_idx: 0,
            wizard_name: String::new(),
            wizard_api_base: String::new(),
            wizard_api_key: String::new(),
            wizard_models: String::new(),
            wizard_input: String::new(),
            show_file_tree: false,
            tree_focused: false,
            file_tree_entries: Vec::new(),
            file_tree_selected: 0,
            show_save_popup: false,
            pending_blocks: Vec::new(),
            save_selected: 0,
            show_file_preview: false,
            preview_content: String::new(),
            preview_path: String::new(),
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
        };
        state.reload_session_from_disk();
        state
    }

    pub fn update_palette_filter(&mut self) {
        let lower = self.palette_filter.to_lowercase();
        self.palette_filtered = PALETTE_COMMANDS.iter()
            .enumerate()
            .filter(|(_, item)| {
                lower.is_empty() || item.name.to_lowercase().contains(&lower) || item.desc.to_lowercase().contains(&lower)
            })
            .map(|(i, _)| i)
            .collect();
        if self.palette_selected >= self.palette_filtered.len() {
            self.palette_selected = self.palette_filtered.len().saturating_sub(1);
        }
    }

    pub fn reload_session_from_disk(&mut self) {
        use crate::session;
        let session = session::load_session(&self.active_session);
        if let Some(ref m) = session.model {
            if m != "[auto]" {
                self.active_model = m.clone();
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

    pub fn btw_insert_char(&mut self, c: char) {
        let mut chars: Vec<char> = self.btw_input.chars().collect();
        if self.btw_cursor <= chars.len() {
            chars.insert(self.btw_cursor, c);
            self.btw_input = chars.into_iter().collect();
            self.btw_cursor += 1;
        }
    }

    pub fn btw_remove_char_left(&mut self) {
        if self.btw_cursor > 0 {
            let mut chars: Vec<char> = self.btw_input.chars().collect();
            chars.remove(self.btw_cursor - 1);
            self.btw_input = chars.into_iter().collect();
            self.btw_cursor -= 1;
        }
    }

    pub fn open_palette(&mut self) {
        self.show_palette = true;
        self.palette_filter.clear();
        self.palette_selected = 0;
        self.update_palette_filter();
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

    pub fn reload_file_tree(&mut self) {
        self.file_tree_current_dir = self.workspace.clone();
        match crate::fs::list_directory(&self.file_tree_current_dir) {
            Ok(entries) => self.file_tree_entries = entries,
            Err(e) => self.set_status(&e, 3),
        }
        self.file_tree_selected = 0;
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

    pub fn reload_file_tree_from_current(&mut self) {
        match crate::fs::list_directory(&self.file_tree_current_dir) {
            Ok(entries) => self.file_tree_entries = entries,
            Err(e) => self.set_status(&e, 3),
        }
        if self.file_tree_selected >= self.file_tree_entries.len() {
            self.file_tree_selected = self.file_tree_entries.len().saturating_sub(1);
        }
    }
}

pub fn is_outside_workspace(path: &str, workspace: &str) -> bool {
    !path.starts_with(workspace)
}

pub fn resolve_save_path(workspace: &str, filename: &str) -> String {
    if filename.starts_with('/') {
        filename.to_string()
    } else if filename.contains('/') && !filename.starts_with('.') {
        format!("{}/{}", workspace, filename)
    } else {
        format!("{}/{}", workspace, filename)
    }
}
