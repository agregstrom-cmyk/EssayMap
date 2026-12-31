# EssayMap 1.0 — Accessibility & Microsoft Word 2021+ Manual QA Checklist

This checklist complements EssayMap's 212 automated unit, integration, performance, and `axe-core` WCAG 2.2 AA tests with human assistive-technology and Word desktop verification before tagging a public release.

## 1. Screen Reader Verification (NVDA & Windows Narrator)

### Environment
- Windows 11 64-bit (x64)
- **NVDA** (latest stable) and **Windows Narrator** (built-in)
- Display scaling tested at **100%**, **150%**, and **200%**

### Checklist
- [ ] **Five Landmarks Announced:** Ribbon (`banner`), Open Maps (`navigation`), Workspace (`main`), Node Inspector (`complementary`), Status Bar (`contentinfo`).
- [ ] **Outline View Linear Essay Workflow (AT-07):**
  - Switch to Outline View via `Ctrl+Shift+O`.
  - Navigate nodes with `ArrowUp` / `ArrowDown`; verify NVDA and Windows Narrator announce **node text, hierarchy level, sibling position (e.g. "Level 2, item 1 of 3"), curated icon label, "Has notes", and "Detached"**.
  - Create child (`Insert`), edit (`F2`), commit (`Enter`), create sibling (`Enter`), indent (`Tab`), outdent (`Shift+Tab`), reorder (`Alt+Up`/`Alt+Down`), and undo (`Ctrl+Z`) purely by keyboard.
- [ ] **Detached Branches (`Unlinked ideas`):** Verify collapsible `Unlinked ideas` region announces expanded/collapsed state and allows reconnecting into the main tree.
- [ ] **Image Lightbox Modal:**
  - Verify attached images do **not** render inline on canvas nodes.
  - Activate the clickable image icon button in Node Inspector via `Enter`/`Space`.
  - Verify modal announces filename and image `alt` text, closes cleanly via the clickable Close button or `Escape`, and **restores focus back to the triggering image icon button**.
- [ ] **Modals & Focus Restoration:** Confirm Delete Branch dialog, Application Options (including Shortcut Customiser conflict alerts), Version History, Map Library, Export Map, Import Map, and About & Licences all trap/restore focus cleanly.

## 2. Visual Accessibility & Responsive Layouts

- [ ] **Themes:** Verify Light, Dark, and **Windows High Contrast** (`forced-colors: active` / High Contrast theme) maintain ≥ 4.5:1 normal text contrast and ≥ 3:1 focus indicators without relying on colour alone.
- [ ] **OpenDyslexic & 200% Text Enlargement:** Select `OpenDyslexic` and `200%` text size in Application Options; verify zero clipped text or inaccessible controls.
- [ ] **Resolutions:** Verify layout integrity at `1366×768` (overlay inspector), `1920×1080` (docked inspector), and `3840×1600`, plus compact `< 1200 px` icon tab strip and `"More commands"` overflow menu.

## 3. Microsoft Word 2021+ / Microsoft 365 Compatibility

- [ ] Open an exported **Essay outline** `.docx` in **Microsoft Word 2021+** or **Microsoft 365**:
  - Zero repair/corruption prompts on open.
  - Root renders with Word's genuine `Title` style; Levels 1–3 appear in Word's **Navigation Pane** as `Heading 1`, `Heading 2`, `Heading 3`.
  - Level 4+ renders as genuine Word multilevel bullets (`ListParagraph` + `numPr`) by default, and as `Heading 4–9` when opted in.
  - Default export inherits the active Word template font; opting into **Apply map font** applies `OpenDyslexic` cleanly.
  - Collapsed map descendants are present in the Word document.
- [ ] Open an exported **Bullet plan** `.docx` and **Selected branch** `.docx`; verify rebased `Title` and multilevel bullets.
- [ ] Open an export with **Include notes**, **Include images**, **Include cross-links**, and **Include detached branches** enabled; verify embedded images display cleanly with alt text and `"Unlinked ideas"` / `"Cross-links"` sections appear at the end.
