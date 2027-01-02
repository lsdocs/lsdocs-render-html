//! The command `fonts`: lists a site's fonts, or updates their versions in
//! the settings file.

use std::cmp::Ordering;
use std::ops::Range;
use std::path::Path;

use toml::de::{DeTable, DeValue};

use super::reference::Reference;
use super::source::{Fontsource, is_shipped};
use crate::Theme;

const USAGE: &str = "\
Lists the site's fonts, and which have newer versions.

Usage: lsdocs fonts [update]

  update    Write the newest versions into the settings file
";

/// A version that was written into the settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The font's family, as it is written there.
    pub family: String,
    /// The version before, if there was one.
    pub old: Option<String>,
    /// The newest version.
    pub new: String,
}

/// A font setting in the text of a settings file.
struct Written {
    setting: String,
    value: String,
    /// Where the value is in the text, with its quotes.
    at: Range<usize>,
}

/// The font settings `names` in the text of a settings file, in the order
/// of the text.
fn written(text: &str, names: &[String]) -> Result<Vec<Written>, String> {
    let table = DeTable::parse(text).map_err(|e| e.to_string())?;
    let settings = table.get_ref().get("theme_settings");
    let Some(DeValue::Table(settings)) = settings.map(|value| value.get_ref()) else {
        return Ok(Vec::new());
    };
    let mut written = Vec::new();
    for name in names {
        if let Some(value) = settings.get(name.as_str())
            && let DeValue::String(string) = value.get_ref()
        {
            written.push(Written {
                setting: name.clone(),
                value: string.to_string(),
                at: value.span(),
            });
        }
    }
    written.sort_by_key(|setting| setting.at.start);
    Ok(written)
}

/// `text`, a settings file, with the newest version in each font setting of
/// `names` that is a font of Fontsource, and what changed. Everything else
/// stays as it is. `newest` has the newest version of a family.
pub fn update_text(
    text: &str,
    names: &[String],
    newest: &dyn Fn(&str) -> Result<String, String>,
) -> Result<(String, Vec<Change>), String> {
    let (mut out, mut from) = (String::with_capacity(text.len()), 0);
    let mut changes = Vec::new();
    for setting in written(text, names)? {
        let error = |error: String| format!("{}: {error}", setting.setting);
        let Reference::Fontsource {
            family, version, ..
        } = Reference::parse(&setting.value).map_err(error)?
        else {
            continue;
        };
        let new = newest(&family).map_err(error)?;
        if version.as_deref().is_some_and(|old| !is_newer(&new, old)) {
            continue;
        }
        let literal = text.get(setting.at.clone()).unwrap_or_default();
        out.push_str(&text[from..setting.at.start]);
        out.push_str(&with_version(literal, &setting.value, &new));
        from = setting.at.end;
        changes.push(Change {
            family,
            old: version,
            new,
        });
    }
    out.push_str(&text[from..]);
    Ok((out, changes))
}

/// The string `literal`, which says `value`, with another version.
fn with_version(literal: &str, value: &str, version: &str) -> String {
    let family = value.rsplit_once('@').map_or(value, |(family, _)| family);
    let new = format!("{}@{version}", family.trim_end());
    match literal.split_once(value) {
        Some((before, after)) => format!("{before}{new}{after}"),
        // It has escapes.
        None => toml::Value::String(new).to_string(),
    }
}

/// Whether the version `new` comes after `old`.
fn is_newer(new: &str, old: &str) -> bool {
    let parts = |version: &str| {
        let version = version.split('+').next().unwrap_or_default();
        let (numbers, pre) = match version.split_once('-') {
            Some((numbers, pre)) => (numbers, Some(pre.to_owned())),
            None => (version, None),
        };
        let numbers: Option<Vec<u64>> = numbers.split('.').map(|n| n.parse().ok()).collect();
        numbers.map(|numbers| (numbers, pre))
    };
    match (parts(new), parts(old)) {
        (Some((new, new_pre)), Some((old, old_pre))) => match new.cmp(&old) {
            // `7.0.0` comes after `7.0.0-beta.1`.
            Ordering::Equal => new_pre.is_none() && old_pre.is_some(),
            order => order == Ordering::Greater,
        },
        // What is no version is none to keep.
        (_, old) => old.is_none(),
    }
}

/// The settings with fonts, one a line: the setting, the font, and what
/// there is to know. Also whether all that had to be asked was answered.
fn list(theme: &Theme, text: &str, net: &dyn Fontsource) -> Result<(String, bool), String> {
    let written = written(text, &theme.fonts)?;
    let mut complete = true;
    let mut rows = Vec::new();
    for name in &theme.fonts {
        let given = written.iter().find(|setting| setting.setting == *name);
        let default = theme.settings.get(name).and_then(toml::Value::as_str);
        let value = match given {
            Some(setting) => &setting.value,
            None => default.unwrap_or_default(),
        };
        let reference = Reference::parse(value).map_err(|e| format!("{name}: {e}"))?;
        let (font, about) = match reference {
            Reference::System => ("system".into(), "the reader's system fonts".into()),
            Reference::Name(font) => (font, "not part of the site".into()),
            Reference::Stylesheet(path) => (path, "of the project".into()),
            Reference::Fontsource {
                family,
                id,
                version,
            } => {
                let shipped = version
                    .as_deref()
                    .is_some_and(|version| is_shipped(theme, &id, version));
                let about = if given.is_none() && shipped {
                    "shipped with the theme".into()
                } else {
                    match (net.newest(&family), &version) {
                        (Err(error), _) => {
                            complete = false;
                            format!("newest version unknown: {}", error.message())
                        }
                        (Ok(newest), None) => format!("needs a version: {newest} is the newest"),
                        (Ok(newest), Some(version)) if is_newer(&newest, version) => {
                            format!("{newest} is out")
                        }
                        (Ok(_), Some(_)) => "up to date".into(),
                    }
                };
                let version = version.map(|version| format!(" {version}"));
                (format!("{family}{}", version.unwrap_or_default()), about)
            }
        };
        rows.push((name, font, about));
    }
    let width = |of: &dyn Fn(&(&String, String, String)) -> usize| rows.iter().map(of).max();
    let names = width(&|row| row.0.chars().count()).unwrap_or_default();
    let fonts = width(&|row| row.1.chars().count()).unwrap_or_default();
    let lines = rows
        .iter()
        .map(|(name, font, about)| format!("{name:names$}  {font:fonts$}  {about}\n"));
    Ok((lines.collect(), complete))
}

/// Runs the command for a site with this theme and the settings file
/// `file`. Returns what to print and the exit code, or what went wrong.
pub fn run(
    args: &[String],
    theme: &Theme,
    file: &Path,
    net: &dyn Fontsource,
) -> Result<(String, i32), String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let update = match args[..] {
        [] => false,
        ["update"] => true,
        ["-h" | "--help"] | ["update", "-h" | "--help"] => return Ok((USAGE.into(), 0)),
        _ => return Err(format!("unknown arguments: {}\n\n{USAGE}", args.join(" "))),
    };
    if theme.fonts.is_empty() {
        let message = format!("The theme `{}` has no settings for fonts.\n", theme.name);
        return Ok((message, 0));
    }
    let shown = file.display();
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("cannot read {shown}: {e}")),
    };
    if !update {
        let (lines, complete) = list(theme, &text, net).map_err(|e| format!("{shown}: {e}"))?;
        return Ok((lines, i32::from(!complete)));
    }
    let newest = |family: &str| net.newest(family).map_err(|e| e.message().to_owned());
    let (new, changes) =
        update_text(&text, &theme.fonts, &newest).map_err(|e| format!("{shown}: {e}"))?;
    if changes.is_empty() {
        return Ok(("No font in the settings has a newer version.\n".into(), 0));
    }
    std::fs::write(file, new).map_err(|e| format!("cannot write {shown}: {e}"))?;
    let lines = changes.iter().map(|change| {
        let old = change.old.as_deref().unwrap_or("no version");
        format!("{shown}: {} {old} -> {}\n", change.family, change.new)
    });
    Ok((lines.collect(), 0))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::super::source::Failure;
    use super::*;
    use std::path::PathBuf;

    /// Knows the newest versions of two fonts.
    struct Newest;
    impl Fontsource for Newest {
        fn whole_font(&self, _: &str, _: &str) -> Result<PathBuf, Failure> {
            Err(Failure::Failed("no command downloads a font".into()))
        }
        fn newest(&self, family: &str) -> Result<String, Failure> {
            match family {
                "Inter" | "Fira Code" => Ok("6.10.0".into()),
                _ => Err(Failure::Missing(format!("no family '{family}'"))),
            }
        }
    }

    fn newest(family: &str) -> Result<String, String> {
        Newest
            .newest(family)
            .map_err(|error| error.message().into())
    }

    fn names() -> Vec<String> {
        vec!["font_text".into(), "font_code".into()]
    }

    fn theme() -> Theme {
        crate::theme::load("default", Path::new(""), None).unwrap()
    }

    fn settings(label: &str, text: &str) -> PathBuf {
        let name = format!("lsdocs-font-command-{label}-{}", std::process::id());
        let file = std::env::temp_dir().join(name);
        std::fs::write(&file, text).unwrap();
        file
    }

    fn args(args: &[&str]) -> Vec<String> {
        args.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn versions_are_updated_in_place() {
        let text = "# fontsource:Inter@6.0.3 is what we had\r\n\
                    footer = \"fontsource:Inter@6.0.3\"\r\n\r\n\
                    [theme_settings] # \u{fc}\r\n\
                    font_code   =   'fontsource:Fira Code@6.9.1'\t# a comment: @6.0.3\r\n\
                    footer = \"fontsource:Inter@6.0.3\"\r\n\
                    font_text = \"fontsource:Inter@6.0.3\" # fontsource:Inter@6.0.3";
        let (new, changes) = update_text(text, &names(), &newest).unwrap();
        assert_eq!(
            new,
            text.replace("Code@6.9.1", "Code@6.10.0").replace(
                "font_text = \"fontsource:Inter@6.0.3\"",
                "font_text = \"fontsource:Inter@6.10.0\""
            )
        );
        let change = |family: &str, old: &str| Change {
            family: family.into(),
            old: Some(old.into()),
            new: "6.10.0".into(),
        };
        assert_eq!(
            changes,
            [change("Fira Code", "6.9.1"), change("Inter", "6.0.3")]
        );
        assert_eq!(update_text(&new, &names(), &newest).unwrap(), (new, vec![]));
    }

    /// The other ways to write a table and a string.
    #[test]
    fn other_forms_of_settings() {
        for (text, expected) in [
            (
                "theme_settings = { font_text = \"fontsource:Inter@6.0.3\", footer = \"\" }",
                "theme_settings = { font_text = \"fontsource:Inter@6.10.0\", footer = \"\" }",
            ),
            (
                "theme_settings.font_text = '''fontsource:Inter@6.0.3'''",
                "theme_settings.font_text = '''fontsource:Inter@6.10.0'''",
            ),
            (
                "theme_settings.font_text = \"fontsource:\\u0049nter@6.0.3\"",
                "theme_settings.font_text = \"fontsource:Inter@6.10.0\"",
            ),
            (
                "\u{feff}theme_settings.font_text = \"fontsource:Inter@6.0.3\"",
                "\u{feff}theme_settings.font_text = \"fontsource:Inter@6.10.0\"",
            ),
        ] {
            assert_eq!(update_text(text, &names(), &newest).unwrap().0, expected);
        }
    }

    #[test]
    fn a_missing_version_is_added() {
        for written in [
            "fontsource:Inter",
            "fontsource:Inter@",
            "fontsource:Inter @ ",
        ] {
            let text = format!("[theme_settings]\nfont_text = \"{written}\"\n");
            let (new, changes) = update_text(&text, &names(), &newest).unwrap();
            assert_eq!(
                new,
                "[theme_settings]\nfont_text = \"fontsource:Inter@6.10.0\"\n"
            );
            assert_eq!(changes[0].old, None);
        }
    }

    #[test]
    fn a_newer_version_than_the_newest_stays() {
        let update = |version: &str| {
            let text = format!("theme_settings.font_text = \"fontsource:Inter@{version}\"");
            !update_text(&text, &names(), &newest).unwrap().1.is_empty()
        };
        for version in ["6.10.0", "6.10.1", "7.0.0-beta.1", "6.10.0+build"] {
            assert!(!update(version), "{version}");
        }
        for version in ["6.9.99", "6.10.0-beta.1", "latest", "6"] {
            assert!(update(version), "{version}");
        }
    }

    #[test]
    fn a_family_that_is_not_found_changes_nothing() {
        let text = "[theme_settings]\nfont_text = \"fontsource:Inter@6.0.3\"\n\
                    font_code = \"fontsource:Nothing@1.0.0\"\n";
        let file = settings("missing", text);
        let error = run(&args(&["update"]), &theme(), &file, &Newest).unwrap_err();
        assert!(error.contains("font_code: no family 'Nothing'"), "{error}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    }

    #[test]
    fn update_writes_the_file() {
        let file = settings("update", "theme_settings.font_text = \"fontsource:Inter\"");
        let (out, code) = run(&args(&["update"]), &theme(), &file, &Newest).unwrap();
        assert_eq!(code, 0);
        assert!(out.ends_with(": Inter no version -> 6.10.0\n"), "{out}");
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(
            text,
            "theme_settings.font_text = \"fontsource:Inter@6.10.0\""
        );
        let (out, code) = run(&args(&["update"]), &theme(), &file, &Newest).unwrap();
        assert_eq!((out.contains("No font"), code), (true, 0));
    }

    #[test]
    fn list_shows_each_setting() {
        let list = |text: &str| {
            let file = settings("list", text);
            run(&[], &theme(), &file, &Newest).unwrap()
        };
        for (text, lines, code) in [
            (
                "theme_settings.font_text = \"fontsource:Inter@6.0.3\"",
                "font_text  Inter 6.0.3          6.10.0 is out\n\
                 font_code  Roboto Mono 6.0.1    shipped with the theme\n\
                 font_math  STIX Two Math 6.0.0  shipped with the theme\n",
                0,
            ),
            (
                "[theme_settings]\nfont_text = \"fontsource:Inter@6.10.0\"\nfont_code = \"a/b.css\"\nfont_math = \"system\"",
                "font_text  Inter 6.10.0  up to date\n\
                 font_code  a/b.css       of the project\n\
                 font_math  system        the reader's system fonts\n",
                0,
            ),
            (
                "[theme_settings]\nfont_text = \"system\"\nfont_code = \"Consolas\"\nfont_math = \"system\"",
                "font_text  system    the reader's system fonts\n\
                 font_code  Consolas  not part of the site\n\
                 font_math  system    the reader's system fonts\n",
                0,
            ),
            (
                "[theme_settings]\nfont_text = \"fontsource:Inter\"\nfont_code = \"fontsource:No@1.0\"\nfont_math = \"system\"",
                "font_text  Inter   needs a version: 6.10.0 is the newest\n\
                 font_code  No 1.0  newest version unknown: no family 'No'\n\
                 font_math  system  the reader's system fonts\n",
                1,
            ),
        ] {
            assert_eq!(list(text), (lines.to_owned(), code));
        }
        // No settings file, and a theme without fonts.
        let none = Path::new("none.toml");
        let (lines, _) = run(&[], &theme(), none, &Newest).unwrap();
        assert_eq!(lines.matches("shipped with the theme").count(), 3);
        let plain = crate::theme::load("plain", Path::new(""), None).unwrap();
        let (lines, code) = run(&[], &plain, none, &Newest).unwrap();
        assert!(lines.contains("`plain` has no") && code == 0, "{lines}");
    }

    #[test]
    fn unknown_arguments_are_an_error() {
        for wrong in [&["upgrade"][..], &["update", "Inter"], &["--all"]] {
            let error = run(&args(wrong), &theme(), Path::new("x"), &Newest).unwrap_err();
            assert!(error.contains(&wrong.join(" ")), "{error}");
            assert!(error.contains("Usage: lsdocs fonts"), "{error}");
        }
        let (help, code) = run(&args(&["--help"]), &theme(), Path::new("x"), &Newest).unwrap();
        assert!(help.contains("Usage: lsdocs fonts") && code == 0);
    }
}
