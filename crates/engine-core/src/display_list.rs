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
        if paint.visible && paint.background.a > 0 && layout.width > 0.0 && layout.height > 0.0 {
            items.push(DisplayItem::Rect {
                x: layout.x,
                y: layout.y,
                width: layout.width,
                height: layout.height,
                color: paint.background,
            });
        }
        if paint.visible {
            paint_border(layout, &mut items);
        }
        paint_lines(layout, &mut items);
        pending.extend(layout.children.iter().rev());
    }

    items
}

/// Menggambar tiap sisi border sebagai persegi panjang.
fn paint_border(layout: &LayoutBox, items: &mut Vec<DisplayItem>) {
    let edges = layout.paint.border.0;
    let [top, right, bottom, left] = layout.paint.border.widths();
    let (x, y, width, height) = (layout.x, layout.y, layout.width, layout.height);
    let inner = (height - top - bottom).max(0.0);
    let rects = [
        (x, y, width, top),
        (x + width - right, y + top, right, inner),
        (x, y + height - bottom, width, bottom),
        (x, y + top, left, inner),
    ];
    for (edge, (x, y, width, height)) in edges.iter().zip(rects) {
        let color = edge.color.unwrap_or(layout.paint.color);
        if width > 0.0 && height > 0.0 && color.a > 0 {
            items.push(DisplayItem::Rect {
                x,
                y,
                width,
                height,
                color,
            });
        }
    }
}

/// Menambahkan latar dan teks setiap potongan baris.
fn paint_lines(layout: &LayoutBox, items: &mut Vec<DisplayItem>) {
    let mut top = layout.y;
    for line in &layout.lines {
        let free = (layout.width - line.width()).max(0.0);
        let mut x = layout.x
            + match layout.paint.align {
                TextAlign::Center => free / 2.0,
                TextAlign::Right => free,
                TextAlign::Left | TextAlign::Justify => 0.0,
            };
        // Semua potongan berbagi garis dasar dari huruf terbesar.
        let largest = line
            .segments
            .iter()
            .map(|part| part.paint.font_size)
            .fold(0.0, f64::max);
        let baseline = top + (line.height - largest) / 2.0 + largest * 0.8;

        for part in &line.segments {
            let paint = part.paint;
            let width = part.width();
            if paint.visible {
                if paint.background.a > 0 {
                    items.push(DisplayItem::Rect {
                        x,
                        y: top,
                        width,
                        height: line.height,
                        color: paint.background,
                    });
                }
                items.push(DisplayItem::Text {
                    x,
                    y: baseline,
                    width,
                    text: part.text.clone(),
                    color: paint.color,
                    font_size: paint.font_size,
                    bold: paint.bold,
                    italic: paint.italic,
                });
            }
            x += width;
        }
        top += line.height;
    }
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
                    "<text xml:space=\"preserve\" x=\"{x}\" y=\"{y}\" textLength=\"{width}\" lengthAdjust=\"spacingAndGlyphs\" \
                     font-family=\"Liberation Sans, Arial, Helvetica, sans-serif\" font-size=\"{font_size}\" font-weight=\"{weight}\" \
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
    use crate::font::text_width;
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
        let expected = text_width("ab", 10.0, false);
        assert!(matches!(list[1], DisplayItem::Text { x, width, .. }
            if x == (100.0 - expected) / 2.0 && width == expected));
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn skips_hidden_boxes_and_escapes_svg() {
        let list = items("<p style='visibility:hidden'>x</p><p>a &lt; b</p>");
        assert_eq!(list.len(), 1);
        assert!(to_svg(&list, 100.0, 50.0).contains(">a &lt; b</text>"));
    }

    #[test]
    fn keeps_inline_styles_within_a_line() {
        let list = items(
            "<style>body{margin:0; font-size:10px} span{background-color:yellow}</style>\
             a<b>b</b> <span>c</span>",
        );
        let texts: Vec<_> = list
            .iter()
            .filter_map(|item| match item {
                DisplayItem::Text { x, text, bold, .. } => Some((*x, text.as_str(), *bold)),
                DisplayItem::Rect { .. } => None,
            })
            .collect();
        let a = text_width("a", 10.0, false);
        let b = a + text_width("b", 10.0, true);
        let c = b + text_width(" ", 10.0, false);
        assert_eq!(
            texts,
            [
                (0.0, "a", false),
                (a, "b", true),
                (b, " ", false),
                (c, "c", false)
            ]
        );
        assert!(list
            .iter()
            .any(|item| matches!(item, DisplayItem::Rect { x, .. } if *x == c)));
    }

    #[test]
    fn paints_each_border_side_with_its_color() {
        let list = items(
            "<style>body{margin:0} div{color:blue; height:10px; border:1px solid rgb(255, 0, 0); \
             border-left:4px solid; border-bottom-style:none}</style><div></div>",
        );
        let rects: Vec<_> = list
            .iter()
            .filter_map(|item| match item {
                DisplayItem::Rect { width, color, .. } => Some((*width, color.r, color.b)),
                DisplayItem::Text { .. } => None,
            })
            .collect();
        assert_eq!(rects, [(100.0, 255, 0), (1.0, 255, 0), (4.0, 0, 255)]);
    }
}
