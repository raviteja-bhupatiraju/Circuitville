// The application icon, drawn procedurally: a mint ring and a chip-like core on deep navy.
//
// This file has no `use` items and depends only on `std`, because it is shared two ways: `main.rs` includes it as a
// module (the window icon) and `build.rs` `include!`s it to write the Windows `.ico` embedded in the exe.

/// RGBA pixels (row-major, top row first) of the icon at `n` x `n`. The artwork is designed on a 128 px grid and
/// sampled at the requested size, with 4x4 supersampling so the small sizes (16, 24, 32) stay smooth.
pub fn icon_rgba(n: usize) -> Vec<u8> {
    let mut rgba = vec![0u8; n * n * 4];
    let scale = 128.0 / n as f32;
    const SS: usize = 4;
    for y in 0..n {
        for x in 0..n {
            let mut acc = [0f32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = (x as f32 + (sx as f32 + 0.5) / SS as f32) * scale;
                    let py = (y as f32 + (sy as f32 + 0.5) / SS as f32) * scale;
                    let c = sample(px, py);
                    let a = c[3] as f32 / 255.0;
                    // premultiplied accumulation so the anti-aliased edge has no dark fringe
                    acc[0] += c[0] as f32 * a;
                    acc[1] += c[1] as f32 * a;
                    acc[2] += c[2] as f32 * a;
                    acc[3] += a;
                }
            }
            let i = (y * n + x) * 4;
            let cov = acc[3];
            if cov > 0.0 {
                rgba[i] = (acc[0] / cov).round().clamp(0.0, 255.0) as u8;
                rgba[i + 1] = (acc[1] / cov).round().clamp(0.0, 255.0) as u8;
                rgba[i + 2] = (acc[2] / cov).round().clamp(0.0, 255.0) as u8;
                rgba[i + 3] = (cov / (SS * SS) as f32 * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    rgba
}

/// One point of the artwork, in 128-grid coordinates.
fn sample(px: f32, py: f32) -> [u8; 4] {
    let (fx, fy) = (px - 64.0, py - 64.0);
    let r = (fx * fx + fy * fy).sqrt();
    let rr = 62.0;
    if r >= rr {
        return [0, 0, 0, 0];
    }
    let t = (py / 128.0).clamp(0.0, 1.0);
    let mut c = [(14.0 + 10.0 * t) as u8, (20.0 + 14.0 * t) as u8, (32.0 + 20.0 * t) as u8, 255];
    let mint = [0x34, 0xd3, 0x99, 255];
    if r > rr - 9.0 {
        c = mint;
    }
    let in_body = fx.abs() < 24.0 && fy.abs() < 24.0;
    let in_pin = (fx.abs() < 33.0 && fy.abs() < 24.0 && ((fy + 24.0).rem_euclid(16.0)) < 7.0) || (fy.abs() < 33.0 && fx.abs() < 24.0 && ((fx + 24.0).rem_euclid(16.0)) < 7.0);
    if in_pin || in_body {
        c = mint;
    }
    if in_body && fx.abs() < 15.0 && fy.abs() < 15.0 {
        c = [0x0c, 0x16, 0x20, 255];
    }
    c
}

/// A Windows `.ico` file holding the icon at the usual shell sizes (32-bit BMP entries, which every Windows
/// version reads, including at 256 px).
#[allow(dead_code)]
pub fn icon_ico() -> Vec<u8> {
    let sizes = [16usize, 20, 24, 32, 40, 48, 64, 256];
    let mut images: Vec<Vec<u8>> = vec![];
    for &n in &sizes {
        let px = icon_rgba(n);
        let mut b = Vec::new();
        // BITMAPINFOHEADER: the height counts the XOR (colour) and AND (mask) bitmaps together
        b.extend_from_slice(&40u32.to_le_bytes());
        b.extend_from_slice(&(n as i32).to_le_bytes());
        b.extend_from_slice(&((n * 2) as i32).to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&32u16.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        let mask_row = n.div_ceil(32) * 4;
        b.extend_from_slice(&((n * n * 4 + mask_row * n) as u32).to_le_bytes());
        b.extend_from_slice(&[0u8; 16]);
        // colour rows, bottom-up, BGRA
        for y in (0..n).rev() {
            for x in 0..n {
                let i = (y * n + x) * 4;
                b.extend_from_slice(&[px[i + 2], px[i + 1], px[i], px[i + 3]]);
            }
        }
        // AND mask, bottom-up: 1 = transparent (ignored by the shell for 32-bit images, but kept correct)
        for y in (0..n).rev() {
            let mut row = vec![0u8; mask_row];
            for x in 0..n {
                if px[(y * n + x) * 4 + 3] < 128 {
                    row[x / 8] |= 0x80 >> (x % 8);
                }
            }
            b.extend_from_slice(&row);
        }
        images.push(b);
    }
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // icon
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len();
    for (k, &n) in sizes.iter().enumerate() {
        let dim = if n >= 256 { 0u8 } else { n as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(images[k].len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += images[k].len();
    }
    for img in images {
        out.extend_from_slice(&img);
    }
    out
}
