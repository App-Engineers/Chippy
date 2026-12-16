# Chippy

Local-only remote-control desktop app built in Rust. Lets an AI agent (or another client) view your screen, send chat messages, and control your mouse/keyboard — with strict capability enforcement.

**Open source under the MIT License.** See [LICENSE](LICENSE).

---

## 📖 Get Chippy Running

### Option A: Install from Release (Recommended)

Download `Chippy-setup.exe` from the [Releases](https://github.com/App-Engineers/Chippy/releases) page and run it. The installer puts both `chippy-server.exe` and `chippy-ui.exe` in `%LOCALAPPDATA%\Chippy\` and creates a Start Menu shortcut. No Rust toolchain or build tools are needed.

On first launch, Chippy starts its local server automatically and connects without requiring you to copy a token from a console window.

### Option B: Build from Source

This guide walks you through building Chippy from source on Windows.

#### Prerequisites

*   **Windows 10 or 11**
*   **Rust toolchain** — install from [rustup.rs](https://rustup.rs/)
*   **Visual Studio C++ build tools** — required for the Win32 API screen capture and input injection. Install via the Visual Studio Community installer ("Desktop development with C++" workload).

#### Step 1: Get the code

```powershell
# Clone the repository
git clone https://github.com/App-Engineers/Chippy.git
cd Chippy
```

Or download the ZIP from the [Releases](https://github.com/App-Engineers/Chippy/releases) page and extract it.

#### Step 2: Build

```powershell
cargo build --release --workspace
```

This compiles both the server (`chippy-server.exe`) and the UI (`chippy-ui.exe`) into `target/release/`.

#### Step 3: Run the server

The server binds to `127.0.0.1` only by default — it is not exposed to your network or the internet.

```powershell
# Auto-generate a secure token (stored in %LOCALAPPDATA%\Chippy\chippy_token.json)
cargo run --release --bin chippy-server

# Or provide your own token
$env:CHIPPY_TOKEN="my-secret-key"
cargo run --release --bin chippy-server

# Custom bind address (still localhost recommended)
$env:CHIPPY_BIND="127.0.0.1:8765"
cargo run --release --bin chippy-server
```

The server does not print the token to the console. On first run it generates a token and persists it to `%LOCALAPPDATA%\Chippy\chippy_token.json`. The UI reads this token automatically on connect.

#### Step 4: Run the UI

In a separate terminal:

```powershell
cargo run --release --bin chippy-ui
```

The UI opens the Chippy chat and floating cookie. It reads the server token automatically from `%LOCALAPPDATA%\Chippy\chippy_token.json` and connects to `ws://127.0.0.1:8765`.

Choose **OpenCode**, **Claude Code**, **Codex**, or an OpenAI-compatible API provider, then click **Connect**. CLI providers must already be installed and signed in. API keys are held in UI memory for that run and are not saved in settings. You can optionally set a model name.

Choose a **Capability Level** (Strict / Default / Full / Custom). Screen sharing starts off and must be enabled explicitly. The chat, voice input, read-aloud, cookie color, animation, and floating window controls are available in the UI. The floating cookie opens the shared chat on hover or click, and can be dragged.

Voice input uses Windows Speech Recognition locally; speech recognition language support depends on the Windows speech language installed on the computer. It listens for “Hey Chippy” and places the following speech into the composer for review. Read-aloud uses Windows speech voices.

#### Step 5: Connect an AI agent

Chippy speaks JSON over WebSocket. Any agent (OpenCode, Claude Code, Codex, etc.) can connect:

```
ws://127.0.0.1:8765/?token=YOUR_TOKEN
```

**Client messages:**
```json
{"type":"Auth","payload":{"token":"..."}}
{"type":"Capability","payload":{"level":"full"}}
{"type":"CursorMove","payload":{"x":100,"y":200}}
{"type":"CursorClick","payload":{"button":"left"}}}
{"type":"KeyPress","payload":{"key":"enter","down":true}}
{"type":"Chat","payload":{"message":"hello"}}
{"type":"RequestScreen"}
{"type":"GetCapability"}
```

**Server messages:** `ScreenFrame`, `CursorUpdate`, `Chat`, `CapabilityChanged`, `Error`.

### Capability Levels

| Level   | View screen | Chat | Input (mouse/keyboard) | File system |
|---------|-------------|------|------------------------|-------------|
| strict  | ✅          | ❌   | ❌                     | ❌          |
| default | ✅          | ✅   | limited                | ❌          |
| full    | ✅          | ✅   | ✅                     | ✅          |
| custom  | configurable| configurable | configurable   | configurable |

Start at **strict** and raise only when you trust the connection. Screen sharing starts turned off.

> **Implementation status:** The server currently captures and broadcasts the primary display when screen sharing is enabled. The UI's built-in CLI/API chat currently sends text conversation context to the selected provider; it does not attach screen images to those provider requests. The server's mouse-click and keyboard injection handlers are placeholders, so those actions are not implemented yet. Full file-system access is also not implemented. Capability settings gate the available server paths, but do not treat the current app as finished remote control software.

### Download Prebuilt Binaries

Prebuilt Windows `.exe` releases are available on the [Releases](https://github.com/App-Engineers/Chippy/releases) page. Download `chippy-server.exe` and `chippy-ui.exe`, then run them directly — no Rust installation needed. Or download `Chippy-setup.exe` for a guided installer.

### First Launch

When you run `chippy-ui.exe` for the first time:
1. The UI attempts to connect to `ws://127.0.0.1:8765`.
2. If no server is running, the UI can start `chippy-server.exe` automatically from the same folder.
3. The auth token is read from `%LOCALAPPDATA%\Chippy\chippy_token.json` — no manual copying required.
4. Choose your provider (OpenCode, Claude Code, Codex, or API key) in Settings.

### Data and Uninstall

- **Settings** (`chippy_settings.json`), **conversation history** (`chippy_conversation.json`), and **auth token** (`chippy_token.json`) are stored in `%LOCALAPPDATA%\Chippy\`.
- Uninstalling Chippy removes the program files and Start Menu shortcut but **preserves** your data in `%LOCALAPPDATA%\Chippy\`. Reinstalling will pick up your existing settings and conversations.
- To fully remove Chippy including data, delete `%LOCALAPPDATA%\Chippy\` manually.

### Providers

Provider CLIs (OpenCode, Claude Code, Codex) and provider accounts are separate from Chippy. The installer does not install or sign into any provider. On first run, Chippy shows an in-app prompt explaining which provider to select or configure. No API key is requested during installation.

### Step 5: Connect an AI agent

Chippy speaks JSON over WebSocket. Any agent (OpenCode, Claude Code, Codex, etc.) can connect:

```
ws://127.0.0.1:8765/?token=YOUR_TOKEN
```

**Client messages:**
```json
{"type":"Auth","payload":{"token":"..."}}
{"type":"Capability","payload":{"level":"full"}}
{"type":"CursorMove","payload":{"x":100,"y":200}}
{"type":"CursorClick","payload":{"button":"left"}}}
{"type":"KeyPress","payload":{"key":"enter","down":true}}
{"type":"Chat","payload":{"message":"hello"}}
{"type":"RequestScreen"}
{"type":"GetCapability"}
```

**Server messages:** `ScreenFrame`, `CursorUpdate`, `Chat`, `CapabilityChanged`, `Error`.

### Capability levels

| Level   | View screen | Chat | Input (mouse/keyboard) | File system |
|---------|-------------|------|------------------------|-------------|
| strict  | ✅          | ❌   | ❌                     | ❌          |
| default | ✅          | ✅   | limited                | ❌          |
| full    | ✅          | ✅   | ✅                     | ✅          |
| custom  | configurable| configurable | configurable   | configurable |

Start at **strict** and raise only when you trust the connection. Screen sharing has its own opt-in switch and begins off.

> **Implementation status:** The server currently captures and broadcasts the primary display when screen sharing is enabled. The UI's built-in CLI/API chat currently sends text conversation context to the selected provider; it does not attach screen images to those provider requests. The server's mouse-click and keyboard injection handlers are placeholders, so those actions are not implemented yet. Full file-system access is also not implemented. Capability settings gate the available server paths, but do not treat the current app as finished remote control software.

### Download prebuilt binaries

Prebuilt Windows `.exe` releases are available on the [Releases](https://github.com/App-Engineers/Chippy/releases) page. Download `chippy-server.exe` and `chippy-ui.exe`, then run them directly — no Rust installation needed.

---

## 🌐 Website

Visit the Chippy website for downloads and docs: **[App-Engineers.github.io/Chippy](https://App-Engineers.github.io/Chippy/)** (or open `website/index.html` locally).

---

## Security notes

*   **Localhost only** by default. Do not bind to `0.0.0.0` unless you trust the network.
*   Treat the auth token like a password — never commit it to git.
*   Start at `strict` capability and raise only when needed.
*   Full mode gives the client complete control of your PC.

---

## License

MIT — see [LICENSE](LICENSE). Contributions welcome! See [CONTRIBUTING](CONTRIBUTING.md).
