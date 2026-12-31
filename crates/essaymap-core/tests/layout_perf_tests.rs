use std::time::Instant;

use essaymap_core::export::docx::{DocxExportOptions, export_docx_bytes};
use essaymap_core::invariants::validate_invariants;
use essaymap_core::layout::{
    LayoutConfig, MAX_ZOOM, MIN_ZOOM, Rect, compute_fit_viewport, compute_focus_viewport,
    compute_radial_layout, query_visible_in_rect, set_node_collapsed,
};
use essaymap_core::model::{Edge, LayoutMode, MapDocument, Node};
use essaymap_core::ops::add_child;
use essaymap_core::package::{SaveOptions, load_package, save_package};
use serde_json::Map;
use tempfile::tempdir;

fn build_large_map(total_nodes: usize) -> MapDocument {
    let mut doc = MapDocument::new_essay("5,000-Node Essay Stress Test");
    doc.nodes.reserve(total_nodes);
    doc.edges.reserve(total_nodes);

    let mut parent_counts = vec![0u32; total_nodes];
    for idx in 1..total_nodes {
        let parent_idx = (idx - 1) / 5;
        let parent_id = if parent_idx == 0 {
            "n_root".to_string()
        } else {
            format!("n_{parent_idx}")
        };
        let node_id = format!("n_{idx}");
        let order = parent_counts[parent_idx];
        parent_counts[parent_idx] += 1;

        doc.nodes.push(Node {
            id: node_id.clone(),
            text: format!("Essay point {idx}"),
            rich_text: None,
            note: None,
            note_rich_text: None,
            links: None,
            attachments: None,
            icon: None,
            style: None,
            metadata: None,
            position: None,
            layout_mode: Some(LayoutMode::Automatic),
            extra: Map::new(),
        });
        doc.edges.push(Edge::Child {
            id: format!("e_{idx}"),
            source: parent_id,
            target: node_id,
            order,
        });
    }
    doc
}

#[test]
fn m3_perf_01_toggle_collapse_updates_view_state_without_mutating_content() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let _a1 = add_child(&mut doc, &a, "A1").unwrap();
    let nodes_before = doc.nodes.clone();
    let edges_before = doc.edges.clone();

    set_node_collapsed(&mut doc, &a, true).unwrap();
    set_node_collapsed(&mut doc, &a, true).unwrap();
    assert_eq!(
        doc.view
            .as_ref()
            .unwrap()
            .collapsed_node_ids
            .as_ref()
            .unwrap(),
        &vec![a.clone()]
    );
    assert_eq!(doc.nodes, nodes_before);
    assert_eq!(doc.edges, edges_before);

    set_node_collapsed(&mut doc, &a, false).unwrap();
    assert!(
        doc.view
            .as_ref()
            .unwrap()
            .collapsed_node_ids
            .as_ref()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn m3_perf_02_compute_fit_viewport_frames_all_visible_nodes_within_bounds() {
    let doc = build_large_map(40);
    let layout = compute_radial_layout(&doc, &LayoutConfig::default());

    for (vw, vh) in [(1366.0, 768.0), (1920.0, 1080.0)] {
        let tf = compute_fit_viewport(&layout, vw, vh, 32.0);
        assert!(tf.zoom >= MIN_ZOOM && tf.zoom <= MAX_ZOOM);

        for node in &layout.nodes {
            let left = node.bounds.x * tf.zoom + tf.viewport.x;
            let right = (node.bounds.x + node.bounds.width) * tf.zoom + tf.viewport.x;
            let top = node.bounds.y * tf.zoom + tf.viewport.y;
            let bottom = (node.bounds.y + node.bounds.height) * tf.zoom + tf.viewport.y;

            assert!(
                left >= -1.0 && right <= vw + 1.0,
                "node {} x out of [{vw}]",
                node.node_id
            );
            assert!(
                top >= -1.0 && bottom <= vh + 1.0,
                "node {} y out of [{vh}]",
                node.node_id
            );
        }
    }
}

#[test]
fn m3_perf_03_compute_focus_viewport_centres_selected_node() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let a1 = add_child(&mut doc, &a, "Target Grandchild").unwrap();
    let layout = compute_radial_layout(&doc, &LayoutConfig::default());

    let tf = compute_focus_viewport(&layout, &a1, 1280.0, 720.0, 1.5).expect("focus viewport");
    let target = layout.node(&a1).unwrap();
    let screen_x = target.position.x * tf.zoom + tf.viewport.x;
    let screen_y = target.position.y * tf.zoom + tf.viewport.y;

    assert!((screen_x - 640.0).abs() < 1e-6);
    assert!((screen_y - 360.0).abs() < 1e-6);
}

#[test]
fn m3_perf_04_viewport_culling_returns_only_intersecting_visible_nodes_and_edges() {
    let doc = build_large_map(500);
    let layout = compute_radial_layout(&doc, &LayoutConfig::default());

    let small_rect = Rect {
        x: -250.0,
        y: -150.0,
        width: 500.0,
        height: 300.0,
    };
    let culled = query_visible_in_rect(&doc, &layout, &small_rect);

    assert!(
        !culled.nodes.is_empty(),
        "root area must contain visible nodes"
    );
    assert!(
        culled.nodes.len() < 100,
        "culling must significantly filter 500 nodes, got {}",
        culled.nodes.len()
    );
    for node in &culled.nodes {
        assert!(node.bounds.intersects(&small_rect, 0.0));
    }
}

#[test]
fn m3_perf_05_five_thousand_node_radial_layout_and_culling_meet_performance_targets() {
    let doc = build_large_map(5_000);
    let cfg = LayoutConfig::default();

    let start_layout = Instant::now();
    let layout = compute_radial_layout(&doc, &cfg);
    let layout_elapsed = start_layout.elapsed();

    assert_eq!(layout.nodes.len(), 5_000);
    assert!(
        layout_elapsed.as_secs_f64() < 2.0,
        "5,000-node radial layout took {layout_elapsed:?} (must be < 2 s even in debug)"
    );

    let viewport_rect = Rect {
        x: -600.0,
        y: -400.0,
        width: 1200.0,
        height: 800.0,
    };
    let start_cull = Instant::now();
    let culled = query_visible_in_rect(&doc, &layout, &viewport_rect);
    let cull_elapsed = start_cull.elapsed();

    assert!(!culled.nodes.is_empty());
    assert!(
        cull_elapsed.as_millis() < 33,
        "5,000-node viewport culling took {cull_elapsed:?} (exceeds 33 ms / 30 fps frame budget)"
    );
}

#[test]
fn m3_perf_06_five_thousand_node_package_open_and_docx_export_stay_within_envelope() {
    let doc = build_large_map(5_000);
    validate_invariants(&doc).unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path().join("large_5000.essaymap");
    save_package(&doc, &path, &SaveOptions::default()).unwrap();

    let start_open = Instant::now();
    let loaded = load_package(&path).unwrap();
    let open_elapsed = start_open.elapsed();
    assert_eq!(loaded.document.nodes.len(), 5_000);
    assert!(
        open_elapsed.as_secs_f64() < 5.0,
        "opening 5,000-node package took {open_elapsed:?} (PRD §9.4 target < 5 s)"
    );

    let start_docx = Instant::now();
    let docx_bytes = export_docx_bytes(&loaded.document, &DocxExportOptions::default()).unwrap();
    let docx_elapsed = start_docx.elapsed();
    assert!(!docx_bytes.is_empty());
    assert!(
        docx_elapsed.as_secs_f64() < 10.0,
        "exporting 5,000-node DOCX took {docx_elapsed:?} (PRD §9.4 target < 10 s)"
    );
}
