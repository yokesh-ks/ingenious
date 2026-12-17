//! Terminal tabs (Issue #628). The host's shell output is parsed by a
//! Rust terminal emulator, `vt100`, and drawn as a grid of styled runs;
//! keys go back to the shell as the bytes a terminal sends.

pub mod view;

use dioxus::prelude::Key;
use vt100::{Color, Screen};

/// Font size and line height of the grid, in pixels. A cell is as wide
/// as a monospace glyph at that size.
pub const FONT_PX: f64 = 12.0;
pub const LINE_PX: f64 = 16.0;
const CELL_W: f64 = FONT_PX * 0.6;

/// Lines kept above the screen for scrolling back.
pub const SCROLLBACK: usize = 5000;
/// Most frames handled before the grid is drawn again. A flood of output
/// is parsed in batches, so the grid redraws once per batch, not once
/// per frame.
pub const BATCH: usize = 256;

/// How many columns and rows fit in a box of this many pixels.
pub fn grid_size(width: f64, height: f64) -> (u16, u16) {
    let fit = |px: f64, cell: f64, min: f64, max: f64| (px / cell).floor().clamp(min, max) as u16;
    (
        fit(width, CELL_W, 2.0, 500.0),
        fit(height, LINE_PX, 1.0, 200.0),
    )
}

/// One stretch of cells drawn the same way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    /// Inline colours and weights.
    pub style: String,
    /// Where the cursor sits.
    pub cursor: bool,
}

/// The 16 ANSI colours, close to a common dark-on-light and light-on-dark
/// terminal palette.
const ANSI: [&str; 16] = [
    "#000000", "#cd3131", "#0dbc79", "#e5e510", "#2472c8", "#bc3fbc", "#11a8cd", "#e5e5e5",
    "#666666", "#f14c4c", "#23d18b", "#f5f543", "#3b8eea", "#d670d6", "#29b8db", "#ffffff",
];

/// A terminal colour as CSS, or `None` for the theme's own.
pub fn css_colour(colour: Color) -> Option<String> {
    match colour {
        Color::Default => None,
        Color::Idx(i) if i < 16 => Some(ANSI[i as usize].to_string()),
        Color::Idx(i) if i < 232 => {
            let i = i - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Some(format!(
                "#{:02x}{:02x}{:02x}",
                level(i / 36),
                level((i / 6) % 6),
                level(i % 6)
            ))
        }
        Color::Idx(i) => {
            let v = 8 + (i - 232) * 10;
            Some(format!("#{v:02x}{v:02x}{v:02x}"))
        }
        Color::Rgb(r, g, b) => Some(format!("#{r:02x}{g:02x}{b:02x}")),
    }
}

fn cell_style(cell: &vt100::Cell) -> String {
    let (mut fg, mut bg) = (css_colour(cell.fgcolor()), css_colour(cell.bgcolor()));
    if cell.inverse() {
        std::mem::swap(&mut fg, &mut bg);
        fg.get_or_insert_with(|| "var(--color-background)".into());
        bg.get_or_insert_with(|| "var(--color-foreground)".into());
    }
    let mut style = String::new();
    if let Some(fg) = fg {
        style.push_str(&format!("color:{fg};"));
    }
    if let Some(bg) = bg {
        style.push_str(&format!("background:{bg};"));
    }
    if cell.bold() {
        style.push_str("font-weight:700;");
    }
    if cell.dim() {
        style.push_str("opacity:.7;");
    }
    if cell.italic() {
        style.push_str("font-style:italic;");
    }
    if cell.underline() {
        style.push_str("text-decoration:underline;");
    }
    style
}

/// The visible screen as rows of runs. Neighbouring cells drawn alike
/// share a run, so a row is a handful of elements, not one per cell.
pub fn rows(screen: &Screen) -> Vec<Vec<Run>> {
    let (rows, cols) = screen.size();
    let (cursor_row, cursor_col) = screen.cursor_position();
    let show_cursor = !screen.hide_cursor() && screen.scrollback() == 0;
    let mut out = Vec::with_capacity(rows.get() as usize);
    for row in 0..rows.get() {
        let mut line: Vec<Run> = Vec::new();
        for col in 0..cols.get() {
            let Some(cell) = screen.cell(row, col) else {
                continue;
            };
            if cell.is_wide_continuation() {
                continue;
            }
            let text = if cell.has_contents() {
                cell.contents()
            } else {
                " "
            };
            let cursor = show_cursor && row == cursor_row && col == cursor_col;
            let style = cell_style(cell);
            match line.last_mut() {
                Some(last) if !cursor && !last.cursor && last.style == style => {
                    last.text.push_str(text);
                }
                _ => line.push(Run {
                    text: text.to_string(),
                    style,
                    cursor,
                }),
            }
        }
        // Trailing blanks drawn the default way add nothing.
        if let Some(last) = line.last_mut()
            && last.style.is_empty()
            && !last.cursor
        {
            let kept = last.text.trim_end().len();
            last.text.truncate(kept);
            if last.text.is_empty() {
                line.pop();
            }
        }
        out.push(line);
    }
    out
}

/// What the modifier keys hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

/// The bytes a terminal sends for a key, or `None` for a key the text
/// box types itself (a plain character) or that means nothing here.
/// `app_cursor` is the shell's cursor-key mode.
pub fn key_input(key: &Key, mods: Mods, app_cursor: bool) -> Option<String> {
    let arrow = |c: char| {
        if app_cursor {
            format!("\x1bO{c}")
        } else {
            format!("\x1b[{c}")
        }
    };
    let text = match key {
        Key::Enter => "\r".to_string(),
        Key::Backspace => "\x7f".to_string(),
        Key::Tab => "\t".to_string(),
        Key::Escape => "\x1b".to_string(),
        Key::ArrowUp => arrow('A'),
        Key::ArrowDown => arrow('B'),
        Key::ArrowRight => arrow('C'),
        Key::ArrowLeft => arrow('D'),
        Key::Home => arrow('H'),
        Key::End => arrow('F'),
        Key::Delete => "\x1b[3~".to_string(),
        Key::Insert => "\x1b[2~".to_string(),
        Key::PageUp => "\x1b[5~".to_string(),
        Key::PageDown => "\x1b[6~".to_string(),
        Key::Character(c) if mods.ctrl && !mods.meta => {
            let ch = c.chars().next()?.to_ascii_lowercase();
            match ch {
                'a'..='z' => ((ch as u8 - b'a' + 1) as char).to_string(),
                '[' => "\x1b".to_string(),
                '\\' => "\x1c".to_string(),
                ']' => "\x1d".to_string(),
                ' ' | '@' => "\0".to_string(),
                _ => return None,
            }
        }
        Key::Character(c) if mods.alt && !mods.meta => format!("\x1b{c}"),
        _ => return None,
    };
    Some(text)
}

/// Text typed or pasted into the terminal, as the shell should get it:
/// line breaks become carriage returns, and a paste into a program that
/// asked for bracketed paste is marked as one.
pub fn typed(text: &str, bracketed: bool) -> String {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed && text.chars().count() > 1 {
        format!("\x1b[200~{text}\x1b[201~")
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flood_of_output_redraws_once_per_batch() {
        use futures::StreamExt;
        let frames = futures::stream::iter((0..10_000).map(|i| format!("line {i}\r\n")));
        let mut screen = vt100::Parser::new(
            std::num::NonZeroU16::new(24).unwrap(),
            std::num::NonZeroU16::new(80).unwrap(),
            SCROLLBACK,
        );
        let draws =
            futures::executor::block_on(frames.ready_chunks(BATCH).fold(0usize, |draws, batch| {
                for frame in batch {
                    screen.process(frame.as_bytes());
                }
                std::future::ready(draws + 1)
            }));
        assert_eq!(draws, 10_000usize.div_ceil(BATCH));
        let grid = rows(screen.screen());
        assert_eq!(grid.len(), 24);
    }

    fn parser(bytes: &[u8]) -> vt100::Parser {
        let mut p = vt100::Parser::new(
            std::num::NonZeroU16::new(3).unwrap(),
            std::num::NonZeroU16::new(10).unwrap(),
            0,
        );
        p.process(bytes);
        p
    }

    #[test]
    fn plain_text_is_one_run_per_row_with_the_cursor_apart() {
        let p = parser(b"hi");
        let rows = rows(p.screen());
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0][0].text, "hi");
        assert!(rows[0][1].cursor);
        assert!(rows[1].is_empty());
    }

    #[test]
    fn colours_and_weights_split_runs() {
        let p = parser(b"\x1b[1;31mred\x1b[0m ok\x1b[?25l");
        let row = &rows(p.screen())[0];
        assert_eq!(row[0].text, "red");
        assert!(row[0].style.contains("color:#cd3131"));
        assert!(row[0].style.contains("font-weight:700"));
        assert_eq!(row[1].text, " ok");
        assert!(row[1].style.is_empty());
    }

    #[test]
    fn a_full_screen_program_redraws_in_place() {
        // Clear, move to row 2 col 3, write, on the alternate screen.
        let p = parser(b"before\x1b[?1049h\x1b[2J\x1b[2;3Hmid");
        let rows = rows(p.screen());
        assert!(p.screen().alternate_screen());
        assert!(rows[0].is_empty(), "{rows:?}");
        assert_eq!(rows[1][0].text, "  mid");
    }

    #[test]
    fn the_256_colour_cube_and_grey_ramp_map_to_css() {
        assert_eq!(css_colour(Color::Idx(16)).unwrap(), "#000000");
        assert_eq!(css_colour(Color::Idx(231)).unwrap(), "#ffffff");
        assert_eq!(css_colour(Color::Idx(232)).unwrap(), "#080808");
        assert_eq!(css_colour(Color::Rgb(1, 2, 3)).unwrap(), "#010203");
        assert_eq!(css_colour(Color::Default), None);
    }

    #[test]
    fn keys_become_terminal_bytes() {
        let none = Mods::default();
        let ctrl = Mods {
            ctrl: true,
            ..Mods::default()
        };
        assert_eq!(key_input(&Key::Enter, none, false).unwrap(), "\r");
        assert_eq!(key_input(&Key::ArrowUp, none, false).unwrap(), "\x1b[A");
        assert_eq!(key_input(&Key::ArrowUp, none, true).unwrap(), "\x1bOA");
        assert_eq!(
            key_input(&Key::Character("c".into()), ctrl, false).unwrap(),
            "\x03"
        );
        assert_eq!(key_input(&Key::Character("x".into()), none, false), None);
    }

    #[test]
    fn pasted_text_uses_carriage_returns_and_brackets() {
        assert_eq!(typed("a\nb", false), "a\rb");
        assert_eq!(typed("ab", true), "\x1b[200~ab\x1b[201~");
        assert_eq!(typed("a", true), "a");
    }

    #[test]
    fn a_box_fits_whole_cells() {
        assert_eq!(grid_size(72.0, 32.0), (10, 2));
        assert_eq!(grid_size(0.0, 0.0), (2, 1));
    }
}
