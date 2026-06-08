use std::fs::OpenOptions;
use std::io::Write;
use std::time::SystemTime;

pub fn log(msg: &str) {
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open("/tmp/aichattui.log")
    {
        let ts = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(file, "[{}] {}", ts, msg);
    }
}

pub fn log_init() {
    let _ = std::fs::remove_file("/tmp/aichattui.log");
    log("=== aichattui log started ===");

    // Install panic hook that logs to file
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let msg = format!("PANIC: {}", panic_info);
        let _ = OpenOptions::new()
            .create(true)
            .append(true)
            .open("/tmp/aichattui.log")
            .and_then(|mut f| writeln!(f, "[PANIC] {}", msg));
        default_hook(panic_info);
    }));
}
