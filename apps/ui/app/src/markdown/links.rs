//! Which links in a message lead anywhere: web pages, and files in the
//! project. Ported from the web app's `lib/open-file.tsx`.

/// A file a link points to, with the line it names, if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileTarget {
    pub path: String,
    pub line: Option<u32>,
}

/// Whether `href` is a web page, the only kind opened in a new tab.
pub fn is_web(href: &str) -> bool {
    let lower = href.get(..8).unwrap_or(href).to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// `C:\` or `C:/`, which looks like a scheme but is a Windows drive.
fn is_drive(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'/' || b[2] == b'\\')
}

/// The scheme at the start of `href`, such as `mailto:`, if any.
fn has_scheme(href: &str) -> bool {
    let Some(colon) = href.find(':') else {
        return false;
    };
    let name = &href[..colon];
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

/// `a.ts:7` or `src/a:7:2`, which looks like a scheme but names a line.
fn is_path_with_line(href: &str) -> bool {
    let end = href.find(['?', '#']).unwrap_or(href.len());
    let head = &href[..end];
    let mut parts = head.split(':');
    let path = parts.next().unwrap_or("");
    let numbers: Vec<&str> = parts.collect();
    !path.is_empty()
        && path.contains(['.', '/'])
        && (1..=2).contains(&numbers.len())
        && numbers
            .iter()
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// `%xx` escapes decoded, or the text as it is when they are not valid.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok());
            let Some(byte) = hex else {
                return text.to_owned();
            };
            out.push(byte);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// `path` with `.` and `..` worked out. A `..` that climbs past the start
/// of a relative path is kept, for the host to refuse.
fn normalize(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut out: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if out.last().is_some_and(|last| *last != "..") => {
                out.pop();
            }
            ".." if absolute => {}
            part => out.push(part),
        }
    }
    format!("{}{}", if absolute { "/" } else { "" }, out.join("/"))
}

/// The file a link points to, or none when it is not a file link. Relative
/// links start from `base_dir`; `#L12` and a trailing `:12` name a line.
pub fn file_link(href: &str, base_dir: &str) -> Option<FileTarget> {
    if href.starts_with('#') {
        return None;
    }
    if has_scheme(href) && !is_drive(href) && !is_path_with_line(href) {
        return None;
    }
    let (before_hash, fragment) = href.split_once('#').unwrap_or((href, ""));
    let path = before_hash.split_once('?').map_or(before_hash, |(p, _)| p);
    let mut path = decode(path);
    let mut line = fragment
        .strip_prefix('L')
        .map(|n| {
            n.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
        })
        .and_then(|n| n.parse::<u32>().ok());
    if let Some((rest, number)) = trailing_line(&path)
        && !is_drive(&format!("{rest}:"))
    {
        line = line.or(Some(number));
        path = rest.to_owned();
    }
    if path.is_empty() {
        return None;
    }
    let joined = if path.starts_with('/') || base_dir.is_empty() {
        path
    } else {
        format!("{base_dir}/{path}")
    };
    let normalized = normalize(&joined);
    if normalized.is_empty() || normalized == "/" {
        return None;
    }
    Some(FileTarget {
        path: normalized,
        line,
    })
}

/// `path:12` or `path:12:3` split into the path and the line.
fn trailing_line(path: &str) -> Option<(&str, u32)> {
    let mut parts = path.rsplitn(3, ':');
    let last = parts.next()?;
    let middle = parts.next()?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(last) {
        return None;
    }
    if digits(middle)
        && let Some(rest) = parts.next()
    {
        return Some((rest, middle.parse().ok()?));
    }
    let rest = &path[..path.len() - last.len() - 1];
    Some((rest, last.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(path: &str, line: Option<u32>) -> Option<FileTarget> {
        Some(FileTarget {
            path: path.into(),
            line,
        })
    }

    #[test]
    fn only_http_and_https_are_web_links() {
        assert!(is_web("https://x.io"));
        assert!(is_web("HTTP://x.io"));
        assert!(!is_web("javascript:alert(1)"));
        assert!(!is_web("mailto:a@b.c"));
        assert!(!is_web("src/a.rs"));
    }

    #[test]
    fn project_paths_become_file_links_with_their_lines() {
        assert_eq!(file_link("src/a.rs", ""), target("src/a.rs", None));
        assert_eq!(file_link("a.ts:7", "src"), target("src/a.ts", Some(7)));
        assert_eq!(file_link("a.ts:7:3", ""), target("a.ts", Some(7)));
        assert_eq!(
            file_link("./b/../c.md#L12", "docs"),
            target("docs/c.md", Some(12))
        );
        assert_eq!(file_link("/abs/x.rs", "docs"), target("/abs/x.rs", None));
        assert_eq!(file_link("my%20file.txt", ""), target("my file.txt", None));
        assert_eq!(file_link("C:/repo/a.rs", ""), target("C:/repo/a.rs", None));
    }

    #[test]
    fn schemes_anchors_and_empty_paths_are_not_file_links() {
        for href in [
            "https://x.io",
            "javascript:alert(1)",
            "mailto:a@b.c",
            "#top",
            "",
            "/",
            "?q",
        ] {
            assert_eq!(file_link(href, ""), None, "{href}");
        }
    }

    #[test]
    fn climbing_out_of_a_relative_path_is_kept_for_the_host_to_refuse() {
        assert_eq!(file_link("../../x", ""), target("../../x", None));
        assert_eq!(file_link("/../x", ""), target("/x", None));
    }
}
