# Security Policy

## Token & Credential Handling

- Wavr never writes GitHub Personal Access Tokens to `config.toml` or application logs.
- Tokens entered in the UI are either kept in memory for the current session only or stored in the operating system's native credential store (macOS Keychain, Linux Secret Service, or Windows Credential Manager).
- External URLs clicked inside PR markdown or check links are validated to use `http://` or `https://` before being passed to the OS browser launcher.

## Reporting a Vulnerability

If you discover a security issue in Wavr, please report it privately via [GitHub Security Advisories](https://github.com/seltonfiuza/wavr/security/advisories/new) rather than opening a public issue.
