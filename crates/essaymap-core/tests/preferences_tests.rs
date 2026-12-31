use essaymap_core::invariants::validate_invariants;
use essaymap_core::model::{MapDocument, NodeStyle};
use essaymap_core::preferences::{
    AppPreferences, DEFAULT_FALLBACK_FONT, OPEN_DYSLEXIC_FONT, ShortcutAction, ShortcutContext,
    ShortcutRegistry, ThemeMode, ViewPreference, load_preferences, save_preferences,
};
use tempfile::tempdir;

#[test]
fn m4_pref_01_default_preferences_match_prd_accessibility_and_uk_defaults() {
    let prefs = AppPreferences::default();
    assert_eq!(prefs.theme, ThemeMode::Light);
    assert_eq!(prefs.content_font, DEFAULT_FALLBACK_FONT);
    assert_eq!(prefs.fallback_font, DEFAULT_FALLBACK_FONT);
    assert_eq!(prefs.text_scale_percent, 100);
    assert_eq!(prefs.delete_confirm_threshold, 1);
    assert!(prefs.inspector_open);
    assert!(prefs.tab_strip_expanded);
    assert_eq!(prefs.default_view_mode, ViewPreference::Map);
    assert_eq!(prefs.window_width, 1280);
    assert_eq!(prefs.window_height, 800);
}

#[test]
fn m4_pref_02_preferences_persist_and_reload_atomically_across_sessions() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("preferences.json");

    let mut prefs = AppPreferences {
        theme: ThemeMode::Dark,
        text_scale_percent: 200,
        delete_confirm_threshold: 4,
        inspector_open: false,
        default_view_mode: ViewPreference::Outline,
        window_width: 1920,
        window_height: 1080,
        ..AppPreferences::default()
    };
    prefs.set_content_font(OPEN_DYSLEXIC_FONT);
    prefs
        .shortcuts
        .rebind(ShortcutAction::ToggleView, "Ctrl+Shift+V")
        .unwrap();

    save_preferences(&prefs, &path).unwrap();
    assert!(!path.with_extension("json.tmp").exists());

    let reloaded = load_preferences(&path).unwrap();
    assert_eq!(reloaded, prefs);
}

#[test]
fn m4_pref_03_default_shortcuts_cover_all_prd_section_5_5_actions() {
    let reg = ShortcutRegistry::default();
    let required = [
        (ShortcutAction::NewMap, "Ctrl+N"),
        (ShortcutAction::OpenMap, "Ctrl+O"),
        (ShortcutAction::SaveMap, "Ctrl+S"),
        (ShortcutAction::CloseTab, "Ctrl+W"),
        (ShortcutAction::NextTab, "Ctrl+Tab"),
        (ShortcutAction::PreviousTab, "Ctrl+Shift+Tab"),
        (ShortcutAction::AddChild, "Tab"),
        (ShortcutAction::AddSibling, "Enter"),
        (ShortcutAction::EditNode, "F2"),
        (ShortcutAction::CancelEdit, "Escape"),
        (ShortcutAction::Indent, "Tab"),
        (ShortcutAction::Outdent, "Shift+Tab"),
        (ShortcutAction::MoveSiblingUp, "Alt+Up"),
        (ShortcutAction::MoveSiblingDown, "Alt+Down"),
        (ShortcutAction::Copy, "Ctrl+C"),
        (ShortcutAction::Cut, "Ctrl+X"),
        (ShortcutAction::Paste, "Ctrl+V"),
        (ShortcutAction::Undo, "Ctrl+Z"),
        (ShortcutAction::Redo, "Ctrl+Y"),
        (ShortcutAction::Find, "Ctrl+F"),
        (ShortcutAction::ToggleView, "Ctrl+Shift+O"),
        (ShortcutAction::ZoomIn, "Ctrl+Plus"),
        (ShortcutAction::ZoomOut, "Ctrl+Minus"),
        (ShortcutAction::FitMap, "Ctrl+0"),
    ];

    for (action, expected_keys) in required {
        let binding = reg
            .binding_for(action)
            .unwrap_or_else(|| panic!("missing default shortcut for {action:?}"));
        assert_eq!(binding.keys, expected_keys, "mismatch for {action:?}");
    }
}

#[test]
fn m4_pref_04_customising_shortcut_detects_and_explains_conflicts() {
    let mut reg = ShortcutRegistry::default();
    let conflict = reg
        .rebind(ShortcutAction::SaveMap, "ctrl+o")
        .expect_err("Ctrl+O conflicts with OpenMap");

    assert_eq!(conflict.action, ShortcutAction::SaveMap);
    assert_eq!(conflict.conflicting_action, ShortcutAction::OpenMap);
    assert!(
        !conflict.message.trim().is_empty(),
        "conflict must include a clear explanation"
    );
    // Original binding remains intact after failed rebind.
    assert_eq!(
        reg.binding_for(ShortcutAction::SaveMap).unwrap().keys,
        "Ctrl+S"
    );
}

#[test]
fn m4_pref_05_non_conflicting_context_scoped_shortcuts_are_allowed() {
    let mut reg = ShortcutRegistry::default();
    assert_eq!(
        reg.binding_for(ShortcutAction::AddChild).unwrap().context,
        ShortcutContext::MapView
    );
    assert_eq!(
        reg.binding_for(ShortcutAction::Indent).unwrap().context,
        ShortcutContext::OutlineView
    );
    assert_eq!(
        reg.binding_for(ShortcutAction::AddChild).unwrap().keys,
        "Tab"
    );
    assert_eq!(reg.binding_for(ShortcutAction::Indent).unwrap().keys, "Tab");

    reg.rebind(ShortcutAction::AddParent, "Ctrl+Shift+P")
        .expect("unused binding should succeed");
    assert_eq!(
        reg.binding_for(ShortcutAction::AddParent).unwrap().keys,
        "Ctrl+Shift+P"
    );
}

#[test]
fn m4_pref_06_open_dyslexic_font_selection_preserves_declared_fallback_and_content() {
    let mut prefs = AppPreferences::default();
    prefs.set_content_font(OPEN_DYSLEXIC_FONT);
    assert_eq!(prefs.content_font, OPEN_DYSLEXIC_FONT);
    assert_eq!(prefs.fallback_font, DEFAULT_FALLBACK_FONT);

    let mut doc = MapDocument::new_essay("Accessible Essay");
    doc.nodes[0].style = Some(NodeStyle {
        font_family: Some(prefs.content_font.clone()),
        fallback_font: Some(prefs.fallback_font.clone()),
        ..Default::default()
    });
    validate_invariants(&doc).unwrap();
    assert_eq!(doc.nodes[0].text, "Accessible Essay");
}
