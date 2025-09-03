use rand::{SeedableRng, Rng as _};
use rand::rngs::StdRng;
use rand::prelude::SliceRandom;

pub fn generate_with_step(seed: u64, w: usize, h: usize, step_len: i32) -> Vec<Vec<u8>> {
    let mut maze = vec![vec![1u8; w]; h];
    let mut rng = StdRng::seed_from_u64(seed);
    carve1_seeded_step(1, 1, w, h, &mut maze, &mut rng, step_len.max(1));
    clean_sides(w, h, &mut maze);
    maze
}

fn carve1_seeded_step(x: usize, y: usize, w: usize, h: usize, maze: &mut Vec<Vec<u8>>, rng: &mut StdRng, step_len: i32) {
    let s = step_len as isize;
    let mut dirs: Vec<(isize, isize)> = vec![(0, -s), (s, 0), (0, s), (-s, 0)];
    dirs.shuffle(rng);

    for (dx, dy) in dirs {
    let nx_isize = (x as isize) + dx;
    let ny_isize = (y as isize) + dy;

        if nx_isize > 0 && ny_isize > 0 && nx_isize < ((w - 1) as isize) && ny_isize < ((h - 1) as isize) {
            let nx = nx_isize as usize;
            let ny = ny_isize as usize;

            if maze[ny][nx] == 1 {
                if dy == 0 {
                    // horizontal move
                    let step: isize = if dx > 0 { 1 } else { -1 };
                    let steps: usize = dx.abs() as usize;
                    for i in 1..=steps {
                        let xi = ((x as isize) + (i as isize) * step) as usize;
                        maze[y][xi] = 0;
                    }
                } else {
                    // vertical move
                    let step: isize = if dy > 0 { 1 } else { -1 };
                    let steps: usize = dy.abs() as usize;
                    for i in 1..=steps {
                        let yi = ((y as isize) + (i as isize) * step) as usize;
                        maze[yi][x] = 0;
                    }
                }

                maze[ny][nx] = 0;
                carve1_seeded_step(nx, ny, w, h, maze, rng, step_len);
            }
        }
    }
}

fn clean_sides(w: usize, h: usize, maze: &mut Vec<Vec<u8>>) {
    for i in 0..h {
        if i > 0 && i < w - 1 {
            maze[1][i] = 0;
            maze[i][1] = 0;
            maze[h - 2][i] = 0;
            maze[i][w - 2] = 0;
        }
    }
}

pub fn pick_random_spawn(maze: &Vec<Vec<u8>>, rng: &mut StdRng) -> (f32, f32) {
    let h = maze.len();
    let w = maze[0].len();
    // collect open cells (avoid border)
    let mut open: Vec<(usize, usize)> = Vec::new();
    for y in 1..(h - 1) { for x in 1..(w - 1) { if maze[y][x] == 0 { open.push((x, y)); } } }
    if open.is_empty() { return (1.5, 1.5); }
    let idx = rng.random_range(0..open.len());
    let (x, y) = open[idx];
    (x as f32 + 0.5, y as f32 + 0.5)
}

// Bit-pack 0/1 grid row-major into Vec<u8> (LSB-first per byte)
pub fn pack_bits(maze: &Vec<Vec<u8>>) -> Vec<u8> {
    let h = maze.len();
    let w = maze[0].len();
    let total = w * h;
    let mut out = vec![0u8; (total + 7) / 8];
    let mut bit_idx = 0;
    for y in 0..h {
        for x in 0..w {
            let v = if maze[y][x] != 0 { 1u8 } else { 0u8 };
            let byte = bit_idx / 8;
            let bit = bit_idx % 8; // LSB-first
            out[byte] |= v << bit;
            bit_idx += 1;
        }
    }
    out
}

// (server side does not need unpack_bits)
