# OpenCode task: build Chippy's Windows installer

Implement a real, user-friendly Windows setup package for the existing Chippy project. Do the coding and verify it builds. Use the current source tree as the source of truth; do not assume documentation accurately describes current behavior.

## Read these first

- `README.md`
- `assets/branding/setup_notes.md`
- `assets/branding/chippy_setup_preview.html`
- `assets/branding/chippy_brand_notes.md`
- `.github/workflows/build.yml`
- Existing Rust workspace and UI/server startup, authentication, settings, and shutdown code.

Match the visual direction in the preview: paper and cream surfaces, cocoa text and borders, cookie gold, berry accents, the existing asymmetrical cookie character, tidy spacing, and restrained motion. Avoid robot/AI iconography, purple gradients, glossy effects, or generic installer clip art.

## Installer outcome

- Produce a downloadable `Chippy-setup.exe` for 64-bit Windows 10/11. The end user must not need Rust, Cargo, Visual Studio build tools, or a repository checkout.
- Package both `chippy-ui.exe` and `chippy-server.exe` plus any runtime files the release actually needs. Do not bundle development files, user settings, tokens, logs, or API keys.
- Use a maintained Windows installer tool such as Inno Setup. Include a branded welcome/finish experience using the Chippy artwork and the warm setup style. Implement install location choice, Start Menu shortcut, optional desktop shortcut, launch-after-install, and a proper uninstall entry. Use the Windows per-user install by default where practical; do not require administrator access unless the chosen install location requires it.
- Upgrade installs must preserve the user's settings and conversations. Uninstall must remove installed program files and shortcuts without silently deleting user data; explain where that data remains.
- Add the installer script and any generated/derived assets to the repository. Keep source assets editable and document how to rebuild the installer locally.

## First launch and local service

Inspect how the current UI connects to the local WebSocket server. Make the installed app straightforward to start: launching Chippy should start or connect to its bundled local server without asking users to copy a server token from a console window. Keep the server bound to `127.0.0.1` by default. Keep authentication enabled, generate or store credentials securely for the current Windows user, and never print secrets into logs or show them in the installer. Do not open firewall ports or bind to the LAN.

Handle an already-running Chippy/server cleanly, report a useful error if the local port is unavailable, and shut down any server process Chippy owns when the app exits. Do not kill unrelated processes. Put mutable settings and conversation data in an appropriate per-user data directory, not under `Program Files` or the current working directory. Preserve old settings when migrating paths if feasible; if not, document a safe migration.

Provider CLIs and provider accounts are separate from this installer. Do not silently install/sign into OpenCode, Claude Code, Codex, or request an API key during setup. On first run, give a clear in-app explanation of what the user must choose/configure. Do not describe unfinished screen viewing, mouse/keyboard actions, or file access as working features.

## GitHub Actions

- Update the existing Windows workflow so pull requests and pushes can compile-check/build the app and installer without needing secrets.
- Upload the installer as a clearly named Actions artifact for normal CI runs.
- On a version tag such as `v0.1.0`, build the release installer and attach `Chippy-setup.exe` to that GitHub Release. Keep version numbers consistent between Cargo, installer metadata, and release artifact naming where practical.
- Do not commit the generated installer or other build outputs to git.
- Check `.gitignore` and tracking status carefully; ensure the workflow itself is tracked and not accidentally ignored.
- Do not claim GitHub Actions runs the desktop app or can access a user's screen.

## Finish

- Run formatting, compile/build checks, and any installer validation that is available in this environment; report exactly what passed and what could not be run.
- Update `README.md` with a short install path, first-run/provider setup notes, data/uninstall behavior, and the release download location.
- Summarize changed files and give the exact local command to build `Chippy-setup.exe`.
