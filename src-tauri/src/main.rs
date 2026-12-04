#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(target_os = "macos")]
    if let Some(port) = gemini_mcp_port() {
        if let Err(error) = knowtrace_lib::run_gemini_mcp(port) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    knowtrace_lib::run();
}

#[cfg(target_os = "macos")]
fn gemini_mcp_port() -> Option<u16> {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--gemini-mcp")) {
        return None;
    }
    match args.next().and_then(|port| port.to_str()?.parse().ok()) {
        Some(port) if port != 0 && args.next().is_none() => Some(port),
        _ => {
            eprintln!("知迹 MCP 需要一个有效的本机端口");
            std::process::exit(2);
        }
    }
}
