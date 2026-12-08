#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]
#[cfg(not(target_arch = "wasm32"))]
include!("native_main.rs");

#[cfg(target_arch = "wasm32")]
fn main() {}
