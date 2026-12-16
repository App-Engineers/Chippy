# Chippy

A local-only remote-control desktop app built in Rust. Lets an AI agent (or another client) view your screen, send chat messages, and control your mouse/keyboard — with strict capability enforcement.

**Open source under the MIT License.** See [LICENSE](LICENSE).

## Folder layout

```
D:\DesktopApps\                    # parent folder for all desktop apps
└── Chippy\                     # this app
    ├── Cargo.toml                 # workspace root
    ├── protocol/                  # shared wire messages (serde)
    ├── server/                    # Rust backend: screen capture, input injection, auth, WS server
    ├── ui/                        # Iced frontend: floating icon, chat, capability selector, cursor overlay
    ├── .github/workflows/build.yml # GitHub Actions CI (Windows build)
    └── README.md
```

## Prerequisites

- **Rust** — install from [rustup.rs](https://rustup.rs/) (Windows)
- **Windows** — screen capture and input injection use the Win32 API (`windows` crate)

## Build

```bash
cd D:\DesktopApps\Chippy
cargo build --release
```

## Run

The server binds to `127.0.0.1:8765` by default (localhost only).

```bash
# Auto-generate a token
cargo run --release --bin chippy-server

# Or provide your own token
set PC_REMOTE_TOKEN=my-secret-key
cargo run --release --bin chippy-server

# Change bind address
set PC_REMOTE_BIND=127.0.0.1:9000
cargo run --release --bin chippy-server
```

The server prints the auth token on startup. Use it to connect from the UI or an agent.

## Capability levels

| Level   | View screen | Chat | Input (mouse/keyboard) | File system |
|---------|-------------|------|------------------------|-------------|
| strict  | ✅          | ❌   | ❌                     | ❌          |
| default | ✅          | ✅   | limited                | ❌          |
| full    | ✅          | ✅   | ✅                     | ✅          |
| custom  | configurable| configurable | configurable   | configurable |

Set the level from the UI dropdown or via the `Capability` client message.

## Connecting an agent (OpenCode / Claude Code / etc.)

The server speaks JSON over WebSocket. An agent can connect with:

```
ws://127.0.0.1:8765/?token=<YOUR_TOKEN>
```

Client messages:
- `{"type":"Auth","payload":{"token":"..."}}`
- `{"type":"Capability","payload":{"level":"full"}}`
- `{"type":"CursorMove","payload":{"x":100,"y":200}}`
- `{"type":"CursorClick","payload":{"button":"left"}}`
- `{"type":"KeyPress","payload":{"key":"enter","down":true}}`
- `{"type":"Chat","payload":{"message":"hello"}}`
- `{"type":"RequestScreen"}`
- `{"type":"GetCapability"}`

Server messages include `ScreenFrame`, `CursorUpdate`, `Chat`, `CapabilityChanged`, and `Error`.

## GitHub Actions

Pushes to `main` trigger a Windows build via `dtolnay/rust-toolchain`, run `cargo build --release`, `cargo test`, and `cargo clippy`, and upload the `chippy-server.exe` artifact.

## Security notes

- **Localhost only** by default. Do not bind to `0.0.0.0` unless you trust the network.
- Treat the auth token like a password.
- Start at `strict` capability and raise it only when needed.
- Input injection is powerful — full mode gives the client full control of your PC.


