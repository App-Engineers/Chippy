# Chippy Installer

This directory contains the Inno Setup script that builds `Chippy-setup.exe`.

## Files

| File | Purpose |
|------|---------|
| `chippy-setup.iss` | Inno Setup compilation script |
| `README.md` | This file |
| `output/` | Build output (gitignored) |

## Prerequisites

1. **Inno Setup 6** — Download from https://jrsoftware.org/isinfo.php and install.
2. **Built binaries** — `chippy-server.exe` and `chippy-ui.exe` from `cargo build --release --workspace`.

## Building the Installer Locally

```powershell
# 1. Build the Rust binaries (release)
cargo build --release --workspace

# 2. Build the installer (run from the chippy/ directory)
iscc installer/chippy-setup.iss

# 3. Output: installer\output\Chippy-setup.exe
```

## What the Installer Does

- Installs `chippy-server.exe` and `chippy-ui.exe` to `%LOCALAPPDATA%\Chippy\` by default (per-user, no admin required)
- Creates a Start Menu shortcut
- Optionally creates a desktop shortcut
- Optionally launches Chippy after install
- Creates a proper uninstall entry (Add/Remove Programs)
- **Does not** delete user settings, conversations, or token on uninstall

## GitHub Actions

The `.github/workflows/build.yml` workflow:
1. Builds the Rust binaries on every push/PR to `main`
2. Builds `Chippy-setup.exe` with Inno Setup
3. Uploads the installer as a CI artifact
4. On version tags (e.g. `v0.1.0`), creates a GitHub Release and attaches the installer

## Branding

- Cookie icon: `assets/icon/chippy_cookie.svg` (used by the app)
- Setup visual direction: `assets/branding/setup_notes.md`
- Setup preview: `assets/branding/chippy_setup_preview.html`

**Note:** Inno Setup requires `.ico` files for window/icons. The SVG needs to be converted to `chippy.ico` for branded setup windows. See `setup_notes.md` for the color palette.