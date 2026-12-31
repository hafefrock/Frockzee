use std::process::ExitCode;

use frockzee_engine_core::css::computed::compute_styles;
use frockzee_engine_core::display_list::{build_display_list, to_svg};
use frockzee_engine_core::engine_info;
use frockzee_engine_core::html::tree_builder::parse_html;
use frockzee_engine_core::layout::{dump, layout_document};

const USAGE: &str = "Pemakaian: frockzee [--svg] <berkas.html> [lebar-viewport]";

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
    let html =
        std::fs::read_to_string(path).map_err(|error| format!("Gagal membaca {path}: {error}"))?;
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
