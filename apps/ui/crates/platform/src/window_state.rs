//! Where the desktop window was and how big, kept between runs (issue
//! #576), in logical pixels so a change of display scale keeps its size.

/// The preference it is kept under.
pub const KEY: &str = "window";

/// The smallest window a saved state opens, so one shrunk to almost
/// nothing still opens usable.
pub const MIN_SIZE: (u32, u32) = (480, 360);

/// How much of the window's top edge must be on a screen for the saved
/// place to be used, so it can still be dragged by its title bar.
const GRIP: i64 = 48;

/// The window's place, size and whether it was maximized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowState {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    /// The window was maximized; the place and size are where it goes
    /// back to when it is restored.
    pub maximized: bool,
}

/// One screen's area, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl WindowState {
    /// The stored text: `x y width height`, then `maximized` when it was.
    pub fn encode(&self) -> String {
        let mut text = format!("{} {} {} {}", self.x, self.y, self.width, self.height);
        if self.maximized {
            text.push_str(" maximized");
        }
        text
    }

    /// The state stored as `text`, with its size raised to [`MIN_SIZE`];
    /// `None` when the text is not one.
    pub fn decode(text: &str) -> Option<Self> {
        let mut parts = text.split_whitespace();
        let x = parts.next()?.parse().ok()?;
        let y = parts.next()?.parse().ok()?;
        let width: u32 = parts.next()?.parse().ok()?;
        let height: u32 = parts.next()?.parse().ok()?;
        let maximized = match parts.next() {
            None => false,
            Some("maximized") => true,
            Some(_) => return None,
        };
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            x,
            y,
            width: width.max(MIN_SIZE.0),
            height: height.max(MIN_SIZE.1),
            maximized,
        })
    }

    /// Whether enough of the window's top edge is on one of `screens` to
    /// grab it there. A window saved on a screen that has since gone opens
    /// where the system puts it instead.
    pub fn reachable_on(&self, screens: &[Screen]) -> bool {
        let (left, top) = (i64::from(self.x), i64::from(self.y));
        let right = left + i64::from(self.width);
        screens.iter().any(|screen| {
            let (sx, sy) = (i64::from(screen.x), i64::from(screen.y));
            let (sr, sb) = (sx + i64::from(screen.width), sy + i64::from(screen.height));
            let overlap = right.min(sr) - left.max(sx);
            top >= sy && top < sb && overlap >= GRIP
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_reads_back_as_it_was_written() {
        let state = WindowState {
            x: -1200,
            y: 40,
            width: 1280,
            height: 800,
            maximized: true,
        };
        assert_eq!(state.encode(), "-1200 40 1280 800 maximized");
        assert_eq!(WindowState::decode(&state.encode()), Some(state));
        let plain = WindowState {
            maximized: false,
            ..state
        };
        assert_eq!(WindowState::decode(&plain.encode()), Some(plain));
    }

    #[test]
    fn a_tiny_window_opens_usable_and_odd_text_is_ignored() {
        let small = WindowState::decode("10 10 20 30").unwrap();
        assert_eq!((small.width, small.height), MIN_SIZE);
        for odd in [
            "",
            "1 2 3",
            "a b c d",
            "1 2 3 4 huge",
            "1 2 3 4 maximized x",
            "1 2 -3 4",
        ] {
            assert_eq!(WindowState::decode(odd), None, "{odd}");
        }
    }

    #[test]
    fn a_window_off_every_screen_is_not_put_back_there() {
        let laptop = Screen {
            x: 0,
            y: 0,
            width: 1440,
            height: 900,
        };
        let left = Screen {
            x: -1920,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let at = |x, y| WindowState {
            x,
            y,
            width: 800,
            height: 600,
            maximized: false,
        };
        assert!(at(100, 100).reachable_on(&[laptop]));
        assert!(at(-1500, 100).reachable_on(&[laptop, left]));
        // The second screen was unplugged.
        assert!(!at(-1500, 100).reachable_on(&[laptop]));
        // Only a sliver of the title bar is on screen, or it is above it.
        assert!(!at(1420, 100).reachable_on(&[laptop]));
        assert!(!at(100, -200).reachable_on(&[laptop]));
        assert!(!at(100, 100).reachable_on(&[]));
    }
}
