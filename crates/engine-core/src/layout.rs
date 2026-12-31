//! Block layout sederhana dengan keluaran teks.
//!
//! Batasan: margin belum collapsing, border belum ada,
//! `inline-block` diperlakukan seperti inline, dan setiap glyph selebar
//! setengah ukuran huruf blok yang memuatnya.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::css::computed::{Color, Display, Length, LineHeight, Style, TextAlign};
use crate::dom::{Document, NodeId, NodeKind};

/// Informasi gambar milik sebuah kotak. Style elemen inline belum dibawa.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paint {
    pub background: Color,
    pub color: Color,
    pub font_size: f64,
    pub line_height: f64,
    pub bold: bool,
    pub italic: bool,
    pub align: TextAlign,
    pub visible: bool,
}

impl Paint {
    fn from_style(style: &Style) -> Self {
        Self {
            background: style.background_color,
            color: style.color,
            font_size: style.font_size,
            line_height: match style.line_height {
                LineHeight::Normal => style.font_size * 1.2,
                LineHeight::Number(factor) => style.font_size * factor,
                LineHeight::Px(value) => value,
            },
            bold: style.font_weight >= 600,
            italic: style.italic,
            align: style.text_align,
            visible: style.visible,
        }
    }

    /// Lebar satu glyph pada model huruf sederhana.
    pub fn glyph_width(&self) -> f64 {
        (self.font_size / 2.0).max(1.0)
    }
}

/// Kotak blok. Posisi dan ukuran mencakup padding, tanpa margin.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutBox {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub lines: Vec<String>,
    pub paint: Paint,
    pub children: Vec<LayoutBox>,
}

/// Menyusun dokumen pada lebar viewport tertentu (piksel).
pub fn layout_document(
    document: &Document,
    styles: &BTreeMap<NodeId, Style>,
    viewport_width: f64,
) -> Option<LayoutBox> {
    let html = document
        .node(document.root())?
        .children
        .iter()
        .copied()
        .find(|id| styles.contains_key(id))?;
    if styles[&html].display == Display::None {
        return None;
    }
    let context = Context { document, styles };
    Some(context.block(html, 0.0, 0.0, viewport_width).0)
}

struct Context<'a> {
    document: &'a Document,
    styles: &'a BTreeMap<NodeId, Style>,
}

/// Keadaan penyusunan anak-anak sebuah blok.
struct Flow {
    x: f64,
    cursor: f64,
    width: f64,
    paint: Paint,
    /// Teks inline yang belum dipecah; `\n` menandai `<br>`.
    text: String,
    children: Vec<LayoutBox>,
}

impl Flow {
    /// Memecah teks inline tertunda menjadi kotak anonim.
    fn flush(&mut self) {
        let text = std::mem::take(&mut self.text);
        let lines = wrap(&text, (self.width / self.paint.glyph_width()) as usize);
        if lines.is_empty() {
            return;
        }
        let height = lines.len() as f64 * self.paint.line_height;
        self.children.push(LayoutBox {
            name: "#text".into(),
            x: self.x,
            y: self.cursor,
            width: self.width,
            height,
            lines,
            paint: Paint {
                background: Color::TRANSPARENT,
                ..self.paint
            },
            children: Vec::new(),
        });
        self.cursor += height;
    }
}

impl Context<'_> {
    /// Mengembalikan kotak beserta tinggi total termasuk margin vertikal.
    fn block(&self, id: NodeId, left: f64, top: f64, containing: f64) -> (LayoutBox, f64) {
        let style = &self.styles[&id];
        let resolve = |length: Length| match length {
            Length::Px(value) => value,
            Length::Percent(value) => containing * value / 100.0,
            Length::Auto => 0.0,
        };
        let [margin_top, margin_right, margin_bottom, margin_left] = style.margin.map(resolve);
        let [pad_top, pad_right, pad_bottom, pad_left] = style.padding.map(resolve);

        let (content_width, offset) = match style.width {
            Length::Auto => {
                let used = margin_left + margin_right + pad_left + pad_right;
                ((containing - used).max(0.0), margin_left)
            }
            width => {
                let width = resolve(width);
                let free = containing - width - pad_left - pad_right;
                let offset = match (style.margin[3], style.margin[1]) {
                    (Length::Auto, Length::Auto) => (free / 2.0).max(0.0),
                    (Length::Auto, _) => (free - margin_right).max(0.0),
                    _ => margin_left,
                };
                (width, offset)
            }
        };

        let x = left + offset;
        let y = top + margin_top;
        let mut flow = Flow {
            x: x + pad_left,
            cursor: y + pad_top,
            width: content_width,
            paint: Paint::from_style(style),
            text: String::new(),
            children: Vec::new(),
        };
        self.children(id, &mut flow);
        flow.flush();

        let content_height = match style.height {
            Length::Px(value) => value,
            _ => flow.cursor - y - pad_top,
        };
        let height = pad_top + content_height + pad_bottom;
        let name = match self.document.node(id).map(|node| &node.kind) {
            Some(NodeKind::Element { name, .. }) => name.clone(),
            _ => String::new(),
        };
        let layout = LayoutBox {
            name,
            x,
            y,
            width: pad_left + content_width + pad_right,
            height,
            lines: Vec::new(),
            paint: Paint::from_style(style),
            children: flow.children,
        };
        (layout, margin_top + height + margin_bottom)
    }

    fn children(&self, id: NodeId, flow: &mut Flow) {
        let Some(node) = self.document.node(id) else {
            return;
        };
        for &child in &node.children {
            match self.document.node(child).map(|node| &node.kind) {
                Some(NodeKind::Text(text)) => flow.text.push_str(&text.replace('\n', " ")),
                Some(NodeKind::Element { name, .. }) => match self.styles[&child].display {
                    Display::None => {}
                    Display::Block => {
                        flow.flush();
                        let (layout, outer) = self.block(child, flow.x, flow.cursor, flow.width);
                        flow.cursor += outer;
                        flow.children.push(layout);
                    }
                    Display::Inline | Display::InlineBlock if name == "br" => {
                        flow.text.push('\n');
                    }
                    Display::Inline | Display::InlineBlock => self.children(child, flow),
                },
                _ => {}
            }
        }
    }
}

/// Pemenggalan per kata; kata yang lebih panjang dari baris dibiarkan utuh.
fn wrap(text: &str, columns: usize) -> Vec<String> {
    let mut lines = Vec::new();
    if text.trim().is_empty() && !text.contains('\n') {
        return lines;
    }
    for segment in text.split('\n') {
        let mut line = String::new();
        for word in segment.split_whitespace() {
            let length = line.chars().count();
            if length > 0 && length + 1 + word.chars().count() > columns {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(line);
    }
    lines
}

/// Membulatkan ke dua desimal agar keluaran mudah dibaca.
fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// Representasi teks pohon kotak untuk pengujian dan CLI.
pub fn dump(layout: &LayoutBox) -> String {
    let mut output = String::new();
    let mut pending = vec![(layout, 0)];
    while let Some((item, depth)) = pending.pop() {
        let indent = "  ".repeat(depth);
        let _ = writeln!(
            output,
            "{indent}{} x={} y={} w={} h={}",
            item.name,
            round(item.x),
            round(item.y),
            round(item.width),
            round(item.height)
        );
        for line in &item.lines {
            let _ = writeln!(output, "{indent}  \"{line}\"");
        }
        pending.extend(item.children.iter().rev().map(|child| (child, depth + 1)));
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::computed::compute_styles;
    use crate::html::tree_builder::parse_html;

    fn render(html: &str, width: f64) -> String {
        let document = parse_html(html);
        let styles = compute_styles(&document, &[]);
        dump(&layout_document(&document, &styles, width).unwrap())
    }

    #[test]
    fn stacks_blocks_with_margin_and_padding() {
        let output = render(
            "<style>body{margin:10px} div{padding:5px; height:20px}</style><div></div><div></div>",
            200.0,
        );
        assert_eq!(
            output,
            "html x=0 y=0 w=200 h=80\n  body x=10 y=10 w=180 h=60\n    \
             div x=10 y=10 w=180 h=30\n    div x=10 y=40 w=180 h=30\n"
        );
    }

    #[test]
    fn wraps_inline_text_and_skips_hidden_elements() {
        let output = render(
            "<style>body{margin:0; font-size:10px; line-height:12px}</style>\
             satu <b>dua</b> tiga<br>empat<span style='display:none'>x</span>",
            20.0,
        );
        assert!(output.contains("\"satu\"\n"));
        assert!(output.contains("\"dua\"\n"));
        assert!(output.contains("\"tiga\"\n"));
        assert!(output.contains("\"empat\"\n"));
        assert!(!output.contains("empatx"));
        assert!(output.contains("body x=0 y=0 w=20 h=48"));
    }

    #[test]
    fn centers_fixed_width_block() {
        let output = render(
            "<style>body{margin:0} div{width:50px; margin:0 auto}</style><div></div>",
            200.0,
        );
        assert!(output.contains("div x=75 y=0 w=50 h=0"));
    }
}
