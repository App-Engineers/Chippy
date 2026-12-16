# Chippy setup visual direction

The setup should feel like a calm welcome from Chippy, not a generic driver or security utility. Keep the existing cookie face and warm, hand-made identity. Use the original mark from `assets/icon/chippy_cookie.svg` and the wordmark from `assets/branding/chippy_lockup.svg`.

## Visual language

- Paper background: `#F4ECDD`; cream surfaces: `#FFFAF1`; oatmeal borders: `#D9C7AE`.
- Cocoa text and outlines: `#493329`; softer body text: `#806B5B`.
- Cookie gold: `#DCA45F`; berry accent: `#B96851`; small success details: `#718D69`.
- Use rounded but restrained surfaces, thin cocoa-tinted borders, generous spacing, and readable Segoe UI text. Use the existing Georgia wordmark feel for a few large headings.
- Let the cookie mark be the main illustration. Avoid robot imagery, AI sparkles, purple gradients, shiny glass effects, confetti, and generic stock art.
- Motion should be quiet and short. Respect Windows reduced-motion preferences.

## Setup flow

1. **Welcome:** explain in plain language that the app and local service are installed together, and that screen sharing stays off until enabled.
2. **Options:** install folder, desktop shortcut, and launch-after-setup preference. Keep choices easy to change.
3. **Installing:** simple progress state with friendly status text and no fake progress claims.
4. **Ready:** finish page with an option to open Chippy.

The installer should not imply that it installs, purchases, or signs the user into OpenCode, Claude Code, Codex, or an API provider. Explain that provider setup happens after installation. Never ask for a provider API key in the installer.

## Preview

Open `assets/branding/chippy_setup_preview.html` in a browser to see an interactive visual study of those four screens. It is a mockup only; its buttons do not install anything.
