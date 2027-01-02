//! Fondasi inti Frockzee.

pub mod css;
pub mod display_list;
pub mod dom;
pub mod font;
pub mod html;
pub mod http;
pub mod layout;
pub mod net;
pub mod resources;

pub const ENGINE_NAME: &str = "Frockzee";
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineInfo {
    pub name: &'static str,
    pub version: &'static str,
}

pub const fn engine_info() -> EngineInfo {
    EngineInfo {
        name: ENGINE_NAME,
        version: ENGINE_VERSION,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_engine_identity() {
        let info = engine_info();
        assert_eq!(info.name, "Frockzee");
        assert!(!info.version.is_empty());
    }
}
