//! Pemuat resource HTTP dan HTTPS (TLS oleh `rustls`).
//!
//! Dibatasi ukuran, waktu tunggu, dan jumlah redirect. Cache, cookie, serta
//! pembatasan akses ke alamat jaringan lokal belum ada.

use std::io::Read;
use std::time::Duration;

use ureq::{Agent, ResponseExt};

use crate::net::{ResourceError, ResourceLoader, ResourceRequest, ResourceResponse};

const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_REDIRECTS: u32 = 10;

#[derive(Debug, Default, Clone, Copy)]
pub struct HttpLoader;

/// Benar bila URL memakai skema yang dilayani [`HttpLoader`].
pub fn is_http_url(url: &str) -> bool {
    ["http://", "https://"].iter().any(|scheme| {
        url.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })
}

impl ResourceLoader for HttpLoader {
    fn load(&self, request: &ResourceRequest) -> Result<ResourceResponse, ResourceError> {
        if !is_http_url(&request.url) {
            return Err(ResourceError::UnsupportedScheme);
        }

        let agent: Agent = Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .max_redirects(MAX_REDIRECTS)
            .build()
            .into();
        let mut response = agent
            .get(&request.url)
            .header(
                "User-Agent",
                concat!("Frockzee/", env!("CARGO_PKG_VERSION")),
            )
            .call()
            .map_err(network)?;

        let url = response.get_uri().to_string();
        let media_type = response
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("application/octet-stream")
            .to_owned();

        // Baca satu byte lebih banyak untuk mendeteksi resource yang kebesaran.
        let mut body = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take((request.max_bytes as u64).saturating_add(1))
            .read_to_end(&mut body)
            .map_err(|error| ResourceError::Network(error.to_string()))?;
        if body.len() > request.max_bytes {
            return Err(ResourceError::ResourceTooLarge {
                limit: request.max_bytes,
                // Sisa badan tidak dibaca, jadi ini batas bawah ukurannya.
                actual: body.len(),
            });
        }

        Ok(ResourceResponse {
            url,
            media_type,
            body,
        })
    }
}

fn network(error: ureq::Error) -> ResourceError {
    ResourceError::Network(error.to_string())
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::thread;

    use super::*;

    /// Server lokal sekali pakai agar tes tidak memerlukan internet.
    fn serve(response: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 2 {
                line.clear();
            }
            let _ = stream.write_all(response.as_bytes());
        });
        url
    }

    const OK: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\
                      Content-Length: 5\r\nConnection: close\r\n\r\nhalo!";

    #[test]
    fn loads_a_page_over_http() {
        let response = HttpLoader
            .load(&ResourceRequest::new(serve(OK), 64))
            .unwrap();

        assert_eq!(response.media_type, "text/html");
        assert_eq!(response.body, b"halo!");
    }

    #[test]
    fn enforces_the_size_limit() {
        assert!(matches!(
            HttpLoader.load(&ResourceRequest::new(serve(OK), 4)),
            Err(ResourceError::ResourceTooLarge { limit: 4, .. })
        ));
    }

    #[test]
    fn reports_error_status_and_other_schemes() {
        let url = serve("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        assert!(matches!(
            HttpLoader.load(&ResourceRequest::new(url, 64)),
            Err(ResourceError::Network(_))
        ));
        assert_eq!(
            HttpLoader.load(&ResourceRequest::new("file:///etc/passwd", 64)),
            Err(ResourceError::UnsupportedScheme)
        );
    }
}
