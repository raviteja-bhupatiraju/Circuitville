//! Platform boundaries. Desktop types are unchanged; browser locks never call
//! Atomics.wait on the UI thread (which browsers prohibit).
#[cfg(not(target_arch = "wasm32"))]
pub use std::sync::Mutex;
#[cfg(not(target_arch = "wasm32"))]
pub use std::{thread, time};
#[cfg(all(target_arch = "wasm32", not(feature = "single-thread")))]
pub use wasm_thread as thread;
#[cfg(all(target_arch = "wasm32", feature = "single-thread"))]
pub use crate::web::coroutine as thread;
#[cfg(target_arch = "wasm32")]
pub use web_time as time;

#[cfg(target_arch = "wasm32")]
pub struct Mutex<T>(std::sync::Mutex<T>);
#[cfg(target_arch = "wasm32")]
impl<T> Mutex<T> {
    pub const fn new(value: T) -> Self { Self(std::sync::Mutex::new(value)) }
    pub fn lock(&self) -> std::sync::LockResult<std::sync::MutexGuard<'_, T>> {
        loop {
            match self.0.try_lock() {
                Err(std::sync::TryLockError::WouldBlock) => std::hint::spin_loop(),
                Err(std::sync::TryLockError::Poisoned(e)) => return Err(e),
                Ok(g) => return Ok(g),
            }
        }
    }
    pub fn try_lock(&self) -> std::sync::TryLockResult<std::sync::MutexGuard<'_, T>> { self.0.try_lock() }
}
#[cfg(target_arch = "wasm32")]
impl<T: Default> Default for Mutex<T> { fn default() -> Self { Self::new(T::default()) } }
