# Security Policy

## Supported Versions

| Version | Supported |
|---------|-----------|
| 0.1.0   | :white_check_mark: |

## Reporting a Vulnerability

Chippy is remote-control software — security is critical. If you discover a
security vulnerability, please report it responsibly:

1. **Do not** open a public GitHub issue
2. Contact the maintainers directly through GitHub
3. Include steps to reproduce, affected versions, and potential impact

We will acknowledge your report within 48 hours and keep you updated on our
progress toward a fix.

## Security best practices for users

* Run Chippy on `localhost` only unless you trust your network
* Treat the auth token like a password — never commit it
* Start at `strict` capability and raise only when needed
* Full capability gives the client complete control of your PC
