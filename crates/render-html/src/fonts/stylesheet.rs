//! The stylesheet of a font: its `@font-face` rules and the files they name.

use std::ops::Range;

use super::in_css;

/// What a stylesheet has, read from its `@font-face` rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stylesheet {
    /// The name that its rules give the font.
    pub family: String,
    /// The file to load early: of the upright, regular font with basic Latin
    /// letters, if it is a `woff2`.
    pub preload: Option<String>,
    /// Each `url(...)`, in order.
    urls: Vec<Url>,
}

/// A `url(...)` of a stylesheet.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Url {
    /// Where it is, with `url(` and `)`.
    at: Range<usize>,
    /// What it names.
    text: String,
}

/// What a `url(...)` names.
enum Target<'a> {
    /// A file, relative to the stylesheet, and what follows its name
    /// (`?#iefix`, `#name`).
    File(&'a str, &'a str),
    /// A URL that is none of the project's files.
    Elsewhere,
    /// The data itself, or a part of a document.
    Nothing,
}

impl Url {
    fn target(&self) -> Target<'_> {
        let text = self.text.as_str();
        let scheme = text.split_once(':').is_some_and(|(scheme, _)| {
            scheme.len() > 1
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        });
        if text.is_empty()
            || text.starts_with('#')
            || text
                .get(..5)
                .is_some_and(|start| start.eq_ignore_ascii_case("data:"))
        {
            Target::Nothing
        } else if scheme || text.starts_with('/') {
            Target::Elsewhere
        } else {
            let end = text.find(['?', '#']).unwrap_or(text.len());
            Target::File(&text[..end], &text[end..])
        }
    }
}

/// A `@font-face` rule, as far as it is read.
#[derive(Default)]
struct Face {
    family: Option<String>,
    italic: bool,
    regular: bool,
    latin: bool,
    woff2: Option<String>,
}

impl Stylesheet {
    /// Reads a stylesheet. Errors go after its path.
    pub fn read(css: &str) -> Result<Self, String> {
        let (mut faces, mut urls) = (Vec::new(), Vec::new());
        // The rules that are open: whether each is a `@font-face`.
        let mut open = Vec::new();
        // What was read since the last rule or declaration, without comments
        // and the contents of `url(...)`, and where its URLs are in `urls`.
        let (mut text, mut from) = (String::new(), 0);
        // The end of the text closes what is open.
        for token in tokens(css).into_iter().chain([Token::Other('}')]) {
            match token {
                Token::Comment => text.push(' '),
                Token::String(string) => text.push_str(string),
                Token::Url(url) => {
                    text.push_str("url()");
                    urls.push(url);
                }
                Token::Other('{') => {
                    let is_face = text.trim().eq_ignore_ascii_case("@font-face");
                    if is_face {
                        faces.push(Face {
                            regular: true,
                            latin: true,
                            ..Face::default()
                        });
                    }
                    open.push(is_face);
                    text.clear();
                    from = urls.len();
                }
                Token::Other(end @ (';' | '}')) => {
                    if text.trim().to_ascii_lowercase().starts_with("@import") {
                        return Err("has an `@import`, which is not read: write the \
                                    `@font-face` rules into the stylesheet itself"
                            .into());
                    }
                    if open.last() == Some(&true)
                        && let Some(face) = faces.last_mut()
                    {
                        face.declare(&text, &urls[from..]);
                    }
                    if end == '}' {
                        open.pop();
                    }
                    text.clear();
                    from = urls.len();
                }
                Token::Other(c) => text.push(c),
            }
        }

        if faces.is_empty() {
            return Err("has no `@font-face` rule".into());
        }
        let mut families: Vec<&str> = Vec::new();
        for family in faces.iter().filter_map(|face| face.family.as_deref()) {
            let same = |other: &&str| other.to_lowercase() == family.to_lowercase();
            if !families.iter().any(same) {
                families.push(family);
            }
        }
        let family = match families[..] {
            [] => return Err("has no `font-family` in its `@font-face` rules".into()),
            [family] => family.to_owned(),
            _ => {
                return Err(format!(
                    "has rules for more than one font ({}): write a stylesheet for each",
                    families.join(", ")
                ));
            }
        };
        // Of the rules that have a letter, browsers take the last.
        let preload = faces
            .iter()
            .rev()
            .find(|face| !face.italic && face.regular && face.latin)
            .and_then(|face| face.woff2.clone());
        Ok(Self {
            family,
            preload,
            urls,
        })
    }

    /// The files it names, relative to it, each once.
    pub fn files(&self) -> Vec<&str> {
        let mut files = Vec::new();
        for url in &self.urls {
            if let Target::File(file, _) = url.target()
                && !files.contains(&file)
            {
                files.push(file);
            }
        }
        files
    }

    /// Its URLs that are none of the project's files.
    pub fn elsewhere(&self) -> Vec<&str> {
        self.urls
            .iter()
            .filter(|url| matches!(url.target(), Target::Elsewhere))
            .map(|url| url.text.as_str())
            .collect()
    }

    /// The stylesheet `css`, which this was read from, with other names for
    /// its files. They need no escapes.
    pub fn with_files(&self, css: &str, name: impl Fn(&str) -> String) -> String {
        let (mut out, mut from) = (String::with_capacity(css.len()), 0);
        for url in &self.urls {
            if let Target::File(file, suffix) = url.target() {
                // A query is for caches, which the names take care of. Old
                // browsers need that of `eot` files.
                let suffix = if file.to_ascii_lowercase().ends_with(".eot") {
                    suffix
                } else {
                    suffix.find('#').map_or("", |at| &suffix[at..])
                };
                out.push_str(&css[from..url.at.start]);
                out.push_str(&format!(
                    "url(\"{}{suffix}\")",
                    name(file),
                    suffix = in_css(suffix)
                ));
                from = url.at.end;
            }
        }
        out.push_str(&css[from..]);
        out
    }
}

impl Face {
    /// Reads a declaration, `name: value`, whose URLs are `urls`.
    fn declare(&mut self, text: &str, urls: &[Url]) {
        let Some((name, value)) = text.split_once(':') else {
            return;
        };
        let value = value.trim();
        let lower = value.to_ascii_lowercase();
        match name.trim().to_ascii_lowercase().as_str() {
            "font-family" => {
                self.family = Some(if value.starts_with(['"', '\'']) {
                    unquoted(value)
                } else {
                    let words: Vec<&str> = value.split_whitespace().collect();
                    unquoted(&words.join(" "))
                });
            }
            "font-style" => self.italic = lower != "normal",
            "font-weight" => {
                let weight = |word: &str| match word {
                    "normal" => Some(400.0),
                    "bold" => Some(700.0),
                    _ => word.parse::<f32>().ok(),
                };
                let weights: Vec<f32> = lower.split_whitespace().filter_map(weight).collect();
                self.regular = match weights[..] {
                    [one] => one == 400.0,
                    [low, high] => low <= 400.0 && 400.0 <= high,
                    _ => true,
                };
            }
            "unicode-range" => self.latin = lower.split(',').any(|range| has_a(range.trim())),
            "src" => {
                self.woff2 = urls.iter().find_map(|url| match url.target() {
                    Target::File(file, _) if file.to_ascii_lowercase().ends_with(".woff2") => {
                        Some(file.to_owned())
                    }
                    _ => None,
                });
            }
            _ => {}
        }
    }
}

/// Whether a range of `unicode-range`, in lower case, has the letter `A`:
/// `u+41`, `u+0-ff` or `u+4?`.
fn has_a(range: &str) -> bool {
    let Some(range) = range.strip_prefix("u+") else {
        return false;
    };
    let (low, high) = match range.split_once('-') {
        Some((low, high)) => (low.to_owned(), high.to_owned()),
        None => (range.replace('?', "0"), range.replace('?', "f")),
    };
    let number = |text: &str| u32::from_str_radix(text, 16).ok();
    match (number(&low), number(&high)) {
        (Some(low), Some(high)) => low <= 0x41 && 0x41 <= high,
        _ => false,
    }
}

/// A piece of a stylesheet.
enum Token<'a> {
    Comment,
    /// A string, with its quotes.
    String(&'a str),
    Url(Url),
    Other(char),
}

/// The pieces of a stylesheet, in order.
fn tokens(css: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut at = 0;
    while let Some(c) = css[at..].chars().next() {
        let rest = &css[at..];
        let length = if let Some(comment) = rest.strip_prefix("/*") {
            tokens.push(Token::Comment);
            comment.find("*/").map_or(rest.len(), |end| end + 4)
        } else if matches!(c, '"' | '\'') {
            let length = string_length(rest, c);
            tokens.push(Token::String(&rest[..length]));
            length
        } else if rest
            .get(..4)
            .is_some_and(|start| start.eq_ignore_ascii_case("url("))
            && !css[..at].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_'))
        {
            let inner = &rest[4..];
            let blank = inner.len() - inner.trim_start().len();
            let inner = &inner[blank..];
            let end = match inner.chars().next() {
                Some(quote @ ('"' | '\'')) => string_length(inner, quote),
                _ => 0,
            };
            let end = end + inner[end..].find(')').unwrap_or(inner.len() - end);
            let length = (4 + blank + end + 1).min(rest.len());
            tokens.push(Token::Url(Url {
                at: at..at + length,
                text: unquoted(inner[..end].trim()),
            }));
            length
        } else {
            tokens.push(Token::Other(c));
            c.len_utf8()
        };
        at += length;
    }
    tokens
}

/// How long the string is that `text` starts with, with its quotes.
fn string_length(text: &str, quote: char) -> usize {
    let mut escaped = false;
    for (at, c) in text.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            _ if c == quote => return at + c.len_utf8(),
            _ => {}
        }
    }
    text.len()
}

/// What a string, or a text without quotes, says: escapes are resolved.
fn unquoted(text: &str) -> String {
    let inner = ['"', '\'']
        .iter()
        .find_map(|quote| text.strip_prefix(*quote)?.strip_suffix(*quote))
        .unwrap_or(text);
    let mut out = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let mut code = String::new();
        while code.len() < 6
            && let Some(digit) = chars.next_if(char::is_ascii_hexdigit)
        {
            code.push(digit);
        }
        if code.is_empty() {
            // An escaped line break is nothing.
            out.extend(chars.next().filter(|c| *c != '\n'));
        } else {
            chars.next_if(|c| c.is_whitespace());
            let c = u32::from_str_radix(&code, 16).ok().and_then(char::from_u32);
            out.push(c.unwrap_or(char::REPLACEMENT_CHARACTER));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// As Fontsource's packages are: a rule for each subset and style.
    #[test]
    fn fontsource_package() {
        let face = |subset: &str, style: &str, range: &str| {
            format!(
                "@font-face {{\n  font-family: 'Roboto Variable';\n  font-style: {style};\n  \
                 font-display: swap;\n  font-weight: 100 900;\n  src: \
                 url(./files/roboto-{subset}-wght-{style}.woff2) format('woff2-variations');\n  \
                 unicode-range: {range};\n}}\n"
            )
        };
        let css = [
            face("greek", "normal", "U+0370-0377,U+037A-037F"),
            face("latin", "italic", "U+0000-00FF,U+0131"),
            face("latin", "normal", "U+0000-00FF,U+0131"),
        ]
        .concat();

        let sheet = Stylesheet::read(&css).unwrap();

        assert_eq!(sheet.family, "Roboto Variable");
        assert_eq!(
            sheet.files(),
            [
                "./files/roboto-greek-wght-normal.woff2",
                "./files/roboto-latin-wght-italic.woff2",
                "./files/roboto-latin-wght-normal.woff2"
            ]
        );
        assert_eq!(
            sheet.preload.as_deref(),
            Some("./files/roboto-latin-wght-normal.woff2")
        );
        assert!(sheet.elsewhere().is_empty());
        let same = sheet.with_files(&css, str::to_owned);
        assert_eq!(same.replace('"', ""), css);
    }

    /// The forms in stylesheets that font shops and generators make.
    #[test]
    fn a_kit() {
        let css = r#"/* url(old.woff2) @font-face { font-family: Old } */
@FONT-FACE{font-family:"My \"Font\" \41";src:url('../My%20Font.eot');
  src:local("x; url(no.woff)"), URL( "../My%20Font.eot?#iefix" ) format("embedded-opentype"),
    url(font.woff2)format("woff2"),url(data:font/woff;base64,AA==) /* ) */, url('font.svg#f');
  font-weight:normal}
@font-face { font-family: 'My "Font" A'; font-weight: bold; src: url(https://x.org/b.woff2), url(//x.org/b.ttf) , url(/b.otf) }
.icon::before { content: "url(no.png) }"; background: url(back.png); my-url(no) }
"#;
        let sheet = Stylesheet::read(css).unwrap();

        assert_eq!(sheet.family, "My \"Font\" A");
        assert_eq!(
            sheet.files(),
            ["../My%20Font.eot", "font.woff2", "font.svg", "back.png"]
        );
        assert_eq!(sheet.preload.as_deref(), Some("font.woff2"));
        assert_eq!(
            sheet.elsewhere(),
            ["https://x.org/b.woff2", "//x.org/b.ttf", "/b.otf"]
        );
        let new = sheet.with_files(css, |file| format!("N{}", file.len()));
        for part in [
            "/* url(old.woff2) @font-face",
            r#"src:url("N16");"#,
            r#"url("N16?#iefix") format("embedded-opentype")"#,
            r#"url("N10")format("woff2"),url(data:font/woff;base64,AA==) /* ) */, url("N8#f");"#,
            r#"url(https://x.org/b.woff2), url(//x.org/b.ttf)"#,
            r#"content: "url(no.png) }"; background: url("N8"); my-url(no) }"#,
        ] {
            assert!(new.contains(part), "no {part} in {new}");
        }
    }

    #[test]
    fn preloads_the_regular_font() {
        let face = |declarations: &str, file: &str| {
            format!("@font-face {{ font-family: A; {declarations}; src: url({file}) }}")
        };
        for (css, expected) in [
            (
                face("font-weight: 700", "bold.woff2") + &face("font-weight: 400", "regular.woff2"),
                Some("regular.woff2"),
            ),
            (face("unicode-range: U+4?", "a.woff2"), Some("a.woff2")),
            (
                face("unicode-range: U+20-7E", "math.woff2")
                    + &face("unicode-range: U+0-FF", "latin.woff2")
                    + &face("unicode-range: U+2000", "extra.woff2"),
                Some("latin.woff2"),
            ),
            (face("unicode-range: U+5?, U+61", "a.woff2"), None),
            (face("font-style: oblique 5deg", "a.woff2"), None),
            (face("font-style: normal", "a.woff"), None),
        ] {
            let sheet = Stylesheet::read(&css).unwrap();
            assert_eq!(sheet.preload.as_deref(), expected, "{css}");
        }
    }

    /// As browsers compare them: without case, and without more than one
    /// space in a name that has no quotes.
    #[test]
    fn one_family_in_two_spellings() {
        let css = "@font-face{font-family:My  Font}@font-face{font-family:'my font'}";
        assert_eq!(Stylesheet::read(css).unwrap().family, "My Font");
    }

    /// The end of the text closes what is open.
    #[test]
    fn a_rule_without_its_end() {
        let css = "@font-face{src:url(a.woff2);font-family:A";
        let sheet = Stylesheet::read(css).unwrap();
        assert_eq!(sheet.family, "A");
        let css = "@font-face{font-family:A;src:url(a.woff2)";
        let sheet = Stylesheet::read(css).unwrap();
        assert_eq!(sheet.preload.as_deref(), Some("a.woff2"));
    }

    /// The hash in a file's name does what a query is for; with one, the
    /// preload would be another address. Old browsers need that of `eot`.
    #[test]
    fn what_follows_a_file() {
        for (url, expected) in [
            ("a.woff2?v=1", "url(\"N\")"),
            ("a.svg?v=1#x", "url(\"N#x\")"),
            ("a.eot?#iefix", "url(\"N?#iefix\")"),
            ("'a.svg#x\\22 y'", "url(\"N#x\\22 y\")"),
        ] {
            let css = format!("@font-face{{font-family:A;src:url({url})}}");
            let sheet = Stylesheet::read(&css).unwrap();
            let new = sheet.with_files(&css, |_| "N".into());
            assert!(new.contains(expected), "{new}");
        }
    }

    #[test]
    fn errors() {
        for (css, part) in [
            ("", "no `@font-face`"),
            ("body { font-family: A }", "no `@font-face`"),
            ("@font-face { src: url(a.woff2) }", "no `font-family`"),
            (
                "@font-face { font-family: A } @font-face { font-family: 'B C' }",
                "(A, B C)",
            ),
            (
                "@import url(more.css); @font-face { font-family: A }",
                "`@import`",
            ),
        ] {
            let error = Stylesheet::read(css).unwrap_err();
            assert!(error.contains(part), "{css}: {error}");
        }
    }

    /// Nothing that is cut off, or that is no CSS, is a panic.
    #[test]
    fn broken_stylesheets() {
        let css = "@font-face { font-family: 'é\\'; src: url( \"a\\62 .woff2\" ) /* ü */; }";
        for end in (0..=css.len()).filter(|end| css.is_char_boundary(*end)) {
            if let Ok(sheet) = Stylesheet::read(&css[..end]) {
                sheet.with_files(&css[..end], str::to_owned);
            }
        }
    }
}
