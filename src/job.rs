use crate::opcode as op;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clamp {
    Pen,
    Blade,
}

#[derive(Clone, Debug)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    pub down: bool,
}

#[derive(Clone, Debug)]
pub struct Job {
    pub clamp: Clamp,
    pub pressure: u16,
    pub points: Vec<Point>,
}

impl Default for Job {
    fn default() -> Self {
        Job {
            clamp: Clamp::Pen,
            pressure: 120,
            points: Vec::new(),
        }
    }
}

pub fn clamp_name(c: &str) -> Result<Clamp, String> {
    match c {
        "pen" => Ok(Clamp::Pen),
        "blade" => Ok(Clamp::Blade),
        other => Err(format!("unknown clamp {}", other)),
    }
}

pub const GEOMETRY: &[u8] = &[
    0x31, 0x0f, 0x0f, 0x0f, 0x0f, 0x0f, 0x01, 0x2c, 0x01, 0x2c, 0x01, 0x90, 0x01, 0x90, 0x03, 0xe8,
    0x01, 0x2c, 0x01, 0x2c, 0x01, 0x90, 0x01, 0x90, 0x03, 0xe8, 0x03, 0xe8, 0x03, 0xe8, 0x07, 0xd0,
    0x07, 0xd0, 0x09, 0xc4, 0x03, 0xe8, 0x03, 0xe8, 0x0f, 0x14, 0x0f, 0x14, 0x61, 0xa8,
];

pub fn machine_state(clamp: Clamp, pressure: u16) -> Vec<u8> {
    let (sub, tool) = match clamp {
        Clamp::Pen => (0xa9u8, 0x02u8),
        Clamp::Blade => (0x28, 0x00),
    };
    let mut v = vec![op::SET_MACHINE_STATE, sub, 0, 0, 0x0d, 0x0c, 0x03, 0xe8, 0x03, 0xe8, tool];
    v.extend_from_slice(&pressure.to_be_bytes());
    v
}

pub fn vector_frame(points: &[&Point]) -> Vec<u8> {
    let mut v = vec![op::MULTI_DRAW_VECTOR];
    for p in points {
        let kind = if p.down { op::VECTOR_LINE } else { op::VECTOR_MOVE };
        v.extend_from_slice(&op::vector_entry(kind, p.x, p.y));
    }
    v
}

/// The frame sequence this Maker accepts, in order.
pub fn frames(job: &Job) -> Vec<Vec<u8>> {
    let mut out = vec![
        machine_state(job.clamp, job.pressure),
        GEOMETRY.to_vec(),
        vec![op::BEGIN_DRAW, 0, 0, 0],
    ];
    for chunk in job.points.chunks(op::VECTORS_PER_FRAME) {
        let refs: Vec<&Point> = chunk.iter().collect();
        out.push(vector_frame(&refs));
    }
    out.push(vec![op::END_DRAW, 0, 0, 0]);
    out
}

/// Reads the newline-delimited job format shared with the inkcut plugin.
pub fn from_json_lines(text: &str) -> Result<Job, String> {
    let mut job = Job::default();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let v: Value = serde_json::from_str(line).map_err(|e| format!("line {}: {}", i + 1, e))?;
        let kind = v.get("t").and_then(Value::as_str).unwrap_or("");
        match kind {
            "job" => {
                if let Some(c) = v.get("clamp").and_then(Value::as_str) {
                    job.clamp = clamp_name(c).map_err(|e| format!("line {}: {}", i + 1, e))?;
                }
                if let Some(p) = v.get("pressure").and_then(Value::as_f64) {
                    job.pressure = p.clamp(0.0, 65535.0) as u16;
                }
            }
            "move" => {
                let x = v.get("x").and_then(Value::as_f64).ok_or("move needs x")? as f32;
                let y = v.get("y").and_then(Value::as_f64).ok_or("move needs y")? as f32;
                let down = v.get("down").and_then(Value::as_bool).unwrap_or(false);
                job.points.push(Point { x, y, down });
            }
            "end" => {}
            other => return Err(format!("line {}: unknown message {}", i + 1, other)),
        }
    }
    Ok(job)
}

/// Reads the hex frames files the Swift driver already runs, for A/B comparison.
pub fn from_hex_frames(text: &str) -> Result<Vec<Vec<u8>>, String> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut body = Vec::new();
        for part in line.split_whitespace() {
            let b = u8::from_str_radix(part, 16).map_err(|_| format!("line {}: bad byte {}", i + 1, part))?;
            body.push(b);
        }
        if body.is_empty() {
            return Err(format!("line {}: empty frame", i + 1));
        }
        out.push(body);
    }
    Ok(out)
}
