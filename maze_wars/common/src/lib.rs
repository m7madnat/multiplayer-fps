pub const MOVE_SPEED: f32 = 3.5;
// Match external project: PLAYER_SIZE = 0.25 -> radius = 0.125
pub const PLAYER_RADIUS: f32 = 0.125;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveInput {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub aim_x: f32,
    pub aim_y: f32,
}

#[inline]
pub fn compute_aim_basis(aim_x: f32, aim_y: f32) -> ((f32, f32), (f32, f32)) {
    // forward = (aim_x, aim_y), right = (-aim_y, aim_x)
    ((aim_x, aim_y), (-aim_y, aim_x))
}

#[inline]
pub fn build_motion_vec(inp: MoveInput) -> (f32, f32) {
    let ((fx, fy), (rx, ry)) = compute_aim_basis(inp.aim_x, inp.aim_y);
    let mut vx = 0.0f32;
    let mut vy = 0.0f32;
    if inp.up { vx += fx; vy += fy; }
    if inp.down { vx -= fx; vy -= fy; }
    if inp.right { vx += rx; vy += ry; }
    if inp.left { vx -= rx; vy -= ry; }
    let len = (vx*vx + vy*vy).sqrt();
    if len > 0.0001 { (vx/len, vy/len) } else { (0.0, 0.0) }
}

/// Collision helper: sample a circle of radius r around (x,y) against a grid of walls (non-zero).
pub fn can_walk_radius(grid: &Vec<Vec<u8>>, x: f32, y: f32, r: f32) -> bool {
    let h = grid.len() as i32;
    if h == 0 { return false; }
    let w = grid[0].len() as i32;
    let mut i = 0;
    while i < 16 {
        let theta = (i as f32) * (std::f32::consts::TAU / 16.0);
        let sx = x + r * theta.cos();
        let sy = y + r * theta.sin();
        let gx = sx.floor() as i32;
        let gy = sy.floor() as i32;
        if gy < 0 || gx < 0 || gy >= h || gx >= w { return false; }
        if grid[gy as usize][gx as usize] != 0 { return false; }
        i += 1;
    }
    true
}

/// Move with axis-aligned sliding and small depenetration to avoid sticky corners.
pub fn slide_move(
    grid: &Vec<Vec<u8>>,
    mut x: f32,
    mut y: f32,
    dx: f32,
    dy: f32,
    r: f32,
)
-> (f32, f32) {
    let mut moved = false;
    let nx = x + dx;
    if can_walk_radius(grid, nx, y, r) { x = nx; moved = true; }
    let ny = y + dy;
    if can_walk_radius(grid, x, ny, r) { y = ny; moved = true; }
    if moved { return (x, y); }

    // Fallback: try with slightly smaller radius to allow gentle sliding near corners
    let r2 = (r - 0.03).max(r * 0.85);
    let nx2 = x + dx;
    if can_walk_radius(grid, nx2, y, r2) { x = nx2; moved = true; }
    let ny2 = y + dy;
    if can_walk_radius(grid, x, ny2, r2) { y = ny2; moved = true; }
    if moved { return (x, y); }

    // Depenetrate slightly if we're overlapping or completely stuck
    if !can_walk_radius(grid, x, y, r) {
        let eps = 0.02f32;
        let mut i = 0;
        while i < 8 {
            let th = (i as f32) * (std::f32::consts::TAU / 8.0);
            let px = x + eps * th.cos();
            let py = y + eps * th.sin();
            if can_walk_radius(grid, px, py, r) { x = px; y = py; break; }
            i += 1;
        }
    }
    // Final pass: clamp against solid neighbor sides and push out of solid corners (external project style)
    resolve_cell_collision(grid, x, y, r)
}

/// Clamp the circle center within the current cell if neighbors are walls, and push away from solid corners.
pub fn resolve_cell_collision(grid: &Vec<Vec<u8>>, mut x: f32, mut y: f32, r: f32) -> (f32, f32) {
    if grid.is_empty() || grid[0].is_empty() { return (x, y); }
    let h = grid.len() as i32;
    let w = grid[0].len() as i32;
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = xi as f32;
    let yf = yi as f32;

    // Helper to check wall
    let is_wall = |cx: i32, cy: i32| -> bool {
        if cy < 0 || cx < 0 || cy >= h || cx >= w { return true; }
        grid[cy as usize][cx as usize] != 0
    };

    // Sides: top (0, yi+1), right (xi+1, 0), bottom (0, yi-1), left (xi-1, 0)
    if is_wall(xi, yi + 1) { // top neighbor
        let limit = yf + 1.0 - r;
        if y > limit { y = limit; }
    }
    if is_wall(xi + 1, yi) { // right neighbor
        let limit = xf + 1.0 - r;
        if x > limit { x = limit; }
    }
    if is_wall(xi, yi - 1) { // bottom neighbor
        let limit = yf + r;
        if y < limit { y = limit; }
    }
    if is_wall(xi - 1, yi) { // left neighbor
        let limit = xf + r;
        if x < limit { x = limit; }
    }

    // Corners: push out if inside radius of solid diagonal cell corner
    let corners = [
        (xi, yi + 1, xf, yf + 1.0),       // top-left corner
        (xi + 1, yi + 1, xf + 1.0, yf + 1.0), // top-right
        (xi + 1, yi, xf + 1.0, yf),       // bottom-right
        (xi, yi, xf, yf),                 // bottom-left
    ];
    for (cx, cy, cx_f, cy_f) in corners {
        if is_wall(cx, cy) {
            let vx = x - cx_f;
            let vy = y - cy_f;
            let d2 = vx*vx + vy*vy;
            let r2 = r*r;
            if d2 < r2 - 1e-6 {
                let d = d2.max(1e-6).sqrt();
                let ux = vx / d;
                let uy = vy / d;
                x = cx_f + ux * r;
                y = cy_f + uy * r;
            }
        }
    }
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diag_is_normalized() {
        let v = build_motion_vec(MoveInput{ up:true, down:false, left:false, right:true, aim_x:1.0, aim_y:0.0 });
        let len = (v.0*v.0 + v.1*v.1).sqrt();
        assert!((len - 1.0).abs() < 1e-4);
    }

    #[test]
    fn basis_perp() {
        let ((fx, fy), (rx, ry)) = compute_aim_basis(0.0, 1.0);
        assert!((fx*rx + fy*ry).abs() < 1e-6);
    }

    #[test]
    fn no_move_when_blocked_everywhere() {
        let g = vec![vec![0u8; 8]; 8];
        assert!(can_walk_radius(&g, 1.5, 1.5, PLAYER_RADIUS));
    }
}
