# EssayMap

**EssayMap** is an easy-to-use, accessible, offline-first mind mapping and essay-planning desktop application for **Windows 11 (x64)**, designed for students and writers.

Built with **Tauri v2**, **Rust** (`essaymap-core`), and **React 19 / TypeScript**.

## Key Features

- **Dual Synchronised Views:** Switch seamlessly between a balanced radial **Map View** (with rigid subtree drag, collision nudging, collapse/expand, and viewport culling up to 5,000 nodes) and a keyboard-first **Outline View**.
- **Accessibility First (WCAG 2.2 AA):** Full keyboard navigation, 5 ARIA landmarks, screen-reader announcements (NVDA & Windows Narrator), Light / Dark / High Contrast themes, bundled **OpenDyslexic** font option, up to 200% text scaling, and customisable keyboard shortcuts.
- **Essay-Ready Word Export:** Export directly to **Microsoft Word 2021+ / Microsoft 365 (`.docx`)** (`Title`, `Heading 1–3`, multilevel lists or `Heading 4–9`, embedded image attachments, template font inheritance), plus Markdown, OPML, and high-DPI PNG (`1x`/`2x`/`3x`).
- **Rich Notes & Attachments:** Portable rich-text node notes with validated hyperlinks, curated 16-icon node set, tags, and non-inline image attachments opened in an accessible lightbox modal.
- **Safe Offline Storage:** Portable `.essaymap` ZIP archive format, atomic live autosave, crash recovery, deduplicated local version history, detached branches (*Unlinked ideas*), and full-text Map Library search — with **zero telemetry and no cloud accounts**.

## Code signing policy

Free code signing provided by SignPath.io, certificate by SignPath Foundation.

See our full **[Code signing policy](CODE_SIGNING.md)** for details on signed release artefacts, GitHub Actions build provenance, maintainer roles, and our **[Privacy Policy](PRIVACY.md)** (no personal data required; strictly offline with zero data sent to external services).

## Development & Verification

EssayMap follows a strict test-driven development workflow with automated CI verification on `windows-latest`:

```powershell
# Rust core tests, lint, and formatting
cargo test -p essaymap-core
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check

# Frontend typecheck, unit/accessibility tests, and production bundle
npm --prefix ui ci
npm --prefix ui run typecheck
npm --prefix ui test
npm --prefix ui run build
```

## Documentation

- [Code signing policy](CODE_SIGNING.md)
- [Privacy Policy](PRIVACY.md)
- [Security Policy](SECURITY.md)
- [Windows Packaging & SignPath Setup Guide](docs/RELEASE_AND_SIGNING.md)
- [Manual Accessibility & Word 2021+ QA Checklist](docs/QA_CHECKLIST_ACCESSIBILITY_AND_WORD.md)
- [Third-Party Licences & Notices](THIRD_PARTY_NOTICES.md)

## Licence

EssayMap is open-source software licensed under the **[MIT License](LICENSE)**. Third-party attributions (including the OpenDyslexic SIL Open Font License 1.1) are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
