# EssayMap 1.0 — Windows 11 Packaging & SignPath.io Open-Source Signing Guide

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/). See also the repository [Code Signing Policy](../CODE_SIGNING.md).

## 1. Installer Architecture
- **Platform:** Windows 11 64-bit (`x86_64-pc-windows-msvc`).
- **Installer Type:** Tauri v2 **NSIS per-user installer** (`installMode: "currentUser"` in `src-tauri/tauri.conf.json`).
  - Installs cleanly without administrator privileges.
  - Registers the `.essaymap` file association (`application/vnd.essaymap+zip`).
  - Strictly offline with zero telemetry and zero network capabilities (`default-src 'self'`).
- **Footprint Budgets (enforced in CI):**
  - Downloadable NSIS installer ≤ **100 MB** (measured ~**1.8 MB**).
  - Installed binary footprint ≤ **250 MB** (measured ~**5.2 MB**).

## 2. Two-Stage Open-Source Code Signing via SignPath.io

To satisfy Windows 11 Smart App Control without local exemptions, **both** `essaymap.exe` (inside the installer) and `EssayMap_<version>_x64-setup.exe` (the NSIS installer itself) are signed in two stages by [`.github/workflows/release.yml`](../.github/workflows/release.yml):

1. **Apply for SignPath Foundation (Free Open-Source Tier):**
   - Ensure GitHub 2FA (MFA) is enabled on the maintainer account (`agregstrom-cmyk`).
   - Submit `https://github.com/agregstrom-cmyk/EssayMap` (MIT License) at [https://signpath.org/apply.html](https://signpath.org/apply.html), referencing `https://github.com/agregstrom-cmyk/EssayMap/blob/main/CODE_SIGNING.md`.
2. **Configure SignPath Project & GitHub Actions Connector:**
   - Connect GitHub repository `agregstrom-cmyk/EssayMap` and workflow `.github/workflows/release.yml`.
   - Create project `EssayMap` and signing policy `release-signing`.
3. **Add GitHub Repository Secrets:**
   - `SIGNPATH_API_TOKEN` — CI submission token from SignPath.
   - `SIGNPATH_ORG_ID` — SignPath organisation GUID.
   - `SIGNPATH_PROJECT_SLUG` — `EssayMap` (optional; defaults to `EssayMap`).
   - `SIGNPATH_SIGNING_POLICY_SLUG` — `release-signing` (optional; defaults to `release-signing`).
4. **Cut a Signed Release:**
   - Tag and push a semantic version tag (e.g. `git tag v1.0.0 && git push origin v1.0.0`) or trigger `.github/workflows/release.yml` via `workflow_dispatch`.
   - The workflow verifies all Rust and Frontend tests, builds `essaymap.exe` (`tauri build --no-bundle`), submits `essaymap.exe` to SignPath via `signpath/github-action-submit-signing-request@v3`, bundles the signed binary into the NSIS installer (`tauri bundle --bundles nsis`), submits the NSIS installer to SignPath, verifies footprint budgets, generates `SHA256SUMS.txt`, and publishes the GitHub Release.
