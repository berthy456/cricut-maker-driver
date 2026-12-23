pub const BEGIN_DRAW: u8 = 0x21;
pub const END_DRAW: u8 = 0x22;
pub const LOAD: u8 = 0x11;
pub const SET_MACHINE_STATE: u8 = 0x30;
pub const GEOMETRY: u8 = 0x31;
pub const SPEED_REGISTER: u8 = 0x3e;
pub const MULTI_DRAW_VECTOR: u8 = 0x43;
pub const MACHINE_STATUS: u8 = 0x60;
pub const ABORT: u8 = 0x68;
pub const CLEAR_BUTTONS: u8 = 0x71;
pub const SET_LIGHTS: u8 = 0x72;
pub const INTERFACE_STATE: u8 = 0x73;
pub const ORIENT_BLADE: u8 = 0x76;
pub const UNLOAD_MAT: u8 = 0x84;
pub const READ_POSITION: u8 = 0xb9;
pub const SEED_RANDOM: u8 = 0xcf;
pub const NEW_AES: u8 = 0xc7;
pub const PRE_HANDSHAKE: u8 = 0xe5;
pub const CLEAR_ERRORS: u8 = 0x0a;
pub const SPEED_REGISTER_2: u8 = 0xee;

pub const VECTORS_PER_FRAME: usize = 13;
pub const VECTOR_MOVE: u8 = 2;
pub const VECTOR_LINE: u8 = 0;

pub const BUTTON_GO: u8 = 0x02;
pub const BUTTON_LOAD: u8 = 0x04;
pub const BUTTON_PAUSE: u8 = 0x10;

pub const LIGHT_MAT_LOADED: u8 = 0x10;

pub fn name(op: u8) -> &'static str {
    match op {
        BEGIN_DRAW => "BeginDraw",
        END_DRAW => "EndDraw",
        LOAD => "Load",
        SET_MACHINE_STATE => "SetMachineState",
        GEOMETRY => "Geometry",
        SPEED_REGISTER => "SpeedRegister",
        MULTI_DRAW_VECTOR => "MultiDrawVector",
        MACHINE_STATUS => "MachineStatus",
        ABORT => "Abort",
        CLEAR_BUTTONS => "ClearButtons",
        SET_LIGHTS => "SetLights",
        INTERFACE_STATE => "InterfaceState",
        ORIENT_BLADE => "OrientBlade",
        UNLOAD_MAT => "UnloadMat",
        READ_POSITION => "ReadPosition",
        SEED_RANDOM => "SeedRandom",
        NEW_AES => "NewAES",
        PRE_HANDSHAKE => "PreHandshake",
        CLEAR_ERRORS => "ClearErrors",
        _ => "Unknown",
    }
}

/// The Maker puts the accept/drop flag in the first byte (`00 43 …`, `01 72 …`);
/// the Explore Air 2 puts it in the second (`07 01 43 …`).
pub fn is_drop_nak(body: &[u8]) -> bool {
    body.first() == Some(&0x01) || body.get(1) == Some(&0x01)
}

pub fn vector_entry(kind: u8, x: f32, y: f32) -> Vec<u8> {
    let mut v = vec![kind];
    v.extend_from_slice(&x.to_le_bytes());
    v.extend_from_slice(&y.to_le_bytes());
    v
}

pub fn parse_position(body: &[u8]) -> Option<(f32, f32)> {
    if body.len() < 9 || body[0] != READ_POSITION {
        return None;
    }
    let x = u32::from_be_bytes([body[1], body[2], body[3], body[4]]);
    let y = u32::from_be_bytes([body[5], body[6], body[7], body[8]]);
    Some((f32::from_bits(x), f32::from_bits(y)))
}
