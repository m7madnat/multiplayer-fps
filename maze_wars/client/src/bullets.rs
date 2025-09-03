use crate::player::Player;
use crate::{SCREEN_H, SCREEN_W};
use sdl2::pixels::Color;
use sdl2::render::Canvas;
use sdl2::video::Window;

// -------------------- Bullet Struct --------------------
#[derive(Debug, Clone)]
pub struct Bullet {
    pub x: f32,
    pub y: f32,
    pub dir_x: f32,
    pub dir_y: f32,
    pub speed: f32,
}

impl Bullet {
    pub fn update(&mut self, dt: f32) {
        self.x += self.dir_x * self.speed * dt;
        self.y += self.dir_y * self.speed * dt;
    }
}

// -------------------- update and remove bullets --------------------
pub fn update_bullets(bullets: &mut Vec<Bullet>, dt: f32, grid: &Vec<Vec<u8>>) {
    for b in bullets.iter_mut() {
        b.update(dt);
    }

    // remove bullets that hit walls or go out of bounds
    bullets.retain(|b| {
        let gx = b.x.floor() as i32;
        let gy = b.y.floor() as i32;
        if gy < 0 || gx < 0 || (gy as usize) >= grid.len() || (gx as usize) >= grid[0].len() {
            return false;
        }
        grid[gy as usize][gx as usize] == 0
    });
}

// -------------------- draw bullets (billboarded, z-buffer occluded) --------------------
pub fn draw_bullets(
    canvas: &mut Canvas<Window>,
    bullets: &Vec<Bullet>,
    you: &Player,
    depth: &[f32],
) -> Result<(), String> {
    let pitch_px: i32 = (you.pitch * ((SCREEN_H as f32) * 0.45)) as i32;

    let cos = you.angle.cos();
    let sin = you.angle.sin();
    let lens = (you.fov * 0.5).tan();

    for b in bullets.iter() {
        // World to camera space
        let dx = b.x - you.x;
        let dy = b.y - you.y;
        let z = dx * cos + dy * sin;         // forward depth
        let x_cam = -dx * sin + dy * cos;     // right

        if z <= 0.05 { continue; } // behind or too close

        let nx = x_cam / (z * lens);
        let sx = ((SCREEN_W as f32) * (0.5 + 0.5 * nx)) as i32;

        // Size scales with distance; keep small
        let h = ((SCREEN_H as f32) / z.max(0.1) * 0.08).clamp(3.0, 10.0) as i32;
        let w = ((h as f32) * 0.6).max(2.0) as i32; // at least 2px wide

        let top = SCREEN_H / 2 + pitch_px - h / 2;
        let left = sx - w / 2;
        let right = left + w;

        let y1 = top.max(0);
        let y2 = (top + h).min(SCREEN_H);

        canvas.set_draw_color(Color::RGB(255, 230, 80));
        for xcol in left.max(0)..right.min(SCREEN_W) {
            if (xcol as usize) < depth.len() && z < depth[xcol as usize] {
                let _ = canvas.draw_line((xcol, y1), (xcol, y2));
            }
        }
    }

    Ok(())
}
