//! The pieces of a formula, and the spaces between them, which are TeX's.

use lsdocs_plugin_sdk::html::escape;

/// What a piece is for the spaces around it, as in TeX.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// A letter, a number, a group.
    Ord,
    /// A large operator, or the name of a function.
    Op,
    /// An operator between two things.
    Bin,
    Rel,
    Open,
    Close,
    Punct,
    /// Dots, and what is between `\left` and `\right`.
    Inner,
}

/// A piece of a formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub class: Class,
    pub shape: Shape,
    /// Whether scripts go below and above it.
    pub limits: bool,
    /// Whether they do so within a line too.
    pub always: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    /// One element.
    Element(String),
    /// An operator: its text, and its attributes but the spaces.
    Sign(String, String),
    /// A space, which says nothing about what is around it.
    Space(String),
}

impl Item {
    pub fn new(class: Class, element: String) -> Self {
        Self {
            class,
            shape: Shape::Element(element),
            limits: false,
            always: false,
        }
    }

    pub fn sign(class: Class, text: impl Into<String>) -> Self {
        let text = text.into();
        // What would grow with its neighbors by itself.
        let grows = text.chars().all(|c| {
            "()[]{}|\u{2016}\u{27e8}\u{27e9}\u{230a}\u{230b}\u{2308}\u{2309}\u{27e6}\u{27e7}\
             \u{27ee}\u{27ef}\u{23b0}\u{23b1}\u{2191}\u{2193}\u{2195}\u{21d1}\u{21d3}\u{21d5}"
                .contains(c)
        });
        let attributes = if grows { " stretchy=\"false\"" } else { "" };
        Self {
            class,
            shape: Shape::Sign(text, attributes.into()),
            limits: false,
            always: false,
        }
    }

    /// An operator with these attributes.
    pub fn sign_with(class: Class, text: impl Into<String>, attributes: impl Into<String>) -> Self {
        Self {
            class,
            shape: Shape::Sign(text.into(), attributes.into()),
            limits: false,
            always: false,
        }
    }

    pub fn space(element: String) -> Self {
        Self {
            class: Class::Ord,
            shape: Shape::Space(element),
            limits: false,
            always: false,
        }
    }

    /// It alone, as one element, without spaces around it.
    pub fn element(&self) -> String {
        match &self.shape {
            Shape::Element(element) | Shape::Space(element) => element.clone(),
            Shape::Sign(text, attributes) => sign(text, attributes, (0, 0), true),
        }
    }
}

/// Spaces in eighteenths of an em.
fn em(space: u8) -> &'static str {
    match space {
        0 => "0",
        3 => "0.1667em",
        4 => "0.2222em",
        _ => "0.2778em",
    }
}

/// An operator with the spaces `around` it. `edge`: it is the first or the
/// last of its group, where a browser takes it for a sign of one thing.
fn sign(text: &str, attributes: &str, around: (u8, u8), edge: bool) -> String {
    let mut chars = text.chars();
    let known = match (chars.next(), chars.next()) {
        // Those that browsers give these spaces by themselves.
        (Some(c), None) => match c {
            '(' | ')' | '[' | ']' | '{' | '}' => Some((0, 0)),
            '+' | '\u{2212}' if !edge => Some((4, 4)),
            '=' | '<' | '>' | '\u{2260}' | '\u{2264}' | '\u{2265}' | '\u{2208}' | '\u{2192}'
            | '\u{2248}' | '\u{223c}' | '\u{2261}' => Some((5, 5)),
            _ => None,
        },
        _ => None,
    };
    let text = escape(text);
    if known == Some(around) {
        return format!("<mo{attributes}>{text}</mo>");
    }
    let (left, right) = (em(around.0), em(around.1));
    format!("<mo{attributes} lspace=\"{left}\" rspace=\"{right}\">{text}</mo>")
}

/// TeX's space between two pieces. In scripts (`small`) most are left out.
fn between(left: Class, right: Class, small: bool) -> u8 {
    use Class::*;
    let (space, always) = match (left, right) {
        (Ord | Op | Close | Inner, Op) | (Op, Ord) => (3, true),
        (Ord | Close | Inner, Bin) | (Bin, _) => (4, false),
        (Rel, Rel | Close | Punct) | (Open, _) => (0, true),
        (Punct, _) => (3, false),
        (_, Rel) | (Rel, _) => (5, false),
        (Inner, Ord | Open | Punct | Inner) | (Ord | Op | Close, Inner) => (3, false),
        _ => (0, true),
    };
    if small && !always { 0 } else { space }
}

/// Where a list of pieces is.
#[derive(Debug, Clone, Copy, Default)]
pub struct Place {
    /// In a script, or in a fraction that is small.
    pub small: bool,
    /// What is before it, for a `-` at its start: a sign, or between two
    /// things.
    pub after: Option<Class>,
    /// Whether the space after that is still to come.
    pub lead: bool,
}

/// The classes of `items`, with TeX's rule that an operator without
/// something at both sides is a sign of one thing.
fn classes(items: &[Item], after: Option<Class>) -> Vec<Class> {
    let mut classes: Vec<Class> = Vec::with_capacity(items.len());
    let mut last: Option<(Option<usize>, Class)> = after.map(|class| (None, class));
    for (at, item) in items.iter().enumerate() {
        let mut class = item.class;
        if matches!(item.shape, Shape::Space(_)) {
            classes.push(class);
            continue;
        }
        let before = last.map(|(_, class)| class);
        if class == Class::Bin && !matches!(before, Some(Class::Ord | Class::Close | Class::Inner))
        {
            class = Class::Ord;
        }
        if matches!(class, Class::Rel | Class::Close | Class::Punct)
            && let Some((Some(before), Class::Bin)) = last
        {
            classes[before] = Class::Ord;
        }
        classes.push(class);
        last = Some((Some(at), class));
    }
    // What a color is for, say, may go on in it.
    if let Some((Some(at), Class::Bin)) = last
        && matches!(items[at].shape, Shape::Sign(..))
    {
        classes[at] = Class::Ord;
    }
    classes
}

/// The class of the first of `items`, for what is before them.
pub fn first_class(items: &[Item], place: Place) -> Class {
    let classes = classes(items, place.after);
    let mut both = items.iter().zip(classes);
    both.find(|(item, _)| !matches!(item.shape, Shape::Space(_)))
        .map_or(Class::Ord, |(_, class)| class)
}

/// `items` as elements, with the spaces between them, and how many there
/// are.
pub fn row(items: &[Item], place: Place) -> (String, usize) {
    let classes = classes(items, place.after);
    // The pieces that are no spaces.
    let solid: Vec<usize> = (0..items.len())
        .filter(|at| !matches!(items[*at].shape, Shape::Space(_)))
        .collect();
    let mut left = vec![0u8; items.len()];
    let mut right = vec![0u8; items.len()];
    if let (Some(after), Some(first), true) = (place.after, solid.first(), place.lead) {
        left[*first] = between(after, classes[*first], place.small);
    }
    for pair in solid.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let space = between(classes[a], classes[b], place.small);
        if matches!(items[a].shape, Shape::Sign(..)) {
            right[a] = space;
        } else {
            left[b] = space;
        }
    }
    let (mut out, mut count) = (String::new(), 0);
    for (at, item) in items.iter().enumerate() {
        count += 1;
        match &item.shape {
            Shape::Sign(text, attributes) => {
                let edge = at == 0 || at + 1 == items.len();
                out.push_str(&sign(text, attributes, (left[at], right[at]), edge));
            }
            Shape::Element(element) | Shape::Space(element) => {
                if left[at] > 0 {
                    out.push_str(&space(em(left[at])));
                    count += 1;
                }
                out.push_str(element);
            }
        }
    }
    (out, count)
}

/// `items` as one element.
pub fn group(items: &[Item], place: Place) -> String {
    match row(items, place) {
        (one, 1) => one,
        (row, _) => format!("<mrow>{row}</mrow>"),
    }
}

/// A space of the width `width`, in CSS.
pub fn space(width: &str) -> String {
    format!("<mspace width=\"{width}\"/>")
}
