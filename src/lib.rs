//! atlbroker: a broker's API spec in TOML, checked, and the C++ broker header for algotradelib it gives.

pub mod diag;
pub mod emit;
pub mod guide;
pub mod info;
pub mod reference;
pub mod spec;
pub mod toml;

/// atlbroker's version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Reads and checks a spec: `source` is the whole file, a standalone spec or cmdatl's `broker.toml` with `[api]`.
pub fn check(source: &str) -> Result<spec::Spec, Vec<diag::Diag>> {
    let root = toml::parse(source).map_err(|d| vec![d])?;
    spec::read(&root, source)
}
