//! What a font setting says.

/// The start of a setting for a font of Fontsource.
pub const PREFIX: &str = "fontsource:";

/// A font, as a setting names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reference {
    /// `fontsource:<family>@<version>`.
    Fontsource {
        /// The family as written: its name or its id.
        family: String,
        /// Its id (`roboto-mono`).
        id: String,
        /// None if it is missing, which is an error that says what to write.
        version: Option<String>,
    },
    /// A stylesheet of the project, relative to `lsdocs.toml`.
    Stylesheet(String),
    /// The reader's system fonts.
    System,
    /// The name of a font that the reader has, or that `extra_css` loads.
    Name(String),
}

impl Reference {
    /// Reads a setting. Errors go after the setting's name.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("it is empty: write `system` for the fonts of the reader's system".into());
        }
        let start = text.get(..PREFIX.len());
        if start.is_some_and(|start| start.eq_ignore_ascii_case(PREFIX)) {
            let font = &text[PREFIX.len()..];
            let (family, version) = font.rsplit_once('@').unwrap_or((font, ""));
            let (family, version) = (family.trim(), version.trim());
            if family.is_empty() {
                return Err(format!(
                    "`{text}` names no font: write `{PREFIX}<family>@<version>`, \
                     e.g. `{PREFIX}Inter@6.0.3`"
                ));
            }
            return Ok(Self::Fontsource {
                family: family.to_owned(),
                id: fontsource_downloader::family_id(family),
                version: (!version.is_empty()).then(|| version.to_owned()),
            });
        }
        if text.contains("://") || text.starts_with("//") {
            return Err(format!(
                "`{text}` is an address: a stylesheet of another site goes into `extra_css`, \
                 and the font's name here"
            ));
        }
        let lower = text.to_ascii_lowercase();
        if [".woff2", ".woff", ".ttf", ".otf", ".eot"]
            .iter()
            .any(|end| lower.ends_with(end))
        {
            return Err(format!(
                "`{text}` is a font file: write a stylesheet with a `@font-face` rule for it, \
                 and the stylesheet's path here"
            ));
        }
        if text.contains('@') {
            return Err(format!(
                "`{text}` has a version: write `{PREFIX}{text}` for a font of Fontsource"
            ));
        }
        Ok(if lower == "system" {
            Self::System
        } else if lower.ends_with(".css") {
            Self::Stylesheet(text.to_owned())
        } else {
            Self::Name(text.to_owned())
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn references() {
        let fontsource = |family: &str, id: &str, version: Option<&str>| Reference::Fontsource {
            family: family.into(),
            id: id.into(),
            version: version.map(Into::into),
        };
        for (text, expected) in [
            (
                "fontsource:Inter@6.0.3",
                fontsource("Inter", "inter", Some("6.0.3")),
            ),
            (
                " fontsource: Roboto Mono @ 6.0.1 ",
                fontsource("Roboto Mono", "roboto-mono", Some("6.0.1")),
            ),
            (
                "fontsource:roboto-mono@6.0.1",
                fontsource("roboto-mono", "roboto-mono", Some("6.0.1")),
            ),
            ("fontsource:Inter", fontsource("Inter", "inter", None)),
            ("fontsource:Inter@", fontsource("Inter", "inter", None)),
            ("Fontsource:Inter", fontsource("Inter", "inter", None)),
            (
                "fonts/mono.css",
                Reference::Stylesheet("fonts/mono.css".into()),
            ),
            ("Mono.CSS", Reference::Stylesheet("Mono.CSS".into())),
            ("system", Reference::System),
            ("System", Reference::System),
            ("Comic Sans MS", Reference::Name("Comic Sans MS".into())),
        ] {
            assert_eq!(Reference::parse(text).unwrap(), expected, "{text}");
        }
        for (text, part) in [
            ("", "`system`"),
            ("  ", "`system`"),
            ("fontsource:", "`fontsource:Inter@"),
            ("fontsource:@6.0.3", "`fontsource:Inter@"),
            ("https://example.com/a.css", "`extra_css`"),
            ("fonts/Inter.WOFF2", "`@font-face`"),
            ("Inter.ttf", "`@font-face`"),
            ("Roboto@6.0.1", "`fontsource:Roboto@6.0.1`"),
            ("//example.com/a.css", "`extra_css`"),
        ] {
            let error = Reference::parse(text).unwrap_err();
            assert!(error.contains(part), "{text}: {error}");
        }
    }
}
