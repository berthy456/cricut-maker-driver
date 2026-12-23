use serde_json::{json, Value};

#[derive(Clone, Debug)]
pub enum Event {
    Tx { hex: String, enc: bool },
    Rx { hex: String },
    Status(String),
    Position { x: f32, y: f32 },
    Interface { lights: u8, buttons: u8 },
    Done,
    Error(String),
}

impl Event {
    pub fn to_json(&self) -> Value {
        match self {
            Event::Tx { hex, enc } => json!({"t": "tx", "hex": hex, "enc": enc}),
            Event::Rx { hex } => json!({"t": "rx", "hex": hex}),
            Event::Status(s) => json!({"t": "status", "value": s}),
            Event::Position { x, y } => json!({"t": "pos", "x": x, "y": y}),
            Event::Interface { lights, buttons } => json!({"t": "iface", "lights": lights, "buttons": buttons}),
            Event::Done => json!({"t": "done"}),
            Event::Error(s) => json!({"t": "error", "value": s}),
        }
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect::<Vec<_>>()
        .join(" ")
}

