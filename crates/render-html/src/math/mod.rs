//! LaTeX math as MathML. It knows nothing of documents: text in, text out.
//!
//! [`lex`] makes tokens and replaces macros, [`parse`] makes the pieces of
//! the formula, and [`write`] puts TeX's spaces between them. Every command
//! that is not known is an error, and no part of a formula is left out
//! without a word. A macro holds from its definition to the end of the
//! formula, also if a group defines it.

mod lex;
mod parse;
mod symbols;
mod write;

#[cfg(test)]
mod tests;

pub use lex::Macros;

use lsdocs_plugin_sdk::html::escape;

/// A formula as MathML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Formula {
    /// The element `math`, with the LaTeX as its annotation.
    pub mathml: String,
    /// Its number (`\tag`), as HTML with its parentheses.
    pub tag: Option<String>,
}

/// Converts `tex`, which has no delimiters. An error says what is wrong, for
/// a message.
pub fn convert(tex: &str, display: bool, macros: &Macros) -> Result<Formula, String> {
    let (content, tag) = parse::formula(tex, display, macros)?;
    let display = if display { " display=\"block\"" } else { "" };
    Ok(Formula {
        mathml: format!(
            "<math{display}><semantics>{content}<annotation encoding=\"application/x-tex\">{}\
             </annotation></semantics></math>",
            escape(tex.trim())
        ),
        tag,
    })
}
