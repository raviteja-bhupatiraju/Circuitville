//! Raspberry Pi 4/5 40-pin header metadata (shared by validation, UI and the simulator).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinKind {
    Gpio,
    V3,
    V5,
    Gnd,
}

#[derive(Clone, Debug)]
pub struct PinInfo {
    pub phys: u8,
    pub name: &'static str,
    pub kind: PinKind,
    /// BCM number for GPIO pins.
    pub bcm: Option<u8>,
    pub port: String,
    pub row: u8,
    pub right: bool,
    pub alt: &'static str,
    pub hw_pwm: bool,
    pub fixed_pullup: bool,
}

const H: [(&str, PinKind); 40] = [
    ("3V3", PinKind::V3), ("5V", PinKind::V5), ("GPIO2", PinKind::Gpio), ("5V", PinKind::V5),
    ("GPIO3", PinKind::Gpio), ("GND", PinKind::Gnd), ("GPIO4", PinKind::Gpio), ("GPIO14", PinKind::Gpio),
    ("GND", PinKind::Gnd), ("GPIO15", PinKind::Gpio), ("GPIO17", PinKind::Gpio), ("GPIO18", PinKind::Gpio),
    ("GPIO27", PinKind::Gpio), ("GND", PinKind::Gnd), ("GPIO22", PinKind::Gpio), ("GPIO23", PinKind::Gpio),
    ("3V3", PinKind::V3), ("GPIO24", PinKind::Gpio), ("GPIO10", PinKind::Gpio), ("GND", PinKind::Gnd),
    ("GPIO9", PinKind::Gpio), ("GPIO25", PinKind::Gpio), ("GPIO11", PinKind::Gpio), ("GPIO8", PinKind::Gpio),
    ("GND", PinKind::Gnd), ("GPIO7", PinKind::Gpio), ("GPIO0", PinKind::Gpio), ("GPIO1", PinKind::Gpio),
    ("GPIO5", PinKind::Gpio), ("GND", PinKind::Gnd), ("GPIO6", PinKind::Gpio), ("GPIO12", PinKind::Gpio),
    ("GPIO13", PinKind::Gpio), ("GND", PinKind::Gnd), ("GPIO19", PinKind::Gpio), ("GPIO16", PinKind::Gpio),
    ("GPIO26", PinKind::Gpio), ("GND", PinKind::Gnd), ("GPIO20", PinKind::Gpio), ("GPIO21", PinKind::Gpio),
];

pub fn alt_function(bcm: u8) -> &'static str {
    match bcm {
        2 => "I2C1 SDA", 3 => "I2C1 SCL", 4 => "1-Wire", 14 => "UART TXD", 15 => "UART RXD",
        18 => "PWM0 / PCM CLK", 12 => "PWM0", 13 => "PWM1", 19 => "PWM1 / PCM FS",
        10 => "SPI MOSI", 9 => "SPI MISO", 11 => "SPI SCLK", 8 => "SPI CE0", 7 => "SPI CE1",
        0 => "ID_SD", 1 => "ID_SC", 20 => "PCM DOUT", 21 => "PCM DIN", _ => "",
    }
}

pub fn pins() -> &'static [PinInfo] {
    use std::sync::OnceLock;
    static P: OnceLock<Vec<PinInfo>> = OnceLock::new();
    P.get_or_init(|| {
        H.iter()
            .enumerate()
            .map(|(i, (name, kind))| {
                let phys = (i + 1) as u8;
                let bcm = if *kind == PinKind::Gpio { name[4..].parse::<u8>().ok() } else { None };
                PinInfo {
                    phys,
                    name,
                    kind: *kind,
                    bcm,
                    port: if bcm.is_some() { name.to_string() } else { format!("{}_{}", name, phys) },
                    row: ((phys - 1) / 2) as u8,
                    right: phys % 2 == 0,
                    alt: bcm.map(alt_function).unwrap_or(""),
                    hw_pwm: matches!(bcm, Some(12 | 13 | 18 | 19)),
                    fixed_pullup: matches!(bcm, Some(2 | 3)),
                }
            })
            .collect()
    })
}

pub fn port_info(port: &str) -> Option<&'static PinInfo> {
    pins().iter().find(|p| p.port == port)
}

pub fn default_pull(bcm: u8) -> crate::sim::Pull {
    if bcm <= 8 { crate::sim::Pull::Up } else { crate::sim::Pull::Down }
}

pub const R_OUT: f64 = 50.0;
pub const R_PULL: f64 = 50_000.0;
pub const R_PULL_FIXED: f64 = 1_800.0;
pub const V_IH: f64 = 1.65;
pub const PIN_RATED_MA: f64 = 16.0;
pub const PIN_DAMAGE_MA: f64 = 50.0;
pub const GPIO_TOTAL_MA: f64 = 50.0;
pub const RAIL_3V3_MA: f64 = 500.0;
