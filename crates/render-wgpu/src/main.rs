//! `frockzee-png <berkas.html> <keluaran.png> [lebar]`

use std::fs::File;
use std::io::BufWriter;
use std::process::ExitCode;

use frockzee_engine_core::css::computed::compute_styles;
use frockzee_engine_core::display_list::build_display_list;
use frockzee_engine_core::layout::layout_document;
use frockzee_engine_core::resources::load_page;

const USAGE: &str = "Pemakaian: frockzee-png <berkas.html|url> <keluaran.png> [lebar]";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[String]) -> Result<(), String> {
    let (source, target, width) = match arguments {
        [source, target] => (source, target, 360),
        [source, target, width] => (source, target, width.parse().map_err(|_| USAGE)?),
        _ => return Err(USAGE.into()),
    };

    let page = load_page(source)?;
    for warning in &page.warnings {
        eprintln!("{warning}");
    }
    let styles = compute_styles(&page.document, &page.stylesheets);
    let layout = layout_document(&page.document, &styles, f64::from(width))
        .ok_or("Halaman tidak punya isi untuk digambar")?;
    // Halaman yang sangat panjang dipotong pada batas ukuran tekstur.
    let height = layout.height.ceil().clamp(1.0, 8192.0) as u32;
    let pixels = frockzee_render_wgpu::render(&build_display_list(&layout), width, height)?;

    let file = File::create(target).map_err(|error| format!("Gagal menulis {target}: {error}"))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&pixels))
        .map_err(|error| error.to_string())
}
