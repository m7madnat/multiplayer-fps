// config.rs
// EN: Load server configuration from YAML, with sane defaults if file missing.
// AR: تحميل إعدادات السيرفر من YAML، مع افتراضات معقولة إن لم يوجد الملف.

use serde::Deserialize;
use std::{fs, path::Path};

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    /// EN: Address to bind, e.g. "0.0.0.0:40000"
    /// AR: عنوان الربط، مثل "0.0.0.0:40000"
    pub bind_addr: String,

    /// EN: Server tick rate (simulation/broadcast cadence). Not strictly used in your current main.rs yet.
    /// AR: تردد التِك للسيرفر (إرسال/محاكاة). غير مستخدم بشكل صارم حاليًا في main.rs.
    pub tick_hz: u32,

    /// EN: List of available levels; current_level must stay fixed when new players join (per your spec).
    /// AR: قائمة الخرائط المتاحة؛ current_level يبقى ثابت عند دخول لاعبين جدد (حسب متطلباتك).
    pub levels: Vec<String>,

    /// EN: The chosen fixed level id/filename.
    /// AR: اسم/معرّف الخريطة الحالية الثابتة.
    pub current_level: String,

    /// EN: Max players the server accepts.
    /// AR: الحد الأقصى لعدد اللاعبين.
    pub max_players: u32,

    /// EN: Optional seed for RNG; if None you can pick a random in main.rs.
    /// AR: Seed اختياري للمولّد العشوائي؛ لو None ممكن تختاري عشوائيًا في main.rs.
    pub seed: Option<u64>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: "127.0.0.1:40000".to_string(),
            tick_hz: 30,
            levels: vec![
                "level1.map".to_string(),
                "level2.map".to_string(),
                "level3.map".to_string(),
            ],
            current_level: "level1.map".to_string(),
            max_players: 16,
            seed: None,
        }
    }
}

impl ServerConfig {
    /// EN: Load from a YAML file; if file is missing or invalid, fall back to defaults.
    /// AR: تحميل من ملف YAML؛ وإن لم يُوجد الملف أو كان غير صالح، نعود لقيم افتراضية.
    pub fn load_or_default<P: AsRef<Path>>(path: P) -> Self {
        match fs::read_to_string(&path) {
            Ok(txt) => match serde_yaml::from_str::<ServerConfig>(&txt) {
                Ok(cfg) => cfg,
                Err(err) => {
                    eprintln!("[config] parse error: {err}. Using defaults.");
                    ServerConfig::default()
                }
            },
            Err(_) => {
                eprintln!("[config] file not found. Using defaults.");
                ServerConfig::default()
            }
        }
    }

    // (strict loader removed as unused)
}
