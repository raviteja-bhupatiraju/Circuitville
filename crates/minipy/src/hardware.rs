//! The seam between the interpreter and the simulator.
//!
//! `minipy` knows nothing about circuits.  Everything the user's program does to the outside world
//! (set a pin, read a pin, wait, print) goes through this trait.  The app implements it on top of
//! its simulation engine; tests implement it with a mock.

/// Internal pull resistor requested by the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pull {
    None,
    Up,
    Down,
}

/// Everything a running program can ask of the (simulated) Raspberry Pi.
/// Pins are always addressed by BCM number (the number after "GPIO").
pub trait Hardware: Send {
    /// Claim a pin as an input (`output == false`) or output.  `initial` is the starting level of an output.
    /// Return `Err(message)` for things real hardware would refuse (bad pin number, ...).
    fn setup(
        &mut self,
        bcm: u8,
        output: bool,
        pull: Pull,
        initial: Option<bool>,
    ) -> Result<(), String>;
    /// Drive an output pin high or low (this also stops any PWM on it).
    fn write(&mut self, bcm: u8, high: bool);
    /// Start/update PWM on an output pin: `duty` in 0.0..=1.0, `freq` in Hz.  `hw` = the program asked for *hardware* PWM.
    fn pwm(&mut self, bcm: u8, duty: f64, freq: f64, hw: bool);
    /// Logic level currently seen at a pin (an input reads the solved circuit voltage vs. 1.65 V; an output reads back what it drives).
    fn read(&mut self, bcm: u8) -> bool;
    /// Release a pin (back to a floating input).
    fn close(&mut self, bcm: u8);
    /// Simulation time in seconds (follows pause and speed).
    fn now(&self) -> f64;
    /// Let simulated time pass: block in *real* time for a short slice (<= ~10 ms real) or until `max_dt` simulated seconds
    /// have elapsed, whichever is first.  Returns `false` when the user pressed Stop (the interpreter must unwind at once).
    /// While the simulation is paused this still blocks ~10 ms but simulated time does not advance.
    fn advance(&mut self, max_dt: f64) -> bool;
    /// True once the user pressed Stop.
    fn stopped(&self) -> bool;
    /// Text the program printed (stdout). Include the trailing newline if the program printed one.
    fn console(&mut self, text: &str, is_error: bool);
    /// Optional: an HC-SR04 style measurement on trigger/echo pins -> distance in metres, or None if nothing answers.
    fn distance(&mut self, _trig: u8, _echo: u8) -> Option<f64> {
        None
    }
    /// Optional: one I2C transaction with the device at 7-bit `addr`: write `write` bytes (if any), then read `read` bytes.
    /// `Err(())` means NACK (nobody answers) and becomes Python `OSError: [Errno 121] Remote I/O error`.
    #[allow(clippy::result_unit_err)]
    fn i2c(&mut self, _addr: u8, _write: &[u8], _read: usize) -> Result<Vec<u8>, ()> {
        Err(())
    }
    /// Optional: ids of the 1-Wire temperature sensors present (e.g. "28-0000075a1b2c").
    fn w1_list(&mut self) -> Vec<String> {
        vec![]
    }
    /// Optional: temperature in degrees Celsius of a 1-Wire sensor.
    fn w1_temp(&mut self, _id: &str) -> Option<f64> {
        None
    }
    /// Optional: temperature (°C) and relative humidity (%) of a DHT11 (`kind` 11) / DHT22 (22) on GPIO `bcm`.
    fn dht(&mut self, _bcm: u8, _kind: u8) -> Option<(f64, f64)> {
        None
    }
    /// Optional: a NeoPixel / WS2812 program pushed these colours to the strip on GPIO `bcm`.
    fn pixels(&mut self, _bcm: u8, _rgb: &[[u8; 3]]) {}
    /// Optional: called before each statement runs (1-based source line) so the editor can highlight the running line.
    fn trace_line(&mut self, _line: u32) {}
}
