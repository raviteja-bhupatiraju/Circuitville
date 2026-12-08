//! Web Audio implementation is provided by the browser bridge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sfx { Chime, Fanfare, Star, Click, Good, Nudge }
pub fn play(s: Sfx) {
    let settings = crate::settings::get();
    if settings.sound { crate::web::sound(s as u32, settings.volume); }
}
pub fn buzzer(freq: Option<f32>) {
    let settings = crate::settings::get();
    crate::web::buzzer(freq.unwrap_or(0.0), if settings.sound { settings.volume } else { 0.0 });
}
