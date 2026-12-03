//! Dominant-color palette.
//!
//! 1. Images are shrunk to at most `THUMB` px on the long side; screen regions are sampled evenly.
//! 2. Pixels go into a 5-bit-per-channel histogram; each bin's mean color is a real, unmixed color.
//! 3. Bins are clustered greedily in CIE Lab, most common first: a bin within `MERGE_DE` of a
//!    cluster's seed joins it, otherwise it seeds a new one. A cluster's color is its seed, i.e.
//!    its most common bin, so a red never becomes pink from averaging with anti-aliased edges.
//! 4. Tiny clusters (noise, edges) are dropped. A cluster covering most of the image is the
//!    background: it does not compete for slots and is listed last.
//! 5. Swatches are picked greedily by importance = area (dampened) × saturation boost ×
//!    isolation, times distance to the swatches already picked, never closer than `DISTINCT_DE`.
//!    Dampened area and the saturation boost keep small vivid colors; isolation keeps distinct
//!    colors (a black square) ahead of the many neighbouring tones of a gradient.

use std::path::Path;

use image::{imageops, DynamicImage, RgbaImage};

/// Most swatches a palette has.
pub const MAX_COLORS: usize = 8;
/// Long side images are shrunk to before clustering.
const THUMB: u32 = 400;
/// Upper bound on pixels read from raw input; bigger inputs are sampled evenly.
const MAX_SAMPLES: usize = 160_000;
/// Colors closer than this (CIE76 ΔE) are the same swatch.
const MERGE_DE: f32 = 10.0;
/// Final swatches are at least this far apart.
const DISTINCT_DE: f32 = 20.0;
/// Clusters under this share of the pixels are noise.
const MIN_SHARE: f32 = 0.004;
/// A cluster this close to the line between two much bigger clusters is a blend of them.
const BLEND_DE: f32 = 6.0;
/// A cluster with at least this share is the background.
const BACKGROUND_SHARE: f32 = 0.5;

/// Most files looked at in one drop or clipboard file list, so a huge selection can't stall.
const MAX_FILES: usize = 32;

/// Palette of the first of `paths` that is an image. Folders, non-images and broken files
/// are skipped; errors only when none of the first `MAX_FILES` is an image.
pub fn from_first_image<P: AsRef<Path>>(paths: &[P]) -> Result<Vec<[u8; 3]>, String> {
    paths.iter().take(MAX_FILES).find_map(|p| from_file(p).ok()).ok_or_else(|| "Not an image".into())
}

/// Palette of an image file, any format the `image` crate reads. Slow part is decoding.
pub fn from_file(path: impl AsRef<Path>) -> Result<Vec<[u8; 3]>, String> {
    let img = image::ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|_| "Can't open")?
        .decode()
        .map_err(|_| "Not an image")?;
    Ok(from_image(img))
}

/// Palette of a raw RGBA image (e.g. from the clipboard).
pub fn from_rgba(w: u32, h: u32, rgba: Vec<u8>) -> Vec<[u8; 3]> {
    RgbaImage::from_raw(w, h, rgba).map(|i| from_image(i.into())).unwrap_or_default()
}

fn from_image(img: DynamicImage) -> Vec<[u8; 3]> {
    let small = if img.width().max(img.height()) > THUMB {
        let s = THUMB as f32 / img.width().max(img.height()) as f32;
        let (w, h) = ((img.width() as f32 * s).round().max(1.0), (img.height() as f32 * s).round().max(1.0));
        imageops::thumbnail(&img, w as u32, h as u32)
    } else {
        img.to_rgba8()
    };
    // Mostly transparent pixels are skipped, so PNG backgrounds don't count.
    let rgb: Vec<u8> = small.chunks_exact(4).filter(|p| p[3] >= 128).flat_map(|p| [p[0], p[1], p[2]]).collect();
    palette(&rgb, MAX_COLORS)
}

struct Cluster {
    rgb: [u8; 3],
    lab: [f32; 3],
    count: u32,
}

/// Up to `k` dominant colors of an RGB buffer, most important first, background last.
pub fn palette(rgb: &[u8], k: usize) -> Vec<[u8; 3]> {
    let n = rgb.len() / 3;
    let step = n.div_ceil(MAX_SAMPLES).max(1);

    // Per 15-bit bin: pixel count and exact channel sums (u32 is enough for MAX_SAMPLES * 255).
    let mut count = vec![0u32; 1 << 15];
    let mut sum = vec![[0u32; 3]; 1 << 15];
    for p in rgb.chunks_exact(3).step_by(step) {
        let i = bin(p);
        count[i] += 1;
        for c in 0..3 {
            sum[i][c] += p[c] as u32;
        }
    }
    let mut bins: Vec<usize> = (0..1 << 15).filter(|&i| count[i] > 0).collect();
    if bins.is_empty() {
        return Vec::new();
    }
    bins.sort_by_key(|&i| (std::cmp::Reverse(count[i]), i));

    // Greedy clustering in Lab; seeds are the most common bins.
    let mut clusters: Vec<Cluster> = Vec::new();
    for i in bins {
        let c = count[i];
        let rgb = sum[i].map(|s| (s as f32 / c as f32).round() as u8);
        let lab = lab(rgb);
        let near = clusters
            .iter_mut()
            .map(|k| (de(&k.lab, &lab), k))
            .filter(|(d, _)| *d < MERGE_DE)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match near {
            Some((_, k)) => k.count += c,
            None => clusters.push(Cluster { rgb, lab, count: c }),
        }
    }
    clusters.sort_by_key(|k| std::cmp::Reverse(k.count));

    let total = clusters.iter().map(|k| k.count).sum::<u32>() as f32;
    let share = |k: &Cluster| k.count as f32 / total;
    let background = (share(&clusters[0]) >= BACKGROUND_SHARE).then(|| clusters.remove(0));
    clusters.retain(|k| share(k) >= MIN_SHARE);
    // Blends: a cluster on the Lab line between two much bigger ones is an edge or mix
    // (anti-aliasing, a red stroke fading into white), not a color of its own.
    let parents: Vec<&Cluster> = clusters.iter().chain(background.iter()).collect();
    let blend: Vec<bool> = clusters
        .iter()
        .map(|k| {
            let big: Vec<&&Cluster> = parents.iter().filter(|p| p.count >= 2 * k.count).collect();
            big.iter().enumerate().any(|(i, a)| big[i + 1..].iter().any(|b| on_segment(&k.lab, &a.lab, &b.lab)))
        })
        .collect();
    let mut keep = blend.iter().map(|b| !b);
    clusters.retain(|_| keep.next().unwrap());

    // Importance: dampened area, boosted by saturation, cut for tones that sit among similar big tones.
    let importance: Vec<f32> = clusters
        .iter()
        .map(|k| {
            let chroma = k.lab[1].hypot(k.lab[2]);
            let nearest = clusters
                .iter()
                .filter(|o| !std::ptr::eq(*o, k) && o.count * 4 >= k.count)
                .map(|o| de(&o.lab, &k.lab))
                .fold(f32::INFINITY, f32::min);
            let isolation = (nearest / 30.0).clamp(0.3, 1.0);
            share(k).sqrt() * (1.0 + 2.0 * (chroma / 60.0).min(1.0)) * isolation
        })
        .collect();

    let slots = k.saturating_sub(background.is_some() as usize);
    let mut picked: Vec<usize> = Vec::new();
    while picked.len() < slots {
        let best = (0..clusters.len())
            .filter(|i| !picked.contains(i))
            .filter_map(|i| {
                let d = picked
                    .iter()
                    .map(|&p| &clusters[p].lab)
                    .chain(background.as_ref().map(|b| &b.lab))
                    .map(|l| de(l, &clusters[i].lab))
                    .fold(f32::INFINITY, f32::min);
                (d >= DISTINCT_DE).then(|| (i, importance[i] * (d / 40.0).min(1.0)))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, _)) = best else { break };
        picked.push(i);
    }

    let mut out: Vec<[u8; 3]> = picked.into_iter().map(|i| clusters[i].rgb).collect();
    out.extend(background.map(|b| b.rgb));
    out
}

fn bin(p: &[u8]) -> usize {
    ((p[0] as usize >> 3) << 10) | ((p[1] as usize >> 3) << 5) | (p[2] as usize >> 3)
}

/// sRGB → CIE Lab (D65).
fn lab(c: [u8; 3]) -> [f32; 3] {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f32| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// Whether `p` lies strictly between `a` and `b` in Lab, within `BLEND_DE` of the line.
fn on_segment(p: &[f32; 3], a: &[f32; 3], b: &[f32; 3]) -> bool {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let len2 = ab.iter().map(|v| v * v).sum::<f32>();
    if len2 == 0.0 {
        return false;
    }
    let t = (0..3).map(|i| ab[i] * ap[i]).sum::<f32>() / len2;
    let closest = [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t];
    (0.05..0.95).contains(&t) && de(p, &closest) < BLEND_DE
}

/// CIE76 color difference.
fn de(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(parts: &[([u8; 3], usize)]) -> Vec<u8> {
        parts.iter().flat_map(|&(c, n)| std::iter::repeat_n(c, n).flatten()).collect()
    }

    /// Asserts every `want` color has a swatch within ΔE 12, and no two swatches are near-duplicates.
    fn assert_palette(got: &[[u8; 3]], want: &[[u8; 3]]) {
        let hex: Vec<String> = got.iter().map(|c| format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])).collect();
        for w in want {
            assert!(got.iter().any(|g| de(&lab(*g), &lab(*w)) < 12.0), "missing {w:?} in {hex:?}");
        }
        for (i, a) in got.iter().enumerate() {
            for b in &got[i + 1..] {
                assert!(de(&lab(*a), &lab(*b)) >= DISTINCT_DE, "near-duplicates in {hex:?}");
            }
        }
    }

    /// Tiny deterministic noise source, like film grain / JPEG noise.
    fn noise(seed: &mut u32) -> i32 {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*seed >> 24) as i32 % 9 - 4
    }

    fn put(img: &mut RgbaImage, x: u32, y: u32, c: [u8; 3]) {
        img.put_pixel(x, y, image::Rgba([c[0], c[1], c[2], 255]));
    }

    const RED: [u8; 3] = [200, 28, 40];
    const GREEN: [u8; 3] = [32, 144, 72];
    const YELLOW: [u8; 3] = [248, 212, 32];
    const ORANGE: [u8; 3] = [250, 140, 32];
    const NEAR_BLACK: [u8; 3] = [22, 22, 28];

    /// Same layout as the 24 MP regression image, at 1/10 scale: grainy blue→sand gradient,
    /// red/green/yellow blocks, an orange circle and a near-black square.
    fn regression_image() -> RgbaImage {
        let (w, h) = (600, 400);
        let (top, bottom) = ([42.0, 110.0, 204.0], [240.0, 200.0, 122.0]);
        let mut img = RgbaImage::new(w, h);
        let mut seed = 7;
        for y in 0..h {
            for x in 0..w {
                let t = y as f32 / (h - 1) as f32;
                let mut c = [0u8; 3];
                for i in 0..3 {
                    c[i] = (top[i] + (bottom[i] - top[i]) * t + noise(&mut seed) as f32).clamp(0.0, 255.0) as u8;
                }
                let inside = |x0, y0, x1, y1| (x0..x1).contains(&x) && (y0..y1).contains(&y);
                let (dx, dy) = (x as f32 - 468.0, y as f32 - 80.0);
                let fill = if inside(30, 40, 120, 120) {
                    Some(NEAR_BLACK)
                } else if dx * dx + dy * dy < 54.0 * 54.0 {
                    Some(ORANGE)
                } else if inside(30, 240, 180, 360) {
                    Some(RED)
                } else if inside(210, 240, 360, 360) {
                    Some(GREEN)
                } else if inside(390, 240, 540, 360) {
                    Some(YELLOW)
                } else {
                    None
                };
                if let Some(f) = fill {
                    c = f.map(|v| (v as i32 + noise(&mut seed)).clamp(0, 255) as u8);
                }
                put(&mut img, x, y, c);
            }
        }
        img
    }

    #[test]
    fn regression_blocks_on_gradient_are_separate() {
        let got = from_image(regression_image().into());
        assert_palette(&got, &[RED, GREEN, YELLOW, ORANGE, NEAR_BLACK]);
    }

    #[test]
    fn flat_logo_on_checkerboard_keeps_red_and_black() {
        // Like the lion logo: black and red strokes with anti-aliased edges on a fake-transparency
        // checkerboard of white and light grey.
        let (w, h) = (500, 500);
        let mut img = RgbaImage::new(w, h);
        let (red, black) = ([210u8, 30, 36], [24u8, 20, 20]);
        for y in 0..h {
            for x in 0..w {
                let bg = if (x / 16 + y / 16) % 2 == 0 { [255, 255, 255] } else { [240, 240, 240] };
                // Ring of black (outer) and a red band, with a 3 px soft edge each.
                let r = ((x as f32 - 250.0).powi(2) + (y as f32 - 250.0).powi(2)).sqrt();
                let cover = |r0: f32, r1: f32| ((r - r0).min(r1 - r) / 3.0).clamp(0.0, 1.0);
                let (cb, cr) = (cover(150.0, 200.0), cover(100.0, 125.0));
                let mix = |a: [u8; 3], b: [u8; 3], t: f32| [0, 1, 2].map(|i| (a[i] as f32 * (1.0 - t) + b[i] as f32 * t) as u8);
                put(&mut img, x, y, mix(mix(bg, black, cb), red, cr));
            }
        }
        let got = from_image(img.into());
        assert_palette(&got, &[red, black, [255, 255, 255]]);
        assert_eq!(got.last(), Some(&[255, 255, 255]), "background goes last: {got:?}");
    }

    #[test]
    fn gradient_has_no_near_duplicates() {
        let mut img = RgbaImage::new(400, 100);
        for x in 0..400 {
            for y in 0..100 {
                let t = x as f32 / 399.0;
                put(&mut img, x, y, [(20.0 + 200.0 * t) as u8, (180.0 - 60.0 * t) as u8, (220.0 - 180.0 * t) as u8]);
            }
        }
        let got = from_image(img.into());
        assert!(got.len() >= 2, "{got:?}");
        assert_palette(&got, &[]);
    }

    #[test]
    fn exact_colors_and_background_last() {
        let rgb = solid(&[([0, 0, 255], 50), ([255, 0, 0], 100)]);
        assert_eq!(palette(&rgb, 8), vec![[0, 0, 255], [255, 0, 0]]);
    }

    #[test]
    fn single_color_gives_one_swatch() {
        assert_eq!(palette(&solid(&[([136, 0, 21], 500)]), 8), vec![[136, 0, 21]]);
    }

    #[test]
    fn caps_at_k_and_handles_empty() {
        let rgb = solid(&[([0, 0, 0], 40), ([255, 255, 255], 30), ([255, 0, 0], 20), ([0, 255, 0], 10)]);
        assert_eq!(palette(&rgb, 2).len(), 2);
        assert_eq!(palette(&rgb, 4).len(), 4);
        assert!(palette(&[], 8).is_empty());
    }

    #[test]
    fn rgba_skips_transparent_pixels() {
        let mut rgba = [[0u8, 0, 0, 0]; 900].concat(); // transparent background
        rgba.extend([[255u8, 200, 0, 255]; 100].concat());
        assert_eq!(from_rgba(100, 10, rgba), vec![[255, 200, 0]]);
        assert!(from_rgba(1, 1, vec![0, 0, 0, 0]).is_empty());
    }

    #[test]
    fn first_image_skips_folders_and_non_images() {
        let dir = std::env::temp_dir().join(format!("palet-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let txt = dir.join("a.txt");
        let empty = dir.join("b.png"); // zero bytes, image extension
        let png = dir.join("c.png");
        std::fs::write(&txt, "hello").unwrap();
        std::fs::write(&empty, "").unwrap();
        RgbaImage::from_pixel(8, 8, image::Rgba([10, 200, 30, 255])).save(&png).unwrap();

        assert_eq!(from_first_image(&[&txt, &dir, &empty, &png]), Ok(vec![[10, 200, 30]]));
        assert_eq!(from_first_image(&[&txt, &empty]), Err("Not an image".to_string()));
        assert!(from_first_image::<&Path>(&[]).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Real files, timed. Run: `$env:PALET_IMAGES="a.jpg;b.png"; cargo test --release real_images -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_images() {
        let paths = std::env::var("PALET_IMAGES").expect("set PALET_IMAGES to ;-separated image paths");
        for path in paths.split(';') {
            let t = std::time::Instant::now();
            let out = match from_file(path) {
                Ok(got) => got.iter().map(|c| format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])).collect::<Vec<_>>().join(" "),
                Err(e) => format!("Err({e})"),
            };
            println!("{:>6} ms  {}  {}", t.elapsed().as_millis(), out, path);
        }
    }
}
