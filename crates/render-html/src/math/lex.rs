//! LaTeX as tokens, and the macros.

use std::collections::BTreeMap;

/// The most tokens that macros may make of a formula.
const LIMIT: usize = 50_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// A command, without its backslash.
    Command(String),
    Char(char),
    /// Any number of spaces. None follows a command that is a word.
    Space,
    /// A blank line that starts a new row.
    Blank,
    /// `#1` to `#9`, in a macro.
    Argument(usize),
}

impl Token {
    /// As the author writes it.
    pub fn text(&self) -> String {
        match self {
            Self::Command(name) => format!("\\{name}"),
            Self::Char(c) => c.to_string(),
            Self::Space | Self::Blank => " ".into(),
            Self::Argument(n) => format!("#{n}"),
        }
    }
}

/// Reads LaTeX. With `rows`, a blank line outside of braces and environments
/// starts a new row, as Sphinx has it.
pub fn tokens(tex: &str, rows: bool) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    let mut chars = tex.trim().chars().peekable();
    let mut depth = 0usize;
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let mut name = String::new();
                while let Some(c) = chars.next_if(char::is_ascii_alphabetic) {
                    name.push(c);
                }
                if name.is_empty() {
                    match chars.next() {
                        Some(c) if c.is_whitespace() => name.push(' '),
                        Some(c) => name.push(c),
                        // At the end, where the space after it was cut off.
                        None => name.push(' '),
                    }
                } else {
                    let mut lines = 0;
                    while let Some(c) = chars.next_if(|c| c.is_whitespace()) {
                        lines += usize::from(c == '\n');
                    }
                    if rows && depth == 0 && lines > 1 {
                        out.push(Token::Command(name));
                        out.push(Token::Blank);
                        continue;
                    }
                }
                match name.as_str() {
                    "begin" => depth += 1,
                    "end" => depth = depth.saturating_sub(1),
                    _ => {}
                }
                out.push(Token::Command(name));
            }
            '%' => {
                // To the end of the line, with the spaces of the next.
                while chars.next_if(|c| *c != '\n').is_some() {}
                chars.next();
                while chars.next_if(|c| matches!(c, ' ' | '\t')).is_some() {}
                if chars.peek() == Some(&'\n') {
                    while chars.next_if(|c| c.is_whitespace()).is_some() {}
                    let row = rows && depth == 0;
                    out.push(if row { Token::Blank } else { Token::Space });
                }
            }
            c if c.is_whitespace() => {
                let mut lines = usize::from(c == '\n');
                while let Some(c) = chars.next_if(|c| c.is_whitespace()) {
                    lines += usize::from(c == '\n');
                }
                let row = rows && depth == 0 && lines > 1;
                out.push(if row { Token::Blank } else { Token::Space });
            }
            '#' => match chars.next_if(|c| matches!(c, '1'..='9')) {
                Some(n) => out.push(Token::Argument(n as usize - '0' as usize)),
                None => out.push(Token::Char('#')),
            },
            c => {
                match c {
                    '{' => depth += 1,
                    '}' => depth = depth.saturating_sub(1),
                    _ => {}
                }
                out.push(Token::Char(c));
            }
        }
    }
    out
}

/// What a macro stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Macro {
    pub arguments: usize,
    /// What the first argument is if it is not given in `[...]`.
    pub default: Option<Vec<Token>>,
    pub body: Vec<Token>,
}

/// The macros of a project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Macros(pub(super) BTreeMap<String, Macro>);

impl Macros {
    /// From names with their backslash (`\R`) and the LaTeX they stand for.
    /// The highest of `#1` to `#9` is the number of arguments.
    pub fn new<'a>(given: impl IntoIterator<Item = (&'a str, &'a str)>) -> Result<Self, String> {
        let mut macros = BTreeMap::new();
        for (name, tex) in given {
            let named = tokens(name, false);
            let [Token::Command(command)] = named.as_slice() else {
                return Err(format!(
                    "`{name}` is no name for a macro: write a backslash and letters, \
                     as `\"\\\\name\"`"
                ));
            };
            let body = tokens(tex, false);
            let arguments = body.iter().map(|token| match token {
                Token::Argument(n) => *n,
                _ => 0,
            });
            let found = Macro {
                arguments: arguments.max().unwrap_or(0),
                default: None,
                body,
            };
            macros.insert(command.clone(), found);
        }
        Ok(Self(macros))
    }
}

/// The tokens that are left of a formula.
pub struct Tokens {
    /// In reverse.
    left: Vec<Token>,
    /// How many more may be added.
    budget: usize,
    pub macros: BTreeMap<String, Macro>,
}

impl Tokens {
    pub fn new(tex: &str, display: bool, macros: &Macros) -> Self {
        let mut left = tokens(tex, display);
        left.reverse();
        Self {
            left,
            budget: LIMIT,
            macros: macros.0.clone(),
        }
    }

    /// The next token as it is written.
    pub fn raw(&mut self) -> Option<Token> {
        self.left.pop()
    }

    /// The next token as it is written, if it is `c`.
    pub fn raw_if(&mut self, c: char) -> bool {
        let is = self.left.last() == Some(&Token::Char(c));
        if is {
            self.left.pop();
        }
        is
    }

    pub fn skip_spaces(&mut self) {
        while self.left.last() == Some(&Token::Space) {
            self.left.pop();
        }
    }

    /// Whether the next token that is no space is `c`, as it is written.
    pub fn at(&mut self, c: char) -> bool {
        self.skip_spaces();
        self.left.last() == Some(&Token::Char(c))
    }

    /// Puts braces around a macro that comes next: as an argument it is a
    /// whole one, whatever it stands for.
    pub fn macro_in_braces(&mut self) {
        self.skip_spaces();
        if let Some(Token::Command(name)) = self.left.last()
            && self.macros.contains_key(name)
        {
            let at = self.left.len() - 1;
            self.left.insert(at, Token::Char('}'));
            self.left.push(Token::Char('{'));
        }
    }

    /// Takes `[c]`, if that is next and `c` is one of `allowed`.
    pub fn option(&mut self, allowed: &str) -> Option<char> {
        self.skip_spaces();
        let [.., Token::Char(']'), Token::Char(c), Token::Char('[')] = self.left.as_slice() else {
            return None;
        };
        let c = *c;
        if !allowed.contains(c) {
            return None;
        }
        self.left.truncate(self.left.len() - 3);
        Some(c)
    }

    /// Takes `[text]`, if that is next, `text` is short, and `read` can read
    /// it.
    pub fn option_as<T>(&mut self, read: impl FnOnce(&str) -> Option<T>) -> Option<T> {
        if self.left.last() != Some(&Token::Char('[')) {
            return None;
        }
        let mut text = String::new();
        for (at, token) in self.left.iter().rev().skip(1).take(40).enumerate() {
            if *token == Token::Char(']') {
                let found = read(&text)?;
                self.left.truncate(self.left.len() - at - 2);
                return Some(found);
            }
            text.push_str(&token.text());
        }
        None
    }

    /// Takes `word`, if it is next.
    pub fn word(&mut self, word: &str) -> bool {
        self.skip_spaces();
        let next = self.left.iter().rev().take(word.len());
        let is = next.eq(word.chars().map(Token::Char).collect::<Vec<_>>().iter());
        if is {
            self.left.truncate(self.left.len() - word.len());
        }
        is
    }

    /// Puts `token` back.
    pub fn back(&mut self, token: Token) {
        self.left.push(token);
    }

    /// The next token once macros are replaced, which stays.
    pub fn peek(&mut self) -> Result<Option<&Token>, String> {
        while let Some(Token::Command(name)) = self.left.last() {
            let Some(found) = self.macros.get(name).cloned() else {
                break;
            };
            let name = name.clone();
            self.left.pop();
            self.expand(&name, found)?;
        }
        Ok(self.left.last())
    }

    pub fn next(&mut self) -> Result<Option<Token>, String> {
        self.peek()?;
        Ok(self.left.pop())
    }

    fn expand(&mut self, name: &str, found: Macro) -> Result<(), String> {
        let mut arguments = Vec::new();
        if let Some(default) = found.default {
            arguments.push(self.optional()?.unwrap_or(default));
        }
        while arguments.len() < found.arguments {
            arguments.push(self.argument(name)?);
        }
        for token in found.body.iter().rev() {
            let argument;
            let tokens = match token {
                Token::Argument(n) => {
                    argument = arguments.get(n - 1).cloned().unwrap_or_default();
                    argument.as_slice()
                }
                token => std::slice::from_ref(token),
            };
            self.budget = (self.budget.checked_sub(tokens.len() + 1))
                .ok_or_else(|| format!("the macro `\\{name}` never ends, or makes too much"))?;
            self.left.extend(tokens.iter().rev().cloned());
        }
        // One that stands for nothing costs something too.
        self.budget = self.budget.saturating_sub(1);
        Ok(())
    }

    /// An argument of `\name` as it is written, without its braces.
    pub fn argument(&mut self, name: &str) -> Result<Vec<Token>, String> {
        self.skip_spaces();
        match self.left.pop() {
            Some(Token::Char('{')) => self.until('}', name),
            None | Some(Token::Char('}') | Token::Blank) => Err(missing(name)),
            Some(token) => Ok(vec![token]),
        }
    }

    /// An argument in brackets, if there is one.
    pub fn optional(&mut self) -> Result<Option<Vec<Token>>, String> {
        let spaces = self.left.last() == Some(&Token::Space);
        self.skip_spaces();
        if self.raw_if('[') {
            return self.until(']', "[").map(Some);
        }
        if spaces {
            self.left.push(Token::Space);
        }
        Ok(None)
    }

    /// What comes before `end`, which is outside of braces.
    fn until(&mut self, end: char, name: &str) -> Result<Vec<Token>, String> {
        let mut out = Vec::new();
        let mut depth = 0usize;
        while let Some(token) = self.left.pop() {
            match token {
                Token::Char(c) if c == end && depth == 0 => return Ok(out),
                Token::Char('{') => depth += 1,
                Token::Char('}') if depth == 0 => break,
                Token::Char('}') => depth -= 1,
                _ => {}
            }
            out.push(token);
        }
        Err(match name {
            "[" => "`[` without its `]`".into(),
            name => format!("the argument of `\\{name}` has no `{end}`"),
        })
    }
}

pub fn missing(name: &str) -> String {
    format!("`\\{name}` lacks an argument")
}
