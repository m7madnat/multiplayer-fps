// path: client/src/ui.rs
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use crate::messages::PlayerState;

const MINI_TILE: i32 = 4;
const MINI_ORIGIN_X: i32 = 20;
const MINI_ORIGIN_Y: i32 = 20;

// ... removed old minimap helpers; single source of truth is server snapshot

// (imports are declared at the top of this module)
// Render minimap using server snapshot players so all clients see identical positions
pub fn draw_minimap_from_states(
    canvas: &mut sdl2::render::Canvas<sdl2::video::Window>,
    grid: &Vec<Vec<u8>>, 
    players: &Vec<PlayerState>,
    my_id: u32,
) -> Result<(), String> {
    // draw walls
    for (gy, row) in grid.iter().enumerate() {
        for (gx, &cell) in row.iter().enumerate() {
            if cell != 0 {
                let x = MINI_ORIGIN_X + (gx as i32) * MINI_TILE;
                let y = MINI_ORIGIN_Y + (gy as i32) * MINI_TILE;
                canvas.set_draw_color(Color::RGB(235, 235, 232));
                canvas.fill_rect(Rect::new(x, y, MINI_TILE as u32, MINI_TILE as u32))?;
            }
        }
    }
    // draw players from snapshot
    for p in players {
        let px = MINI_ORIGIN_X + ((p.x * (MINI_TILE as f32)) as i32);
        let py = MINI_ORIGIN_Y + ((p.y * (MINI_TILE as f32)) as i32);
        if p.id == my_id {
            canvas.set_draw_color(Color::RGB(60, 200, 60)); // you = green
        } else {
            canvas.set_draw_color(Color::RGB(255, 40, 40)); // others = red
        }
        let _ = canvas.fill_rect(Rect::new(px - 2, py - 2, 6, 6));
    }
    Ok(())
}
// (debug pose overlay removed per request)
