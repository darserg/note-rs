//! A small Markdown highlighter: splits text into styled byte ranges.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    Text,
    Heading(u8),
    Quote,
    Marker,
    Bold,
    Italic,
    Link,
    Code,
    CodeBlock,
}

pub type Span = (Range<usize>, Style);

/// The returned spans are in order and cover the whole text.
pub fn highlight(text: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut fenced = false;
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let end = start + line.len();
        let body = line.trim_start();
        if body.starts_with("```") {
            fenced = !fenced;
            spans.push((start..end, Style::CodeBlock));
        } else if fenced {
            spans.push((start..end, Style::CodeBlock));
        } else if let Some(level) = heading_level(line) {
            spans.push((start..end, Style::Heading(level)));
        } else if body.starts_with('>') {
            spans.push((start..end, Style::Quote));
        } else {
            let marker = line.len() - body.len() + marker_len(body);
            let marker = if marker_len(body) > 0 { marker } else { 0 };
            if marker > 0 {
                spans.push((start..start + marker, Style::Marker));
            }
            inline(&line[marker..], start + marker, &mut spans);
        }
        start = end;
    }
    spans
}

fn heading_level(line: &str) -> Option<u8> {
    let n = line.bytes().take_while(|&b| b == b'#').count();
    ((1..=6).contains(&n) && line[n..].starts_with(' ')).then_some(n as u8)
}

/// Length of a list marker ("- ", "12. ", "- [x] "), or 0.
fn marker_len(body: &str) -> usize {
    let digits = body.bytes().take_while(u8::is_ascii_digit).count();
    let mut n = if ["- ", "* ", "+ "].iter().any(|m| body.starts_with(m)) {
        2
    } else if digits > 0 && body[digits..].starts_with(". ") {
        digits + 2
    } else {
        return 0;
    };
    if ["[ ]", "[x]", "[X]"]
        .iter()
        .any(|m| body[n..].starts_with(m))
    {
        n += 3;
    }
    n
}

fn inline(line: &str, offset: usize, spans: &mut Vec<Span>) {
    let (mut plain, mut i) = (0, 0);
    while i < line.len() {
        if let Some((len, style)) = token(line, i) {
            if plain < i {
                spans.push((offset + plain..offset + i, Style::Text));
            }
            spans.push((offset + i..offset + i + len, style));
            i += len;
            plain = i;
        } else {
            i += line[i..].chars().next().map_or(1, char::len_utf8);
        }
    }
    if plain < line.len() {
        spans.push((offset + plain..offset + line.len(), Style::Text));
    }
}

fn token(line: &str, i: usize) -> Option<(usize, Style)> {
    let rest = &line[i..];
    let after_word = line[..i]
        .chars()
        .next_back()
        .is_some_and(char::is_alphanumeric);
    if rest.starts_with('`') {
        return closing(rest, "`").map(|n| (n, Style::Code));
    }
    if rest.starts_with('[') {
        let middle = rest.find("](")?;
        let end = middle + rest[middle..].find(')')?;
        return Some((end + 1, Style::Link));
    }
    for (mark, style) in [
        ("**", Style::Bold),
        ("__", Style::Bold),
        ("*", Style::Italic),
        ("_", Style::Italic),
    ] {
        if rest.starts_with(mark) {
            if after_word && mark.starts_with('_') {
                return None; // snake_case is not emphasis
            }
            return closing(rest, mark).map(|n| (n, style));
        }
    }
    None
}

/// Length of `mark ... mark` at the start of `rest`, if it is closed properly.
fn closing(rest: &str, mark: &str) -> Option<usize> {
    let inner = &rest[mark.len()..];
    let end = inner.find(mark)?;
    let content = &inner[..end];
    let spaced = mark != "`"
        && (content.starts_with(char::is_whitespace) || content.ends_with(char::is_whitespace));
    (!content.is_empty() && !spaced).then_some(end + 2 * mark.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn styled(text: &str) -> Vec<(&str, Style)> {
        highlight(text)
            .into_iter()
            .map(|(r, s)| (&text[r], s))
            .collect()
    }

    #[test]
    fn covers_all_text() {
        let text = "# Title\n- [x] done **b** *i* `c` [a](u)\n> q\n```\n**raw**\n```\nпривет _мир_ 🙂 a_b_c ** [ `\n";
        let joined: String = styled(text).iter().map(|(t, _)| *t).collect();
        assert_eq!(joined, text);
    }

    #[test]
    fn recognises_syntax() {
        assert_eq!(styled("## Hi"), [("## Hi", Style::Heading(2))]);
        assert_eq!(styled("- [x] a")[0], ("- [x]", Style::Marker));
        assert!(styled("a **b** c").contains(&("**b**", Style::Bold)));
        assert!(styled("*мир*").contains(&("*мир*", Style::Italic)));
        assert_eq!(styled("a_b_c"), [("a_b_c", Style::Text)]);
        assert_eq!(styled("```\n# x\n```")[1], ("# x\n", Style::CodeBlock));
    }
}
