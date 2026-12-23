use std::sync::mpsc;
use std::thread;

use crate::crypto;
use crate::frame;
use crate::link::Conn;
use crate::opcode as op;

/// A stand-in for the Maker that answers with the frames this machine really sends.
/// It lets the whole pipeline run in CI with no cutter attached.
pub struct SimMachine {
    key: Option<Vec<u8>>,
    buf: Vec<u8>,
    pub requests: Vec<Vec<u8>>,
    x: f32,
    y: f32,
    mat_loaded: bool,
    drawing: bool,
    polls: usize,
    go_after: usize,
}

impl Default for SimMachine {
    fn default() -> Self {
        SimMachine {
            key: None,
            buf: Vec::new(),
            requests: Vec::new(),
            x: 0.0,
            y: 0.0,
            mat_loaded: true,
            drawing: false,
            polls: 0,
            go_after: 2,
        }
    }
}

impl SimMachine {
    fn lights(&self) -> u8 {
        if self.mat_loaded {
            0xd3
        } else {
            0xc3
        }
    }

    fn status(&self) -> Vec<u8> {
        let state = if self.drawing { 0x0a } else { 0x68 };
        let mat = if self.mat_loaded { 0x11 } else { 0x00 };
        vec![op::MACHINE_STATUS, state, mat, 0, 0, 0, 0, 0, 0]
    }

    /// Byte 3 of the Maker's `73` reply: `00` idle, `22` on the poll a Go press is
    /// caught in, `02` latched after it.
    fn buttons(&mut self) -> u8 {
        self.polls += 1;
        if self.polls < self.go_after {
            0x00
        } else if self.polls == self.go_after {
            0x22
        } else {
            0x02
        }
    }

    fn position(&self) -> Vec<u8> {
        let mut v = vec![op::READ_POSITION];
        v.extend_from_slice(&self.x.to_be_bytes());
        v.extend_from_slice(&self.y.to_be_bytes());
        v
    }

    fn reply_block(&self, body: &[u8]) -> Vec<u8> {
        let total = (body.len() + 3 + 15) / 16 * 16;
        let mut b = vec![0u8; total];
        b[0] = (body.len() & 0xff) as u8;
        b[1] = ((body.len() >> 8) & 0xff) as u8;
        b[2..2 + body.len()].copy_from_slice(body);
        let mut sum = b[0].wrapping_add(b[1]);
        for &v in body {
            sum = sum.wrapping_add(v);
        }
        *b.last_mut().unwrap() = sum;
        b
    }

    fn encrypt_reply(&self, body: &[u8]) -> Option<Vec<u8>> {
        let key = self.key.as_ref()?;
        let blk = self.reply_block(body);
        let ct = crypto::ecb_encrypt(key, &blk)?;
        let hdr = 0x8000 | blk.len();
        let mut out = vec![((hdr >> 8) & 0xff) as u8, (hdr & 0xff) as u8];
        out.extend_from_slice(&ct);
        Some(out)
    }

    fn parse_request(&self, cipher: &[u8]) -> Option<Vec<u8>> {
        let key = self.key.as_ref()?;
        let blk = crypto::ecb_decrypt(key, cipher)?;
        Some(frame::request_body(&blk)?.to_vec())
    }

    /// Feeds one wire frame in, returns the bytes the machine puts back on the wire.
    pub fn handle(&mut self, raw: u16, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();

        if !frame::is_encrypted_header(raw) {
            let body = payload.to_vec();
            match body[0] {
                op::NEW_AES => {
                    let key = demo_key();
                    let mut block = vec![0x01u8];
                    block.extend_from_slice(&key);
                    block.extend_from_slice(&demo_tail());
                    let ct = crypto::ecb_encrypt(&crypto::KEK, &block).unwrap();
                    self.key = Some(key);
                    let hdr = 0x8000 | ct.len();
                    let mut framed = vec![(hdr >> 8) as u8, (hdr & 0xff) as u8];
                    framed.extend_from_slice(&ct);
                    return framed;
                }
                _ => return out,
            }
        }

        let Some(body) = self.parse_request(payload) else {
            return out;
        };
        self.requests.push(body.clone());

        let replies: Vec<Vec<u8>> = match body[0] {
            op::MACHINE_STATUS => vec![self.status()],
            op::INTERFACE_STATE => {
                let buttons = self.buttons();
                vec![vec![op::INTERFACE_STATE, self.lights(), 0x0f, buttons, 0x03, 0x00]]
            }
            op::READ_POSITION => vec![self.position()],
            op::CLEAR_BUTTONS => {
                self.polls = 0;
                vec![body.clone()]
            }
            op::SET_LIGHTS => vec![vec![0x01, op::SET_LIGHTS, 0x05, 0x09, 0xc8, 0x46, 0x10, 0x00]],
            op::ORIENT_BLADE => vec![],
            op::SET_MACHINE_STATE => {
                let mut echo = body.clone();
                echo[1] = 0x00;
                vec![echo]
            }
            op::GEOMETRY => vec![vec![0x00, op::GEOMETRY, 0x05, 0x01, 0xc8]],
            op::BEGIN_DRAW => {
                self.drawing = true;
                vec![vec![0x00, op::BEGIN_DRAW, 0x84, 0x01, 0xc7]]
            }
            op::MULTI_DRAW_VECTOR => {
                let mut extra = vec![vec![0x00, op::MULTI_DRAW_VECTOR, 0x84, 0x01, 0xc4]];
                for entry in body[1..].chunks(9) {
                    if entry.len() == 9 {
                        self.x = f32::from_le_bytes([entry[1], entry[2], entry[3], entry[4]]);
                        self.y = f32::from_le_bytes([entry[5], entry[6], entry[7], entry[8]]);
                        extra.push(self.position());
                    }
                }
                extra
            }
            op::END_DRAW => {
                self.drawing = false;
                vec![vec![0x00, op::END_DRAW, 0x80, 0x00, 0xc4]]
            }
            op::UNLOAD_MAT => {
                self.mat_loaded = false;
                vec![vec![0x14, 0x00, 0x00, 0x00], self.status()]
            }
            _ => vec![vec![0x01, body[0], 0x00]],
        };

        for r in replies {
            if let Some(f) = self.encrypt_reply(&r) {
                out.extend_from_slice(&f);
            }
        }
        out
    }
}

fn demo_key() -> Vec<u8> {
    (1u8..=32).collect()
}

fn demo_tail() -> Vec<u8> {
    vec![0x77u8; 15]
}

/// Starts the simulated machine and returns the host side of the wire.
pub fn connect() -> Conn {
    let (host_tx, sim_rx) = mpsc::channel::<Vec<u8>>();
    let (sim_tx, host_rx) = mpsc::channel::<Vec<u8>>();

    thread::spawn(move || {
        let mut machine = SimMachine::default();
        while let Ok(chunk) = sim_rx.recv() {
            machine.buf.extend_from_slice(&chunk);
            for (raw, payload) in frame::take_frames(&mut machine.buf) {
                let reply = machine.handle(raw, &payload);
                if sim_tx.send(reply).is_err() {
                    break;
                }
            }
        }
    });

    Conn::new(host_tx, host_rx)
}
