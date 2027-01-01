# Privacy Policy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

## 1. No Personal Data Required

- **EssayMap** requires **no personal data** to install or use.
- There are **no user accounts, sign-ins, registrations, licence keys, or cloud profiles**.

## 2. Strictly Offline — Zero External Data Transmission

EssayMap is an **offline-first** Windows 11 desktop application and passes **no data out to external services**:

- **No telemetry or analytics:** Usage metrics, diagnostics, feature counts, and device identifiers are never collected or transmitted.
- **No crash-report uploads:** Errors and recovery snapshots remain solely on your computer.
- **No automatic update checks or background network calls:** The Tauri v2 capability manifest grants no HTTP or remote-fetch permissions, and the WebView2 Content Security Policy enforces `default-src 'self'`.
- **No third-party tracking SDKs or advertising libraries.**

## 3. Data Stored Locally on Your Device

All files created or managed by EssayMap stay strictly on your local Windows device under your control:

- **Mind map documents (`.essaymap`):** Saved in your chosen folder (defaulting to `Documents\EssayMap`).
- **Local version history & crash recovery:** Stored locally in `%LOCALAPPDATA%\EssayMap\versions\` and deleted or managed solely by you.
- **Application preferences:** Accessibility, theme, font, and shortcut settings are stored locally on your machine.

## 4. User-Initiated External Actions

EssayMap will only open an external destination when you explicitly choose to do so:

- **Hyperlinks inside node notes:** Clicking a validated `http://`, `https://`, or `mailto:` link that you placed in a node note hands that URL to your default Windows browser or mail application. No background request is made by EssayMap itself.

## 5. Third-Party Components

EssayMap bundles open-source Rust and JavaScript libraries and the OpenDyslexic font (listed in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)). None of these bundled components transmit user data. On Windows 11, EssayMap renders its interface using the operating system's built-in **Microsoft Edge WebView2** runtime constrained by EssayMap's offline-only Content Security Policy (`default-src 'self'`).

## 6. Changes & Contact

Because EssayMap collects no personal information and runs entirely offline, no user data is held by the maintainer. Any updates to this policy will be published in this repository alongside the corresponding release. Questions or privacy concerns may be raised via the repository issue tracker or [`SECURITY.md`](SECURITY.md).
