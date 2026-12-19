//! The text of a PDF, page by page (#472), read with the same PDF engine
//! that draws page previews. Glyphs are taken in the order the page draws
//! them; a jump down the page starts a new line and a gap along it adds a
//! space, which keeps ordinary documents readable for search.

use std::sync::Arc;

use hayro::hayro_interpret::font::{Glyph, GlyphRun};
use hayro::hayro_interpret::hayro_cmap::BfString;
use hayro::hayro_interpret::hayro_syntax::Pdf;
use hayro::hayro_interpret::kurbo::{Affine, BezPath, Point, Rect, Shape, Vec2};
use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_interpret::{
    interpret_page, BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image,
    ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask,
};

/// The most pages read; text after them is left out.
pub const MAX_PAGES: usize = 2_000;

/// Why a PDF's text could not be read.
#[derive(Debug, PartialEq, Eq)]
pub struct Unreadable;

/// Each page's text, counted from page 1. A page with no text, such as a
/// scanned picture, gives an empty string.
pub fn page_texts(bytes: Arc<Vec<u8>>) -> Result<Vec<String>, Unreadable> {
    let pdf = Pdf::new(bytes).map_err(|_| Unreadable)?;
    let cache = InterpreterCache::new();
    let mut texts = Vec::new();
    for page in pdf.pages().iter().take(MAX_PAGES) {
        let (width, height) = page.render_dimensions();
        let mut context = Context::new(
            page.initial_transform(true).to_kurbo(),
            Rect::new(0.0, 0.0, width as f64, height as f64),
            &cache,
            page.xref(),
            InterpreterSettings::default(),
        );
        let mut collector = TextCollector::default();
        interpret_page(page, &mut context, &mut collector);
        texts.push(collector.finish());
    }
    Ok(texts)
}

/// Gathers glyphs' text as a page draws them.
#[derive(Default)]
struct TextCollector {
    text: String,
    /// Where the last glyph's ink ended and its font size.
    last: Option<(Point, f64)>,
}

/// Glyph space is a thousandth of the font size.
const GLYPH_UNITS: f64 = 1_000.0;

impl TextCollector {
    /// Adds a glyph's text; `right` is where its ink ends, in glyph space.
    fn push(&mut self, piece: &str, at: Affine, right: f64) {
        let origin = at * Point::ZERO;
        let [_, _, c, d, _, _] = at.as_coeffs();
        let size = (Vec2::new(c, d).hypot() * GLYPH_UNITS).max(0.1);
        if let Some((end, last_size)) = self.last {
            let line = size.max(last_size);
            let gap = origin.x - end.x;
            if (origin.y - end.y).abs() > line * 0.6 {
                trim_trailing_space(&mut self.text);
                self.text.push('\n');
            } else if (gap > line * 0.15 || gap < -line) && !self.text.ends_with([' ', '\n']) {
                self.text.push(' ');
            }
        }
        self.text.push_str(piece);
        self.last = Some((at * Point::new(right, 0.0), size));
    }

    fn finish(mut self) -> String {
        trim_trailing_space(&mut self.text);
        self.text
    }
}

fn trim_trailing_space(text: &mut String) {
    while text.ends_with(' ') {
        text.pop();
    }
}

impl<'a> Device<'a> for TextCollector {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        for glyph in run.glyphs() {
            let piece = match glyph.as_unicode() {
                Some(BfString::Char(c)) => c.to_string(),
                Some(BfString::String(s)) => s,
                None => continue,
            };
            if piece.chars().all(char::is_control) {
                continue;
            }
            // A space has no ink, and a drawn (Type 3) glyph no outline to
            // measure, so both count as a usual width.
            let right = match &**glyph {
                Glyph::Outline(outline) => {
                    let ink = outline.outline().bounding_box();
                    if ink.width() > 0.0 {
                        ink.x1
                    } else {
                        GLYPH_UNITS * 0.25
                    }
                }
                Glyph::Type3(_) => GLYPH_UNITS * 0.5,
            };
            self.push(&piece, props.transform * glyph.transform(), right);
        }
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A PDF whose pages each show the given lines in Helvetica.
    pub(crate) fn text_pdf(pages: &[&[&str]]) -> Vec<u8> {
        let contents = pages
            .iter()
            .map(|lines| {
                let mut content = String::from("BT /F1 12 Tf 14 TL 40 760 Td\n");
                for line in *lines {
                    let escaped = line
                        .replace('\\', "\\\\")
                        .replace('(', "\\(")
                        .replace(')', "\\)");
                    content.push_str(&format!("({escaped}) Tj T*\n"));
                }
                content.push_str("ET");
                content
            })
            .collect();
        pdf_of(contents)
    }

    /// A PDF with one page per content stream, Helvetica as font F1.
    fn pdf_of(contents: Vec<String>) -> Vec<u8> {
        let count = contents.len();
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            format!(
                "<< /Type /Pages /Kids [{}] /Count {count} >>",
                (0..count)
                    .map(|i| format!("{} 0 R", 4 + i * 2))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        ];
        for (i, content) in contents.iter().enumerate() {
            objects.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
                 /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
                5 + i * 2
            ));
            objects.push(format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ));
        }
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend(format!("{} 0 obj\n{body}\nendobj\n", i + 1).bytes());
        }
        let xref = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
        for offset in offsets {
            out.extend(format!("{offset:010} 00000 n \n").bytes());
        }
        out.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .bytes(),
        );
        out
    }

    #[test]
    fn spacing_drawn_as_gaps_reads_as_spaces() {
        let pdf = pdf_of(vec![
            "BT /F1 12 Tf 40 760 Td [(Total) -400 (due)] TJ 200 0 Td (now) Tj ET".to_owned(),
        ]);
        let pages = page_texts(Arc::new(pdf)).unwrap();
        assert_eq!(pages, vec!["Total due now".to_owned()]);
    }

    #[test]
    fn each_page_gives_its_own_lines() {
        let pdf = text_pdf(&[
            &["Refund policy", "Returns are accepted within 30 days."],
            &["Shipping takes 5 days."],
        ]);
        let pages = page_texts(Arc::new(pdf)).unwrap();
        assert_eq!(
            pages,
            vec![
                "Refund policy\nReturns are accepted within 30 days.".to_owned(),
                "Shipping takes 5 days.".to_owned(),
            ]
        );
    }

    #[test]
    fn a_page_without_text_is_empty_and_junk_is_unreadable() {
        let pages = page_texts(Arc::new(crate::documents::tests::tiny_pdf())).unwrap();
        assert_eq!(pages, vec![String::new()]);
        assert_eq!(page_texts(Arc::new(b"not a pdf".to_vec())), Err(Unreadable));
    }
}
