//! PNG visual mind map exporter with 1x/2x/3x scaling and optional transparency.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::export::ExportReport;
use crate::export::docx::ExportError;
use crate::layout::{LayoutConfig, compute_radial_layout};
use crate::model::{Edge, MapDocument};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PngExportOptions {
    pub scale: u8,
    pub transparent_background: bool,
}

impl Default for PngExportOptions {
    fn default() -> Self {
        Self {
            scale: 1,
            transparent_background: false,
        }
    }
}

struct RgbaCanvas {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
}

impl RgbaCanvas {
    fn new(width: u32, height: u32, bg: [u8; 4]) -> Self {
        let pixels = bg.repeat((width as usize) * (height as usize));
        Self {
            pixels,
            width,
            height,
        }
    }

    fn set_pixel(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x < 0 || y < 0 || (x as u32) >= self.width || (y as u32) >= self.height {
            return;
        }
        let idx = ((y as u32 * self.width + x as u32) * 4) as usize;
        self.pixels[idx..idx + 4].copy_from_slice(&rgba);
    }

    fn draw_line(&mut self, from: (i32, i32), to: (i32, i32), rgba: [u8; 4], thickness: i32) {
        let (mut x0, mut y0) = from;
        let (x1, y1) = to;
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        loop {
            for ox in 0..thickness {
                for oy in 0..thickness {
                    self.set_pixel(x0 + ox, y0 + oy, rgba);
                }
            }
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    fn draw_rect(
        &mut self,
        origin: (i32, i32),
        size: (i32, i32),
        fill: [u8; 4],
        border: [u8; 4],
        border_px: i32,
    ) {
        let (x, y) = origin;
        let (w, h) = size;
        for py in y..(y + h) {
            for px in x..(x + w) {
                let is_border = px < x + border_px
                    || px >= x + w - border_px
                    || py < y + border_px
                    || py >= y + h - border_px;
                self.set_pixel(px, py, if is_border { border } else { fill });
            }
        }
    }
}

pub fn export_png_bytes(
    doc: &MapDocument,
    options: &PngExportOptions,
) -> Result<(Vec<u8>, ExportReport), ExportError> {
    let layout = compute_radial_layout(doc, &LayoutConfig::default());
    if layout.nodes.is_empty() {
        return Err(ExportError::InvalidDocument(
            "document has no visible nodes to render".to_string(),
        ));
    }

    let scale = options.scale.clamp(1, 3) as u32;
    let margin = 40.0_f64;

    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for node in &layout.nodes {
        min_x = min_x.min(node.bounds.x);
        min_y = min_y.min(node.bounds.y);
        max_x = max_x.max(node.bounds.x + node.bounds.width);
        max_y = max_y.max(node.bounds.y + node.bounds.height);
    }

    let base_w = ((max_x - min_x) + margin * 2.0).ceil().max(64.0) as u32;
    let base_h = ((max_y - min_y) + margin * 2.0).ceil().max(64.0) as u32;
    let width = base_w * scale;
    let height = base_h * scale;

    let bg = if options.transparent_background {
        [0u8, 0, 0, 0]
    } else {
        [255u8, 255, 255, 255]
    };

    let mut canvas = RgbaCanvas::new(width, height, bg);

    let offset_x = margin - min_x;
    let offset_y = margin - min_y;
    let pos_by_id: HashMap<&str, (i32, i32)> = layout
        .nodes
        .iter()
        .map(|n| {
            let cx = ((n.bounds.center_x() + offset_x) * f64::from(scale)).round() as i32;
            let cy = ((n.bounds.center_y() + offset_y) * f64::from(scale)).round() as i32;
            (n.node_id.as_str(), (cx, cy))
        })
        .collect();

    // Draw visible connectors.
    for edge in &doc.edges {
        if let Edge::Child { source, target, .. } = edge
            && let (Some(&from), Some(&to)) = (
                pos_by_id.get(source.as_str()),
                pos_by_id.get(target.as_str()),
            )
        {
            canvas.draw_line(from, to, [148, 163, 184, 255], (2 * scale) as i32);
        }
    }

    // Draw visible node cards (notes intentionally excluded from PNG visual export).
    for node in &layout.nodes {
        let rx = ((node.bounds.x + offset_x) * f64::from(scale)).round() as i32;
        let ry = ((node.bounds.y + offset_y) * f64::from(scale)).round() as i32;
        let rw = (node.bounds.width * f64::from(scale)).round() as i32;
        let rh = (node.bounds.height * f64::from(scale)).round() as i32;
        let border = if node.is_detached {
            [100, 116, 139, 255]
        } else {
            [29, 78, 216, 255]
        };
        canvas.draw_rect(
            (rx, ry),
            (rw, rh),
            [248, 250, 252, 255],
            border,
            (2 * scale) as i32,
        );
    }

    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| ExportError::Xml(e.to_string()))?;
        writer
            .write_image_data(&canvas.pixels)
            .map_err(|e| ExportError::Xml(e.to_string()))?;
    }

    let exported_nodes = layout.nodes.len();
    let summary = format!(
        "Exported {exported_nodes} visible nodes to PNG ({width}×{height}, {scale}×) successfully."
    );
    Ok((
        out,
        ExportReport {
            exported_nodes,
            warnings: Vec::new(),
            summary,
        },
    ))
}
