# EssayMap 1.0 — Windows 11 Packaging & SignPath.io Open-Source Signing Guide

## 1. Installer Architecture
- **Platform:** Windows 11 64-bit (`x86_64-pc-windows-msvc`).
- **Installer Type:** Tauri v2 **NSIS per-user installer** (`installMode: "currentUser"` in `src-tauri/tauri.conf.json`).
  - Installs cleanly without administrator privileges.
  - Registers the `.essaymap` file association (`application/vnd.essaymap+zip`).
  - Strictly offline with zero telemetry and zero network capabilities (`default-src 'self'`).
- **Footprint Budgets (enforced in CI):**
  - Downloadable NSIS installer ≤ **100 MB** (measured ~**1.8 MB**).
  - Installed binary footprint ≤ **250 MB** (measured ~**5.1 MB**).

## 2. Open-Source Code Signing via SignPath.io (Pure Option B CI)

To sign `essaymap.exe` and `EssayMap_1.0.0_x64-setup.exe` with an Authenticode certificate and RFC 3161 timestamp so Windows 11 Smart App Control trusts releases without local exemptions:

1. **Apply for SignPath Foundation (Free Open-Source Tier):**
   - Submit the public repository `https://github.com/agregstrom-cmyk/EssayMap` (MIT License) at [signpath.org](https://signpath.org/).
2. **Configure SignPath Project & Artifact Configuration:**
   - Create project `EssayMap` and signing policy `release-signing` linked to `.github/workflows/release.yml`.
3. **Add GitHub Repository Secrets:**
   - `SIGNPATH_API_TOKEN` — CI submission token from SignPath.
   - `SIGNPATH_ORG_ID` — SignPath organisation GUID.
   - `SIGNPATH_PROJECT_SLUG` — `EssayMap` (default).
   - `SIGNPATH_SIGNING_POLICY_SLUG` — `release-signing` (default).
4. **Cut a Signed Release:**
   - Tag and push a semantic version tag (e.g. `git tag v1.0.0 && git push origin v1.0.0`) or trigger `.github/workflows/release.yml` via `workflow_dispatch`.
   - The workflow runs all Rust and Frontend tests, builds `EssayMap_1.0.0_x64-setup.exe`, submits the unsigned artifact to SignPath when `SIGNPATH_API_TOKEN` is configured, verifies the size budget, generates `SHA256SUMS.txt`, and uploads release artifacts.
