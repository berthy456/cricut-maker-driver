use cricut_maker::crypto;
use cricut_maker::frame;
use cricut_maker::job::{self, Clamp, Point};
use cricut_maker::opcode as op;
use cricut_maker::session;

fn square() -> Vec<Point> {
    [
        (2.0f32, 1.0f32, false),
        (4.0, 1.0, true),
        (4.0, 3.0, true),
        (2.0, 3.0, true),
        (2.0, 1.0, true),
    ]
    .iter()
    .map(|(x, y, down)| Point {
        x: *x,
        y: *y,
        down: *down,
    })
    .collect()
}

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

#[test]
fn kek_is_the_public_cricut_key() {
    assert_eq!(
        hex("18 40 86 c9 cb b2 e5 1e 00 2c 87 8a 8b 05 38 d9 aa 60 36 94 db c3 dd 83 55 16 21 e2 ad 37 cd 4c"),
        crypto::KEK.to_vec()
    );
}

#[test]
fn kek_round_trip_yields_offset_then_session_key() {
    let key: Vec<u8> = (0x40u8..0x60u8).collect();
    let mut block = vec![0x01u8];
    block.extend_from_slice(&key);
    block.extend_from_slice(&[0x55u8; 15]);
    let ct = crypto::ecb_encrypt(&crypto::KEK, &block).unwrap();
    assert_eq!(ct.len(), 48);
    assert_eq!(session::derive_key(&ct).unwrap(), key);
}

#[test]
fn derive_key_accepts_a_length_prefixed_reply() {
    let key: Vec<u8> = (0x10u8..0x30u8).collect();
    let mut block = vec![0x01u8];
    block.extend_from_slice(&key);
    block.extend_from_slice(&[0x55u8; 15]);
    let ct = crypto::ecb_encrypt(&crypto::KEK, &block).unwrap();
    let mut prefixed = vec![0x30, 0x00];
    prefixed.extend_from_slice(&ct);
    assert_eq!(session::derive_key(&prefixed).unwrap(), key);
}

#[test]
fn pen_setup_matches_the_frame_the_maker_accepted() {
    assert_eq!(
        job::machine_state(Clamp::Pen, 120),
        hex("30 a9 00 00 0d 0c 03 e8 03 e8 02 00 78")
    );
    assert_eq!(
        job::machine_state(Clamp::Blade, 200),
        hex("30 28 00 00 0d 0c 03 e8 03 e8 00 00 c8")
    );
}

#[test]
fn vector_frame_matches_the_one_that_cut() {
    let points = square();
    let refs: Vec<&Point> = points.iter().collect();
    assert_eq!(
        job::vector_frame(&refs),
        hex("43 02 00 00 00 40 00 00 80 3f 00 00 00 80 40 00 00 80 3f 00 00 00 80 40 00 00 40 40 00 00 00 00 40 00 00 40 40 00 00 00 00 40 00 00 80 3f")
    );
}

#[test]
fn vectors_split_at_thirteen() {
    let points: Vec<Point> = (0..30)
        .map(|i| Point {
            x: i as f32,
            y: 0.0,
            down: i > 0,
        })
        .collect();
    let j = job::Job {
        clamp: Clamp::Pen,
        pressure: 120,
        points,
    };
    let frames = job::frames(&j);
    let vector_frames: Vec<&Vec<u8>> = frames.iter().filter(|f| f[0] == op::MULTI_DRAW_VECTOR).collect();
    assert_eq!(vector_frames.len(), 3);
    assert_eq!(vector_frames[0].len(), 1 + 13 * 9);
    assert_eq!(vector_frames[2].len(), 1 + 4 * 9);
}

#[test]
fn encrypted_request_carries_bit_fifteen_and_a_checksum() {
    let key = [0x2au8; 32];
    let body = hex("21 00 00 00");
    let wire = frame::encrypted(&key, &body).unwrap();
    let raw = (wire[0] as u16) << 8 | wire[1] as u16;
    assert!(frame::is_encrypted_header(raw));
    assert_eq!(raw & 0x7fff, 16);

    let plain = crypto::ecb_decrypt(&key, &wire[2..]).unwrap();
    assert_eq!(frame::request_body(&plain).unwrap(), body);
    let mut sum = plain[0].wrapping_add(plain[1]);
    for &v in &plain[2..2 + 4] {
        sum = sum.wrapping_add(v);
    }
    assert_eq!(*plain.last().unwrap(), sum);
}

#[test]
fn position_reply_is_big_endian_floats() {
    let body = hex("b9 40 00 00 00 3f 80 00 00");
    let (x, y) = op::parse_position(&body).unwrap();
    assert_eq!((x, y), (2.0, 1.0));
}

#[test]
fn drop_nak_is_detected() {
    assert!(op::is_drop_nak(&hex("01 72 05 09 c8 46 10 00")));
    assert!(!op::is_drop_nak(&hex("00 43 84 01 c4")));
}
