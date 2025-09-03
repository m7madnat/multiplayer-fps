pub const GRID_W: usize = 45;
pub const GRID_H: usize = 45;
// Client no longer generates maze. It only knows dims and can unpack bit-packed grid from server.

// Bit unpack (must match server packing): LSB-first per byte, row-major, values 0=empty,1=wall
pub fn unpack_bits(w: usize, h: usize, data: &[u8]) -> Vec<Vec<u8>> {
    let mut maze = vec![vec![0u8; w]; h];
    let mut bit_idx = 0;
    for y in 0..h {
        for x in 0..w {
            let byte = bit_idx / 8;
            let bit = bit_idx % 8;
            let v = (data.get(byte).copied().unwrap_or(0) >> bit) & 1;
            maze[y][x] = v;
            bit_idx += 1;
        }
    }
    maze
}
