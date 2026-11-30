use serde::Deserialize;
use serde_json::{Map, Value};
use std::{sync::mpsc::Receiver, time::Instant};

use crate::api::ApiError;

#[derive(Debug, Deserialize, Clone, Default)]
pub struct Attack {
    pub id: i32,
    pub status: String,
    pub sensor: String,
    #[serde(rename = "src_ip")]
    pub ip: String,
    #[serde(rename = "type")]
    pub attack_type: String,
    #[serde(default)]
    pub type_label: String,
    pub severity: u8,
    #[serde(default)]
    pub country: Option<String>,
    pub first_seen: f64,
    pub last_seen: f64,
    #[serde(default)]
    pub closed_at: Option<f64>,
    #[serde(default)]
    pub event_count: u32,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub summary: Map<String, Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatusFilter {
    #[default]
    All,
    Open,
    Closed,
}

impl StatusFilter {
    pub const ALL: [StatusFilter; 3] =
        [StatusFilter::All, StatusFilter::Open, StatusFilter::Closed];

    pub fn as_query(&self) -> &'static str {
        match self {
            StatusFilter::All => "all",
            StatusFilter::Open => "open",
            StatusFilter::Closed => "closed",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            StatusFilter::All => "Todos",
            StatusFilter::Open => "En curso",
            StatusFilter::Closed => "Cerrados",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AttackSort {
    #[default]
    Id,
    Ip,
    Sensor,
    Type,
    Severity,
    Status,
}

#[derive(Debug, Default)]
pub struct AttackState {
    pub list: Vec<Attack>,

    // Filtros y orden (los valores por defecto dan: todos, sin mínimo, ID descendente)
    pub status_filter: StatusFilter,
    pub min_severity: u8, // 0 = sin filtro
    pub search: String,
    pub sort: AttackSort,
    pub sort_asc: bool,

    // Actualización
    pub auto_refresh: bool,
    pub last_fetch: Option<Instant>,
    pub loaded: bool, // ya se pidió al menos una vez (evita reintentos en bucle)
    pub is_loading: bool,
    pub error: Option<String>,
    pub rx: Option<Receiver<Result<Vec<Attack>, ApiError>>>,
}
