//! Guided projects: the Basic Electronics course and the Starter Kit, bundled as JSON.

use crate::catalog::ASSETS;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Deserialize, Clone, Debug)]
pub struct Step {
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub hint: String,
    #[serde(default)]
    pub check: Option<Value>,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, Clone, Debug)]
pub struct Project {
    pub id: String,
    #[serde(default)]
    pub kit: String,
    #[serde(default)]
    pub chapter: String,
    #[serde(default)]
    pub chapter_no: i64,
    #[serde(default)]
    pub order: i64,
    #[serde(default)]
    pub level: i64,
    pub title: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub parts: Vec<String>,
    #[serde(default)]
    pub wiring: Vec<String>,
    #[serde(default)]
    pub lesson: String,
    #[serde(default)]
    pub stretch: Vec<String>,
    pub circuit: Value,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub script: Vec<Value>,
    #[serde(default)]
    pub seconds: f64,
    #[serde(default)]
    pub concepts: Vec<String>,
    #[serde(default = "yes")]
    pub pi: bool,
}

impl Project {
    /// True when the circuit uses a part whose behaviour is not simulated (e.g. a camera).
    pub fn uses_unsimulated(&self) -> bool {
        let c = crate::model::Circuit::from_project(&self.circuit);
        c.components.values().any(|x| crate::catalog::part(&x.ty).map(|d| !crate::parts::is_simulated(d)).unwrap_or(false))
    }

    pub fn is_basics(&self) -> bool {
        self.id.starts_with('e')
    }
}

pub fn all() -> &'static Vec<Project> {
    static P: OnceLock<Vec<Project>> = OnceLock::new();
    P.get_or_init(|| {
        let mut v: Vec<Project> = ASSETS
            .get_dir("projects")
            .map(|d| d.files().filter_map(|f| serde_json::from_slice::<Project>(f.contents()).ok()).collect())
            .unwrap_or_default();
        // Basic Electronics first, then the Starter Kit by chapter / order.
        v.sort_by_key(|p| (!p.is_basics(), p.chapter_no, p.order, p.id.clone()));
        v
    })
}

pub fn find(id: &str) -> Option<&'static Project> {
    all().iter().find(|p| p.id == id)
}
