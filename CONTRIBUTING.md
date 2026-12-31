# Contributing to EssayMap

## Mandatory Test-Driven Development (TDD) Process

EssayMap follows strict Test-Driven Development across both the Rust core (`crates/essaymap-core`, `src-tauri`) and the TypeScript/React frontend (`ui`):

1. **Test Plan First:** Before writing any production code for a milestone or feature, write and review a unit/integration test plan traced to PRD requirements.
2. **Red Phase:** Author the failing tests first and run them to confirm they fail for the expected reason.
3. **Green Phase:** Write the minimal, clean implementation required to make all tests pass.
4. **Refactor & Verify:** Refactor with all tests passing. Every commit must pass:
   - `cargo test`
   - `cargo clippy --all-targets -- -D warnings`
   - `npm --prefix ui test`
   - `npm --prefix ui run typecheck`

## Language & Accessibility Standards

- All user-facing strings live in `ui/src/i18n/` using **UK English** (`en-GB`).
- All UI features must meet **WCAG 2.2 Level AA** and remain fully keyboard operable.
