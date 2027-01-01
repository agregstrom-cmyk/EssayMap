# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `1.0.x` | Yes |

## Security Architecture

EssayMap is designed as an **offline-first** Windows 11 desktop application:

- **Zero network access / zero telemetry:** The Tauri v2 capability manifest grants no HTTP or remote-fetch permissions, and the WebView2 Content Security Policy enforces `default-src 'self'`.
- **Safe package handling:** `.essaymap` ZIP packages enforce path-traversal rejection, strict schema validation (`map.v1.schema.json`), 25 MB per-attachment limits, and SHA-256 integrity checks.
- **Safe hyperlinks:** Node notes validate clickable links and allow only `http://`, `https://`, and `mailto:` schemes (blocking `javascript:`, `file://`, and other unsafe protocols).
- **Per-user installation:** The Windows NSIS installer runs in `currentUser` mode and requires no administrator privileges.

## Reporting a Vulnerability

If you discover a security vulnerability in EssayMap, please report it privately rather than opening a public issue:

1. Use **GitHub Private Vulnerability Reporting** on this repository (`Security` → `Advisories` → `Report a vulnerability`), or
2. Contact the maintainer (`agregstrom-cmyk`) via GitHub.

Please include a clear description of the issue, reproduction steps (or a minimal `.essaymap` / import fixture), and the EssayMap version affected. We aim to acknowledge reports within 7 days and publish a fix promptly once verified.
