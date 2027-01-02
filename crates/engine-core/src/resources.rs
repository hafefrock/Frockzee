//! Memuat halaman beserta stylesheet eksternalnya (`<link rel="stylesheet">`).
//!
//! Stylesheet eksternal diterapkan sebelum seluruh elemen `<style>`, apa pun
//! urutannya di dokumen. Atribut `media`, `<base>`, dan `@import` belum dibaca.

use std::path::{Component, Path};

use crate::css::parser::{parse_stylesheet, Stylesheet};
use crate::dom::Document;
use crate::html::tree_builder::parse_html;
use crate::http::{is_http_url, HttpLoader};
use crate::net::{DataUrlLoader, ResourceLoader, ResourceRequest, ResourceResponse};

const MAX_PAGE_BYTES: usize = 5 * 1024 * 1024;
const MAX_STYLESHEET_BYTES: usize = 2 * 1024 * 1024;
const MAX_STYLESHEETS: usize = 32;

pub struct Page {
    pub document: Document,
    pub stylesheets: Vec<Stylesheet>,
    /// Pesan untuk stylesheet yang gagal dimuat; halaman tetap dipakai.
    pub warnings: Vec<String>,
}

/// Memuat halaman dari URL HTTP(S) atau berkas lokal.
pub fn load_page(source: &str) -> Result<Page, String> {
    let (html, base) = if is_http_url(source) {
        let response = fetch(&HttpLoader, source, MAX_PAGE_BYTES)?;
        // URL setelah redirect menjadi dasar URL relatif.
        (text(&response.body), response.url)
    } else {
        let html = std::fs::read_to_string(source)
            .map_err(|error| format!("Gagal membaca {source}: {error}"))?;
        (html, source.to_owned())
    };

    let document = parse_html(&html);
    let mut stylesheets = Vec::new();
    let mut warnings = Vec::new();
    for href in stylesheet_links(&document)
        .into_iter()
        .take(MAX_STYLESHEETS)
    {
        match load_stylesheet(&base, &href) {
            Ok(css) => stylesheets.push(parse_stylesheet(&css)),
            Err(error) => warnings.push(format!("Stylesheet {href} dilewati: {error}")),
        }
    }

    Ok(Page {
        document,
        stylesheets,
        warnings,
    })
}

fn stylesheet_links(document: &Document) -> Vec<String> {
    document
        .get_elements_by_tag_name(document.root(), "link")
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| {
            let rel = document.get_attribute(id, "rel").ok()??;
            let mut kinds = rel.split_ascii_whitespace();
            // "alternate stylesheet" tidak aktif secara bawaan.
            let wanted = kinds.any(|kind| kind.eq_ignore_ascii_case("stylesheet"))
                && !rel.to_ascii_lowercase().contains("alternate");
            let href = document.get_attribute(id, "href").ok()??.trim();
            (wanted && !href.is_empty()).then(|| href.to_owned())
        })
        .collect()
}

fn load_stylesheet(base: &str, href: &str) -> Result<String, String> {
    if href.starts_with("data:") {
        return fetch(&DataUrlLoader, href, MAX_STYLESHEET_BYTES)
            .map(|response| text(&response.body));
    }
    if is_http_url(base) || is_http_url(href) || href.starts_with("//") {
        let url = resolve_url(base, href);
        return fetch(&HttpLoader, &url, MAX_STYLESHEET_BYTES).map(|response| text(&response.body));
    }

    // Halaman lokal hanya boleh membaca berkas di folder yang sama atau di bawahnya.
    let relative = Path::new(href.split(['?', '#']).next().unwrap_or_default());
    let inside = relative
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    if !inside {
        return Err("di luar folder halaman".into());
    }
    let folder = Path::new(base).parent().unwrap_or(Path::new(""));
    std::fs::read_to_string(folder.join(relative)).map_err(|error| error.to_string())
}

fn fetch(
    loader: &dyn ResourceLoader,
    url: &str,
    max_bytes: usize,
) -> Result<ResourceResponse, String> {
    loader
        .load(&ResourceRequest::new(url, max_bytes))
        .map_err(|error| error.to_string())
}

/// Charset selain UTF-8 belum didukung; byte asing diganti.
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Menggabungkan URL HTTP(S) dasar dengan referensi relatif.
fn resolve_url(base: &str, href: &str) -> String {
    let href = href.split('#').next().unwrap_or_default();
    if is_http_url(href) {
        return href.to_owned();
    }
    let (scheme, rest) = base.split_once("://").unwrap_or(("https", base));
    if let Some(other) = href.strip_prefix("//") {
        return format!("{scheme}://{other}");
    }

    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (reference, query) = match href.find('?') {
        Some(index) => href.split_at(index),
        None => (href, ""),
    };
    let joined = if reference.starts_with('/') {
        reference.to_owned()
    } else if reference.is_empty() {
        format!("/{path}")
    } else {
        match path.rsplit_once('/') {
            Some((folder, _)) => format!("/{folder}/{reference}"),
            None => format!("/{reference}"),
        }
    };

    let mut segments: Vec<&str> = Vec::new();
    for segment in joined.split('/').skip(1) {
        match segment {
            "." => {}
            ".." => {
                segments.pop();
            }
            "" if segments.last() == Some(&"") => {}
            _ => segments.push(segment),
        }
    }
    format!("{scheme}://{host}/{}{query}", segments.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_relative_urls() {
        let base = "https://a.test/dir/page.html?x=1";
        for (href, expected) in [
            ("s.css", "https://a.test/dir/s.css"),
            ("./s.css?v=2", "https://a.test/dir/s.css?v=2"),
            ("../s.css", "https://a.test/s.css"),
            ("/css/s.css#top", "https://a.test/css/s.css"),
            ("//cdn.test/s.css", "https://cdn.test/s.css"),
            ("http://b.test/s.css", "http://b.test/s.css"),
        ] {
            assert_eq!(resolve_url(base, href), expected);
        }
        assert_eq!(
            resolve_url("https://a.test", "s.css"),
            "https://a.test/s.css"
        );
    }

    #[test]
    fn loads_linked_stylesheets_next_to_a_local_page() {
        let folder = std::env::temp_dir().join(format!("frockzee-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("s.css"), "p { color: red }").unwrap();
        let page = folder.join("index.html");
        std::fs::write(
            &page,
            "<link rel='stylesheet' href='s.css'><link rel=stylesheet href='../rahasia.css'>\
             <link rel=stylesheet href='data:text/css,p%7Bmargin:0%7D'><p>x</p>",
        )
        .unwrap();

        let loaded = load_page(page.to_str().unwrap()).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();

        assert_eq!(loaded.stylesheets.len(), 2);
        assert_eq!(loaded.warnings.len(), 1);
    }
}
