//! Highlighted code as HTML, and links and names in it: elements around
//! ranges of the text of HTML that has elements of its own.

use std::ops::Range;

use lsdocs_plugin_sdk::html::escape;
use serde_json::Value;

/// The HTML of highlighted code: `tokens` is a list of texts and of
/// `[scope, tokens]`, which becomes a `span` with a class (`hl-...`) for
/// each part of the scope. `None` if it is something else.
pub(crate) fn html(tokens: &Value, language: Option<&str>) -> Option<String> {
    let class = language
        .map(|l| format!(" class=\"language-{}\"", escape(l)))
        .unwrap_or_default();
    let mut out = format!("<pre class=\"highlight\"><code{class}>");
    spans(tokens, &mut out)?;
    out.push_str("</code></pre>");
    Some(out)
}

fn spans(tokens: &Value, out: &mut String) -> Option<()> {
    for token in tokens.as_array()? {
        if let Some(text) = token.as_str() {
            out.push_str(&escape(text));
            continue;
        }
        let [scope, inner] = token.as_array()?.as_slice() else {
            return None;
        };
        let classes: Vec<String> = scope
            .as_str()?
            .split('.')
            .map(|part| format!("hl-{}", escape(part)))
            .collect();
        out.push_str(&format!("<span class=\"{}\">", classes.join(" ")));
        spans(inner, out)?;
        out.push_str("</span>");
    }
    Some(())
}

/// An element to put around a range of the text.
pub(crate) struct Mark {
    /// What it goes around, in bytes of [`text`].
    pub range: Range<usize>,
    /// Its opening tag. It is written more than once if the range crosses
    /// tags, so it should have no `id`.
    pub open: String,
    /// Its closing tag.
    pub close: &'static str,
}

/// A piece of HTML.
enum Piece<'a> {
    /// A tag or a comment.
    Tag(&'a str),
    /// A character of the text, and how the HTML writes it.
    Char(char, &'a str),
}

/// The first piece of `html` and what follows it; `None` at the end.
fn piece(html: &str) -> Option<(Piece<'_>, &str)> {
    let first = html.chars().next()?;
    let tag = match first {
        '<' => tag_len(html),
        _ => None,
    };
    if let Some(len) = tag {
        let (tag, rest) = html.split_at(len);
        return Some((Piece::Tag(tag), rest));
    }
    let (c, len) = match first {
        '&' => reference(html).unwrap_or((first, 1)),
        _ => (first, first.len_utf8()),
    };
    let (written, rest) = html.split_at(len);
    Some((Piece::Char(c, written), rest))
}

/// How long the tag or comment `html` starts with is; `None` if its `<`
/// is text.
fn tag_len(html: &str) -> Option<usize> {
    if html.starts_with("<!--") {
        return Some(html.find("-->").map_or(html.len(), |at| at + 3));
    }
    let next = html[1..].chars().next()?;
    if !(next.is_ascii_alphabetic() || matches!(next, '/' | '!' | '?')) {
        return None;
    }
    let mut quote = None;
    for (at, c) in html.char_indices() {
        match (quote, c) {
            (None, '>') => return Some(at + 1),
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if q == c => quote = None,
            _ => {}
        }
    }
    Some(html.len())
}

/// The character reference `html` starts with, and its length. Of the
/// named ones, only those highlighters write.
fn reference(html: &str) -> Option<(char, usize)> {
    let end = html.bytes().take(12).position(|b| b == b';')?;
    let name = &html[1..end];
    let c = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => number.parse(),
            };
            char::from_u32(code.ok()?)?
        }
    };
    Some((c, end + 1))
}

/// The text of `html`: without tags, character references decoded.
pub(crate) fn text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some((piece, after)) = piece(rest) {
        if let Piece::Char(c, _) = piece {
            out.push(c);
        }
        rest = after;
    }
    out
}

/// `html` with each of `marks` around its range of the text. They are
/// sorted and do not overlap. One that crosses a tag is closed before it
/// and opened again after it, so the result is as well formed as `html`.
pub(crate) fn mark(html: &str, marks: &[Mark]) -> String {
    let mut out = String::with_capacity(html.len());
    let mut marks = marks.iter().peekable();
    // The mark that is open, and the bytes of text so far.
    let mut open: Option<&Mark> = None;
    let mut at = 0;
    let mut rest = html;
    while let Some((piece, after)) = piece(rest) {
        match piece {
            Piece::Tag(tag) => {
                if let Some(mark) = open.take() {
                    out.push_str(mark.close);
                }
                out.push_str(tag);
            }
            Piece::Char(c, written) => {
                if let Some(mark) = open.take_if(|m| m.range.end <= at) {
                    out.push_str(mark.close);
                }
                while marks.next_if(|m| m.range.end <= at).is_some() {}
                if open.is_none()
                    && let Some(mark) = marks.peek().filter(|m| m.range.start <= at)
                {
                    out.push_str(&mark.open);
                    open = Some(mark);
                }
                out.push_str(written);
                at += c.len_utf8();
            }
        }
        rest = after;
    }
    if let Some(mark) = open {
        out.push_str(mark.close);
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    const LINK: &str = "<a href=\"u\">";

    /// Marks `range` as a link, checking that the text stays the same and
    /// that every closing tag closes the element opened last.
    fn linked(html: &str, range: Range<usize>) -> String {
        let out = mark(
            html,
            &[Mark {
                range,
                open: LINK.into(),
                close: "</a>",
            }],
        );
        assert_eq!(text(&out), text(html), "{out}");
        well_formed(&out);
        out
    }

    fn well_formed(html: &str) {
        let mut open = Vec::new();
        for tag in html.split('<').skip(1) {
            let tag = tag.split('>').next().unwrap();
            match tag.strip_prefix('/') {
                Some(name) => assert_eq!(open.pop(), Some(name), "{html}"),
                None => open.push(tag.split(' ').next().unwrap()),
            }
        }
        assert!(open.is_empty(), "{html}");
    }

    #[test]
    fn a_mark_in_one_token() {
        assert_eq!(
            linked("<span class=\"a\">Foo</span> x", 0..3),
            "<span class=\"a\"><a href=\"u\">Foo</a></span> x"
        );
    }

    #[test]
    fn a_mark_across_tokens() {
        assert_eq!(
            linked(
                "<span class=\"a\">st</span><span class=\"b\">d</span>",
                0..3
            ),
            "<span class=\"a\"><a href=\"u\">st</a></span>\
             <span class=\"b\"><a href=\"u\">d</a></span>"
        );
        // Tokens within a token, and text between them.
        assert_eq!(
            linked("<i>a<b>b</b>::<b>c</b>d</i>", 1..5),
            "<i>a<b><a href=\"u\">b</a></b><a href=\"u\">::</a>\
             <b><a href=\"u\">c</a></b>d</i>"
        );
    }

    #[test]
    fn a_mark_over_part_of_a_token() {
        assert_eq!(
            linked("<span class=\"a\">std::Vec</span>", 5..8),
            "<span class=\"a\">std::<a href=\"u\">Vec</a></span>"
        );
    }

    #[test]
    fn marks_count_bytes_of_the_text() {
        // Vec<T>& gr\u{f6}\u{df}e: the name is bytes 8 to 15.
        let plain = "Vec<T>& gr\u{f6}\u{df}e";
        for html in [
            "Vec&lt;T&gt;&amp; gr&#246;&#xDF;e",
            "Vec&lt;T&gt;&amp; gr\u{f6}\u{df}e",
        ] {
            assert_eq!(text(html), plain);
            let name = html.split_once(' ').unwrap().1;
            assert_eq!(
                linked(html, 8..15),
                format!("Vec&lt;T&gt;&amp; <a href=\"u\">{name}</a>")
            );
            assert_eq!(
                linked(html, 3..6),
                format!("Vec<a href=\"u\">&lt;T&gt;</a>&amp; {name}")
            );
        }
        // An ampersand that starts no reference is text, and so is a `<`
        // that starts no tag.
        assert_eq!(text("a & b &x; 1 < 2"), "a & b &x; 1 < 2");
    }

    #[test]
    fn several_marks() {
        let one = |range, open: &str| Mark {
            range,
            open: open.into(),
            close: "</a>",
        };
        assert_eq!(
            mark("ab<b>c</b>d", &[one(0..1, "<a 1>"), one(1..3, "<a 2>")]),
            "<a 1>a</a><a 2>b</a><b><a 2>c</a></b>d"
        );
    }

    #[test]
    fn no_marks_change_nothing() {
        let html = "<pre class=\"a > b\"><!-- > --><b>x &amp; y &nope; <</b>\n</pre>\n";
        assert_eq!(mark(html, &[]), html);
        assert_eq!(text(html), "x & y &nope; <\n\n");
        // One past the end, or empty, is not written.
        assert_eq!(linked("<b>x</b>", 4..9), "<b>x</b>");
        assert_eq!(linked("<b>x</b>", 0..0), "<b>x</b>");
    }

    #[test]
    fn tokens_that_are_none() {
        for tokens in [
            serde_json::json!("x"),
            serde_json::json!([["a"]]),
            serde_json::json!([["a", "x"]]),
            serde_json::json!([[1, []]]),
            serde_json::json!([1]),
        ] {
            assert_eq!(super::html(&tokens, None), None, "{tokens}");
        }
        assert_eq!(
            super::html(&serde_json::json!([]), None).unwrap(),
            "<pre class=\"highlight\"><code></code></pre>"
        );
    }
}
