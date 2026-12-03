//! Dominant-color palette by median cut over a 5-bit-per-channel histogram.
//! Deterministic, fast on large areas, and each color is the true average of the pixels it stands for.

/// Upper bound on pixels read; bigger inputs are sampled evenly.
const MAX_SAMPLES: usize = 250_000;

/// Up to `k` dominant colors of an RGB buffer, most common first.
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

    let mut boxes: Vec<Vec<usize>> = vec![(0..1 << 15).filter(|&i| count[i] > 0).collect()];
    if boxes[0].is_empty() {
        return Vec::new();
    }
    let total = |b: &[usize]| b.iter().map(|&i| count[i] as u64).sum::<u64>();

    while boxes.len() < k {
        // Split the box that is both big and spread out, along its widest channel.
        let best = boxes
            .iter()
            .enumerate()
            .filter(|(_, b)| b.len() > 1)
            .max_by_key(|(_, b)| total(b) * widest(b).1 as u64)
            .map(|(i, _)| i);
        let Some(i) = best else { break };
        let mut b = boxes.swap_remove(i);
        let ch = widest(&b).0;
        b.sort_unstable_by_key(|&i| level(i, ch));
        // Median by pixel count; both halves keep at least one bin.
        let half = total(&b) / 2;
        let mut acc = 0;
        let mut cut = 1;
        for (j, &i) in b.iter().enumerate() {
            acc += count[i] as u64;
            if acc >= half {
                cut = (j + 1).clamp(1, b.len() - 1);
                break;
            }
        }
        let rest = b.split_off(cut);
        boxes.push(b);
        boxes.push(rest);
    }

    let mut out: Vec<(u64, [u8; 3])> = boxes
        .iter()
        .map(|b| {
            let n = total(b);
            let avg = |c: usize| (b.iter().map(|&i| sum[i][c] as u64).sum::<u64>() as f64 / n as f64).round() as u8;
            (n, [avg(0), avg(1), avg(2)])
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|(_, c)| c).collect()
}

/// `palette` for RGBA input. Mostly transparent pixels are skipped, so PNG backgrounds don't count.
pub fn palette_rgba(rgba: &[u8], k: usize) -> Vec<[u8; 3]> {
    let rgb: Vec<u8> = rgba.chunks_exact(4).filter(|p| p[3] >= 128).flat_map(|p| [p[0], p[1], p[2]]).collect();
    palette(&rgb, k)
}

fn bin(p: &[u8]) -> usize {
    ((p[0] as usize >> 3) << 10) | ((p[1] as usize >> 3) << 5) | (p[2] as usize >> 3)
}

/// 5-bit level of channel `ch` (0 = R, 1 = G, 2 = B) of a bin index.
fn level(i: usize, ch: usize) -> usize {
    (i >> (10 - 5 * ch)) & 31
}

/// (channel, range) of the channel with the largest spread in a box.
fn widest(b: &[usize]) -> (usize, usize) {
    (0..3)
        .map(|ch| {
            let (lo, hi) = b.iter().fold((31, 0), |(lo, hi), &i| (lo.min(level(i, ch)), hi.max(level(i, ch))));
            (ch, hi - lo)
        })
        .max_by_key(|&(ch, r)| (r, std::cmp::Reverse(ch)))
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(parts: &[([u8; 3], usize)]) -> Vec<u8> {
        parts.iter().flat_map(|&(c, n)| std::iter::repeat_n(c, n).flatten()).collect()
    }

    #[test]
    fn exact_colors_most_common_first() {
        let rgb = img(&[([0, 0, 255], 50), ([255, 0, 0], 100)]);
        assert_eq!(palette(&rgb, 6), vec![[255, 0, 0], [0, 0, 255]]);
    }

    #[test]
    fn single_color_gives_one_swatch() {
        assert_eq!(palette(&img(&[([136, 0, 21], 500)]), 6), vec![[136, 0, 21]]);
    }

    #[test]
    fn caps_at_k_and_handles_empty() {
        let rgb = img(&[([0, 0, 0], 40), ([255, 255, 255], 30), ([255, 0, 0], 20), ([0, 255, 0], 10)]);
        assert_eq!(palette(&rgb, 2).len(), 2);
        assert_eq!(palette(&rgb, 4).len(), 4);
        assert!(palette(&[], 6).is_empty());
    }

    #[test]
    fn rgba_skips_transparent_pixels() {
        let mut rgba = [[0u8, 0, 0, 0]; 900].concat(); // transparent background
        rgba.extend([[255u8, 200, 0, 255]; 100].concat());
        assert_eq!(palette_rgba(&rgba, 6), vec![[255, 200, 0]]);
        assert!(palette_rgba(&[0, 0, 0, 0], 6).is_empty());
    }

    #[test]
    fn samples_large_inputs() {
        let rgb = img(&[([10, 200, 30], 1_000_000)]);
        assert_eq!(palette(&rgb, 6), vec![[10, 200, 30]]);
    }
}
