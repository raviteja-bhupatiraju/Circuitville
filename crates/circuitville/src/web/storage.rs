//! A virtual filesystem for the existing desktop data formats. Only the UI
//! thread writes it; localStorage failures are surfaced instead of claiming a save.
use std::{collections::BTreeMap, io, path::{Path, PathBuf}, sync::Mutex};
static FILES: Mutex<BTreeMap<String, Vec<u8>>> = Mutex::new(BTreeMap::new());
static UPLOADS: Mutex<BTreeMap<String, Vec<u8>>> = Mutex::new(BTreeMap::new());
static UPLOAD_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const KEY: &str = "pisim.files.v1";
fn key(path: impl AsRef<Path>) -> String { path.as_ref().to_string_lossy().replace('\\', "/") }
fn error(msg: impl ToString) -> io::Error { io::Error::other(msg.to_string()) }
fn local() -> io::Result<web_sys::Storage> {
    web_sys::window().ok_or_else(|| error("Storage is only available in the browser window"))?
        .local_storage().map_err(|e| error(format!("Browser storage blocked: {e:?}")))?
        .ok_or_else(|| error("Browser storage is unavailable"))
}
pub fn init() {
    let result = (|| -> io::Result<()> {
        let storage = local()?;
        if let Some(json) = storage.get_item(KEY).map_err(|e| error(format!("Could not read browser storage: {e:?}")))? {
            *FILES.lock().unwrap() = serde_json::from_str(&json).map_err(|e| error(format!("Saved browser data is damaged: {e}")))?;
        }
        Ok(())
    })();
    if let Err(e) = result { super::status_error(&format!("{e}. Downloads still let you keep circuits.")); }
}
pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    let k = key(path);
    if let Some(bytes) = UPLOADS.lock().unwrap().get(&k).cloned() { return Ok(bytes); }
    FILES.lock().unwrap().get(&k).cloned().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "File not found"))
}
pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(error)
}
pub fn write(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    let k = key(path);
    let mut files = FILES.lock().unwrap();
    let old = files.insert(k.clone(), bytes.as_ref().to_vec());
    let result = serde_json::to_string(&*files).map_err(error).and_then(|json| {
        local()?.set_item(KEY, &json).map_err(|e| error(format!("Could not save browser data (storage blocked or full): {e:?}")))
    });
    if let Err(e) = &result {
        match old { Some(v) => { files.insert(k, v); }, None => { files.remove(&k); } }
        super::status_error(&e.to_string());
    }
    result
}
/// Uploaded files are transient: opening must work even when persistent storage is blocked.
pub fn upload(path: impl AsRef<Path>, bytes: Vec<u8>) -> PathBuf {
    let id = UPLOAD_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let file = path.as_ref().file_name().unwrap_or_default();
    let path = PathBuf::from(format!("/pisim/uploads/{id}")).join(file);
    UPLOADS.lock().unwrap().insert(key(&path), bytes);
    path
}
pub fn is_transient(path: impl AsRef<Path>) -> bool { key(path).starts_with("/pisim/uploads/") }
pub fn exists(path: impl AsRef<Path>) -> bool {
    let k = key(path);
    if UPLOADS.lock().unwrap().contains_key(&k) { return true; }
    let files = FILES.lock().unwrap();
    files.contains_key(&k) || files.keys().any(|p| p.starts_with(&(k.clone()+"/")))
}
pub fn create_dir_all(_path: impl AsRef<Path>) -> io::Result<()> { Ok(()) }
pub fn canonicalize(path: impl AsRef<Path>) -> io::Result<PathBuf> { Ok(path.as_ref().to_path_buf()) }
pub struct Entry(PathBuf);
impl Entry { pub fn path(&self) -> PathBuf { self.0.clone() } }
pub fn read_dir(path: impl AsRef<Path>) -> io::Result<std::vec::IntoIter<io::Result<Entry>>> {
    let dir = path.as_ref();
    Ok(FILES.lock().unwrap().keys().map(PathBuf::from).filter(|p| p.parent() == Some(dir))
        .map(|p| Ok(Entry(p))).collect::<Vec<_>>().into_iter())
}
pub fn remove_file(path: impl AsRef<Path>) -> io::Result<()> {
    let k = key(path); let mut files = FILES.lock().unwrap();
    let old = files.remove(&k);
    let json = serde_json::to_string(&*files).map_err(error)?;
    if let Err(e) = local().and_then(|s| s.set_item(KEY, &json).map_err(|e| error(format!("Could not delete browser data: {e:?}")))) {
        if let Some(v) = old { files.insert(k, v); }
        super::status_error(&e.to_string()); return Err(e);
    }
    Ok(())
}
// Field-guide extraction is native-only; these cannot be reached from the web UI.
pub fn remove_dir_all(_path: impl AsRef<Path>) -> io::Result<()> { Err(error("Use browser storage controls to clear Circuitville data")) }
pub fn rename(_from: impl AsRef<Path>, _to: impl AsRef<Path>) -> io::Result<()> { Err(error("Renaming directories is a desktop feature")) }
