# Code Signing Policy

Free code signing provided by SignPath.io, certificate by SignPath Foundation.

([SignPath.io](https://signpath.io/) | [SignPath Foundation](https://signpath.org/))

This policy covers the official Windows 11 64-bit (`x64`) binaries and installers published for **EssayMap** on [GitHub Releases](https://github.com/agregstrom-cmyk/EssayMap/releases).

---

## 1. Current Status

- **Status:** Application in progress with SignPath Foundation (open-source tier).
- **Verification:** Once active, Windows will display **SignPath Foundation** as the verified publisher for official EssayMap binaries and installers. Until signing is active (and for all release downloads), SHA-256 checksums are published in `SHA256SUMS.txt` alongside each GitHub Release.

---

## 2. Scope — What Is Signed

Only binaries compiled directly from this public repository inside GitHub Actions are submitted for signing:

- **Signed artefacts:**
  - `essaymap.exe` — the EssayMap Windows 11 x64 desktop executable (signed prior to NSIS packaging).
  - `EssayMap_<version>_x64-setup.exe` — the per-user Windows 11 x64 NSIS installer.
- **Not signed by SignPath:**
  - Local developer builds compiled on personal workstations (never submitted for signing).
  - Pull request or feature-branch CI builds (only official release tags / approved release workflow runs are submitted).
  - Third-party system components such as the Windows WebView2 runtime, which are provided and signed by Microsoft.

---

## 3. Build Provenance & Key Security

- **Trusted Build Environment:** All official release artefacts are built exclusively on GitHub-hosted `windows-latest` runners via [`.github/workflows/release.yml`](.github/workflows/release.yml).
- **Two-Stage Signing Pipeline:**
  1. The workflow runs the full Rust (`cargo test`, `cargo clippy -D warnings`, `cargo fmt --check`) and frontend (`tsc --noEmit`, `vitest`, `vite build`) verification suite.
  2. `essaymap.exe` is compiled with `tauri build --no-bundle`, uploaded as a GitHub Actions workflow artefact, and submitted via `signpath/github-action-submit-signing-request@v3` using its verified GitHub `artifact-id`.
  3. The signed `essaymap.exe` is packaged into the per-user NSIS installer via `tauri bundle --bundles nsis`, and the resulting `EssayMap_<version>_x64-setup.exe` is submitted to SignPath as a second verified workflow artefact.
- **Private Key Custody:** Private signing keys remain inside SignPath's Hardware Security Module (HSM) infrastructure and are never accessible to maintainers or CI runners.

---

## 4. Team Roles and Responsibilities

All code changes are committed through pull requests and verified by automated CI checks before merging into `main`:

- **Author / Committer:** `agregstrom-cmyk` — proposes changes via feature branches and pull requests.
- **Reviewer:** `agregstrom-cmyk` — reviews pull requests, unit test plans, and CI verification output prior to squash-merging into `main`.
- **Approver:** `agregstrom-cmyk` — sole maintainer authorised to cut release tags and approve SignPath signing requests (account protected with GitHub Multi-Factor Authentication).

---

## 5. Privacy & Security

- **Privacy Policy:** See [`PRIVACY.md`](PRIVACY.md). This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. EssayMap requires no personal data to use and passes no data out to external services (`default-src 'self'`, zero telemetry).
- **Vulnerability Reporting:** See [`SECURITY.md`](SECURITY.md) for instructions on reporting security issues.
