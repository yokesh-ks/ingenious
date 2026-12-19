//! Code highlighting for the Rust UI (Issue #623). The UI renders Markdown
//! itself but leaves colouring to the host, so the WebAssembly build carries
//! no grammars. The grammars are bat's, through two-face; the light theme is
//! GitHub, as the web app's Shiki theme was, and the dark one One Half Dark.

use std::sync::OnceLock;

use api_types::{HighlightRequest, HighlightToken, Highlighted};
use axum::{extract::DefaultBodyLimit, routing::post, Json, Router};
use syntect::{
    highlighting::{Color, FontStyle, HighlightIterator, HighlightState, Highlighter, Theme},
    parsing::{ParseState, ScopeStack, SyntaxReference, SyntaxSet},
    util::LinesWithEndings,
};
use two_face::theme::EmbeddedThemeName;

/// Code longer than this is shown plain: colouring it would hold a worker
/// for longer than reading it takes.
pub const MAX_CODE_BYTES: usize = 256 * 1024;
/// Code with more lines than this is shown plain too.
pub const MAX_LINES: usize = 5_000;

struct Grammars {
    syntaxes: SyntaxSet,
    light: Theme,
    dark: Theme,
}

fn grammars() -> &'static Grammars {
    static GRAMMARS: OnceLock<Grammars> = OnceLock::new();
    GRAMMARS.get_or_init(|| {
        let themes = two_face::theme::extra();
        Grammars {
            syntaxes: two_face::syntax::extra_newlines(),
            light: themes.get(EmbeddedThemeName::Github).clone(),
            dark: themes.get(EmbeddedThemeName::OneHalfDark).clone(),
        }
    })
}

/// The grammar for a fence's language, by name, alias or file extension.
fn syntax_for<'a>(syntaxes: &'a SyntaxSet, lang: &str) -> Option<&'a SyntaxReference> {
    let lang = lang.trim().to_ascii_lowercase();
    if lang.is_empty() || matches!(lang.as_str(), "text" | "plain" | "plaintext" | "txt") {
        return None;
    }
    let alias = match lang.as_str() {
        "shell" | "zsh" | "console" => "bash",
        "golang" => "go",
        "jsx" | "mjs" | "cjs" => "js",
        "c++" => "cpp",
        "c#" | "csharp" => "cs",
        "jsonc" => "json",
        "yml" => "yaml",
        other => other,
    };
    syntaxes
        .find_syntax_by_token(alias)
        .or_else(|| syntaxes.find_syntax_by_extension(alias))
}

fn hex(color: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
}

/// One line coloured by one theme: each run's end, in bytes from the line's
/// start, with its colour and style.
fn runs(
    line: &str,
    ops: &[(usize, syntect::parsing::ScopeStackOp)],
    highlighter: &Highlighter,
    state: &mut HighlightState,
) -> Vec<(usize, Color, FontStyle)> {
    let mut end = 0;
    HighlightIterator::new(state, ops, line, highlighter)
        .map(|(style, text)| {
            end += text.len();
            (end, style.foreground, style.font_style)
        })
        .collect()
}

/// Colours `code` as `lang`, or returns none when the language is unknown
/// or the code is too long to colour.
pub fn highlight(code: &str, lang: &str) -> Option<Vec<Vec<HighlightToken>>> {
    if code.len() > MAX_CODE_BYTES || code.lines().count() > MAX_LINES {
        return None;
    }
    let grammars = grammars();
    let syntax = syntax_for(&grammars.syntaxes, lang)?;
    let light = Highlighter::new(&grammars.light);
    let dark = Highlighter::new(&grammars.dark);
    let mut parse = ParseState::new(syntax);
    let mut light_state = HighlightState::new(&light, ScopeStack::new());
    let mut dark_state = HighlightState::new(&dark, ScopeStack::new());

    let mut lines = Vec::new();
    for line in LinesWithEndings::from(code) {
        let ops = parse.parse_line(line, &grammars.syntaxes).ok()?;
        let light_runs = runs(line, &ops, &light, &mut light_state);
        let dark_runs = runs(line, &ops, &dark, &mut dark_state);
        lines.push(merge(line, &light_runs, &dark_runs));
    }
    Some(lines)
}

/// Joins the two themes' runs of one line into tokens that each have one
/// colour in both, without the line's ending.
fn merge(
    line: &str,
    light: &[(usize, Color, FontStyle)],
    dark: &[(usize, Color, FontStyle)],
) -> Vec<HighlightToken> {
    let body = line.trim_end_matches(['\n', '\r']).len();
    let mut ends: Vec<usize> = light.iter().chain(dark).map(|r| r.0.min(body)).collect();
    ends.sort_unstable();
    ends.dedup();
    let colour_at = |runs: &[(usize, Color, FontStyle)], at: usize| {
        runs.iter()
            .find(|r| r.0 > at)
            .map(|r| (r.1, r.2))
            .unwrap_or((Color::BLACK, FontStyle::empty()))
    };
    let mut tokens: Vec<HighlightToken> = Vec::new();
    let mut start = 0;
    for end in ends {
        if end <= start {
            continue;
        }
        let (light_colour, style) = colour_at(light, start);
        let (dark_colour, _) = colour_at(dark, start);
        let token = HighlightToken {
            content: line[start..end].to_string(),
            light: hex(light_colour),
            dark: hex(dark_colour),
            italic: style.contains(FontStyle::ITALIC),
            bold: style.contains(FontStyle::BOLD),
        };
        match tokens.last_mut() {
            Some(last)
                if last.light == token.light
                    && last.dark == token.dark
                    && last.italic == token.italic
                    && last.bold == token.bold =>
            {
                last.content.push_str(&token.content);
            }
            _ => tokens.push(token),
        }
        start = end;
    }
    tokens
}

/// `POST /api/highlight`: colours one code block. Colouring runs off the
/// async workers, since a long block takes a while. The grammars load on a
/// thread of their own at start, so the first code block does not wait.
pub fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    std::thread::spawn(|| {
        grammars();
    });
    Router::new().route(
        protocol::HIGHLIGHT_PATH,
        post(|Json(request): Json<HighlightRequest>| async move {
            let lines =
                tokio::task::spawn_blocking(move || highlight(&request.code, &request.lang))
                    .await
                    .ok()
                    .flatten();
            Json(Highlighted { lines })
        })
        .layer(DefaultBodyLimit::max(MAX_CODE_BYTES + 4096)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(lines: &[Vec<HighlightToken>]) -> String {
        lines
            .iter()
            .map(|line| line.iter().map(|t| t.content.as_str()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn rust_is_coloured_line_by_line_and_keeps_its_text() {
        let code = "fn main() {\n    let x = \"hi\";\n}\n";
        let lines = highlight(code, "rust").expect("rust is known");

        assert_eq!(lines.len(), 3);
        assert_eq!(text(&lines), code.trim_end());
        assert!(lines[0].len() > 1, "{:?}", lines[0]);
        let keyword = &lines[0][0];
        assert_eq!(keyword.content, "fn");
        assert!(keyword.light.starts_with('#') && keyword.light.len() == 7);
        assert_ne!(keyword.light, keyword.dark);
    }

    #[test]
    fn the_languages_the_web_app_coloured_are_known() {
        let mut missing = Vec::new();
        for lang in [
            "ts",
            "tsx",
            "typescript",
            "js",
            "jsx",
            "javascript",
            "json",
            "rust",
            "rs",
            "py",
            "python",
            "go",
            "bash",
            "sh",
            "shell",
            "toml",
            "yaml",
            "yml",
            "html",
            "css",
            "sql",
            "md",
            "markdown",
            "diff",
            "java",
            "kotlin",
            "swift",
            "c",
            "cpp",
            "csharp",
            "ruby",
            "dockerfile",
        ] {
            if highlight("x", lang).is_none() {
                missing.push(lang);
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn unknown_or_plain_languages_and_huge_blocks_stay_plain() {
        assert!(highlight("x", "").is_none());
        assert!(highlight("x", "text").is_none());
        assert!(highlight("x", "no-such-language").is_none());
        let huge = "a\n".repeat(MAX_LINES + 1);
        assert!(highlight(&huge, "rust").is_none());
    }

    #[test]
    fn windows_line_endings_are_not_shown() {
        let lines = highlight("let a = 1;\r\nlet b = 2;\r\n", "rust").unwrap();
        assert_eq!(text(&lines), "let a = 1;\nlet b = 2;");
    }

    #[tokio::test]
    async fn the_route_answers_with_lines_or_none() {
        let app: Router = router();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let client = reqwest::Client::new();

        let known: Highlighted = client
            .post(format!("http://{addr}{}", protocol::HIGHLIGHT_PATH))
            .json(&HighlightRequest {
                code: "let x = 1;".into(),
                lang: "rust".into(),
            })
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let unknown: Highlighted = client
            .post(format!("http://{addr}{}", protocol::HIGHLIGHT_PATH))
            .json(&HighlightRequest {
                code: "x".into(),
                lang: "nope".into(),
            })
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();

        assert_eq!(known.lines.unwrap().len(), 1);
        assert!(unknown.lines.is_none());
    }
}
