use crate::player::Player;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::Canvas;
use sdl2::render::Texture;
use sdl2::video::Window;
use crate::messages::PlayerState;

// -------------------- build 3d using raycasting --------------------
pub fn ray_cast(
    canvas: &mut sdl2::render::Canvas<sdl2::video::Window>,
    grid: &Vec<Vec<u8>>,
    player: &Player,
    screen_w: i32,
    screen_h: i32,
    depth: &mut [f32]
) -> Result<(), String> {
    assert_eq!(depth.len(), screen_w as usize);
    for d in depth.iter_mut() {
        *d = f32::INFINITY;
    }
    let pitch_offset: i32 = (player.pitch * ((screen_h as f32) * 0.45)) as i32;

    // ceiling: from y=0 .. horizon_y
    let horizon_y = screen_h / 2 + pitch_offset;
    let ceil_h = horizon_y.clamp(0, screen_h);
    canvas.set_draw_color(Color::RGB(138, 165, 184));
    if ceil_h > 0 {
        canvas.fill_rect(Rect::new(0, 0, screen_w as u32, ceil_h as u32))?;
    }

    // floor: from horizon_y .. bottom
    let floor_y = ceil_h;
    let floor_h = (screen_h - floor_y).max(0);
    canvas.set_draw_color(Color::RGB(138, 165, 184));
    if floor_h > 0 {
        canvas.fill_rect(Rect::new(0, floor_y, screen_w as u32, floor_h as u32))?;
    }

    // camera basis
    let dir_x = player.angle.cos();
    let dir_y = player.angle.sin();
    let plane_scale = (player.fov * 0.5f32).tan();
    let plane_x = -dir_y * plane_scale;
    let plane_y = dir_x * plane_scale;

    let h = grid.len();
    let w = grid[0].len();

    for x in 0..screen_w {
        let camera_x = (2.0f32 * (x as f32)) / (screen_w as f32) - 1.0f32;
        let ray_dir_x = dir_x + plane_x * camera_x;
        let ray_dir_y = dir_y + plane_y * camera_x;

        let mut map_x = player.x.floor() as i32;
        let mut map_y = player.y.floor() as i32;

        let delta_dist_x = if ray_dir_x == 0.0 {
            f32::INFINITY
        } else {
            (1.0f32 / ray_dir_x).abs()
        };
        let delta_dist_y = if ray_dir_y == 0.0 {
            f32::INFINITY
        } else {
            (1.0f32 / ray_dir_y).abs()
        };

        let (step_x, mut side_dist_x) = if ray_dir_x < 0.0 {
            (-1, (player.x - (map_x as f32)) * delta_dist_x)
        } else {
            (1, ((map_x as f32) + 1.0f32 - player.x) * delta_dist_x)
        };
        let (step_y, mut side_dist_y) = if ray_dir_y < 0.0 {
            (-1, (player.y - (map_y as f32)) * delta_dist_y)
        } else {
            (1, ((map_y as f32) + 1.0f32 - player.y) * delta_dist_y)
        };

        let mut hit = false;
        let mut side = 0; // 0=x hit, 1=y hit

        while !hit {
            if side_dist_x < side_dist_y {
                side_dist_x += delta_dist_x;
                map_x += step_x;
                side = 0;
            } else {
                side_dist_y += delta_dist_y;
                map_y += step_y;
                side = 1;
            }

            // out of bounds
            if map_y < 0 || map_x < 0 || (map_y as usize) >= h || (map_x as usize) >= w {
                break;
            }
            if grid[map_y as usize][map_x as usize] != 0 {
                hit = true;
            }
        }

        if hit {
            let perp_dist = (
                if side == 0 {
                    ((map_x as f32) - player.x + ((1 - step_x) as f32) * 0.5f32) / ray_dir_x
                } else {
                    ((map_y as f32) - player.y + ((1 - step_y) as f32) * 0.5f32) / ray_dir_y
                }
            ).abs();

            if perp_dist.is_finite() && perp_dist > 0.0001 {
                depth[x as usize] = perp_dist; // ← NEW: خزِّن عمق العمود

                let line_h = ((screen_h as f32) / perp_dist) as i32;

                let draw_start = (screen_h - line_h) / 2 + pitch_offset;
                let draw_end = (screen_h + line_h) / 2 + pitch_offset;

                // simple side shading
                let (r, g, b) = if side == 1 { (60, 90, 110) } else { (79, 109, 137) };
                canvas.set_draw_color(Color::RGB(r, g, b));
                canvas.draw_line((x, draw_start.max(0)), (x, draw_end.min(screen_h)))?;
            }
        }
    }

    Ok(())
}

// -------------------- draw weapon --------------------
pub fn draw_weapon(
    canvas: &mut Canvas<Window>,
    weapon_tex: &Texture,
    screen_w: i32,
    screen_h: i32
) -> Result<(), String> {
    let query = weapon_tex.query();
    let scale = 1.5; // 1.0 = normal, >1 = bigger, <1 = smaller

    let dst_rect = Rect::new(
        screen_w / 2 - (((query.width as f32) * scale) as i32) / 2,
        screen_h - (((query.height as f32) * scale) as i32),
        ((query.width as f32) * scale) as u32,
        ((query.height as f32) * scale) as u32
    );

    canvas.copy(weapon_tex, None, Some(dst_rect))?;
    Ok(())
}

// -------------------- draw crosshair at screen center --------------------
pub fn draw_crosshair(
    canvas: &mut Canvas<Window>,
    screen_w: i32,
    screen_h: i32,
    size: i32,
    color: Color,
) -> Result<(), String> {
    let cx = screen_w / 2;
    let cy = screen_h / 2;
    canvas.set_draw_color(color);
    // horizontal line
    let _ = canvas.draw_line((cx - size, cy), (cx + size, cy));
    // vertical line
    let _ = canvas.draw_line((cx, cy - size), (cx, cy + size));
    Ok(())
}

// -------------------- draw remote players (billboards with z-buffer occlusion) --------------------
pub fn draw_remote_players(
    canvas: &mut sdl2::render::Canvas<sdl2::video::Window>,
    you: &Player,
    actors: &[PlayerState],
    my_id: u32,
    screen_w: i32,
    screen_h: i32,
    depth: &[f32],
    enemy_tex: &Texture,
) -> Result<(), String> {
    let pitch_px: i32 = (you.pitch * ((screen_h as f32) * 0.45)) as i32;
    for a in actors {
        if a.id == my_id {
            continue;
        } 

        let dx = a.x - you.x;
        let dy = a.y - you.y;

        let cos = you.angle.cos();
        let sin = you.angle.sin();

        let z = dx * cos + dy * sin; // forward 
        let x = -dx * sin + dy * cos; // right

        if z <= 0.01 {
            continue;
        }
        let lens = (you.fov * 0.5).tan();
        let nx = x / (z * lens); //
        let sx = ((screen_w as f32) * (0.5 + 0.5 * nx)) as i32;

    let size = ((screen_h as f32) / z.max(0.1)) as i32;
    let h = size.clamp(8, screen_h);
    let tex_q = enemy_tex.query();
    let aspect = if tex_q.height > 0 { tex_q.width as f32 / tex_q.height as f32 } else { 1.0 };
    let w = ((h as f32) * aspect) as i32;

        let top = screen_h / 2 + pitch_px - h / 2;
        let left = sx - w / 2;
        for i in 0..w {
            let xcol = left + i;
            if xcol < 0 || xcol >= screen_w { continue; }
            let idx = xcol as usize;
            if idx >= depth.len() { continue; }
            if z >= depth[idx] { continue; }

            let src_x = ((i as f32) / (w.max(1) as f32) * (tex_q.width as f32))
                .floor()
                .clamp(0.0, (tex_q.width.saturating_sub(1)) as f32) as i32;
            let src = Rect::new(src_x, 0, 1, tex_q.height);

            let dst = Rect::new(xcol, top, 1, h.max(1) as u32);
            let _ = canvas.copy(enemy_tex, Some(src), Some(dst));
        }
    }
    Ok(())
}

