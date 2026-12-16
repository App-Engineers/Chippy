# Contributing to Chippy

Chippy is open source under the MIT License. Contributions are welcome!

## Division of labor

- **Codex** = branding / designer → icons, animations, visuals in `assets/`
- **Coder** = code → Rust server/UI, protocol, capability enforcement

## How to contribute

1. Fork the repo
2. Create a feature branch (`git checkout -b feature/your-feature`)
3. Make your changes
4. Run `cargo build --release --workspace` to verify it compiles
5. Commit and push (`git push origin feature/your-feature`)
6. Open a Pull Request

## Code style

- Rust edition 2021
- Run `cargo clippy --workspace -- -D warnings` before submitting
- Keep commits atomic with clear messages

## Security

This app controls your PC remotely. Take security seriously:
- Never commit tokens or secrets
- Start at `strict` capability and raise only when needed
- Report security issues privately, not in public issues

## License

MIT — see [LICENSE](LICENSE)
