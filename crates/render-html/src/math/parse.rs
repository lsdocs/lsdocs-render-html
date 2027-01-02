//! Tokens as the pieces of a formula.

use lsdocs_plugin_sdk::html::escape;

use super::lex::{Macro, Macros, Token, Tokens, missing, tokens};
use super::symbols::{self, Font, Kind};
use super::write::{Class, Item, Place, Shape, first_class, group, row, space};

/// How deep a formula may nest.
const DEPTH: usize = 64;

/// The size of a part of a formula, as in TeX.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    /// On lines of its own: limits go below and above.
    Display,
    Text,
    /// Smaller: a script.
    Script,
}

/// The elements of a formula, as one, and its number as HTML.
pub fn formula(
    tex: &str,
    display: bool,
    macros: &Macros,
) -> Result<(String, Option<String>), String> {
    let mut parser = Parser {
        tokens: Tokens::new(tex, display, macros),
        style: if display { Style::Display } else { Style::Text },
        font: Font::Default,
        depth: 0,
        tags: Vec::new(),
        bracket: false,
        color: None,
    };
    let table = parser.rows(None, true)?;
    let one = table.rows.len() == 1 && table.rows[0].cells.len() == 1;
    let mut rows = table.rows;
    // The one number of several rows is the formula's.
    let mut tags = rows.iter_mut().filter(|row| row.tag.is_some());
    let tag = match (tags.next(), tags.next()) {
        (Some(row), None) => row.tag.take(),
        _ => None,
    };
    if tag.is_some() && !display {
        return Err("`\\tag` in a formula within a line".into());
    }
    let content = match (one, rows.pop()) {
        (true, Some(Row { mut cells, .. })) => cells.pop().unwrap_or_default().items,
        (_, last) => {
            rows.extend(last);
            let columns = rows.iter().any(|row| row.cells.len() > 1);
            let look = Look::aligned(if columns {
                Columns::Pairs
            } else {
                Columns::All('c')
            });
            let table = Table {
                rows,
                line_below: table.line_below,
            };
            vec![Item::new(Class::Ord, table.write(&look))]
        }
    };
    Ok((group(&content, Place::default()), tag))
}

/// A table while it is read.
#[derive(Debug, Default)]
struct Table {
    rows: Vec<Row>,
    /// Lines (`\hline`) below the last row.
    line_below: bool,
}

#[derive(Debug, Default)]
struct Row {
    cells: Vec<Cell>,
    /// A line above it.
    line: bool,
    /// Further space below it, in em.
    gap: f32,
    tag: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct Cell {
    items: Vec<Item>,
    /// How many columns it has (`\hdotsfor`).
    span: usize,
}

/// The sides of columns.
#[derive(Debug, Clone, PartialEq)]
enum Columns {
    /// All the same: `l`, `c` or `r`.
    All(char),
    /// Right and left in turn.
    Pairs,
    /// Each its own, and the lines between: before the first, and so on.
    Each(Vec<char>, Vec<bool>),
    /// The first at the left, the last at the right.
    Spread,
}

/// How a table looks.
#[derive(Debug, Clone)]
struct Look {
    columns: Columns,
    /// The space between two columns; in pairs, between the pairs.
    column: f32,
    /// The space between two rows.
    row: f32,
    display: bool,
    small: bool,
}

impl Look {
    fn aligned(columns: Columns) -> Self {
        Self {
            columns,
            column: 2.0,
            row: 0.5,
            display: true,
            small: false,
        }
    }

    fn matrix(columns: Columns) -> Self {
        Self {
            columns,
            column: 1.0,
            row: 0.2,
            display: false,
            small: false,
        }
    }
}

/// As high as a line, and nothing to see.
const STRUT: &str = "<mspace width=\"0\" height=\"0.7em\" depth=\"0.3em\"/>";

/// The attributes of a bracket that grows with what is next to it, and
/// stays centered in Firefox too.
const GROWS: &str = " fence=\"true\" stretchy=\"true\" symmetric=\"true\"";

/// A length for CSS, in em.
fn em(length: f32) -> String {
    let text = format!("{length:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    match text {
        "0" | "-0" => "0".into(),
        text => format!("{text}em"),
    }
}

impl Table {
    fn write(&self, look: &Look) -> String {
        let pairs = look.columns == Columns::Pairs;
        let count = self.rows.iter().map(|row| row.cells.len()).max();
        let count = count.unwrap_or(0);
        let small = Place {
            small: look.small,
            ..Place::default()
        };
        let mut out = String::from(if look.display {
            "<mtable displaystyle=\"true\" style=\"line-height:1\">"
        } else {
            "<mtable style=\"line-height:1\">"
        });
        for (y, row) in self.rows.iter().enumerate() {
            let last = y + 1 == self.rows.len();
            out.push_str("<mtr>");
            let mut x = 0;
            for cell in &row.cells {
                let end = x + cell.span.max(1);
                let side = match &look.columns {
                    _ if cell.span > 1 => 'c',
                    Columns::All(side) => *side,
                    Columns::Pairs if x % 2 == 0 => 'r',
                    Columns::Pairs => 'l',
                    Columns::Each(sides, _) => sides.get(x).copied().unwrap_or('c'),
                    Columns::Spread if y == 0 => 'l',
                    Columns::Spread if last => 'r',
                    Columns::Spread => 'c',
                };
                let line = |at: usize| match &look.columns {
                    Columns::Each(_, lines) => lines.get(at).copied().unwrap_or(false),
                    _ => false,
                };
                // Half of the space between two columns is in each.
                let before = match x {
                    0 if !line(0) => 0.0,
                    _ if pairs && x % 2 == 1 => 0.0,
                    _ => look.column / 2.0,
                };
                let after = match end {
                    _ if end >= count && !line(end) => 0.0,
                    _ if pairs && end % 2 == 1 => 0.0,
                    _ => look.column / 2.0,
                };
                let above = if y == 0 && !row.line {
                    0.0
                } else {
                    look.row / 2.0
                };
                let below = if last && !self.line_below {
                    0.0
                } else {
                    look.row / 2.0
                };
                let mut style = match side {
                    'l' => String::from("text-align:left;"),
                    // Chrome only moves formulas for the second.
                    'r' => String::from("text-align:right;text-align:-webkit-right;"),
                    _ => String::new(),
                };
                style.push_str(&format!(
                    "padding:{} {} {} {}",
                    em(above),
                    em(after),
                    em(below + row.gap),
                    em(before)
                ));
                for (is, name) in [
                    (x == 0 && line(0), "left"),
                    (line(end), "right"),
                    (row.line, "top"),
                    (last && self.line_below, "bottom"),
                ] {
                    if is {
                        style.push_str(&format!(";border-{name}:.05em solid"));
                    }
                }
                let span = match cell.span {
                    0 | 1 => String::new(),
                    span => format!(" columnspan=\"{span}\""),
                };
                let place = Place {
                    // `a &= b`, `a & - b`: there is something before it.
                    after: (pairs && x % 2 == 1).then_some(Class::Ord),
                    lead: true,
                    ..small
                };
                let (mut content, _) = self::row(&cell.items, place);
                if x == 0 {
                    // Lines are 1em apart in every browser, however low.
                    content.insert_str(0, STRUT);
                }
                out.push_str(&format!("<mtd{span} style=\"{style}\">{content}</mtd>"));
                x = end;
            }
            let below = last && self.line_below;
            if x < count && (row.tag.is_some() || row.line || below) {
                let span = match count - x {
                    1 => String::new(),
                    span => format!(" columnspan=\"{span}\""),
                };
                let mut lines = Vec::new();
                for (is, name) in [(row.line, "top"), (below, "bottom")] {
                    if is {
                        lines.push(format!("border-{name}:.05em solid"));
                    }
                }
                let style = if lines.is_empty() {
                    String::new()
                } else {
                    format!(" style=\"{}\"", lines.join(";"))
                };
                out.push_str(&format!("<mtd{span}{style}></mtd>"));
            }
            if let Some(tag) = &row.tag {
                out.push_str(&format!(
                    "<mtd style=\"text-align:right;text-align:-webkit-right;padding:0 0 0 2em\"><mtext>{tag}</mtext></mtd>"
                ));
            }
            out.push_str("</mtr>");
        }
        out.push_str("</mtable>");
        if look.small {
            format!("<mstyle scriptlevel=\"1\">{out}</mstyle>")
        } else {
            out
        }
    }
}

/// A part of a text.
enum Piece {
    Text(String),
    /// An element.
    Math(String),
}

struct Parser {
    tokens: Tokens,
    style: Style,
    font: Font,
    depth: usize,
    /// The numbers that were read and belong to no row yet.
    tags: Vec<String>,
    /// Whether a `]` ends the list.
    bracket: bool,
    /// What `\color` set for the rest of the group.
    color: Option<String>,
}

type Parsed<T> = Result<T, String>;

impl Parser {
    /// Runs `read` one level deeper.
    fn deeper<T>(&mut self, read: impl FnOnce(&mut Self) -> Parsed<T>) -> Parsed<T> {
        if self.depth >= DEPTH {
            return Err(format!("it nests more than {DEPTH} levels"));
        }
        self.depth += 1;
        let read = read(self);
        self.depth -= 1;
        read
    }

    /// Runs `read` in another style.
    fn styled<T>(&mut self, style: Style, read: impl FnOnce(&mut Self) -> Parsed<T>) -> Parsed<T> {
        let before = std::mem::replace(&mut self.style, style);
        let read = read(self);
        self.style = before;
        read
    }

    /// Runs `read` with another alphabet.
    fn lettered<T>(&mut self, font: Font, read: impl FnOnce(&mut Self) -> Parsed<T>) -> Parsed<T> {
        let before = std::mem::replace(&mut self.font, font);
        let read = read(self);
        self.font = before;
        read
    }

    fn place(&self) -> Place {
        Place {
            small: self.style == Style::Script,
            ..Place::default()
        }
    }

    fn group(&self, items: &[Item]) -> String {
        group(items, self.place())
    }

    /// The next token that is no space, which stays.
    fn peek(&mut self) -> Parsed<Option<Token>> {
        while self.tokens.peek()? == Some(&Token::Space) {
            self.tokens.raw();
        }
        Ok(self.tokens.peek()?.cloned())
    }

    /// Takes the next token if it is the command `name`.
    fn command(&mut self, name: &str) -> Parsed<bool> {
        let is = matches!(self.peek()?, Some(Token::Command(next)) if next == name);
        if is {
            self.tokens.raw();
        }
        Ok(is)
    }

    /// Whether a list ends before `token`.
    fn ends(&self, token: &Token) -> bool {
        match token {
            Token::Char('}' | '&' | '$') | Token::Blank => true,
            Token::Char(']') => self.bracket,
            Token::Command(name) => matches!(
                name.as_str(),
                "\\" | "cr" | "right" | "middle" | "end" | ")" | "]"
            ),
            _ => false,
        }
    }

    /// The pieces up to what ends the list, which stays. Changes of style
    /// and alphabet end with it.
    fn items(&mut self, after: Option<Class>) -> Parsed<Vec<Item>> {
        let (style, font, color) = (self.style, self.font, self.color.take());
        let items = self.deeper(|parser| parser.list(after));
        (self.style, self.font, self.color) = (style, font, color);
        items
    }

    /// The pieces of a group, which may be a fraction with `\over`.
    fn list(&mut self, after: Option<Class>) -> Parsed<Vec<Item>> {
        let style = self.style;
        let above = self.run(after)?;
        let Some((line, fence)) = self.infix()? else {
            return Ok(above);
        };
        // An alphabet and a color go on below the line, a style does not.
        self.style = style;
        let above = self.group(&above);
        let color = self.color.clone();
        let below = self.deeper(|parser| parser.run(None))?;
        if self.infix()?.is_some() {
            return Err("two of `\\over` and the like in one group".into());
        }
        self.style = style;
        let mut below = self.group(&below);
        if let Some(color) = color {
            below = format!("<mrow style=\"color:{color}\">{below}</mrow>");
        }
        let line = if line { "" } else { " linethickness=\"0\"" };
        Ok(vec![fraction(&above, &below, line, fence)])
    }

    /// The pieces up to what ends the list, or to an `\over`.
    fn run(&mut self, after: Option<Class>) -> Parsed<Vec<Item>> {
        let mut items: Vec<Item> = Vec::new();
        // The class of the last piece that is no space.
        let mut before = after;
        while let Some(token) = self.peek()? {
            if self.ends(&token) || infix_of(&token).is_some() {
                break;
            }
            self.tokens.raw();
            if let Token::Command(name) = &token
                && let Some(rest) = self.switch(name, before)?
            {
                items.extend(rest);
                break;
            }
            if let Some(item) = self.item(token)? {
                let item = self.scripts(item)?;
                if !matches!(item.shape, Shape::Space(_)) {
                    before = Some(item.class);
                }
                items.push(item);
            }
        }
        Ok(items)
    }

    /// Commands for all that follows in the group: what follows, as one.
    fn switch(&mut self, name: &str, after: Option<Class>) -> Parsed<Option<Vec<Item>>> {
        let font = match name {
            "rm" => Font::Normal,
            "it" | "mit" => Font::Italic,
            "bf" => Font::Bold,
            "cal" => Font::Script,
            "sf" => Font::Sans,
            "tt" => Font::Mono,
            _ => Font::Default,
        };
        if font != Font::Default {
            self.font = font;
            return self.deeper(|parser| parser.run(after)).map(Some);
        }
        let style = match name {
            "displaystyle" => Some((Style::Display, "true", 0)),
            "textstyle" => Some((Style::Text, "false", 0)),
            "scriptstyle" => Some((Style::Script, "false", 1)),
            "scriptscriptstyle" => Some((Style::Script, "false", 2)),
            _ => None,
        };
        let (start, end) = if let Some((style, display, level)) = style {
            if self.style == style && style != Style::Script {
                return self.deeper(|parser| parser.run(after)).map(Some);
            }
            self.style = style;
            let start = format!("<mstyle displaystyle=\"{display}\" scriptlevel=\"{level}\">");
            (start, "</mstyle>")
        } else if name == "color" {
            let color = self.color(name)?;
            self.color = Some(color.clone());
            (format!("<mrow style=\"color:{color}\">"), "</mrow>")
        } else if let Some(size) = text_size(name) {
            (format!("<mrow style=\"font-size:{size}\">"), "</mrow>")
        } else {
            return Ok(None);
        };
        let items = self.deeper(|parser| parser.run(after))?;
        let place = Place {
            after,
            ..self.place()
        };
        let class = first_class(&items, place);
        let (content, _) = row(&items, place);
        Ok(Some(vec![Item::new(
            class,
            format!("{start}{content}{end}"),
        )]))
    }

    /// Takes an `\over` or the like, which has what is before it above.
    fn infix(&mut self) -> Parsed<Option<Infix>> {
        let found = self.peek()?.as_ref().and_then(infix_of);
        if found.is_some() {
            self.tokens.raw();
        }
        Ok(found)
    }

    /// The scripts after `item`, and it with them.
    fn scripts(&mut self, item: Item) -> Parsed<Item> {
        if matches!(item.shape, Shape::Space(_)) {
            return Ok(item);
        }
        let (mut below, mut above): (Option<String>, Option<String>) = (None, None);
        let mut primes = 0usize;
        let mut limits = item.limits;
        // `\limits` where the style would not put them there.
        let mut forced = item.always;
        loop {
            match self.peek()? {
                Some(Token::Char('_')) => {
                    self.tokens.raw();
                    if below.is_some() {
                        return Err("two `_` after one another: put the first in braces".into());
                    }
                    below = Some(self.script("_")?);
                }
                Some(Token::Char('^')) => {
                    self.tokens.raw();
                    if above.is_some() {
                        return Err("two `^` after one another: put the first in braces".into());
                    }
                    above = Some(self.script("^")?);
                }
                Some(Token::Char('\'' | '\u{2019}')) if above.is_none() => {
                    self.tokens.raw();
                    primes += 1;
                }
                Some(Token::Char('\'' | '\u{2019}')) => {
                    return Err("a prime after `^`: put it before, or in the braces".into());
                }
                Some(Token::Command(name)) if name == "limits" => {
                    self.tokens.raw();
                    (limits, forced) = (true, true);
                }
                Some(Token::Command(name)) if name == "nolimits" => {
                    self.tokens.raw();
                    limits = false;
                }
                Some(Token::Command(name)) if name == "displaylimits" => {
                    self.tokens.raw();
                }
                _ => break,
            }
        }
        if primes > 0 {
            let marks = match primes {
                1 => "\u{2032}".to_owned(),
                2 => "\u{2033}".to_owned(),
                3 => "\u{2034}".to_owned(),
                n => "\u{2032}".repeat(n),
            };
            // As large as what they are for, and lower: in fonts they are
            // already where a script is.
            let level = if above.is_some() { "-1" } else { "+0" };
            let marks = format!(
                "<mpadded scriptlevel=\"{level}\" voffset=\"-0.3em\" height=\"0.8em\">\
                 <mo lspace=\"0\" rspace=\"0\">{marks}</mo></mpadded>"
            );
            above = Some(match above {
                Some(above) => format!("<mrow>{marks}{above}</mrow>"),
                None => marks,
            });
        }
        if below.is_none() && above.is_none() {
            return Ok(item);
        }
        let around = limits && (forced || self.style == Style::Display);
        let mut base = item.element();
        if forced && self.style != Style::Display {
            base = fixed(base);
        }
        let name = match (around, below.is_some(), above.is_some()) {
            (true, true, true) => "munderover",
            (true, true, false) => "munder",
            (true, false, _) => "mover",
            (false, true, true) => "msubsup",
            (false, true, false) => "msub",
            (false, false, _) => "msup",
        };
        let scripts = [below, above].into_iter().flatten().collect::<String>();
        Ok(Item::new(
            item.class,
            format!("<{name}>{base}{scripts}</{name}>"),
        ))
    }

    /// What `_` or `^` is for, as one element.
    fn script(&mut self, sign: &str) -> Parsed<String> {
        let lacks = |_| format!("`{sign}` lacks what it is for");
        let empty = match self.peek()? {
            None => true,
            Some(token) => self.ends(&token) || matches!(token, Token::Char('_' | '^')),
        };
        if empty {
            return Err(lacks(()));
        }
        self.styled(Style::Script, |parser| {
            let items = parser.argument_items(sign)?;
            Ok(parser.group(&items))
        })
    }

    /// An argument of `\name`, as pieces.
    fn argument_items(&mut self, name: &str) -> Parsed<Vec<Item>> {
        self.tokens.macro_in_braces();
        let Some(token) = self.peek()? else {
            return Err(missing(name));
        };
        if self.ends(&token) {
            return Err(missing(name));
        }
        self.tokens.raw();
        if token == Token::Char('{') {
            return self.braces();
        }
        // One digit, not the number that it starts.
        if let Token::Char(c @ '0'..='9') = token {
            return Ok(vec![self.number(c.to_string())]);
        }
        if let Token::Char(c) = token
            && c.is_ascii_alphabetic()
        {
            return Ok(vec![self.word(c.to_string())]);
        }
        let item = self.deeper(|parser| parser.item(token))?;
        Ok(item.into_iter().collect())
    }

    /// An argument of `\name`, as one element.
    fn argument(&mut self, name: &str) -> Parsed<String> {
        let items = self.argument_items(name)?;
        Ok(self.group(&items))
    }

    /// An argument of `\name` as it is written.
    fn raw(&mut self, name: &str) -> Parsed<String> {
        let tokens = self.tokens.argument(name)?;
        let text = tokens.iter().map(Token::text).collect::<String>();
        Ok(text.trim().to_owned())
    }

    /// The pieces of a group after its `{`, and its `}`.
    fn braces(&mut self) -> Parsed<Vec<Item>> {
        let bracket = std::mem::replace(&mut self.bracket, false);
        let items = self.items(None);
        self.bracket = bracket;
        let items = items?;
        match self.tokens.next()? {
            Some(Token::Char('}')) => Ok(items),
            Some(token) => Err(format!("{} before the `}}`", self.stray(&token))),
            None => Err("a `{` without its `}`".into()),
        }
    }

    /// What is wrong about a token that ends a list where none ends.
    fn stray(&self, token: &Token) -> String {
        match token {
            Token::Char('}') => "a `}` without its `{`".into(),
            Token::Blank => "a blank line".into(),
            Token::Char('&') => "`&` outside of a table".into(),
            Token::Char('$') => "`$` inside of a formula".into(),
            Token::Command(name) if name == "right" => "`\\right` without its `\\left`".into(),
            Token::Command(name) if name == "middle" => "`\\middle` without its `\\left`".into(),
            Token::Command(name) if name == "end" => "`\\end` without its `\\begin`".into(),
            token => format!("`{}`", token.text()),
        }
    }

    /// The piece that `token` starts. `None`: it has no look.
    fn item(&mut self, token: Token) -> Parsed<Option<Item>> {
        Ok(Some(match token {
            Token::Space | Token::Blank => return Ok(None),
            Token::Argument(n) => return Err(format!("`#{n}` outside of a macro")),
            Token::Command(name) => return self.named(&name),
            Token::Char(c) => match c {
                '{' => {
                    let items = self.braces()?;
                    Item::new(Class::Ord, self.group(&items))
                }
                // A script of nothing.
                '_' | '^' | '\'' => {
                    self.tokens.back(Token::Char(c));
                    Item::new(Class::Ord, "<mrow></mrow>".into())
                }
                '0'..='9' => {
                    let mut number = c.to_string();
                    while let Some(Token::Char(next)) = self.tokens.peek()?.cloned() {
                        if !next.is_ascii_digit() && next != '.' {
                            break;
                        }
                        self.tokens.raw();
                        if next == '.'
                            && !matches!(self.tokens.peek()?, Some(Token::Char('0'..='9')))
                        {
                            self.tokens.back(Token::Char('.'));
                            break;
                        }
                        number.push(next);
                    }
                    self.number(number)
                }
                c if c.is_ascii_alphabetic() => {
                    let mut word = c.to_string();
                    if self.font != Font::Default {
                        self.more_letters(&mut word, false)?;
                    }
                    self.word(word)
                }
                '~' => Item::space(space("0.3333em")),
                '+' => Item::sign(Class::Bin, "+"),
                '-' | '\u{2212}' => Item::sign(Class::Bin, "\u{2212}"),
                '\u{b7}' => Item::sign(Class::Bin, "\u{22c5}"),
                '*' => Item::sign(Class::Bin, "\u{2217}"),
                '=' | '<' | '>' | ':' => Item::sign(Class::Rel, c),
                '(' | '[' => Item::sign(Class::Open, c),
                ')' | ']' | '!' | '?' => Item::sign(Class::Close, c),
                ',' | ';' => Item::sign(Class::Punct, c),
                '/' | '|' => Item::sign(Class::Ord, c),
                '.' | '"' | '@' | '`' => {
                    Item::new(Class::Ord, format!("<mi>{}</mi>", escape(&c.to_string())))
                }
                '#' => return Err("`#` outside of a macro: write `\\#`".into()),
                c if c.is_control() => return Err("a control character".into()),
                c => match symbols::of_char(c) {
                    Some(kind) => self.symbol(kind, c),
                    None if c.is_alphabetic() => self.word(c.to_string()),
                    None => Item::new(Class::Ord, format!("<mi>{}</mi>", escape(&c.to_string()))),
                },
            },
        }))
    }

    /// Adds the letters that follow to a word.
    fn more_letters(&mut self, word: &mut String, hyphens: bool) -> Parsed<()> {
        loop {
            match self.tokens.peek()? {
                Some(Token::Char(c)) if c.is_alphabetic() || (hyphens && *c == '-') => {
                    word.push(*c);
                }
                Some(Token::Command(name)) if name == "_" => word.push('_'),
                _ => return Ok(()),
            }
            self.tokens.raw();
        }
    }

    /// Letters in the alphabet of this place.
    fn word(&self, word: String) -> Item {
        let mapped: String = word.chars().map(|c| self.font.map(c)).collect();
        let mut chars = mapped.chars();
        let alone = match (chars.next(), chars.next()) {
            (Some(c), None) => Some(c),
            _ => None,
        };
        // A browser slants a letter that is alone, and these are not: what
        // is upright, Greek capitals, and a letter that is in its alphabet.
        let upright = alone.is_some_and(|c| {
            self.font == Font::Normal
                || self.font != Font::Default && mapped == word
                || matches!(c, '\u{391}'..='\u{3a9}' | '\u{2207}')
        });
        let attribute = if upright {
            " mathvariant=\"normal\""
        } else {
            ""
        };
        Item::new(
            Class::Ord,
            format!("<mi{attribute}>{}</mi>", escape(&mapped)),
        )
    }

    fn number(&self, number: String) -> Item {
        let mapped: String = number.chars().map(|c| self.font.map(c)).collect();
        Item::new(Class::Ord, format!("<mn>{mapped}</mn>"))
    }

    fn symbol(&self, kind: Kind, c: char) -> Item {
        match kind {
            Kind::Letter => self.word(c.into()),
            Kind::Ord => Item::new(Class::Ord, format!("<mi>{}</mi>", escape(&c.to_string()))),
            Kind::Sign(class) => Item::sign(class, c),
            Kind::Big { limits } => Item {
                limits,
                ..Item::new(
                    Class::Op,
                    format!("<mo largeop=\"true\" lspace=\"0\" rspace=\"0\">{c}</mo>"),
                )
            },
        }
    }

    /// The piece of the command `name`.
    fn named(&mut self, name: &str) -> Parsed<Option<Item>> {
        if let Some((kind, c)) = symbols::find(name) {
            return Ok(Some(self.symbol(kind, c)));
        }
        if let Some((shown, limits)) = symbols::function(name) {
            return Ok(Some(Item {
                limits,
                ..Item::new(Class::Op, format!("<mi>{shown}</mi>"))
            }));
        }
        if let Some(width) = known_space(name) {
            return Ok(Some(space_of(width)));
        }
        if let Some(font) = alphabet(name) {
            let items = self.lettered(font, |parser| parser.argument_items(name))?;
            return Ok(Some(Item::new(Class::Ord, self.group(&items))));
        }
        if let Some(font) = text_font(name) {
            let pieces = self.text(name, font)?;
            return Ok(Some(Item::new(Class::Ord, text_element(pieces))));
        }
        if let Some((mark, wide, below)) = accent(name) {
            let limits = matches!(
                name,
                "overbrace" | "underbrace" | "overbracket" | "underbracket"
            );
            let base = self.argument(name)?;
            let mark = format!("<mo stretchy=\"{wide}\" lspace=\"0\" rspace=\"0\">{mark}</mo>");
            let element = if below {
                format!("<munder accentunder=\"true\">{base}{mark}</munder>")
            } else {
                format!("<mover accent=\"true\">{base}{mark}</mover>")
            };
            return Ok(Some(Item {
                limits,
                always: limits,
                ..Item::new(if limits { Class::Op } else { Class::Ord }, element)
            }));
        }
        if let Some(arrow) = long_arrow(name) {
            return self.long_arrow(name, arrow).map(Some);
        }
        if let Some((size, class)) = big(name) {
            let delimiter = self.delimiter(name)?;
            let attributes = format!(
                " stretchy=\"true\" symmetric=\"true\" minsize=\"{size}em\" maxsize=\"{size}em\""
            );
            return Ok(Some(match delimiter {
                Some(c) => Item::sign_with(class, c, attributes),
                None => Item::new(class, "<mrow></mrow>".into()),
            }));
        }
        let class = match name {
            "mathord" => Some(Class::Ord),
            "mathop" => Some(Class::Op),
            "mathbin" => Some(Class::Bin),
            "mathrel" => Some(Class::Rel),
            "mathopen" => Some(Class::Open),
            "mathclose" => Some(Class::Close),
            "mathpunct" => Some(Class::Punct),
            "mathinner" => Some(Class::Inner),
            _ => None,
        };
        if let Some(class) = class {
            return Ok(Some(Item {
                limits: class == Class::Op,
                ..Item::new(class, self.argument(name)?)
            }));
        }
        let ord = |element: String| Ok(Some(Item::new(Class::Ord, element)));
        match name {
            "frac" | "dfrac" | "tfrac" | "cfrac" | "binom" | "dbinom" | "tbinom" => {
                if name == "cfrac" {
                    self.tokens.optional()?;
                }
                let own = match name.as_bytes()[0] {
                    b'd' | b'c' => Some(Style::Display),
                    b't' => Some(Style::Text),
                    _ => None,
                };
                let binom = name.ends_with("binom");
                let (line, fence) = if binom {
                    (" linethickness=\"0\"", Some(("(", ")")))
                } else {
                    ("", None)
                };
                self.fraction(name, own, line, fence).map(Some)
            }
            "genfrac" => {
                let left = self.raw(name)?;
                let right = self.raw(name)?;
                let line = match self.raw(name)?.as_str() {
                    "" => String::new(),
                    width => format!(" linethickness=\"{}\"", em(length(width)?)),
                };
                let own = match self.raw(name)?.as_str() {
                    "" => None,
                    "0" => Some(Style::Display),
                    "1" => Some(Style::Text),
                    "2" | "3" => Some(Style::Script),
                    other => return Err(format!("`\\genfrac` has no style `{other}`")),
                };
                let fence = |text: &str| match text {
                    "" | "." => Ok(String::new()),
                    text => match tokens(text, false).as_slice() {
                        [token] => delimiter(token).map(|c| c.unwrap_or_default()),
                        _ => Err(format!("`{text}` is no delimiter")),
                    },
                };
                let (left, right) = (fence(&left)?, fence(&right)?);
                let fence = (!left.is_empty() || !right.is_empty())
                    .then_some((left.as_str(), right.as_str()));
                self.fraction(name, own, &line, fence).map(Some)
            }
            "sqrt" => {
                let index = if self.tokens.at('[') {
                    self.tokens.raw();
                    let bracket = std::mem::replace(&mut self.bracket, true);
                    let items = self.styled(Style::Script, |parser| parser.items(None));
                    self.bracket = bracket;
                    let items = items?;
                    if self.tokens.next()? != Some(Token::Char(']')) {
                        return Err("the index of `\\sqrt` has no `]`".into());
                    }
                    Some(group(
                        &items,
                        Place {
                            small: true,
                            ..Place::default()
                        },
                    ))
                } else {
                    None
                };
                let of = self.argument(name)?;
                ord(match index {
                    Some(index) => format!("<mroot>{of}{index}</mroot>"),
                    None => format!("<msqrt>{of}</msqrt>"),
                })
            }
            "left" => self.fenced().map(Some),
            "begin" => self.environment().map(Some),
            "operatorname" => {
                let limits = self.tokens.raw_if('*');
                let content = self.lettered(Font::Normal, |parser| parser.operator(name))?;
                Ok(Some(Item {
                    limits,
                    ..Item::new(Class::Op, content)
                }))
            }
            "not" => self.not().map(Some),
            "overset" | "stackrel" | "underset" => {
                let script = self.styled(Style::Script, |parser| parser.argument(name))?;
                let items = self.argument_items(name)?;
                let class = match items.as_slice() {
                    _ if name == "stackrel" => Class::Rel,
                    [item] => item.class,
                    _ => Class::Ord,
                };
                let base = fixed(self.group(&items));
                let element = if name == "underset" {
                    "munder"
                } else {
                    "mover"
                };
                Ok(Some(Item::new(
                    class,
                    format!("<{element}>{base}{script}</{element}>"),
                )))
            }
            "substack" => {
                self.tokens.macro_in_braces();
                if !self.tokens.at('{') {
                    return Err(missing(name));
                }
                self.tokens.raw();
                let tags = std::mem::take(&mut self.tags);
                let bracket = std::mem::replace(&mut self.bracket, false);
                let table = self.rows(Some("}"), false);
                (self.tags, self.bracket) = (tags, bracket);
                let table = table?;
                let look = Look {
                    row: 0.0,
                    ..Look::matrix(Columns::All('c'))
                };
                ord(table.write(&look))
            }
            "pmod" | "mod" | "pod" | "bmod" => self.modulo(name).map(Some),
            "textcolor" => {
                let color = self.color(name)?;
                let of = self.argument(name)?;
                ord(format!("<mrow style=\"color:{color}\">{of}</mrow>"))
            }
            "boxed" | "fbox" => {
                let of = if name == "boxed" {
                    self.styled(Style::Display, |parser| parser.argument(name))?
                } else {
                    text_element(self.text(name, Font::Default)?)
                };
                // Within a line, limits stay below and above in a box.
                let display = match self.style {
                    Style::Display => "",
                    _ if name == "fbox" => "",
                    _ => " displaystyle=\"true\"",
                };
                ord(format!(
                    "<mrow{display} style=\"border:.05em solid;padding:.3em\">{of}</mrow>"
                ))
            }
            "cancel" | "bcancel" | "xcancel" => {
                let of = self.argument(name)?;
                let line = |to: &str| {
                    format!(
                        "linear-gradient(to {to},transparent calc(50% - .04em),currentcolor \
                         calc(50% - .04em) calc(50% + .04em),transparent calc(50% + .04em))"
                    )
                };
                let lines = match name {
                    "cancel" => line("bottom right"),
                    "bcancel" => line("top right"),
                    _ => format!("{},{}", line("bottom right"), line("top right")),
                };
                ord(format!("<mrow style=\"background:{lines}\">{of}</mrow>"))
            }
            "phantom" => {
                let of = self.argument(name)?;
                ord(format!("<mphantom>{of}</mphantom>"))
            }
            "hphantom" => {
                let of = self.argument(name)?;
                ord(format!(
                    "<mpadded height=\"0\" depth=\"0\"><mphantom>{of}</mphantom></mpadded>"
                ))
            }
            "vphantom" => {
                let of = self.argument(name)?;
                ord(format!(
                    "<mpadded width=\"0\"><mphantom>{of}</mphantom></mpadded>"
                ))
            }
            "mathstrut" | "strut" => ord(
                "<mpadded width=\"0\"><mphantom><mo stretchy=\"false\">(</mo></mphantom></mpadded>"
                    .into(),
            ),
            "smash" => {
                let without = match self.tokens.option("tb") {
                    Some('t') => "height=\"0\"",
                    Some(_) => "depth=\"0\"",
                    None => "height=\"0\" depth=\"0\"",
                };
                let of = self.argument(name)?;
                ord(format!("<mpadded {without}>{of}</mpadded>"))
            }
            "ensuremath" => {
                let of = self.argument(name)?;
                ord(of)
            }
            "hspace" | "mspace" => {
                self.tokens.raw_if('*');
                let width = self.raw(name)?;
                Ok(Some(space_of(length(&width)?)))
            }
            "kern" | "mkern" | "hskip" | "mskip" => {
                let width = self.bare_length(name)?;
                // How much it may stretch and shrink, which it does not.
                for word in ["plus", "minus"] {
                    if name.ends_with("skip") && self.tokens.word(word) {
                        self.bare_length(name)?;
                    }
                }
                Ok(Some(space_of(width)))
            }
            "rule" => {
                let raised = match self.tokens.optional()? {
                    Some(raised) => length(&raised.iter().map(Token::text).collect::<String>())?,
                    None => 0.0,
                };
                let width = length(&self.raw(name)?)?;
                let height = length(&self.raw(name)?)?;
                let rule = format!(
                    "<mspace width=\"{}\" height=\"{}\" style=\"background:currentcolor\"/>",
                    em(width),
                    em(height)
                );
                ord(if raised == 0.0 {
                    rule
                } else {
                    format!(
                        "<mpadded voffset=\"{}\" height=\"{}\" depth=\"{}\">{rule}</mpadded>",
                        em(raised),
                        em((height + raised).max(0.0)),
                        em((-raised).max(0.0))
                    )
                })
            }
            "tag" => {
                let bare = self.tokens.raw_if('*');
                let text = tag_html(self.text(name, Font::Default)?);
                self.tags
                    .push(if bare { text } else { format!("({text})") });
                Ok(None)
            }
            "label" => {
                self.raw(name)?;
                Ok(None)
            }
            "nonumber" | "notag" | "relax" | "allowbreak" | "nobreak" | "null" | "/" => Ok(None),
            "newcommand" | "renewcommand" | "providecommand" | "def" | "DeclareMathOperator" => {
                self.define(name)?;
                Ok(None)
            }
            "limits" | "nolimits" => Err(format!("`\\{name}` after what has no limits")),
            "hline" => Err("`\\hline` that is not at the start of a row".into()),
            "rm" | "it" | "mit" | "bf" | "cal" | "sf" | "tt" | "displaystyle" | "textstyle"
            | "scriptstyle" | "scriptscriptstyle" | "color" | "over" | "atop" | "choose" => Err(
                format!("`\\{name}` as an argument: put it in braces, with what it is for"),
            ),
            name => Err(format!("unknown command `\\{name}`")),
        }
    }

    /// The name of an operator: letters, hyphens and spaces.
    fn operator(&mut self, name: &str) -> Parsed<String> {
        self.tokens.macro_in_braces();
        if !self.tokens.at('{') {
            return self.argument(name);
        }
        self.tokens.raw();
        let mut word = String::new();
        self.peek()?;
        self.more_letters(&mut word, true)?;
        let word = (!word.is_empty()).then(|| self.word(word));
        let rest = self.braces()?;
        let items: Vec<Item> = word.into_iter().chain(rest).collect();
        Ok(self.group(&items))
    }

    fn fraction(
        &mut self,
        name: &str,
        own: Option<Style>,
        line: &str,
        fence: Option<(&str, &str)>,
    ) -> Parsed<Item> {
        let style = own.unwrap_or(self.style);
        let inner = match style {
            Style::Display => Style::Text,
            _ => Style::Script,
        };
        let (above, below) = self.styled(inner, |parser| {
            Ok((parser.argument(name)?, parser.argument(name)?))
        })?;
        let mut item = fraction(&above, &below, line, fence);
        if let Some(own) = own.filter(|own| *own != self.style)
            && let Shape::Element(element) = &mut item.shape
        {
            let (display, level) = match own {
                Style::Display => ("true", 0),
                Style::Text => ("false", 0),
                Style::Script => ("false", 1),
            };
            *element = format!(
                "<mstyle displaystyle=\"{display}\" scriptlevel=\"{level}\">{element}</mstyle>"
            );
        }
        Ok(item)
    }

    /// The bracket after `\name`. `None`: a `.`, for none.
    fn delimiter(&mut self, name: &str) -> Parsed<Option<String>> {
        match self.peek()? {
            Some(token) if token != Token::Char('}') => {
                self.tokens.raw();
                delimiter(&token)
            }
            _ => Err(format!("`\\{name}` lacks its bracket")),
        }
    }

    /// `\left` to `\right`.
    fn fenced(&mut self) -> Parsed<Item> {
        let fence = |c: String, form: &str, class| {
            Item::sign_with(class, c, format!(" form=\"{form}\"{GROWS}"))
        };
        let mut items = Vec::new();
        if let Some(c) = self.delimiter("left")? {
            items.push(fence(c, "prefix", Class::Open));
        }
        loop {
            let bracket = std::mem::replace(&mut self.bracket, false);
            let part = self.items(None);
            self.bracket = bracket;
            items.extend(part?);
            match self.tokens.next()? {
                Some(Token::Command(name)) if name == "middle" => {
                    if let Some(c) = self.delimiter("middle")? {
                        items.push(fence(c, "infix", Class::Open));
                    }
                }
                Some(Token::Command(name)) if name == "right" => break,
                Some(token) => {
                    return Err(match self.stray(&token) {
                        stray
                            if matches!(
                                token,
                                Token::Char('&') | Token::Command(_) | Token::Blank
                            ) =>
                        {
                            format!("{stray} between `\\left` and `\\right`")
                        }
                        _ => "`\\left` without its `\\right`".into(),
                    });
                }
                None => return Err("`\\left` without its `\\right`".into()),
            }
        }
        if let Some(c) = self.delimiter("right")? {
            items.push(fence(c, "postfix", Class::Close));
        }
        let (content, _) = row(&items, self.place());
        Ok(Item::new(Class::Inner, format!("<mrow>{content}</mrow>")))
    }

    fn not(&mut self) -> Parsed<Item> {
        let lacks = "`\\not` lacks its relation";
        let token = self.peek()?.ok_or(lacks)?;
        if self.ends(&token) || matches!(token, Token::Char('{')) {
            return Err(lacks.into());
        }
        self.tokens.raw();
        let item = self.deeper(|parser| parser.item(token))?.ok_or(lacks)?;
        let Shape::Sign(text, attributes) = &item.shape else {
            return Err("`\\not` before what is no relation".into());
        };
        let mut chars = text.chars();
        let text = match (chars.next().and_then(symbols::negated), chars.next()) {
            (Some(negated), None) => negated.to_string(),
            _ => format!("{text}\u{338}"),
        };
        Ok(Item::sign_with(item.class, text, attributes.clone()))
    }

    fn modulo(&mut self, name: &str) -> Parsed<Item> {
        if name == "bmod" {
            return Ok(Item::new(Class::Bin, "<mi>mod</mi>".into()));
        }
        let of = self.argument(name)?;
        let word = if name == "pod" {
            String::new()
        } else {
            format!("<mi>mod</mi>{}", space("0.3333em"))
        };
        let wide = if self.style == Style::Display {
            "1em"
        } else {
            "0.4444em"
        };
        let wide = space(wide);
        Ok(Item::new(
            Class::Ord,
            if name == "mod" {
                format!("<mrow>{wide}{word}{of}</mrow>")
            } else {
                format!(
                    "<mrow>{wide}<mo stretchy=\"false\">(</mo>{word}{of}\
                     <mo stretchy=\"false\">)</mo></mrow>"
                )
            },
        ))
    }

    /// An arrow as long as the texts above and below it.
    fn long_arrow(&mut self, name: &str, arrow: char) -> Parsed<Item> {
        let pad = |text: String| {
            let side = space("0.5em");
            format!("<mrow>{side}{text}{side}</mrow>")
        };
        let below = if self.tokens.at('[') {
            self.tokens.raw();
            let bracket = std::mem::replace(&mut self.bracket, true);
            let items = self.styled(Style::Script, |parser| parser.items(None));
            self.bracket = bracket;
            let items = items?;
            if self.tokens.next()? != Some(Token::Char(']')) {
                return Err(format!("the text below `\\{name}` has no `]`"));
            }
            (!items.is_empty()).then(|| {
                pad(group(
                    &items,
                    Place {
                        small: true,
                        ..Place::default()
                    },
                ))
            })
        } else {
            None
        };
        let above = self.styled(Style::Script, |parser| parser.argument(name))?;
        let above = pad(above);
        let arrow = format!("<mo stretchy=\"true\" lspace=\"0\" rspace=\"0\">{arrow}</mo>");
        Ok(Item::new(
            Class::Rel,
            match below {
                Some(below) => format!("<munderover>{arrow}{below}{above}</munderover>"),
                None => format!("<mover>{arrow}{above}</mover>"),
            },
        ))
    }

    /// The color that `\name` takes, for CSS.
    fn color(&mut self, name: &str) -> Parsed<String> {
        let model = self.tokens.optional()?;
        let model = model.map(|model| model.iter().map(Token::text).collect::<String>());
        let text = self.raw(name)?;
        let wrong = || format!("`\\{name}` has no color `{text}`");
        let numbers = || -> Option<Vec<f32>> {
            let numbers: Option<Vec<f32>> =
                text.split(',').map(|n| n.trim().parse().ok()).collect();
            numbers.filter(|numbers| numbers.iter().all(|n| (0.0..=255.0).contains(n)))
        };
        match model.as_deref() {
            None => {
                let name = text.to_ascii_lowercase();
                let known = match name.strip_prefix('#') {
                    Some(hex) => {
                        matches!(hex.len(), 3 | 6) && hex.chars().all(|c| c.is_ascii_hexdigit())
                    }
                    None => symbols::COLORS.contains(&name.as_str()),
                };
                known.then_some(name).ok_or_else(wrong)
            }
            Some("HTML") => {
                let hex = text.len() == 6 && text.chars().all(|c| c.is_ascii_hexdigit());
                hex.then(|| format!("#{text}")).ok_or_else(wrong)
            }
            Some(model @ ("RGB" | "rgb" | "gray")) => {
                let scale = if model == "RGB" { 1.0 } else { 255.0 };
                let numbers = numbers().ok_or_else(wrong)?;
                let part = |n: &f32| ((n * scale).round() as i32).min(255);
                match (model, numbers.as_slice()) {
                    ("gray", [n]) => Ok(format!("rgb({0},{0},{0})", part(n))),
                    ("RGB" | "rgb", [r, g, b]) => {
                        Ok(format!("rgb({},{},{})", part(r), part(g), part(b)))
                    }
                    _ => Err(wrong()),
                }
            }
            Some(model) => Err(format!("`\\{name}` has no color model `{model}`")),
        }
    }

    /// A length without braces, as `\kern` takes it.
    fn bare_length(&mut self, name: &str) -> Parsed<f32> {
        let mut text = String::new();
        self.peek()?;
        while let Some(Token::Char(c)) = self.tokens.peek()?.cloned() {
            let unit = text.chars().filter(char::is_ascii_alphabetic).count();
            if unit == 2 || !(c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
                break;
            }
            text.push(c);
            self.tokens.raw();
        }
        if text.is_empty() {
            return Err(missing(name));
        }
        length(&text)
    }

    /// A macro that the formula defines.
    fn define(&mut self, how: &str) -> Parsed<()> {
        let star = self.tokens.raw_if('*');
        let name = match self.tokens.argument(how)?.as_slice() {
            [Token::Command(name)] => name.clone(),
            _ => return Err(format!("`\\{how}` lacks the name of a macro")),
        };
        let mut found = Macro {
            arguments: 0,
            default: None,
            body: Vec::new(),
        };
        if how == "def" {
            while let Some(token) = self.tokens.raw() {
                match token {
                    Token::Argument(n) if n == found.arguments + 1 => found.arguments = n,
                    Token::Space => {}
                    token => {
                        self.tokens.back(token);
                        break;
                    }
                }
            }
            if !self.tokens.raw_if('{') {
                return Err(format!(
                    "`\\def\\{name}` is only understood with `{{` after it"
                ));
            }
            self.tokens.back(Token::Char('{'));
        } else if how != "DeclareMathOperator"
            && let Some(count) = self.tokens.optional()?
        {
            let count: String = count.iter().map(Token::text).collect();
            found.arguments = match count.trim().parse() {
                Ok(count @ 0..=9) => count,
                _ => return Err(format!("`\\{name}` cannot have `{count}` arguments")),
            };
            found.default = self.tokens.optional()?;
            if found.default.is_some() && found.arguments == 0 {
                return Err(format!("`\\{name}` has a default, but no arguments"));
            }
        }
        let body = self.tokens.argument(how)?;
        for token in &body {
            if let Token::Argument(n) = token
                && *n > found.arguments
            {
                return Err(format!("the macro `\\{name}` has no argument `#{n}`"));
            }
        }
        if how == "DeclareMathOperator" {
            found.body.push(Token::Command("operatorname".into()));
            if star {
                found.body.push(Token::Char('*'));
            }
            found.body.push(Token::Char('{'));
            found.body.extend(body);
            found.body.push(Token::Char('}'));
        } else {
            found.body = body;
        }
        if how != "providecommand" || !self.tokens.macros.contains_key(&name) {
            self.tokens.macros.insert(name, found);
        }
        Ok(())
    }

    /// The text that `\name` takes.
    fn text(&mut self, name: &str, font: Font) -> Parsed<Vec<Piece>> {
        self.tokens.macro_in_braces();
        match self.tokens.next()? {
            Some(Token::Char('{')) => {}
            Some(Token::Char(c)) if c != '}' && c != '$' => {
                return Ok(vec![Piece::Text(font.map(c).into())]);
            }
            _ => return Err(missing(name)),
        }
        let mut pieces = Vec::new();
        self.deeper(|parser| parser.text_until_brace(name, font, &mut pieces))?;
        Ok(pieces)
    }

    fn text_until_brace(&mut self, name: &str, font: Font, pieces: &mut Vec<Piece>) -> Parsed<()> {
        // What was read since the last piece. `-` and quotes are replaced in
        // it, those after a backslash not.
        let mut text = String::new();
        let end = |text: &mut String, pieces: &mut Vec<Piece>| {
            let shown = quotes(text, font);
            text.clear();
            if !shown.is_empty() {
                pieces.push(Piece::Text(shown.chars().map(|c| font.map(c)).collect()));
            }
        };
        loop {
            let Some(token) = self.tokens.next()? else {
                return Err(format!("the argument of `\\{name}` has no `}}`"));
            };
            match token {
                Token::Char('}') => {
                    end(&mut text, pieces);
                    return Ok(());
                }
                Token::Char('{') => {
                    end(&mut text, pieces);
                    self.deeper(|parser| parser.text_until_brace(name, font, pieces))?;
                }
                Token::Char('$') => {
                    end(&mut text, pieces);
                    pieces.push(Piece::Math(self.math_in_text(&Token::Char('$'))?));
                }
                Token::Char('~') => text.push('\u{a0}'),
                Token::Char(c) if c.is_control() => return Err("a control character".into()),
                Token::Char(c) => text.push(c),
                Token::Space | Token::Blank => text.push(' '),
                Token::Argument(n) => return Err(format!("`#{n}` outside of a macro")),
                Token::Command(command) => match command.as_str() {
                    "(" => {
                        end(&mut text, pieces);
                        let close = Token::Command(")".into());
                        pieces.push(Piece::Math(self.math_in_text(&close)?));
                    }
                    "_" | "%" | "$" | "&" | "#" | "{" | "}" => {
                        end(&mut text, pieces);
                        pieces.push(Piece::Text(command));
                    }
                    " " => text.push(' '),
                    "," | "thinspace" => text.push('\u{2009}'),
                    "quad" => text.push('\u{2003}'),
                    "qquad" => text.push_str("\u{2003}\u{2003}"),
                    "ldots" | "dots" | "textellipsis" => text.push('\u{2026}'),
                    "textbackslash" => {
                        end(&mut text, pieces);
                        pieces.push(Piece::Text("\\".into()));
                    }
                    "'" | "`" | "\"" | "^" | "~" | "c" => {
                        let on = self.raw(&command)?;
                        text.push_str(&on);
                        text.push(match command.as_str() {
                            "'" => '\u{301}',
                            "`" => '\u{300}',
                            "\"" => '\u{308}',
                            "^" => '\u{302}',
                            "~" => '\u{303}',
                            _ => '\u{327}',
                        });
                    }
                    other => match text_font(other) {
                        Some(inner) => {
                            end(&mut text, pieces);
                            let inner = if inner == Font::Default { font } else { inner };
                            pieces.extend(self.text(other, inner)?);
                        }
                        None => {
                            return Err(format!("unknown command `\\{other}` in `\\{name}`"));
                        }
                    },
                },
            }
        }
    }

    /// A formula in a text, up to `close`.
    fn math_in_text(&mut self, close: &Token) -> Parsed<String> {
        let bracket = std::mem::replace(&mut self.bracket, false);
        let style = if self.style == Style::Script {
            Style::Script
        } else {
            Style::Text
        };
        let items = self.lettered(Font::Default, |parser| {
            parser.styled(style, |parser| parser.items(None))
        });
        self.bracket = bracket;
        let items = items?;
        match self.tokens.next()? {
            Some(token) if token == *close => Ok(self.group(&items)),
            _ => Err(format!("a formula in a text has no `{}`", close.text())),
        }
    }

    /// An environment after its `\begin`.
    fn environment(&mut self) -> Parsed<Item> {
        let full = self.raw("begin")?;
        let name = full.strip_suffix('*').unwrap_or(&full);
        let unknown = || format!("unknown environment `{full}`");
        let matrix = matches!(
            name,
            "matrix" | "pmatrix" | "bmatrix" | "Bmatrix" | "vmatrix" | "Vmatrix"
        );
        let star = name != full;
        let may_have_star = matrix
            || matches!(
                name,
                "align"
                    | "flalign"
                    | "alignat"
                    | "xalignat"
                    | "gather"
                    | "multline"
                    | "eqnarray"
                    | "equation"
            );
        if star && !may_have_star {
            return Err(unknown());
        }
        let fences = match name {
            "pmatrix" => Some(("(", ")")),
            "bmatrix" => Some(("[", "]")),
            "Bmatrix" => Some(("{", "}")),
            "vmatrix" => Some(("|", "|")),
            "Vmatrix" => Some(("\u{2016}", "\u{2016}")),
            "cases" | "dcases" => Some(("{", "")),
            "rcases" | "drcases" => Some(("", "}")),
            _ => None,
        };
        let look = match name {
            _ if matrix => {
                let side = star.then(|| self.tokens.option("lcr")).flatten();
                Look::matrix(Columns::All(side.unwrap_or('c')))
            }
            "smallmatrix" => Look {
                column: 0.6,
                row: 0.1,
                small: true,
                ..Look::matrix(Columns::All('c'))
            },
            "array" | "subarray" => {
                self.tokens.option("tbc");
                let (sides, lines) = columns(&self.raw("begin{array}")?)?;
                let row = if name == "array" { 0.2 } else { 0.0 };
                Look {
                    row,
                    ..Look::matrix(Columns::Each(sides, lines))
                }
            }
            "cases" | "rcases" | "dcases" | "drcases" => Look {
                display: name.starts_with('d'),
                row: 0.4,
                ..Look::matrix(Columns::All('l'))
            },
            "aligned" | "align" | "split" | "flalign" => {
                if name == "aligned" {
                    self.tokens.option("tbc");
                }
                Look::aligned(Columns::Pairs)
            }
            "alignat" | "alignedat" | "xalignat" => {
                if name == "alignedat" {
                    self.tokens.option("tbc");
                }
                self.raw("begin{alignat}")?;
                Look {
                    column: 0.0,
                    ..Look::aligned(Columns::Pairs)
                }
            }
            "gather" | "gathered" => {
                if name == "gathered" {
                    self.tokens.option("tbc");
                }
                Look::aligned(Columns::All('c'))
            }
            "multline" | "multlined" => Look::aligned(Columns::Spread),
            "eqnarray" => Look {
                column: 0.5,
                ..Look::aligned(Columns::Each(vec!['r', 'c', 'l'], Vec::new()))
            },
            "equation" | "displaymath" | "math" => {
                let items = self.items(None)?;
                self.end(&full)?;
                return Ok(Item::new(Class::Ord, self.group(&items)));
            }
            _ => return Err(unknown()),
        };
        let style = match (look.display, look.small) {
            (true, _) => Style::Display,
            (_, true) => Style::Script,
            _ => Style::Text,
        };
        let tags = std::mem::take(&mut self.tags);
        let bracket = std::mem::replace(&mut self.bracket, false);
        let font = std::mem::replace(&mut self.font, Font::Default);
        let table = self.styled(style, |parser| {
            parser.rows(Some(&full), look.columns == Columns::Pairs)
        });
        (self.tags, self.bracket, self.font) = (tags, bracket, font);
        let table = table?;
        if name == "multline" && table.rows.iter().any(|row| row.cells.len() > 1) {
            return Err(format!("`&` in `{full}`, which has no columns"));
        }
        if let Columns::Each(sides, _) = &look.columns
            && table.rows.iter().any(|row| row.cells.len() > sides.len())
        {
            return Err(format!("a row of `{full}` has more columns than it names"));
        }
        let table = table.write(&look);
        Ok(match fences {
            None => Item::new(Class::Ord, table),
            Some((left, right)) => Item::new(
                if left.is_empty() || right.is_empty() {
                    Class::Inner
                } else {
                    Class::Ord
                },
                fenced(&table, left, right),
            ),
        })
    }

    /// The `\end` of the environment `name`.
    fn end(&mut self, name: &str) -> Parsed<()> {
        match self.tokens.next()? {
            Some(Token::Command(end)) if end == "end" => {
                let ended = self.raw("end")?;
                if ended == name {
                    Ok(())
                } else {
                    Err(format!("`{name}` ends as `{ended}`"))
                }
            }
            Some(token) => Err(format!("{} in `{name}`", self.stray(&token))),
            None => Err(format!("`\\begin{{{name}}}` without its `\\end`")),
        }
    }

    /// The rows of a table up to the `\end` of the environment `name`, the
    /// brace `}`, or the end of the formula. `pairs`: a second column goes on
    /// with what is in the first.
    fn rows(&mut self, name: Option<&str>, pairs: bool) -> Parsed<Table> {
        let mut table = Table::default();
        loop {
            let mut row = Row::default();
            while name.is_some() && self.command("hline")? {
                row.line = true;
            }
            loop {
                let after = (pairs && row.cells.len() % 2 == 1).then_some(Class::Ord);
                let cell = match self.dots_for()? {
                    Some(cell) => cell,
                    None => Cell {
                        items: self.items(after)?,
                        span: 1,
                    },
                };
                row.cells.push(cell);
                if self.peek()? != Some(Token::Char('&')) {
                    break;
                }
                self.tokens.raw();
            }
            row.tag = match std::mem::take(&mut self.tags).as_slice() {
                [] => None,
                [tag] => Some(tag.clone()),
                _ => return Err("two `\\tag` in one row".into()),
            };
            let newline = self.command("\\")? || self.command("cr")?;
            if newline {
                row.gap = self.row_gap()?;
            }
            let empty = row.tag.is_none() && row.cells.len() == 1 && row.cells[0].items.is_empty();
            if self.peek()? == Some(Token::Blank) && !newline {
                self.tokens.raw();
                // After a `\\`, or only definitions, it starts no other row.
                if !empty {
                    table.rows.push(row);
                }
                continue;
            }
            if newline {
                table.rows.push(row);
                continue;
            }
            // After a `\\` at the end there is no row.
            if empty && !table.rows.is_empty() {
                table.line_below = row.line;
            } else {
                table.rows.push(row);
            }
            break;
        }
        match name {
            Some("}") => match self.tokens.next()? {
                Some(Token::Char('}')) => {}
                Some(token) => return Err(self.stray(&token)),
                None => return Err("a `{` without its `}`".into()),
            },
            Some(name) => self.end(name)?,
            None => {
                if let Some(token) = self.tokens.next()? {
                    return Err(self.stray(&token));
                }
            }
        }
        Ok(table)
    }

    /// `\hdotsfor{3}`, which is a cell.
    fn dots_for(&mut self) -> Parsed<Option<Cell>> {
        if !self.command("hdotsfor")? {
            return Ok(None);
        }
        self.tokens.optional()?;
        let text = self.raw("hdotsfor")?;
        let span = match text.parse() {
            Ok(span @ 1..=100) => span,
            _ => return Err(format!("`\\hdotsfor` of `{text}` columns")),
        };
        let dots = vec![Item::new(Class::Ord, "<mi>\u{2026}</mi>".into()); span];
        Ok(Some(Cell { items: dots, span }))
    }

    /// The space that `\\[1em]` asks for. A `[` that is no length is the
    /// start of the next row.
    fn row_gap(&mut self) -> Parsed<f32> {
        self.tokens.raw_if('*');
        let gap = self.tokens.option_as(|text| length(text).ok());
        Ok(gap.unwrap_or(0.0).max(0.0))
    }
}

/// `content` between brackets that grow with it; empty ones are left out.
fn fenced(content: &str, left: &str, right: &str) -> String {
    let fence = |c: &str, form: &str| {
        if c.is_empty() {
            String::new()
        } else {
            let attributes = format!(" form=\"{form}\"{GROWS}");
            Item::sign_with(Class::Open, c, attributes).element()
        }
    };
    format!(
        "<mrow>{}{content}{}</mrow>",
        fence(left, "prefix"),
        fence(right, "postfix")
    )
}

/// Whether a fraction has its line, and its brackets.
type Infix = (bool, Option<(&'static str, &'static str)>);

fn infix_of(token: &Token) -> Option<Infix> {
    let Token::Command(name) = token else {
        return None;
    };
    match name.as_str() {
        "over" => Some((true, None)),
        "atop" => Some((false, None)),
        "choose" => Some((false, Some(("(", ")")))),
        _ => None,
    }
}

/// A large operator whose limits stay below and above it. Others as they
/// are.
fn fixed(element: String) -> String {
    match element.strip_prefix("<mo largeop") {
        Some(rest) => format!("<mo movablelimits=\"false\" largeop{rest}"),
        None => element,
    }
}

fn fraction(above: &str, below: &str, line: &str, fence: Option<(&str, &str)>) -> Item {
    let element = format!("<mfrac{line}>{above}{below}</mfrac>");
    Item::new(
        Class::Ord,
        match fence {
            Some((left, right)) => fenced(&element, left, right),
            None => element,
        },
    )
}

/// The character of a bracket. `None`: a `.`, for none.
fn delimiter(token: &Token) -> Parsed<Option<String>> {
    let c = match token {
        Token::Char('.') => return Ok(None),
        Token::Char('<') => '\u{27e8}',
        Token::Char('>') => '\u{27e9}',
        Token::Char(c) if "()[]|/\u{27e8}\u{27e9}\u{230a}\u{230b}\u{2308}\u{2309}".contains(*c) => {
            *c
        }
        Token::Command(name) => match symbols::find(name) {
            Some((Kind::Sign(Class::Open | Class::Close), c)) => c,
            Some((_, c))
                if matches!(
                    name.as_str(),
                    "|" | "vert"
                        | "Vert"
                        | "backslash"
                        | "uparrow"
                        | "downarrow"
                        | "updownarrow"
                        | "Uparrow"
                        | "Downarrow"
                        | "Updownarrow"
                ) =>
            {
                c
            }
            _ => return Err(format!("`\\{name}` is no bracket")),
        },
        token => return Err(format!("`{}` is no bracket", token.text())),
    };
    Ok(Some(c.into()))
}

/// The columns of an `array`: their sides, and where lines are.
fn columns(text: &str) -> Parsed<(Vec<char>, Vec<bool>)> {
    let (mut sides, mut lines) = (Vec::new(), vec![false]);
    for c in text.chars() {
        match c {
            'l' | 'c' | 'r' => {
                sides.push(c);
                lines.push(false);
            }
            '|' => {
                if let Some(line) = lines.last_mut() {
                    *line = true;
                }
            }
            c if c.is_whitespace() => {}
            c => {
                return Err(format!(
                    "`array` has no column `{c}`: only `l`, `c`, `r`, `|`"
                ));
            }
        }
    }
    Ok((sides, lines))
}

/// A length of TeX in em, at 10 points.
fn length(text: &str) -> Parsed<f32> {
    let text = text.trim();
    let wrong = || format!("`{text}` is no length");
    let at = text
        .find(|c: char| c.is_ascii_alphabetic())
        .ok_or_else(wrong)?;
    let (number, unit) = text.split_at(at);
    let number: f32 = number.trim().parse().map_err(|_| wrong())?;
    let points = match unit.trim() {
        "em" => 10.0,
        "ex" => 4.3,
        "mu" => 10.0 / 18.0,
        "pt" | "bp" => 1.0,
        "px" => 0.75,
        "pc" => 12.0,
        "mm" => 2.845,
        "cm" => 28.45,
        "in" => 72.27,
        _ => return Err(wrong()),
    };
    let length = number * points / 10.0;
    if length.abs() > 100.0 {
        return Err(format!("`{text}` is too long"));
    }
    Ok(length)
}

/// A space, which may go back.
fn space_of(width: f32) -> Item {
    Item::space(if width < 0.0 {
        format!("<mspace style=\"margin-left:{}\"/>", em(width))
    } else {
        space(&em(width))
    })
}

fn known_space(name: &str) -> Option<f32> {
    Some(match name {
        "," | "thinspace" => 0.1667,
        ":" | ">" | "medspace" => 0.2222,
        ";" | "thickspace" => 0.2778,
        "!" | "negthinspace" => -0.1667,
        "negmedspace" => -0.2222,
        "negthickspace" => -0.2778,
        " " | "space" | "nobreakspace" => 0.3333,
        "enspace" | "enskip" => 0.5,
        "quad" => 1.0,
        "qquad" => 2.0,
        _ => return None,
    })
}

fn alphabet(name: &str) -> Option<Font> {
    Some(match name {
        "mathrm" | "mathup" => Font::Normal,
        "mathnormal" => Font::Default,
        "mathit" => Font::Italic,
        "mathbf" | "symbf" => Font::Bold,
        "boldsymbol" | "bm" | "pmb" | "mathbfit" => Font::BoldItalic,
        "mathcal" | "mathscr" => Font::Script,
        "mathfrak" | "frak" => Font::Fraktur,
        "mathbb" | "Bbb" => Font::Double,
        "mathsf" => Font::Sans,
        "mathtt" => Font::Mono,
        _ => return None,
    })
}

/// The alphabet of a command for text. The default is that around it.
fn text_font(name: &str) -> Option<Font> {
    Some(match name {
        "text" | "mbox" | "hbox" | "textrm" | "textnormal" | "textup" | "textmd" => Font::Default,
        "textit" | "emph" | "textsl" => Font::Italic,
        "textbf" => Font::Bold,
        "textsf" => Font::Sans,
        "texttt" => Font::Mono,
        _ => return None,
    })
}

/// The sign above or below, whether it is as wide as what it is for, and
/// whether it is below.
fn accent(name: &str) -> Option<(&'static str, bool, bool)> {
    Some(match name {
        "hat" => ("^", false, false),
        "widehat" => ("\u{302}", true, false),
        "tilde" => ("~", false, false),
        "widetilde" => ("\u{2dc}", true, false),
        "bar" => ("\u{af}", false, false),
        "overline" => ("\u{203e}", true, false),
        "underline" | "underbar" => ("_", true, true),
        "vec" => ("\u{2192}", false, false),
        "dot" => ("\u{2d9}", false, false),
        "ddot" => ("\u{a8}", false, false),
        "dddot" => ("\u{20db}", false, false),
        "check" => ("\u{2c7}", false, false),
        "breve" => ("\u{2d8}", false, false),
        "acute" => ("\u{b4}", false, false),
        "grave" => ("`", false, false),
        "mathring" => ("\u{2da}", false, false),
        "overrightarrow" => ("\u{2192}", true, false),
        "overleftarrow" => ("\u{2190}", true, false),
        "overleftrightarrow" => ("\u{2194}", true, false),
        "underrightarrow" => ("\u{2192}", true, true),
        "underleftarrow" => ("\u{2190}", true, true),
        "underleftrightarrow" => ("\u{2194}", true, true),
        "overbrace" => ("\u{23de}", true, false),
        "underbrace" => ("\u{23df}", true, true),
        "overbracket" => ("\u{23b4}", true, false),
        "underbracket" => ("\u{23b5}", true, true),
        _ => return None,
    })
}

fn long_arrow(name: &str) -> Option<char> {
    Some(match name {
        "xrightarrow" => '\u{2192}',
        "xleftarrow" => '\u{2190}',
        "xleftrightarrow" => '\u{2194}',
        "xRightarrow" => '\u{21d2}',
        "xLeftarrow" => '\u{21d0}',
        "xLeftrightarrow" => '\u{21d4}',
        "xmapsto" => '\u{21a6}',
        "xhookrightarrow" => '\u{21aa}',
        "xhookleftarrow" => '\u{21a9}',
        "xrightleftharpoons" => '\u{21cc}',
        "xlongequal" => '=',
        _ => return None,
    })
}

/// The size in em, and what the bracket after it is.
fn big(name: &str) -> Option<(&'static str, Class)> {
    let (size, class) = match name.as_bytes() {
        [size @ .., b'l'] => (size, Class::Open),
        [size @ .., b'r'] => (size, Class::Close),
        [size @ .., b'm'] => (size, Class::Rel),
        size => (size, Class::Ord),
    };
    Some(match size {
        b"big" => ("1.2", class),
        b"Big" => ("1.8", class),
        b"bigg" => ("2.4", class),
        b"Bigg" => ("3", class),
        _ => return None,
    })
}

fn text_size(name: &str) -> Option<&'static str> {
    Some(match name {
        "tiny" => "50%",
        "scriptsize" => "70%",
        "footnotesize" => "80%",
        "small" => "90%",
        "normalsize" => "100%",
        "large" => "120%",
        "Large" => "144%",
        "LARGE" => "173%",
        "huge" => "207%",
        "Huge" => "249%",
        _ => return None,
    })
}

/// A text with the quotes and dashes that LaTeX makes of `` ` ``, `'` and
/// `--`. Text like code keeps its dashes.
fn quotes(text: &str, font: Font) -> String {
    let text = text
        .replace("``", "\u{201c}")
        .replace("''", "\u{201d}")
        .replace('`', "\u{2018}")
        .replace('\'', "\u{2019}");
    if font == Font::Mono {
        return text;
    }
    text.replace("---", "\u{2014}").replace("--", "\u{2013}")
}

/// A text as one element.
fn text_element(pieces: Vec<Piece>) -> String {
    let mut joined: Vec<Piece> = Vec::new();
    for piece in pieces {
        match (joined.last_mut(), piece) {
            (Some(Piece::Text(before)), Piece::Text(text)) => before.push_str(&text),
            (_, piece) => joined.push(piece),
        }
    }
    let elements: Vec<String> = joined
        .iter()
        .map(|piece| match piece {
            // HTML drops the spaces at the ends.
            Piece::Text(text) => {
                let inner = text.trim_matches(' ');
                let before = text.len() - text.trim_start_matches(' ').len();
                let after = text.len() - inner.len() - before;
                let spaces = |n: usize| if n > 0 { "\u{a0}" } else { "" };
                format!(
                    "<mtext>{}{}{}</mtext>",
                    spaces(before),
                    escape(inner),
                    spaces(after)
                )
            }
            Piece::Math(element) => element.clone(),
        })
        .collect();
    match elements.as_slice() {
        [] => "<mtext></mtext>".into(),
        [one] => one.clone(),
        many => format!("<mrow>{}</mrow>", many.concat()),
    }
}

/// The text of a number, as HTML.
fn tag_html(pieces: Vec<Piece>) -> String {
    let html = pieces.iter().map(|piece| match piece {
        Piece::Text(text) => escape(text),
        Piece::Math(element) => format!("<math>{element}</math>"),
    });
    html.collect()
}
