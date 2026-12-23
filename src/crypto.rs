use aes::Aes256;
use cipher::{BlockDecrypt, BlockEncrypt, KeyInit};

pub const KEK: [u8; 32] = [
    0x18, 0x40, 0x86, 0xc9, 0xcb, 0xb2, 0xe5, 0x1e, 0x00, 0x2c, 0x87, 0x8a, 0x8b, 0x05, 0x38, 0xd9,
    0xaa, 0x60, 0x36, 0x94, 0xdb, 0xc3, 0xdd, 0x83, 0x55, 0x16, 0x21, 0xe2, 0xad, 0x37, 0xcd, 0x4c,
];

fn cipher(key: &[u8]) -> Option<Aes256> {
    if key.len() != 32 {
        return None;
    }
    Some(Aes256::new_from_slice(key).ok()?)
}

pub fn ecb_encrypt(key: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() || data.len() % 16 != 0 {
        return None;
    }
    let c = cipher(key)?;
    let mut out = data.to_vec();
    for blk in out.chunks_exact_mut(16) {
        c.encrypt_block(GenericArray::from_mut_slice(blk));
    }
    Some(out)
}

pub fn ecb_decrypt(key: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() || data.len() % 16 != 0 {
        return None;
    }
    let c = cipher(key)?;
    let mut out = data.to_vec();
    for blk in out.chunks_exact_mut(16) {
        c.decrypt_block(GenericArray::from_mut_slice(blk));
    }
    Some(out)
}

use cipher::generic_array::GenericArray;

pub fn kek_decrypt(data: &[u8]) -> Option<Vec<u8>> {
    ecb_decrypt(&KEK, data)
}
