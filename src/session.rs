use std::time::{Duration, Instant};

use crate::crypto;
use crate::events::{hex, Event};
use crate::frame;
use crate::link::Conn;
use crate::opcode as op;

pub struct Session {
    pub key: Vec<u8>,
}

fn random(n: usize) -> Vec<u8> {
    let mut v = vec![0u8; n];
    if getrandom::getrandom(&mut v).is_err() {
        for (i, b) in v.iter_mut().enumerate() {
            *b = (i as u8).wrapping_add(0x5b);
        }
    }
    v
}

/// The `c7` reply is 48 bytes of KEK ciphertext: `[offset][32-byte key][tail]`.
/// Some firmwares prefix it with a 2-byte inner length.
pub fn derive_key(reply: &[u8]) -> Option<Vec<u8>> {
    for skip in [0usize, 2usize] {
        if reply.len() < skip + 48 {
            continue;
        }
        let pt = crypto::kek_decrypt(&reply[skip..skip + 48])?;
        let off = pt[0] as usize;
        if off == 0 || off + 32 > pt.len() {
            continue;
        }
        return Some(pt[off..off + 32].to_vec());
    }
    None
}

fn send_plain(conn: &mut Conn, body: &[u8]) -> Result<(), String> {
    conn.send(&frame::plaintext(body))
}

fn send_encrypted(conn: &mut Conn, s: &Session, body: &[u8]) -> Result<(), String> {
    let f = frame::encrypted(&s.key, body).ok_or("cannot encrypt frame")?;
    conn.send(&f)
}

/// The next complete body on the wire, decrypted when the header says it is.
fn next_body(conn: &mut Conn, s: Option<&Session>, deadline: Instant) -> Option<Vec<u8>> {
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        let (raw, body) = conn.recv_frame(left)?;
        if !frame::is_encrypted_header(raw) {
            return Some(body);
        }
        // Before the key is known the c7 reply still carries bit 15.
        let Some(key) = s.map(|x| x.key.as_slice()) else {
            return Some(body);
        };
        let Some(plain) = crypto::ecb_decrypt(key, &body) else {
            continue;
        };
        if let Some(b) = frame::reply_body(&plain) {
            return Some(b.to_vec());
        }
    }
}

/// A reply carries the opcode it answers, either first (`60`, `73`) or second (`00 43`).
fn is_reply(body: &[u8], want: u8) -> bool {
    body.first() == Some(&want) || body.get(1) == Some(&want)
}

fn note(body: &[u8], emit: &mut dyn FnMut(Event)) {
    emit(Event::Rx { hex: hex(body) });
    if body.first() == Some(&op::READ_POSITION) {
        if let Some((x, y)) = op::parse_position(body) {
            emit(Event::Position { x, y });
        }
    }
}

fn drain(conn: &mut Conn, s: Option<&Session>, timeout: Duration, emit: &mut dyn FnMut(Event)) {
    let deadline = Instant::now() + timeout;
    while let Some(body) = next_body(conn, s, deadline) {
        note(&body, emit);
    }
}

pub fn connect(conn: &mut Conn, emit: &mut dyn FnMut(Event)) -> Result<Session, String> {
    let mut pre = vec![op::PRE_HANDSHAKE];
    pre.extend(std::iter::repeat(0u8).take(61));
    send_plain(conn, &pre)?;
    drain(conn, None, Duration::from_millis(400), emit);

    for attempt in 1..=8 {
        emit(Event::Status(format!("handshake attempt {}", attempt)));
        let mut seed = vec![op::SEED_RANDOM];
        seed.extend(random(3));
        send_plain(conn, &seed)?;
        drain(conn, None, Duration::from_millis(300), emit);

        let mut newaes = vec![op::NEW_AES];
        newaes.extend(random(48));
        send_plain(conn, &newaes)?;

        let deadline = Instant::now() + Duration::from_secs(5);
        while let Some(body) = next_body(conn, None, deadline) {
            note(&body, emit);
            if body.len() < 48 {
                continue;
            }
            let Some(key) = derive_key(&body) else { continue };
            let session = Session { key };
            if verifies(conn, &session) {
                emit(Event::Status("session key accepted".into()));
                return Ok(session);
            }
            emit(Event::Status("key did not decrypt a reply, retrying".into()));
        }
    }
    Err("no session key recovered".into())
}

fn verifies(conn: &mut Conn, s: &Session) -> bool {
    if send_encrypted(conn, s, &[op::MACHINE_STATUS, 0, 0, 0]).is_err() {
        return false;
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while let Some(body) = next_body(conn, Some(s), deadline) {
        if is_reply(&body, op::MACHINE_STATUS) {
            return true;
        }
    }
    false
}

pub fn request(
    conn: &mut Conn,
    s: &Session,
    body: &[u8],
    emit: &mut dyn FnMut(Event),
) -> Option<Vec<u8>> {
    let want = body[0];
    let f = frame::encrypted(&s.key, body)?;
    emit(Event::Tx { hex: hex(body), enc: true });
    conn.send(&f).ok()?;
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let reply = next_body(conn, Some(s), deadline)?;
        if is_reply(&reply, want) {
            emit(Event::Rx { hex: hex(&reply) });
            return Some(reply);
        }
        note(&reply, emit);
    }
}
