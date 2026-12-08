//! Remembering the assistant's API key between runs.
//!
//! On Windows the key is encrypted with DPAPI (`CryptProtectData`, tied to the signed-in Windows account, the same
//! mechanism browsers use for saved passwords) and only the encrypted bytes are written to `key.bin` in the Circuitville
//! data folder. Other platforms keep the key in memory for the session only, as before.

use std::path::PathBuf;

/// One remembered key per provider (`key-openrouter.bin`, ...), so switching provider never sends one company's key
/// to another. `key.bin` from older versions is read as the Anthropic key (the only default it could have been for).
fn path(provider: &str) -> PathBuf {
    let safe: String = provider.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    crate::profile::default_root().join(format!("key-{safe}.bin"))
}

fn legacy_path() -> PathBuf {
    crate::profile::default_root().join("key.bin")
}

/// Whether keys can be remembered safely on this platform.
pub fn supported() -> bool {
    cfg!(windows)
}

pub fn load(provider: &str) -> Option<String> {
    let bytes = crate::storage::read(path(provider)).ok().or_else(|| if provider == "anthropic" { crate::storage::read(legacy_path()).ok() } else { None })?;
    let plain = unprotect(&bytes)?;
    String::from_utf8(plain).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn store(provider: &str, key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        forget(provider);
        return Ok(());
    }
    let enc = protect(key.as_bytes()).ok_or_else(|| "the key could not be encrypted".to_string())?;
    super::prefs::write_atomic(&path(provider), &enc).map_err(|e| e.to_string())?;
    if provider == "anthropic" {
        let _ = crate::storage::remove_file(legacy_path());
    }
    Ok(())
}

pub fn forget(provider: &str) {
    let _ = crate::storage::remove_file(path(provider));
    if provider == "anthropic" {
        let _ = crate::storage::remove_file(legacy_path());
    }
}

#[cfg(windows)]
fn protect(data: &[u8]) -> Option<Vec<u8>> {
    dpapi::run(data, true)
}

#[cfg(windows)]
fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
    dpapi::run(data, false)
}

#[cfg(not(windows))]
fn protect(_data: &[u8]) -> Option<Vec<u8>> {
    None
}

#[cfg(not(windows))]
fn unprotect(_data: &[u8]) -> Option<Vec<u8>> {
    None
}

#[cfg(windows)]
mod dpapi {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

    /// Extra entropy so another program running as the same user cannot decrypt the blob by accident.
    const ENTROPY: &[u8] = b"PiSim assistant key v1";

    pub fn run(data: &[u8], encrypt: bool) -> Option<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let entropy = CRYPT_INTEGER_BLOB { cbData: ENTROPY.len() as u32, pbData: ENTROPY.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        // SAFETY: the input blobs point at live slices for the duration of the call; the output is allocated by the
        // system with LocalAlloc, copied out, then released with LocalFree.
        unsafe {
            let ok = if encrypt {
                CryptProtectData(&input, std::ptr::null(), &entropy, std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            } else {
                CryptUnprotectData(&input, std::ptr::null_mut(), &entropy, std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            };
            if ok == 0 || out.pbData.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            LocalFree(out.pbData as _);
            Some(v)
        }
    }
}
