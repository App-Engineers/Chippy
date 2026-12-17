mod app;

use app::ChippyApp;
use iced::Application;

fn main() -> iced::Result {
    // Auto-start the server if it's not already running
    if let Err(e) = ensure_server_running() {
        eprintln!("Warning: could not start Chippy server: {e}");
    }

    let mut settings = iced::Settings::default();
    settings.window.size = iced::Size::new(1120.0, 760.0);
    ChippyApp::run(settings)
}

/// Ensure the server is running. If it's not, start it in the background.
fn ensure_server_running() -> std::io::Result<()> {
    // Try to connect to the server first
    if std::net::TcpStream::connect("127.0.0.1:8765").is_ok() {
        return Ok(()); // Already running
    }

    // Find the server executable next to this executable
    let exe_path = std::env::current_exe()?;
    let exe_dir = exe_path.parent().unwrap_or(std::path::Path::new(""));
    let server_path = exe_dir.join("chippy-server.exe");

    if !server_path.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "chippy-server.exe not found next to chippy-ui.exe",
        ));
    }

    // Start the server in the background, detached
    let _child = std::process::Command::new(&server_path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .stdin(std::process::Stdio::null())
        .spawn()?;

    // Wait briefly for server to start
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if std::net::TcpStream::connect("127.0.0.1:8765").is_ok() {
            return Ok(());
        }
    }

    Err(std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        "Server did not start in time",
    ))
}