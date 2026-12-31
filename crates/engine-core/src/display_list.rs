//! Display list netral platform dan keluaran SVG.

use std::fmt::Write;

use crate::css::computed::{Color, TextAlign};
use crate::layout::LayoutBox;

#[derive(Debug, Clone, PartialEq)]
pub enum DisplayItem {
    Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        color: Color,
    },
    Text {
        x: f64,
        /// Garis dasar teks.
        y: f64,
        /// Lebar teks menurut layout; backend harus menyesuaikan glyph ke sini.
        width: f64,
        text: String,
        color: Color,
        font_size: f64,
        bold: bool,
        italic: bool,
    },
}

/// Mengubah pohon kotak menjadi perintah gambar, urut dari belakang ke depan.
pub fn build_display_list(root: &LayoutBox) -> Vec<DisplayItem> {
    let mut items = Vec::new();
    let mut pending = vec![root];

    while let Some(layout) = pending.pop() {
        let paint = layout.paint;
        if paint.visible {
            if paint.background.a > 0 && layout.width > 0.0 && layout.height > 0.0 {
                items.push(DisplayItem::Rect {
                    x: layout.x,
                    y: layout.y,
                    width: layout.width,
                    height: layout.height,
                    color: paint.background,
                });
            }
            for (index, line) in layout.lines.iter().enumerate() {
                if line.is_empty() {
                    continue;
                }
                let width = line.chars().count() as f64 * paint.glyph_width();
                let free = (layout.width - width).max(0.0);
                let offset = match paint.align {
                    TextAlign::Center => free / 2.0,
                    TextAlign::Right => free,
                    TextAlign::Left | TextAlign::Justify => 0.0,
                };
                // Garis dasar diperkirakan pada 0,8 em di tengah tinggi baris.
                let top = layout.y + index as f64 * paint.line_height;
                let baseline =
                    top + (paint.line_height - paint.font_size) / 2.0 + paint.font_size * 0.8;
                items.push(DisplayItem::Text {
                    x: layout.x + offset,
                    y: baseline,
                    width,
                    text: line.clone(),
                    color: paint.color,
                    font_size: paint.font_size,
                    bold: paint.bold,
                    italic: paint.italic,
                });
            }
        }
        pending.extend(layout.children.iter().rev());
    }

    items
}

/// Membuat dokumen SVG berlatar putih dari display list.
pub fn to_svg(items: &[DisplayItem], width: f64, height: f64) -> String {
    let height = height.max(1.0);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" \
         viewBox=\"0 0 {width} {height}\">\n<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n"
    );
    for item in items {
        match item {
            DisplayItem::Rect {
                x,
                y,
                width,
                height,
                color,
            } => {
                let _ = writeln!(
                    svg,
                    "<rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\" {}/>",
                    fill(*color)
                );
            }
            DisplayItem::Text {
                x,
                y,
                width,
                text,
                color,
                font_size,
                bold,
                italic,
            } => {
                let weight = if *bold { "bold" } else { "normal" };
                let style = if *italic { "italic" } else { "normal" };
                let _ = writeln!(
                    svg,
                    "<text x=\"{x}\" y=\"{y}\" textLength=\"{width}\" lengthAdjust=\"spacingAndGlyphs\" \
                     font-family=\"monospace\" font-size=\"{font_size}\" font-weight=\"{weight}\" \
                     font-style=\"{style}\" {}>{}</text>",
                    fill(*color),
                    escape(text)
                );
            }
        }
    }
    svg.push_str("</svg>\n");
    svg
}

fn fill(color: Color) -> String {
    format!("fill=\"#{:02x}{:02x}{:02x}\"", color.r, color.g, color.b)
}

fn escape(text: &str) -> String {
    text.chars()
        // Karakter kontrol tidak sah di XML.
        .filter(|ch| !ch.is_control())
        .map(|ch| match ch {
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            _ => ch.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::computed::compute_styles;
    use crate::html::tree_builder::parse_html;
    use crate::layout::layout_document;

    fn items(html: &str) -> Vec<DisplayItem> {
        let document = parse_html(html);
        let styles = compute_styles(&document, &[]);
        build_display_list(&layout_document(&document, &styles, 100.0).unwrap())
    }

    #[test]
    fn paints_background_before_centered_text() {
        let list = items(
            "<style>body{margin:0} div{background-color:red; font-size:10px; text-align:center}</style>\
             <div>ab</div>",
        );
        assert!(matches!(list[0], DisplayItem::Rect { width, .. } if width == 100.0));
        assert!(
            matches!(list[1], DisplayItem::Text { x, width, .. } if x == 45.0 && width == 10.0)
        );
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn skips_hidden_boxes_and_escapes_svg() {
        let list = items("<p style='visibility:hidden'>x</p><p>a &lt; b</p>");
        assert_eq!(list.len(), 1);
        assert!(to_svg(&list, 100.0, 50.0).contains(">a &lt; b</text>"));
    }
}
