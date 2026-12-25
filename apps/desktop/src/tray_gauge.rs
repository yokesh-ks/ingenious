//! The tray icon's usage gauge (PRD 2.0 §14, #577, #770): a ring that
//! fills clockwise from the top with the worst meter's share, green below
//! 70 percent, amber below 90 and red from 90. It is plain pixels, so it is
//! drawn and tested on every target.

/// The icon's width and height, in pixels.
pub const SIZE: u32 = 32;

const TRACK: [u8; 4] = [128, 128, 128, 110];
const FINE: [u8; 4] = [16, 185, 129, 255];
const WATCH: [u8; 4] = [245, 158, 11, 255];
const NEAR: [u8; 4] = [239, 68, 68, 255];

/// The ring's colour for `percent` used.
pub fn colour(percent: u8) -> [u8; 4] {
    match percent {
        90.. => NEAR,
        70..=89 => WATCH,
        _ => FINE,
    }
}

/// The gauge for `percent` used (capped at 100), as RGBA pixels, row by
/// row, `SIZE` by `SIZE`.
pub fn pixels(percent: u8) -> Vec<u8> {
    let percent = percent.min(100);
    let filled = colour(percent);
    let centre = SIZE as f64 / 2.0;
    let (outer, inner) = (centre - 1.0, centre - 6.0);
    let mut out = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (dx, dy) = (x as f64 + 0.5 - centre, y as f64 + 0.5 - centre);
            let distance = (dx * dx + dy * dy).sqrt();
            if distance > outer || distance < inner {
                continue;
            }
            // The angle clockwise from the top, as a share of a full turn.
            let turn = (dx.atan2(-dy) / std::f64::consts::TAU).rem_euclid(1.0);
            let colour = if turn * 100.0 < f64::from(percent) {
                filled
            } else {
                TRACK
            };
            let at = ((y * SIZE + x) * 4) as usize;
            out[at..at + 4].copy_from_slice(&colour);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(pixels: &[u8], x: u32, y: u32) -> [u8; 4] {
        let at = ((y * SIZE + x) * 4) as usize;
        pixels[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn the_ring_fills_clockwise_from_the_top() {
        let quarter = pixels(25);
        // Just right of the top: filled. The right side, a quarter turn in,
        // is past the fill; the left side is track.
        assert_eq!(at(&quarter, 17, 2), FINE);
        assert_eq!(at(&quarter, 29, 20), TRACK);
        assert_eq!(at(&quarter, 2, 16), TRACK);
        // The centre and the corners stay clear.
        assert_eq!(at(&quarter, 16, 16), [0; 4]);
        assert_eq!(at(&quarter, 0, 0), [0; 4]);
        // A full ring reaches round to the left side too.
        assert_eq!(at(&pixels(100), 2, 16), NEAR);
        assert_eq!(at(&pixels(0), 17, 2), TRACK);
    }

    #[test]
    fn the_colour_follows_the_usage_tones() {
        assert_eq!(colour(0), FINE);
        assert_eq!(colour(69), FINE);
        assert_eq!(colour(70), WATCH);
        assert_eq!(colour(89), WATCH);
        assert_eq!(colour(90), NEAR);
        assert_eq!(at(&pixels(95), 2, 16), NEAR);
        assert_eq!(at(&pixels(200), 2, 16), NEAR);
    }
}
