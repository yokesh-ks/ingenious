//! `$..$` and `$$..$$` in a message, turned into MathML on the device with
//! math-core (Issue #463, ADR 0029). The view puts the MathML in the page,
//! so it is read back first: only MathML elements, no event handlers or
//! addresses, and colours as the only styles. Anything else, or LaTeX the
//! converter refuses, is shown as its source text.

use math_core::{LatexToMathML, MathCoreConfig, MathDisplay};

thread_local! {
    static CONVERTER: Option<LatexToMathML> =
        LatexToMathML::new(MathCoreConfig::default(), Vec::new()).ok();
}

/// MathML for `source`, or none when it can't be shown safely.
pub fn to_mathml(source: &str, display: bool) -> Option<String> {
    let mode = if display {
        MathDisplay::Block
    } else {
        MathDisplay::Inline
    };
    let mathml = CONVERTER.with(|converter| {
        converter
            .as_ref()?
            .convert_with_local_state(source, mode)
            .ok()
            .map(|result| result.mathml)
    })?;
    safe(&mathml).then_some(mathml)
}

// i18n: not translatable (MathML element names)
const ELEMENTS: &[&str] = &[
    "math",
    "mrow",
    "mi",
    "mn",
    "mo",
    "ms",
    "mtext",
    "mspace",
    "msup",
    "msub",
    "msubsup",
    "munder",
    "mover",
    "munderover",
    "mfrac",
    "msqrt",
    "mroot",
    "mstyle",
    "mpadded",
    "mphantom",
    "merror",
    "mtable",
    "mtr",
    "mtd",
    "mmultiscripts",
    "mprescripts",
    "none",
    "semantics",
    "annotation",
    "menclose",
];

// i18n: not translatable (attribute names)
const FORBIDDEN: &[&str] = &["href", "src", "action", "formaction", "srcdoc", "xmlns"];

/// Whether `mathml` holds only MathML elements with harmless attributes.
fn safe(mathml: &str) -> bool {
    let mut rest = mathml;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        let Some(end) = rest.find('>') else {
            return false;
        };
        let tag = rest[..end].trim_end_matches('/');
        rest = &rest[end + 1..];
        let tag = tag.strip_prefix('/').unwrap_or(tag);
        let name_end = tag.find(char::is_whitespace).unwrap_or(tag.len());
        if !ELEMENTS.contains(&&tag[..name_end]) || !attributes_safe(&tag[name_end..]) {
            return false;
        }
    }
    true
}

fn attributes_safe(mut attrs: &str) -> bool {
    loop {
        attrs = attrs.trim_start();
        if attrs.is_empty() {
            return true;
        }
        let Some(eq) = attrs.find('=') else {
            return false;
        };
        let name = &attrs[..eq];
        let Some(value) = attrs[eq + 1..].strip_prefix('"') else {
            return false;
        };
        let Some(close) = value.find('"') else {
            return false;
        };
        let named_well = !name.is_empty()
            && name.chars().all(|c| c.is_ascii_lowercase() || c == '-')
            && !name.starts_with("on")
            && !FORBIDDEN.contains(&name);
        if !named_well || (name == "style" && !style_safe(&value[..close])) {
            return false;
        }
        attrs = &value[close + 1..];
    }
}

/// Only colours, as `\color` and `\textcolor` make them.
fn style_safe(style: &str) -> bool {
    style
        .split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .all(|part| {
            let Some((property, value)) = part.split_once(':') else {
                return false;
            };
            matches!(property.trim(), "color" | "background-color")
                && value
                    .trim()
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "#(),. %".contains(c))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_formulas_become_mathml() {
        for source in [
            r"x^2 + y^2 = z^2",
            r"\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}",
            r"\sum_{i=0}^{n} i = \frac{n(n+1)}{2}",
            r"\int_0^\infty e^{-x}\,dx = 1",
            r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
            r"\alpha \beta \gamma \mathbb{R} \mathrm{d}x",
            r"\textcolor{red}{x} \text{ if } x < 0",
            r"\lim_{n \to \infty} \left( 1 + \frac{1}{n} \right)^n",
        ] {
            let mathml = to_mathml(source, true);
            assert!(
                mathml.as_deref().is_some_and(|m| m.starts_with("<math")),
                "{source}"
            );
        }
    }

    #[test]
    fn broken_latex_gives_no_mathml() {
        assert_eq!(to_mathml(r"\frac{1}{", false), None);
        assert_eq!(to_mathml(r"\nosuchcommand", false), None);
        assert_eq!(to_mathml(r"\href{javascript:alert(1)}{x}", false), None);
    }

    #[test]
    fn text_inside_maths_stays_text() {
        let mathml = to_mathml(r"\text{<img src=x onerror=alert(1)>}", false).unwrap();
        assert!(!mathml.contains("<img"));
    }

    #[test]
    fn markup_that_is_not_plain_mathml_is_refused() {
        assert!(safe(r#"<math><mi mathvariant="normal">x</mi></math>"#));
        assert!(safe(
            r#"<math><mrow style="color:#FF0000;"><mi>x</mi></mrow><mspace/></math>"#
        ));
        assert!(!safe(r#"<math><script>x</script></math>"#));
        assert!(!safe(r#"<math onclick="x"><mi>x</mi></math>"#));
        assert!(!safe(r#"<math><mi href="javascript:x">x</mi></math>"#));
        assert!(!safe(
            r#"<math><mi style="background:url(x)">x</mi></math>"#
        ));
        assert!(!safe(r#"<math><mi class=x>x</mi></math>"#));
        assert!(!safe("<math><mi"));
    }
}
