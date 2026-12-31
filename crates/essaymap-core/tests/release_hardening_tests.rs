use std::fs;
use std::path::PathBuf;

use serde_json::Value;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn m8_rel_01_verifies_offline_only_config_per_user_nsis_and_file_association() {
    let root = workspace_root();

    // 1. Workspace Cargo.toml: v1.0.0, zero HTTP/telemetry crates.
    let cargo_toml = fs::read_to_string(root.join("Cargo.toml")).expect("read Cargo.toml");
    assert!(
        cargo_toml.contains(r#"version = "1.0.0""#),
        "workspace version must be 1.0.0 for EssayMap 1.0 release"
    );
    for forbidden in ["reqwest", "hyper", "sentry", "opentelemetry", "posthog"] {
        assert!(
            !cargo_toml.contains(forbidden),
            "forbidden network/telemetry crate '{forbidden}' found in Cargo.toml"
        );
    }

    // 2. Tauri config: v1.0.0, offline CSP, per-user NSIS, .essaymap file association.
    let tauri_raw =
        fs::read_to_string(root.join("src-tauri/tauri.conf.json")).expect("read tauri.conf.json");
    let tauri_cfg: Value = serde_json::from_str(&tauri_raw).expect("valid tauri.conf.json");
    assert_eq!(tauri_cfg["version"], "1.0.0");

    let csp = tauri_cfg["app"]["security"]["csp"]
        .as_str()
        .expect("csp string");
    assert!(csp.contains("default-src 'self'"));
    assert!(!csp.contains("http://"));

    assert_eq!(
        tauri_cfg["bundle"]["windows"]["nsis"]["installMode"],
        "currentUser"
    );

    let associations = tauri_cfg["bundle"]["fileAssociations"]
        .as_array()
        .expect("bundle.fileAssociations must register .essaymap");
    assert!(
        associations.iter().any(|assoc| {
            assoc["ext"]
                .as_array()
                .is_some_and(|exts| exts.iter().any(|e| e == "essaymap"))
        }),
        "fileAssociations must include 'essaymap' extension"
    );

    // 3. Capabilities: strictly offline with no HTTP/remote permissions.
    let cap_raw = fs::read_to_string(root.join("src-tauri/capabilities/default.json"))
        .expect("read capabilities/default.json");
    assert!(!cap_raw.contains("http:"));
    assert!(!cap_raw.contains("fetch"));
}

#[test]
fn m8_rel_02_verifies_licences_qa_checklists_and_signpath_release_workflow() {
    let root = workspace_root();

    let license = fs::read_to_string(root.join("LICENSE")).expect("root LICENSE must exist");
    assert!(license.contains("MIT License"));

    let notices = fs::read_to_string(root.join("THIRD_PARTY_NOTICES.md"))
        .expect("THIRD_PARTY_NOTICES.md must exist");
    assert!(notices.contains("OpenDyslexic"));
    assert!(notices.contains("SIL Open Font License"));
    assert!(notices.contains("1.1"));

    let qa = fs::read_to_string(root.join("docs/QA_CHECKLIST_ACCESSIBILITY_AND_WORD.md"))
        .expect("QA checklist must exist");
    assert!(qa.contains("NVDA"));
    assert!(qa.contains("Windows Narrator"));
    assert!(qa.contains("Word 2021"));
    assert!(qa.contains("High Contrast"));

    let release_doc = fs::read_to_string(root.join("docs/RELEASE_AND_SIGNING.md"))
        .expect("RELEASE_AND_SIGNING.md must exist");
    assert!(release_doc.contains("SignPath"));
    assert!(release_doc.contains("currentUser"));

    let release_yml = fs::read_to_string(root.join(".github/workflows/release.yml"))
        .expect(".github/workflows/release.yml must exist");
    assert!(release_yml.contains("SignPath") || release_yml.contains("signpath"));
    assert!(release_yml.contains("nsis"));
}
