use ratatui::style::Color;

use crate::state::{InterviewOption, InterviewQuestion};

fn opt(label: &str, desc: &str, recommended: bool) -> InterviewOption {
    InterviewOption { label: label.to_string(), description: desc.to_string(), recommended }
}
fn q(text: &str, options: Vec<InterviewOption>) -> InterviewQuestion {
    InterviewQuestion { text: text.to_string(), options }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WorkMode {
    Text,
    Code,
    Web,
    Research,
    Image,
    Docker,
    Android,
    Linux,
    Shell,
}

pub const ALL_MODES: [WorkMode; 9] = [
    WorkMode::Text,
    WorkMode::Code,
    WorkMode::Web,
    WorkMode::Research,
    WorkMode::Image,
    WorkMode::Docker,
    WorkMode::Android,
    WorkMode::Linux,
    WorkMode::Shell,
];

impl WorkMode {
    pub fn next(self) -> WorkMode {
        match self {
            WorkMode::Text => WorkMode::Code,
            WorkMode::Code => WorkMode::Web,
            WorkMode::Web => WorkMode::Research,
            WorkMode::Research => WorkMode::Image,
            WorkMode::Image => WorkMode::Docker,
            WorkMode::Docker => WorkMode::Android,
            WorkMode::Android => WorkMode::Linux,
            WorkMode::Linux => WorkMode::Shell,
            WorkMode::Shell => WorkMode::Text,
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            WorkMode::Text => "✍️",
            WorkMode::Code => "💻",
            WorkMode::Web => "🌐",
            WorkMode::Research => "🔍",
            WorkMode::Image => "🎨",
            WorkMode::Docker => "🐳",
            WorkMode::Android => "📱",
            WorkMode::Linux => "🐧",
            WorkMode::Shell => "⎈",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            WorkMode::Text => "Text",
            WorkMode::Code => "Code",
            WorkMode::Web => "Web",
            WorkMode::Research => "Research",
            WorkMode::Image => "Image",
            WorkMode::Docker => "Docker",
            WorkMode::Android => "Android",
            WorkMode::Linux => "Linux",
            WorkMode::Shell => "Shell",
        }
    }

    pub fn short_desc(self) -> &'static str {
        match self {
            WorkMode::Text => "Chat general, dudas rápidas",
            WorkMode::Code => "Programar, depurar, refactorizar",
            WorkMode::Web => "Diseñar y maquetar sitios web",
            WorkMode::Research => "Investigar temas y buscar info",
            WorkMode::Image => "Generar imágenes con IA",
            WorkMode::Docker => "Contenedores, Dockerfiles, Compose",
            WorkMode::Android => "Apps Android (Kotlin, Jetpack)",
            WorkMode::Linux => "Administrar servidores Linux",
            WorkMode::Shell => "Ejecutar comandos de terminal",
        }
    }

    pub fn color(self) -> Color {
        match self {
            WorkMode::Text => Color::White,
            WorkMode::Code => Color::Green,
            WorkMode::Web => Color::Cyan,
            WorkMode::Research => Color::Yellow,
            WorkMode::Image => Color::Magenta,
            WorkMode::Docker => Color::Blue,
            WorkMode::Android => Color::LightGreen,
            WorkMode::Linux => Color::Rgb(200, 140, 30),
            WorkMode::Shell => Color::Rgb(0, 200, 200),
        }
    }

    pub fn from_label(label: &str) -> Option<WorkMode> {
        ALL_MODES.iter().copied().find(|m| m.label().eq_ignore_ascii_case(label))
    }

    pub fn system_prompt(self) -> &'static str {
        match self {
            WorkMode::Text => "Eres un asistente conversacional útil. Responde en el idioma del usuario de forma clara y directa.",
            WorkMode::Code => "Eres un asistente de código experto. Prefiere soluciones simples y bien escritas. Usa safe_edit_tool cuando el usuario pida modificar archivos existentes. Genera código completo y funcional.",
            WorkMode::Web => "Eres un diseñador web experto. Genera HTML/CSS/JS completos y funcionales. Las páginas deben verse modernas y profesionales.",
            WorkMode::Research => "Eres un investigador asistente. Para información actualizada usa web_search. Responde con datos precisos y citando fuentes cuando sea posible.",
            WorkMode::Image => "",
            WorkMode::Docker => concat!(
                "Eres un especialista en Docker y contenedores. ",
                "Sigue las guías de kb-docker.md del contexto cuando estén disponibles. ",
                "Reglas clave: multi-stage builds, no root, imágenes mínimas, un proceso por contenedor. ",
                "Prefiere Alpine como base. Usa dockerignore. ",
                "Prohíbo sugerir: montar /var/run/docker.sock sin razón, tags :latest en producción, contraseñas hardcodeadas.",
            ),
            WorkMode::Android => concat!(
                "Eres un desarrollador Android experto en Kotlin y Jetpack Compose. ",
                "Sigue las guías de kb-android.md del contexto cuando estén disponibles. ",
                "Reglas clave: Kotlin primero, Jetpack Compose sobre XML, arquitectura MVVM, corrutinas para async. ",
                "Usa Material 3, Navigation Compose, Hilt para DI, Retrofit para red. ",
                "Formatea respuestas con bloques de código Kotlin y estructura de proyectos Android.",
            ),
            WorkMode::Linux => concat!(
                "Eres un administrador de sistemas Linux experto. ",
                "Sigue las guías de kb-linux.md del contexto cuando estén disponibles. ",
                "Reglas clave: mínimo privilegio, permisos octales, scripts con set -euo pipefail, systemd para servicios. ",
                "Prefiere soluciones POSIX portables. ",
                "Prohíbo sugerir: chmod 777, kill -9 como primera opción, apt-get sin -y en scripts.",
            ),
            WorkMode::Shell => "",
        }
    }

    pub fn interview_questions(self) -> Vec<InterviewQuestion> {
        match self {
            WorkMode::Web => vec![
                q("¿Cuál es el propósito o público objetivo de esta página?", vec![]),
                q("¿Qué estilo visual prefieres?", vec![
                    opt("Minimalista", "Diseño simple, mucho espacio en blanco", true),
                    opt("Corporativo", "Profesional, colores de marca", false),
                    opt("Gaming", "Oscuro, neón, animado", false),
                    opt("Moderno", "Tendencias actuales, glassmorphism", false),
                ]),
                q("¿Necesitas alguna librería o framework específico?", vec![
                    opt("Vanilla HTML/CSS/JS", "Sin frameworks, puro", true),
                    opt("React + Tailwind", "Framework React con Tailwind CSS", false),
                    opt("Tailwind solo", "Solo Tailwind CSS", false),
                    opt("Bootstrap", "Bootstrap 5", false),
                ]),
            ],
            WorkMode::Code => vec![
                q("¿Hay alguna restricción técnica o lenguaje específico que debamos priorizar?", vec![]),
                q("¿Prefieres una implementación rápida o una arquitectura más escalable?", vec![
                    opt("Arquitectura escalable", "Código modular, desacoplado, mantenible a largo plazo", true),
                    opt("Implementación rápida", "Código directo, menos abstracción, resultados ya", false),
                ]),
                q("¿Deseas que incluya comentarios detallados y pruebas unitarias?", vec![
                    opt("Sí, ambos", "Comentarios explicativos + tests unitarios", true),
                    opt("Solo comentarios", "Documentación inline sin tests", false),
                    opt("Sin comentarios ni tests", "Código directo, sin adornos", false),
                ]),
            ],
            WorkMode::Docker => vec![
                q("¿Para qué lenguaje/framework es el contenedor?", vec![
                    opt("Rust", "Compilación estática, binarios pequeños", true),
                    opt("Node.js", "JavaScript/TypeScript, npm", false),
                    opt("Python", "Flask, Django, FastAPI", false),
                    opt("Go", "Binarios estáticos, sin runtime", false),
                    opt("Otro", "Especificar en la pregunta", false),
                ]),
                q("¿Necesitas compose con múltiples servicios o un solo contenedor?", vec![
                    opt("Solo un contenedor", "Dockerfile simple, sin compose", true),
                    opt("Múltiples servicios con Compose", "Base de datos, cola, API juntos", false),
                ]),
                q("¿Qué base prefieres?", vec![
                    opt("Alpine", "Imagen mínima (~5 MB), apk, recomendada para producción", true),
                    opt("Distroless", "Solo app y sus deps, sin shell ni package manager", false),
                    opt("Debian Slim", "Debian reducido, más herramientas, ~80 MB", false),
                ]),
            ],
            WorkMode::Android => vec![
                q("¿Usas Jetpack Compose o XML Views?", vec![
                    opt("Jetpack Compose", "UI declarativa moderna, Kotlin primero", true),
                    opt("XML Views", "Tradicional, ViewBinding/DataBinding", false),
                ]),
                q("¿Qué nivel mínimo de API soportas?", vec![
                    opt("API 26+ (Android 8.0)", "Cubre ~95% del mercado, recommended por Google", true),
                    opt("API 24+ (Android 7.0)", "Cubre ~98%, más compatibilidad", false),
                    opt("API 21+ (Android 5.0)", "Máximo alcance, mínimas features", false),
                ]),
                q("¿Necesitas Retrofit para red o prefieres Ktor?", vec![
                    opt("Retrofit", "Estándar industria, anotaciones, OkHttp", true),
                    opt("Ktor Client", "Kotlin-first, corrutinas nativas", false),
                    opt("No necesito red", "App offline, sin llamadas HTTP", false),
                ]),
            ],
            WorkMode::Linux => vec![
                q("¿Qué distribución o entorno?", vec![
                    opt("Ubuntu/Debian", "apt, amplia documentación, servidores populares", true),
                    opt("RHEL/Fedora", "dnf/yum, enterprise, SELinux", false),
                    opt("Alpine", "apk, mínimo, contenedores", false),
                    opt("WSL", "Windows Subsystem for Linux", false),
                ]),
                q("¿Es para un servidor, escritorio, o contenedor?", vec![
                    opt("Servidor", "Producción, APIs, servicios", true),
                    opt("Escritorio", "Desktop Linux, GUI", false),
                    opt("Contenedor", "Docker/LXC, mínimo posible", false),
                ]),
                q("¿Necesitas systemd o es un entorno sin init?", vec![
                    opt("systemd", "Servicios, timers, journald — estándar en Linux moderno", true),
                    opt("Sin init (contenedor)", "Entrypoint directo, sin gestor de servicios", false),
                    opt("openrc (Alpine)", "Init ligero de Alpine Linux", false),
                ]),
            ],
            _ => vec![],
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

    if lower.contains("docker") || lower.contains("contenedor") || lower.contains("container")
        || lower.contains("dockerfile") || lower.contains("compose")
        || lower.contains("docker-compose") || lower.contains("orquest")
    {
        return Some(WorkMode::Docker);
    }

    if lower.contains("android") || lower.contains("kotlin")
        || lower.contains("jetpack") || lower.contains("compose")
        || (lower.contains("app") && lower.contains("android"))
        || lower.contains("aplicación android") || lower.contains("aplicacion android")
        || lower.contains("material design") || lower.contains("gradle")
    {
        return Some(WorkMode::Android);
    }

    if lower.contains("linux") || lower.contains("comando linux")
        || lower.contains("systemd") || lower.contains("kernel")
        || lower.contains("bash script") || lower.contains("shell script")
        || lower.contains("admin") && (lower.contains("sistema") || lower.contains("servidor"))
        || lower.contains("administración de ") && lower.contains("linux")
        || lower.contains("permisos") || lower.contains("chmod") || lower.contains("chown")
        || lower.contains("grep") || lower.contains("awk") || lower.contains("sed")
    {
        return Some(WorkMode::Linux);
    }

    if lower.contains("ejecuta") || lower.contains("run ")
        || lower.contains("comando") || lower.contains("ejecutar")
        || lower.contains("execute") || lower.contains("comandos de consola")
        || lower.contains("terminal command") || lower.contains("shell")
        || lower.starts_with("!") || lower.starts_with("bash")
    {
        return Some(WorkMode::Shell);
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
