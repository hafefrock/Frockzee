use std::process::ExitCode;

use frockzee_engine_core::css::computed::compute_styles;
use frockzee_engine_core::display_list::{build_display_list, to_svg};
use frockzee_engine_core::engine_info;
use frockzee_engine_core::html::tree_builder::parse_html;
use frockzee_engine_core::http::{is_http_url, HttpLoader};
use frockzee_engine_core::layout::{dump, layout_document};
use frockzee_engine_core::net::{ResourceLoader, ResourceRequest};

const USAGE: &str = "Pemakaian: frockzee [--svg] <berkas.html|url> [lebar-viewport]";
const MAX_PAGE_BYTES: usize = 5 * 1024 * 1024;

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1).peekable();
    let svg = arguments.next_if(|argument| argument == "--svg").is_some();
    let Some(path) = arguments.next() else {
        let info = engine_info();
        println!("{} engine v{}", info.name, info.version);
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    };

    match run(&path, arguments.next(), svg) {
        Ok(output) => {
            print!("{output}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(path: &str, width: Option<String>, svg: bool) -> Result<String, String> {
    let width = match width {
        Some(value) => value
            .parse::<f64>()
            .ok()
            .filter(|width| width.is_finite() && *width > 0.0)
            .ok_or(USAGE)?,
        None => 800.0,
    };
    let html = read_page(path)?;
    let document = parse_html(&html);
    let styles = compute_styles(&document, &[]);
    let Some(layout) = layout_document(&document, &styles, width) else {
        return Ok(String::new());
    };
    Ok(if svg {
        to_svg(&build_display_list(&layout), layout.width, layout.height)
    } else {
        dump(&layout)
    })
}

/// Memuat halaman dari URL HTTP(S) atau berkas lokal.
fn read_page(source: &str) -> Result<String, String> {
    if is_http_url(source) {
        let response = HttpLoader
            .load(&ResourceRequest::new(source, MAX_PAGE_BYTES))
            .map_err(|error| error.to_string())?;
        // Charset selain UTF-8 belum didukung; byte asing diganti.
        Ok(String::from_utf8_lossy(&response.body).into_owned())
    } else {
        std::fs::read_to_string(source).map_err(|error| format!("Gagal membaca {source}: {error}"))
    }
}
