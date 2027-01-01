//! Kontrak pemuatan resource dan pemuat skema `data:`.
//!
//! HTTP(S) ada di modul `http`. Akses berkas belum termasuk dalam kontrak ini.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceRequest {
    pub url: String,
    pub max_bytes: usize,
}

impl ResourceRequest {
    pub fn new(url: impl Into<String>, max_bytes: usize) -> Self {
        Self {
            url: url.into(),
            max_bytes,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceResponse {
    pub url: String,
    pub media_type: String,
    pub body: Vec<u8>,
}

pub trait ResourceLoader {
    fn load(&self, request: &ResourceRequest) -> Result<ResourceResponse, ResourceError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceError {
    UnsupportedScheme,
    InvalidDataUrl,
    InvalidPercentEncoding,
    InvalidBase64,
    Network(String),
    ResourceTooLarge { limit: usize, actual: usize },
}

impl fmt::Display for ResourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedScheme => write!(f, "Skema resource tidak didukung"),
            Self::InvalidDataUrl => write!(f, "Format data URL tidak valid"),
            Self::InvalidPercentEncoding => write!(f, "Percent-encoding data URL tidak valid"),
            Self::InvalidBase64 => write!(f, "Data Base64 tidak valid"),
            Self::Network(message) => write!(f, "Gagal memuat dari jaringan: {message}"),
            Self::ResourceTooLarge { limit, actual } => {
                write!(
                    f,
                    "Ukuran resource {actual} byte melebihi batas {limit} byte"
                )
            }
        }
    }
}

impl std::error::Error for ResourceError {}

#[derive(Debug, Default, Clone, Copy)]
pub struct DataUrlLoader;

impl ResourceLoader for DataUrlLoader {
    fn load(&self, request: &ResourceRequest) -> Result<ResourceResponse, ResourceError> {
        let url = request.url.as_str();
        let Some(data) = url.strip_prefix("data:") else {
            return Err(ResourceError::UnsupportedScheme);
        };

        let (metadata, encoded_body) = data.split_once(',').ok_or(ResourceError::InvalidDataUrl)?;
        let is_base64 = metadata
            .rsplit(';')
            .next()
            .is_some_and(|part| part.eq_ignore_ascii_case("base64"));
        let media_type = if is_base64 {
            metadata
                .strip_suffix(";base64")
                .or_else(|| metadata.strip_suffix(";BASE64"))
                .unwrap_or(metadata)
        } else {
            metadata
        };
        let media_type = if media_type.is_empty() {
            "text/plain;charset=US-ASCII"
        } else {
            media_type
        };

        let body = if is_base64 {
            decode_base64(encoded_body)?
        } else {
            percent_decode(encoded_body)?
        };

        if body.len() > request.max_bytes {
            return Err(ResourceError::ResourceTooLarge {
                limit: request.max_bytes,
                actual: body.len(),
            });
        }

        Ok(ResourceResponse {
            url: request.url.clone(),
            media_type: media_type.to_owned(),
            body,
        })
    }
}

fn percent_decode(input: &str) -> Result<Vec<u8>, ResourceError> {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'%' {
            let high = bytes
                .get(index + 1)
                .and_then(|byte| hex_value(*byte))
                .ok_or(ResourceError::InvalidPercentEncoding)?;
            let low = bytes
                .get(index + 2)
                .and_then(|byte| hex_value(*byte))
                .ok_or(ResourceError::InvalidPercentEncoding)?;
            decoded.push((high << 4) | low);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }

    Ok(decoded)
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn decode_base64(input: &str) -> Result<Vec<u8>, ResourceError> {
    let mut output = Vec::with_capacity(input.len().saturating_mul(3) / 4);
    let mut quartet = [0_u8; 4];
    let mut count = 0;

    for byte in input.bytes().filter(|byte| !byte.is_ascii_whitespace()) {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => 64,
            _ => return Err(ResourceError::InvalidBase64),
        };

        if value == 64 && count < 2 {
            return Err(ResourceError::InvalidBase64);
        }
        quartet[count] = value;
        count += 1;

        if count == 4 {
            if quartet[2] == 64 && quartet[3] != 64 {
                return Err(ResourceError::InvalidBase64);
            }
            output.push((quartet[0] << 2) | (quartet[1] >> 4));
            if quartet[2] != 64 {
                output.push((quartet[1] << 4) | (quartet[2] >> 2));
            }
            if quartet[3] != 64 {
                output.push((quartet[2] << 6) | quartet[3]);
            }
            count = 0;
        }
    }

    if count != 0 {
        return Err(ResourceError::InvalidBase64);
    }

    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(url: &str, max_bytes: usize) -> Result<ResourceResponse, ResourceError> {
        DataUrlLoader.load(&ResourceRequest::new(url, max_bytes))
    }

    #[test]
    fn loads_percent_encoded_data_url() {
        let response = load("data:text/plain,hello%20frockzee", 64).unwrap();

        assert_eq!(response.media_type, "text/plain");
        assert_eq!(response.body, b"hello frockzee");
    }

    #[test]
    fn loads_base64_data_url() {
        let response = load("data:text/plain;base64,SGVsbG8=", 64).unwrap();

        assert_eq!(response.body, b"Hello");
    }

    #[test]
    fn uses_default_media_type() {
        let response = load("data:,hello", 64).unwrap();

        assert_eq!(response.media_type, "text/plain;charset=US-ASCII");
    }

    #[test]
    fn rejects_unsupported_scheme() {
        assert_eq!(
            load("https://example.com", 64),
            Err(ResourceError::UnsupportedScheme)
        );
    }

    #[test]
    fn rejects_invalid_percent_encoding() {
        assert_eq!(
            load("data:,hello%XZ", 64),
            Err(ResourceError::InvalidPercentEncoding)
        );
    }

    #[test]
    fn enforces_resource_size_limit() {
        assert_eq!(
            load("data:,hello", 4),
            Err(ResourceError::ResourceTooLarge {
                limit: 4,
                actual: 5,
            })
        );
    }
}
