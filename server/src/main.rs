use chippy_server::ChippyServer;
use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Returns the per-user Chippy data directory: %LOCALAPPDATA%\Chippy\
fn app_data_dir() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let local_app_data = env::var("LOCALAPPDATA")
        .map_err(|_| "LOCALAPPDATA environment variable not found".to_string())?;
    let mut path = PathBuf::from(local_app_data);
    path.push("Chippy");
    fs::create_dir_all(&path)?;
    Ok(path)
}

/// Token file path: %LOCALAPPDATA%\Chippy\chippy_token.json
fn token_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let mut path = app_data_dir()?;
    path.push("chippy_token.json");
    Ok(path)
}

/// Read a previously persisted token, or None if none exists.
fn read_stored_token() -> Result<Option<String>, Box<dyn std::error::Error>> {
    let path = token_path()?;
    if !path.exists() {
        return Ok(None);
    }
    let data = fs::read_to_string(&path)?;
    let value: serde_json::Value = serde_json::from_str(&data)?;
    Ok(value
        .get("token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string()))
}

/// Persist a token to the per-user data directory. Never prints it to console.
fn write_token(token: &str) -> Result<(), Box<dyn std::error::Error>> {
    let path = token_path()?;
    let data = serde_json::to_string_pretty(&serde_json::json!({ "token": token }))?;
    fs::write(&path, data)?;
    Ok(())
}

static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();

    let bind_addr = env::var("CHIPPY_BIND").unwrap_or_else(|_| "127.0.0.1:8765".to_string());

    // Determine the auth token:
    // 1. CHIPPY_TOKEN env var (highest priority, for manual/debug runs)
    // 2. Persisted token in %LOCALAPPDATA%\Chippy\chippy_token.json
    // 3. Generate a new one and persist it
    let token = match env::var("CHIPPY_TOKEN") {
        Ok(t) if !t.is_empty() => Some(t),
        _ => match read_stored_token()? {
            Some(t) => Some(t),
            None => {
                let new_token = {
                    use rand::RngCore;
                    let mut rng = rand::thread_rng();
                    let mut bytes = [0u8; 32];
                    rng.fill_bytes(&mut bytes);
                    format!("chippy-{}", hex::encode(bytes))
                };
                // Persist so the UI can read it on next launch without
                // needing to copy from a console window.
                if let Err(e) = write_token(&new_token) {
                    eprintln!("warning: could not persist auth token: {e}");
                }
                Some(new_token)
            }
        },
    };

    println!("Chippy Server starting...");
    println!("  bind: {}", bind_addr);
    // Never print the token value itself.

    let server = ChippyServer::new(&bind_addr, token)?;

    // Ctrl+C handler: set a flag so the server loop can exit gracefully.
    let shutting_down = Arc::new(AtomicBool::new(false));
    let shutting_down_clone = shutting_down.clone();
    ctrlc::set_handler(move || {
        shutting_down_clone.store(true, Ordering::SeqCst);
    })
    .map_err(|e| format!("failed to set Ctrl+C handler: {e}"))?;

    // Run the server. The WebSocket accept loop checks the shutdown flag
    // and exits when Ctrl+C is pressed.
    let result = server.run_with_shutdown(shutting_down.clone());

    if shutting_down.load(Ordering::SeqCst) {
        println!("Chippy Server shutting down.");
    }

    result
}
