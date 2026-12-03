// The Squirrel logo, as ASCII pixel art: one character per pixel on a rounded pine tile.
// The same map lives in squirrel-server/src/logo.ts; keep them in step.
pub const MAP: [&str; 16] = [
    "................",
    ".........DDD....",
    "........DRRRDD..",
    ".......DRRRRRRD.",
    "...DD..DRDDDRRD.",
    "..DRRD.DRD..DRD.",
    ".DRRRRDDD...DRD.",
    ".DKRRRRD...DRRD.",
    ".DRRRRRRD.DRRD..",
    "..DDLRRRRDRRRD..",
    "...DLLRRRRRRD...",
    "...DLLLRRRRD....",
    "...DLLLRRRRD....",
    "..DRLLRRDRRD....",
    "..DDDDDDDDD.....",
    "................",
];

pub const TILE: [u8; 3] = [0x23, 0x40, 0x2f]; // pine
pub fn color(c: u8) -> Option<[u8; 3]> {
    match c {
        b'R' => Some([0xe0, 0x6c, 0x22]), // russet fur
        b'D' => Some([0x7a, 0x34, 0x10]), // dark fur outline
        b'L' => Some([0xf6, 0xe3, 0xc0]), // belly
        b'K' => Some([0x16, 0x12, 0x10]), // eye
        _ => None,
    }
}

const PAD: f32 = 0.0; // tile margin around the map, in map pixels; 0 keeps 16px and 32px pixel-exact
const RADIUS: f32 = 3.0;

fn color_at(x: f32, y: f32) -> Option<[u8; 3]> {
    let size = 16.0 + 2.0 * PAD;
    let (dx, dy) = (
        (RADIUS - x).max(x - (size - RADIUS)).max(0.0),
        (RADIUS - y).max(y - (size - RADIUS)).max(0.0),
    );
    if !(0.0..size).contains(&x) || !(0.0..size).contains(&y) || dx * dx + dy * dy > RADIUS * RADIUS
    {
        return None;
    }
    let (mx, my) = (x - PAD, y - PAD);
    if (0.0..16.0).contains(&mx)
        && (0.0..16.0).contains(&my)
        && let Some(c) = color(MAP[my as usize].as_bytes()[mx as usize])
    {
        return Some(c);
    }
    Some(TILE)
}

/// Straight-alpha RGBA pixels of the logo at `size`×`size`, antialiased by 4×4 supersampling.
pub fn render(size: u32) -> Vec<u8> {
    const SS: u32 = 4;
    let scale = (16.0 + 2.0 * PAD) / size as f32;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let (mut sum, mut hits) = ([0u32; 3], 0u32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (px as f32 + (sx as f32 + 0.5) / SS as f32) * scale;
                    let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) * scale;
                    if let Some(c) = color_at(x, y) {
                        for i in 0..3 {
                            sum[i] += c[i] as u32;
                        }
                        hits += 1;
                    }
                }
            }
            if hits == 0 {
                out.extend([0; 4]);
                continue;
            }
            out.extend(sum.map(|s| (s / hits) as u8));
            out.push((hits * 255 / (SS * SS)) as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn map_is_16_by_16_with_known_colours() {
        assert!(super::MAP.iter().all(|row| row.len() == 16));
        assert!(
            super::MAP
                .iter()
                .flat_map(|r| r.bytes())
                .all(|c| c == b'.' || super::color(c).is_some())
        );
    }

    #[test]
    fn renders_tile_and_fur() {
        let img = super::render(16); // exactly one pixel per map pixel
        let px = |x: usize, y: usize| <[u8; 4]>::try_from(&img[(y * 16 + x) * 4..][..4]).unwrap();
        assert_eq!(px(0, 0)[3], 0); // rounded corner
        assert_eq!(px(3, 1), [0x23, 0x40, 0x2f, 255]); // tile
        assert_eq!(px(9, 2), [0xe0, 0x6c, 0x22, 255]); // fur
    }
}
