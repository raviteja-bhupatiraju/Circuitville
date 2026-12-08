//! Filesystem access. The browser implementation stores virtual files in localStorage.
#[cfg(not(target_arch = "wasm32"))]
pub use std::fs::*;
#[cfg(target_arch = "wasm32")]
pub use crate::web::storage::*;

pub fn exists(path: impl AsRef<std::path::Path>) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    { path.as_ref().exists() }
    #[cfg(target_arch = "wasm32")]
    { crate::web::storage::exists(path) }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn is_transient(_path: impl AsRef<std::path::Path>) -> bool { false }
