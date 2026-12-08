//! The part library: metadata for every component (ports, parameters, sliders, docs) plus bundled assets.

use include_dir::{include_dir, Dir};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub static ASSETS: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../assets");

fn yes() -> bool {
    true
}

#[derive(Deserialize, Clone, Debug)]
pub struct PortDef {
    pub name: String,
    pub label: String,
    pub kind: String,
    pub x: f32,
    pub y: f32,
    #[serde(default = "yes")]
    pub required: bool,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Control {
    pub key: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub min: f64,
    #[serde(default)]
    pub max: f64,
    #[serde(default)]
    pub step: f64,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub default: f64,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub labels: Option<Vec<String>>,
    #[serde(default)]
    pub cols: Option<usize>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Action {
    pub name: String,
    pub label: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct PartDef {
    #[serde(rename = "type")]
    pub ty: String,
    pub title: String,
    pub category: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub kits: Vec<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub params: Map<String, Value>,
    #[serde(default)]
    pub param_help: BTreeMap<String, String>,
    #[serde(default)]
    pub param_options: BTreeMap<String, Vec<String>>,
    pub size: [f32; 2],
    #[serde(default)]
    pub interactive: Option<String>,
    #[serde(default)]
    pub toggle_key: String,
    #[serde(default)]
    pub controls: Vec<Control>,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(default)]
    pub i2c_addr: Option<u32>,
    #[serde(default)]
    pub ref_prefix: String,
    pub ports: Vec<PortDef>,
    #[serde(default)]
    pub short: String,
    #[serde(default)]
    pub dynamic: bool,
}

impl PartDef {
    pub fn port(&self, name: &str) -> Option<&PortDef> {
        self.ports.iter().find(|p| p.name == name)
    }
    pub fn control(&self, key: &str) -> Option<&Control> {
        self.controls.iter().find(|c| c.key == key)
    }
    pub fn has_port(&self, name: &str) -> bool {
        self.ports.iter().any(|p| p.name == name)
    }
    pub fn is_bus(&self) -> bool {
        self.i2c_addr.is_some() || matches!(self.category.as_str(), "I2C" | "SPI" | "UART")
    }
}

pub struct Catalog {
    pub parts: BTreeMap<String, PartDef>,
}

pub fn catalog() -> &'static Catalog {
    static C: OnceLock<Catalog> = OnceLock::new();
    C.get_or_init(|| {
        let raw = ASSETS.get_file("parts.json").expect("parts.json").contents_utf8().unwrap();
        let parts: BTreeMap<String, PartDef> = serde_json::from_str(raw).expect("parts.json parses");
        Catalog { parts }
    })
}

pub fn part(ty: &str) -> Option<&'static PartDef> {
    catalog().parts.get(ty)
}

pub fn svg_bytes(name: &str) -> Option<&'static [u8]> {
    ASSETS.get_file(format!("symbols/{name}.svg")).map(|f| f.contents())
}

/// Markdown page for a part (`components/led`) or a concept (`concepts/current-limiting`).
pub fn doc(path: &str) -> Option<&'static str> {
    if let Some(t) = path.strip_prefix("components/") {
        ASSETS.get_file(format!("parts_md/{t}.md")).and_then(|f| f.contents_utf8())
    } else {
        ASSETS.get_file(format!("docs/{path}.md")).and_then(|f| f.contents_utf8())
    }
}

/// Categories in display order.
pub const CATEGORY_ORDER: &[&str] = &[
    "Board", "Power", "Passive", "Analog", "Input", "Output", "Sensors", "Measure", "ICs", "Drivers", "Displays", "I2C", "SPI", "UART",
];
