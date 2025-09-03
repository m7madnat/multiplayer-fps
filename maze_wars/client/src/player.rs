// Client Player now only holds render/camera pose; movement is server-authoritative

#[derive(Debug, Clone, Copy)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub fov: f32,
    pub pitch: f32,
}

impl Player {}
