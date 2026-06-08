use ratatui::style::Color;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WorkMode {
    Text,
    Code,
    Web,
    Research,
    Image,
}

pub const ALL_MODES: [WorkMode; 5] = [
    WorkMode::Text,
    WorkMode::Code,
    WorkMode::Web,
    WorkMode::Research,
    WorkMode::Image,
];

impl WorkMode {
    pub fn next(self) -> WorkMode {
        match self {
            WorkMode::Text => WorkMode::Code,
            WorkMode::Code => WorkMode::Web,
            WorkMode::Web => WorkMode::Research,
            WorkMode::Research => WorkMode::Image,
            WorkMode::Image => WorkMode::Text,
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            WorkMode::Text => "✍️",
            WorkMode::Code => "💻",
            WorkMode::Web => "🌐",
            WorkMode::Research => "🔍",
            WorkMode::Image => "🎨",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            WorkMode::Text => "Text",
            WorkMode::Code => "Code",
            WorkMode::Web => "Web",
            WorkMode::Research => "Research",
            WorkMode::Image => "Image",
        }
    }

    pub fn color(self) -> Color {
        match self {
            WorkMode::Text => Color::White,
            WorkMode::Code => Color::Green,
            WorkMode::Web => Color::Cyan,
            WorkMode::Research => Color::Yellow,
            WorkMode::Image => Color::Magenta,
        }
    }

    pub fn system_prompt(self) -> &'static str {
        match self {
            WorkMode::Text => "Eres un asistente conversacional útil. Responde en el idioma del usuario de forma clara y directa.",
            WorkMode::Code => "Eres un asistente de código experto. Prefiere soluciones simples y bien escritas. Usa safe_edit_tool cuando el usuario pida modificar archivos existentes. Genera código completo y funcional.",
            WorkMode::Web => "Eres un diseñador web experto. Genera HTML/CSS/JS completos y funcionales. Las páginas deben verse modernas y profesionales.",
            WorkMode::Research => "Eres un investigador asistente. Para información actualizada usa web_search. Responde con datos precisos y citando fuentes cuando sea posible.",
            WorkMode::Image => "",
        }
    }
}

pub fn detect_intent(prompt: &str) -> Option<WorkMode> {
    let lower = prompt.to_lowercase();

    if lower.contains("dibuja") || lower.contains("genera una imagen")
        || (lower.contains("crea un") && (lower.contains("logo") || lower.contains("ilustracion") || lower.contains("imagen")))
        || lower.contains("imagen de") || lower.contains("haz un dibujo")
        || lower.contains("generate an image") || lower.contains("draw")
    {
        return Some(WorkMode::Image);
    }

    if lower.contains("crea una pagina") || lower.contains("pagina web")
        || lower.contains("sitio web") || lower.contains("pagina html")
        || lower.contains("landing page") || lower.contains("create a website")
        || (lower.contains("diseña") && (lower.contains("sitio") || lower.contains("pagina") || lower.contains("web")))
    {
        return Some(WorkMode::Web);
    }

    if lower.contains("implementa") || (lower.contains("funcion") && lower.contains("escribe"))
        || lower.contains("algoritmo") || lower.contains("codigo") || lower.contains("codigo")
        || lower.contains("refactoriza") || lower.contains("debug")
        || lower.contains("escribe un") && (lower.contains("script") || lower.contains("programa") || lower.contains("clase"))
        || lower.contains("write a function") || lower.contains("implement")
    {
        return Some(WorkMode::Code);
    }

    if lower.contains("busca") || lower.contains("investiga")
        || lower.contains("que es") || lower.contains("como funciona")
        || lower.contains("que significa") || lower.contains("quien es")
        || lower.contains("search for") || lower.contains("what is")
        || lower.contains("research")
    {
        return Some(WorkMode::Research);
    }

    None
}
