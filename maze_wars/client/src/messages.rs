use serde::{Serialize, Deserialize};

pub const MAX_PACKET: usize = 1200;      // AR: أقل من MTU | EN: stay under common path MTU
pub const NET_SEND_RATE_HZ: u32 = 12;    // ~20 pkts/sec
pub const INTERP_DELAY_MS: u32 = 100;    // AR: تأخير بسيط للـ interpolation | EN: interpolation delay

// ---------------- Header (light reliability) ----------------
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Header {
    pub seq: u32,       // AR: رقم تسلسلي للحزمة المُرسلة | EN: sender packet sequence
    pub ack: u32,       // AR: آخر seq وصلك من النظير      | EN: last seq seen from peer
    pub ack_bits: u32,  // AR: خريطة استلام آخر 32 seq      | EN: bitmap for previous 32 seqs
    pub time_ms: u32,   // AR: وقت المُرسل (للتنعيم)        | EN: sender time for interpolation
}

// ---------------- Lobby / Level info ----------------
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LobbyPlayer {
    pub id: u32,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LobbyInfo {
    pub players: Vec<LobbyPlayer>,
    pub levels: Vec<String>,      // AR: أسماء ملفات الخرائط | EN: map filenames
    pub current_level: String,    // AR: لا تغيّره عند دخول لاعب جديد | EN: do not change on new joins
    pub max_players: u32,
    pub lobby_elapsed_ms: u32,
}

// ---------------- World state ------------------
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlayerState {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub hp: u16,
    pub vx: f32,
    pub vy: f32,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulletState {
    pub id: u32,
    pub x: f32, pub y: f32,
    pub vx: f32, pub vy: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Snapshot {
    pub tick: u32,
    pub you_id: u32,
    pub last_applied_input_seq: u32, // AR: آخر input seq طبّقه السيرفر | EN: last input seq applied
    pub level_id: String,
    pub level_hash: u64,
    pub players: Vec<PlayerState>,
    pub bullets: Vec<BulletState>,
}

// ---------------- Client -> Server ----------------
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClientToServer {
    Hello { name: String },
    QueryLobby,
    Join { level_id: String },

    // AR: إدخال الحركة مع تسلسل للتنبؤ / التصحيح
    // EN: Movement input with sequencing for prediction/reconciliation
    Input {
        input_seq: u32,
        dt_ms: u16,
        up: bool, down: bool, left: bool, right: bool,
    aim_x: f32, aim_y: f32,
    // Optional hint: client-computed pose for diagnostics (not authoritative)
    client_x: f32, client_y: f32, client_angle: f32,
    },

    Shoot { input_seq: u32, dir_x: f32, dir_y: f32 },
    Ping { nonce: u32 },
}

// ---------------- Server -> Client ----------------
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServerToClient {
    Welcome { player_id: u32, spawn_x: f32, spawn_y: f32, seed: u64 },
    Maze { w: u16, h: u16, data: Vec<u8> },
    Lobby(LobbyInfo),
    Snapshot(Snapshot),
    Hit { victim_id: u32, by_id: u32 },
    Winner { player_id: u32 },
    Pong { nonce: u32 },
}

// ---------------- Packing helpers ----------------
pub fn pack_header_and<T: serde::Serialize>(hdr: &Header, msg: &T) -> Vec<u8> {
    let mut out = bincode::serialize(hdr).expect("header");
    let body = bincode::serialize(msg).expect("msg");
    out.extend_from_slice(&body);
    debug_assert!(out.len() <= MAX_PACKET, "packet too big: {}", out.len());
    out
}

pub fn unpack_header_and<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> (Header, T) {
    let hdr: Header = bincode::deserialize(bytes).expect("hdr");
    let hdr_len = bincode::serialized_size(&hdr).unwrap() as usize;
    let msg: T = bincode::deserialize(&bytes[hdr_len..]).expect("msg");
    (hdr, msg)
}