use crate::crypto;

pub fn block(body: &[u8]) -> Vec<u8> {
    let total = (body.len() + 3 + 15) / 16 * 16;
    let mut b = vec![0u8; total];
    b[0] = ((body.len() >> 8) & 0xff) as u8;
    b[1] = (body.len() & 0xff) as u8;
    b[2..2 + body.len()].copy_from_slice(body);
    let mut sum = b[0].wrapping_add(b[1]);
    for &v in body {
        sum = sum.wrapping_add(v);
    }
    *b.last_mut().unwrap() = sum;
    b
}

pub fn plaintext(body: &[u8]) -> Vec<u8> {
    let mut f = vec![((body.len() >> 8) & 0xff) as u8, (body.len() & 0xff) as u8];
    f.extend_from_slice(body);
    f
}

pub fn encrypted(key: &[u8], body: &[u8]) -> Option<Vec<u8>> {
    let blk = block(body);
    let ct = crypto::ecb_encrypt(key, &blk)?;
    let hdr = 0x8000 | blk.len();
    let mut f = vec![((hdr >> 8) & 0xff) as u8, (hdr & 0xff) as u8];
    f.extend_from_slice(&ct);
    Some(f)
}

pub fn is_encrypted_header(raw: u16) -> bool {
    raw & 0x8000 != 0
}

/// A decrypted request block: `[u16 big-endian len][body][padding][checksum]`.
pub fn request_body(plain: &[u8]) -> Option<&[u8]> {
    split_body(plain, true)
}

/// A decrypted reply block: `[u16 little-endian len][body][padding][checksum]`.
pub fn reply_body(plain: &[u8]) -> Option<&[u8]> {
    split_body(plain, false)
}

fn split_body(plain: &[u8], big_endian: bool) -> Option<&[u8]> {
    if plain.len() < 2 {
        return None;
    }
    let len = if big_endian {
        (plain[0] as usize) << 8 | plain[1] as usize
    } else {
        (plain[1] as usize) << 8 | plain[0] as usize
    };
    if len == 0 || plain.len() < 2 + len {
        return None;
    }
    Some(&plain[2..2 + len])
}

/// Splits a receive buffer into complete wire frames.
pub fn take_frames(buf: &mut Vec<u8>) -> Vec<(u16, Vec<u8>)> {
    let mut out = Vec::new();
    loop {
        if buf.len() < 2 {
            return out;
        }
        let raw = (buf[0] as u16) << 8 | buf[1] as u16;
        let n = (raw & 0x7fff) as usize;
        if n == 0 || n > 4096 {
            buf.remove(0);
            continue;
        }
        if buf.len() < 2 + n {
            return out;
        }
        let body = buf[2..2 + n].to_vec();
        buf.drain(..2 + n);
        out.push((raw, body));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_pads_to_sixteen_with_checksum() {
        let b = block(&[0x60, 0, 0, 0]);
        assert_eq!(b.len(), 16);
        assert_eq!(&b[..6], &[0x00, 0x04, 0x60, 0x00, 0x00, 0x00]);
        assert_eq!(b[15], 0x00 + 0x04 + 0x60);
    }

    #[test]
    fn checksum_wraps_and_counts_length_bytes() {
        let body = vec![0xff; 20];
        let b = block(&body);
        assert_eq!(b.len(), 32);
        let mut sum = 0x00u8.wrapping_add(0x14);
        for _ in 0..20 {
            sum = sum.wrapping_add(0xff);
        }
        assert_eq!(b[31], sum);
    }

    #[test]
    fn plaintext_frame_has_no_padding() {
        assert_eq!(plaintext(&[0x73]), vec![0x00, 0x01, 0x73]);
    }

    #[test]
    fn encrypted_header_sets_bit_fifteen() {
        let key = [7u8; 32];
        let f = encrypted(&key, &[0x73]).unwrap();
        assert_eq!(f.len(), 18);
        assert_eq!((f[0] as u16) << 8 | f[1] as u16, 0x8010);
    }

    #[test]
    fn reply_length_is_little_endian() {
        let plain = [0x06, 0x00, 0x73, 0xd3, 0x0f, 0x00, 0x03, 0x00, 0, 0, 0, 0, 0, 0, 0, 0x00];
        assert_eq!(reply_body(&plain).unwrap(), &[0x73, 0xd3, 0x0f, 0x00, 0x03, 0x00]);
    }

    #[test]
    fn take_frames_handles_partial_and_stuck_bytes() {
        let mut buf = vec![0x00, 0x03, 0x60, 0x01, 0x00, 0x01, 0x73];
        let frames = take_frames(&mut buf);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].1, vec![0x60, 0x01, 0x00]);
        assert_eq!(buf, vec![0x01, 0x73]);
    }
}
