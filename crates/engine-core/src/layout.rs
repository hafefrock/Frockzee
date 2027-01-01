//! Block layout sederhana dengan keluaran teks.
//!
//! Batasan: margin hanya collapsing antar-saudara (belum parent dan anak),
//! `inline-block` diperlakukan seperti inline, dan setiap glyph selebar
//! setengah ukuran hurufnya. Margin dan padding elemen inline diabaikan.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::css::border::Border;
use crate::css::computed::{Color, Display, Length, LineHeight, Style, TextAlign};
use crate::dom::{Document, NodeId, NodeKind};

/// Informasi gambar milik sebuah kotak atau potongan teks.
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
    /// Hanya digambar untuk kotak blok, bukan potongan teks.
    pub border: Border,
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
            border: style.border,
        }
    }

    /// Lebar satu glyph pada model huruf sederhana.
    pub fn glyph_width(&self) -> f64 {
        (self.font_size / 2.0).max(1.0)
    }
}

/// Potongan teks dengan gaya seragam dalam satu baris.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub text: String,
    pub paint: Paint,
}

impl Segment {
    pub fn width(&self) -> f64 {
        self.text.chars().count() as f64 * self.paint.glyph_width()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub segments: Vec<Segment>,
    pub height: f64,
}

impl Line {
    pub fn text(&self) -> String {
        self.segments
            .iter()
            .map(|part| part.text.as_str())
            .collect()
    }

    pub fn width(&self) -> f64 {
        self.segments.iter().map(Segment::width).sum()
    }
}

/// Isi inline yang belum dipecah menjadi baris.
enum Piece {
    Text(String, Paint),
    Break,
}

/// Kotak blok. Posisi dan ukuran mencakup padding dan border, tanpa margin.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutBox {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub lines: Vec<Line>,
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
    /// Margin bawah blok sebelumnya, kandidat untuk collapsing.
    margin: f64,
    pieces: Vec<Piece>,
    children: Vec<LayoutBox>,
}

impl Flow {
    /// Memecah teks inline tertunda menjadi kotak anonim.
    fn flush(&mut self) {
        let pieces = std::mem::take(&mut self.pieces);
        let lines = wrap(pieces, self.width, self.paint.line_height);
        if lines.is_empty() {
            return;
        }
        let height = lines.iter().map(|line| line.height).sum();
        self.children.push(LayoutBox {
            name: "#text".into(),
            x: self.x,
            y: self.cursor,
            width: self.width,
            height,
            lines,
            paint: Paint {
                background: Color::TRANSPARENT,
                border: Border::INITIAL,
                ..self.paint
            },
            children: Vec::new(),
        });
        self.cursor += height;
        // Teks memisahkan margin blok di atas dan di bawahnya.
        self.margin = 0.0;
    }
}

impl Context<'_> {
    /// Mengembalikan kotak beserta tinggi total termasuk margin vertikal.
    fn block(&self, id: NodeId, left: f64, top: f64, containing: f64) -> (LayoutBox, f64) {
        let style = &self.styles[&id];
        let resolve = |length| to_px(length, containing);
        let [margin_top, margin_right, margin_bottom, margin_left] = style.margin.map(resolve);
        let [pad_top, pad_right, pad_bottom, pad_left] = style.padding.map(resolve);

        let [line_top, line_right, line_bottom, line_left] = style.border.widths();
        // Ruang horizontal di sekeliling konten.
        let frame = pad_left + pad_right + line_left + line_right;

        let (content_width, offset) = match style.width {
            Length::Auto => {
                let used = margin_left + margin_right + frame;
                ((containing - used).max(0.0), margin_left)
            }
            width => {
                let width = resolve(width);
                let free = containing - width - frame;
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
            x: x + line_left + pad_left,
            cursor: y + line_top + pad_top,
            width: content_width,
            paint: Paint::from_style(style),
            margin: 0.0,
            pieces: Vec::new(),
            children: Vec::new(),
        };
        let own = Paint {
            background: Color::TRANSPARENT,
            ..flow.paint
        };
        self.children(id, own, &mut flow);
        flow.flush();

        let content_height = match style.height {
            Length::Px(value) => value,
            _ => flow.cursor - y - line_top - pad_top,
        };
        let height = line_top + pad_top + content_height + pad_bottom + line_bottom;
        let name = match self.document.node(id).map(|node| &node.kind) {
            Some(NodeKind::Element { name, .. }) => name.clone(),
            _ => String::new(),
        };
        let layout = LayoutBox {
            name,
            x,
            y,
            width: content_width + frame,
            height,
            lines: Vec::new(),
            paint: Paint::from_style(style),
            children: flow.children,
        };
        (layout, margin_top + height + margin_bottom)
    }

    fn children(&self, id: NodeId, paint: Paint, flow: &mut Flow) {
        let Some(node) = self.document.node(id) else {
            return;
        };
        for &child in &node.children {
            match self.document.node(child).map(|node| &node.kind) {
                Some(NodeKind::Text(text)) => flow.pieces.push(Piece::Text(text.clone(), paint)),
                Some(NodeKind::Element { name, .. }) => match self.styles[&child].display {
                    Display::None => {}
                    Display::Block => {
                        flow.flush();
                        let margin = self.styles[&child].margin;
                        let above = to_px(margin[0], flow.width);
                        // Tarik blok ke atas agar kedua margin saling tumpang.
                        let shift = collapse(flow.margin, above) - flow.margin - above;
                        let (layout, outer) =
                            self.block(child, flow.x, flow.cursor + shift, flow.width);
                        flow.cursor += outer + shift;
                        flow.margin = to_px(margin[2], flow.width);
                        flow.children.push(layout);
                    }
                    Display::Inline | Display::InlineBlock if name == "br" => {
                        flow.pieces.push(Piece::Break);
                    }
                    Display::Inline | Display::InlineBlock => {
                        let paint = Paint::from_style(&self.styles[&child]);
                        self.children(child, paint, flow);
                    }
                },
                _ => {}
            }
        }
    }
}

/// Mengubah panjang menjadi piksel; `auto` dianggap nol.
fn to_px(length: Length, containing: f64) -> f64 {
    match length {
        Length::Px(value) => value,
        Length::Percent(value) => containing * value / 100.0,
        Length::Auto => 0.0,
    }
}

/// Gabungan dua margin vertikal yang bersentuhan.
fn collapse(first: f64, second: f64) -> f64 {
    first.max(second).max(0.0) + first.min(second).min(0.0)
}

/// Pemecah baris. Satu kata dapat terdiri atas beberapa gaya.
struct Wrapper {
    lines: Vec<Line>,
    line: Vec<Segment>,
    word: Vec<Segment>,
    /// Gaya spasi yang menunggu kata berikutnya.
    space: Option<Paint>,
    max_width: f64,
    strut: f64,
}

impl Wrapper {
    fn end_word(&mut self) {
        if self.word.is_empty() {
            return;
        }
        let word = std::mem::take(&mut self.word);
        if let Some(paint) = self.space.take() {
            if !self.line.is_empty() {
                let used: f64 = self.line.iter().chain(&word).map(Segment::width).sum();
                if used + paint.glyph_width() > self.max_width {
                    self.end_line();
                } else {
                    append(&mut self.line, " ", paint);
                }
            }
        }
        for part in word {
            append(&mut self.line, &part.text, part.paint);
        }
    }

    fn end_line(&mut self) {
        let segments = std::mem::take(&mut self.line);
        let height = segments
            .iter()
            .map(|part| part.paint.line_height)
            .reduce(f64::max)
            .unwrap_or(self.strut);
        self.lines.push(Line { segments, height });
    }
}

/// Menambah teks, menyatukannya dengan potongan terakhir bila gayanya sama.
fn append(parts: &mut Vec<Segment>, text: &str, paint: Paint) {
    match parts.last_mut() {
        Some(last) if last.paint == paint => last.text.push_str(text),
        _ => parts.push(Segment {
            text: text.to_owned(),
            paint,
        }),
    }
}

/// Pemenggalan per kata; kata yang lebih panjang dari baris dibiarkan utuh.
fn wrap(pieces: Vec<Piece>, max_width: f64, strut: f64) -> Vec<Line> {
    let mut wrapper = Wrapper {
        lines: Vec::new(),
        line: Vec::new(),
        word: Vec::new(),
        space: None,
        max_width,
        strut,
    };
    for piece in pieces {
        match piece {
            Piece::Break => {
                wrapper.end_word();
                wrapper.end_line();
                wrapper.space = None;
            }
            Piece::Text(text, paint) => {
                for ch in text.chars() {
                    // Spasi tak-terputus (&nbsp;) sengaja tidak memisahkan kata.
                    if ch.is_ascii_whitespace() {
                        wrapper.end_word();
                        wrapper.space.get_or_insert(paint);
                    } else {
                        append(&mut wrapper.word, ch.encode_utf8(&mut [0; 4]), paint);
                    }
                }
            }
        }
    }
    wrapper.end_word();
    if !wrapper.line.is_empty() {
        wrapper.end_line();
    }
    wrapper.lines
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
            let _ = writeln!(output, "{indent}  \"{}\"", line.text());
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
    fn borders_take_space_in_the_box() {
        let output = render(
            "<style>body{margin:0} div{border:2px solid; padding:3px; height:10px}</style>\
             <div></div>",
            100.0,
        );
        assert!(output.contains("div x=0 y=0 w=100 h=20"));
    }

    #[test]
    fn collapses_adjacent_sibling_margins() {
        let output = render(
            "<style>body{margin:0} div{height:10px; margin:20px 0} \
             .naik{margin-top:-5px}</style><div></div><div></div><div class='naik'></div>",
            100.0,
        );
        assert!(output.contains("div x=0 y=20 w=100 h=10"));
        assert!(output.contains("div x=0 y=50 w=100 h=10"));
        assert!(output.contains("div x=0 y=75 w=100 h=10"));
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
