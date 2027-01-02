//! The fonts of a theme: settings that name a font, and the files it has.
//!
//! Every font with files is a stylesheet with `@font-face` rules beside the
//! files it names: one that the theme ships, one from Fontsource, or one of
//! the project.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lsdocs_plugin_sdk::fonts::command::Preset;
use lsdocs_plugin_sdk::fonts::{self as sdk, Fontsource, Invalid, Kind, Reference, in_css};
use lsdocs_plugin_sdk::html::escape;
use lsdocs_plugin_sdk::relative_path;

use crate::assets::OutputFile;
use crate::{Json, PLUGIN_CSS, Theme};
use source::Font;

pub mod source;

/// What a setting says, with what to write into the settings of a site if it
/// says nothing of use.
fn parse(text: &str) -> Result<Reference, String> {
    Reference::parse(text).map_err(|error| match error {
        Invalid::Empty => format!("{error}: write `system` for the fonts of the reader's system"),
        Invalid::Address(text) => format!(
            "`{text}` is an address: a stylesheet of another site goes into `extra_css`, \
             and the font's name here"
        ),
        error => error.to_string(),
    })
}

/// Runs the command `fonts` for a site with this theme and the settings file
/// `file`. Returns what to print and the exit code, or what went wrong.
pub(crate) fn command(
    args: &[String],
    theme: &Theme,
    file: &Path,
    net: &dyn Fontsource,
) -> Result<(String, i32), String> {
    if theme.fonts.is_empty() && (args.is_empty() || args == ["update"]) {
        let message = format!("The theme `{}` has no settings for fonts.\n", theme.name);
        return Ok((message, 0));
    }
    let settings: Vec<(String, Preset)> = theme
        .fonts
        .iter()
        .map(|name| {
            let value = theme.settings.get(name).and_then(toml::Value::as_str);
            let value = value.unwrap_or_default().to_owned();
            let shipped = matches!(
                Reference::parse(&value),
                Ok(Reference::Fontsource { id, version: Some(version), .. })
                    if source::is_shipped(theme, &id, &version)
            );
            (name.clone(), Preset::Setting { value, shipped })
        })
        .collect();
    let fonts = sdk::command::Fonts {
        output: "site",
        settings: &settings,
        table: Some("theme_settings"),
        file,
        kind: Kind::Variable,
        parse: &parse,
        net,
    };
    fonts.run(args)
}

/// The fonts in use.
#[derive(Debug, Default)]
pub(crate) struct Fonts {
    /// Their files, each once.
    pub files: Vec<OutputFile>,
    /// What the author should know.
    pub warnings: Vec<String>,
    /// The output paths of their stylesheets, each once.
    stylesheets: Vec<String>,
    /// That of the file to load early: of the text font.
    preload: Option<String>,
}

impl Fonts {
    /// Finds the fonts that the theme's settings `values` name, and puts
    /// there what templates see: the font's name, for a text between quotes
    /// in CSS. `given` is what the site set, in `file`, for messages.
    pub fn find(
        theme: &Theme,
        values: &mut Json,
        given: Option<&Json>,
        file: &str,
        root: &Path,
        net: &dyn Fontsource,
    ) -> Result<Self, String> {
        let mut fonts = Self::default();
        let mut found: Vec<(Reference, Font)> = Vec::new();
        for (index, setting) in theme.fonts.iter().enumerate() {
            let Some(value) = values.get_mut(setting) else {
                continue;
            };
            let error = |error: String| {
                if given.is_some_and(|given| given.get(setting).is_some()) {
                    format!("{file}: {setting}: {error}")
                } else {
                    format!("theme `{}`: theme.toml: {setting}: {error}", theme.name)
                }
            };
            let reference = parse(value.as_str().unwrap_or_default()).map_err(error)?;
            let font = match found.iter().find(|(other, _)| *other == reference) {
                Some((_, font)) => font.clone(),
                None => {
                    let font = source::find(&reference, theme, root, net).map_err(error)?;
                    fonts.warnings.extend(font.warnings.iter().cloned());
                    found.push((reference, font.clone()));
                    font
                }
            };
            *value = in_css(&font.name).into();
            if index == 0 {
                fonts.preload = font.preload;
            }
            if let Some(sheet) = font.files.first()
                && !fonts.stylesheets.contains(&sheet.path)
            {
                fonts.stylesheets.push(sheet.path.clone());
            }
            for file in font.files {
                if !fonts.files.contains(&file) {
                    fonts.files.push(file);
                }
            }
        }
        Ok(fonts)
    }

    /// `html`, a page rendered from the source `source`, with the links to
    /// the fonts: where the stylesheets of plugins go, before them.
    pub fn link(&self, mut html: String, source: &str) -> String {
        let url = |path: &str| escape(&relative_path(source, path));
        let mut links = String::new();
        if let Some(file) = &self.preload {
            // Fonts are fetched without credentials, even from the site.
            links.push_str(&format!(
                "<link rel=\"preload\" href=\"{}\" as=\"font\" type=\"font/woff2\" crossorigin>\n",
                url(file)
            ));
        }
        for sheet in &self.stylesheets {
            links.push_str(&format!(
                "<link rel=\"stylesheet\" href=\"{}\">\n",
                url(sheet)
            ));
        }
        let end = html.find("</head>").unwrap_or(html.len());
        let at = html[..end].find(PLUGIN_CSS).unwrap_or(end);
        html.insert_str(at, &links);
        html
    }
}

/// The theme's assets without the fonts it ships, which are in the output
/// only if a setting names them.
pub(crate) fn other_assets(theme: &Theme) -> BTreeMap<String, Vec<u8>> {
    let is_font = |path: &str| {
        let font = path
            .strip_prefix("fonts/")
            .and_then(|path| path.split('/').next()?.split_once('@'));
        !theme.fonts.is_empty()
            && font.is_some_and(|(id, version)| source::is_shipped(theme, id, version))
    };
    let others = theme.assets.iter().filter(|(path, _)| !is_font(path));
    others
        .map(|(path, bytes)| (path.clone(), bytes.clone()))
        .collect()
}

/// The files of the project that the fonts are read from, with the site's
/// settings for the theme or its defaults.
pub(crate) fn watched(theme: &Theme, given: Option<&Json>, root: &Path) -> Vec<PathBuf> {
    let setting = |name: &String| {
        let given = given.and_then(|given| given.get(name)?.as_str());
        given.or_else(|| theme.settings.get(name)?.as_str())
    };
    theme
        .fonts
        .iter()
        .filter_map(setting)
        .filter_map(|text| Reference::parse(text).ok())
        .flat_map(|reference| sdk::watched(&reference, root))
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::{Options, Prepared, link_assets, render_page, theme};
    use lsdocs_plugin_sdk::doctree::Document;
    use lsdocs_plugin_sdk::fonts::{Failure, Offline};
    use lsdocs_plugin_sdk::protocol::SiteInfo;
    use serde_json::json;

    fn project(label: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("lsdocs-font-pages-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for name in ["a", "b"] {
            write(
                &root.join(format!("fonts/{name}.css")),
                &format!("@font-face{{font-family:{name};src:url({name}.woff2)}}"),
            );
            write(&root.join(format!("fonts/{name}.woff2")), name);
        }
        root
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn prepared(root: &Path, settings: Json) -> Result<Prepared, String> {
        let theme = theme::load("default", Path::new(""), None).unwrap();
        Prepared::with_fonts(
            &theme,
            Some(&settings),
            "html/settings.toml",
            root,
            &Offline,
        )
    }

    /// A page in a directory, as the plugin writes it.
    fn page(prepared: &Prepared) -> String {
        let doc = Document::new("guide/a.md");
        let options = Options::default();
        let html = render_page(prepared.env(), &doc, &SiteInfo::default(), &options).unwrap();
        link_assets(prepared.fonts.link(html, &doc.source), &doc.source, &[])
    }

    fn font_files(prepared: &Prepared) -> Vec<String> {
        let files = prepared.files();
        let paths = files.iter().map(|file| file.path.clone());
        paths.filter(|path| path.contains("/fonts/")).collect()
    }

    /// A theme that ships two fonts.
    fn shipping(root: &Path) -> Theme {
        write(
            &root.join("mine/theme.toml"),
            "fonts = [\"text\"]\n[settings]\ntext = \"fontsource:One@1.0.0\"",
        );
        write(&root.join("mine/templates/page.html"), "[{{ theme.text }}]");
        for id in ["one", "two"] {
            let dir = root.join(format!("mine/assets/fonts/{id}@1.0.0"));
            let css = format!("@font-face{{font-family:{id};src:url(files/{id}.woff2)}}");
            write(&dir.join(format!("{id}.css")), &css);
            write(&dir.join(format!("files/{id}.woff2")), id);
            write(&dir.join("LICENSE"), "OFL");
        }
        theme::load("mine", root, None).unwrap()
    }

    #[test]
    fn only_fonts_in_use_are_written() {
        let root = project("use");
        let theme = shipping(&root);
        let prepared = Prepared::new(&theme, None, "f").unwrap();
        let files = font_files(&prepared);
        assert_eq!(files.len(), 3, "{files:?}");
        assert!(files.iter().all(|path| path.contains("one@1.0.0")));
        assert!(page(&prepared).starts_with("[one]<link rel=\"preload\""));

        let system = json!({"text": "system"});
        let prepared = Prepared::new(&theme, Some(&system), "f").unwrap();
        assert_eq!(font_files(&prepared), [""; 0]);
        assert_eq!(page(&prepared), "[]");
    }

    /// Without `fonts`, a theme's assets are as they are, wherever.
    #[test]
    fn a_theme_without_fonts_is_as_before() {
        let root = project("without");
        let mut theme = shipping(&root);
        theme.fonts.clear();
        let prepared = Prepared::new(&theme, None, "f").unwrap();
        assert_eq!(font_files(&prepared).len(), 6);
        assert_eq!(page(&prepared), "[fontsource:One@1.0.0]");
    }

    #[test]
    fn one_font_for_both_settings_is_written_once() {
        let root = project("both");
        let both =
            json!({"font_text": "fonts/a.css", "font_code": "fonts/a.css", "font_math": "system"});
        let prepared = prepared(&root, both).unwrap();
        assert_eq!(font_files(&prepared).len(), 2);
        let html = page(&prepared);
        assert_eq!(html.matches("/fonts/a/a.").count(), 2, "{html}");
        for setting in ["text: \"a\", var(", "code: \"a\", var("] {
            assert!(html.contains(setting), "no {setting} in {html}");
        }
    }

    #[test]
    fn links_to_the_fonts() {
        let root = project("links");
        let prepared = prepared(
            &root,
            json!({
                "font_text": "fonts/a.css",
                "font_code": "fonts/b.css",
                "extra_css": ["extra.css"],
            }),
        )
        .unwrap();
        let html = page(&prepared);
        // After the theme's and before the site's, in the order of the
        // settings. Only the text font is loaded early.
        let parts = [
            "/theme.",
            "<link rel=\"preload\" href=\"../_lsdocs/fonts/a/a.",
            ".woff2\" as=\"font\" type=\"font/woff2\" crossorigin>",
            "<link rel=\"stylesheet\" href=\"../_lsdocs/fonts/a/a.",
            "<link rel=\"stylesheet\" href=\"../_lsdocs/fonts/b/b.",
            "../extra.css",
        ];
        let mut rest = html.as_str();
        for part in parts {
            assert!(rest.contains(part), "no {part} in {rest}");
            rest = rest.split_once(part).unwrap().1;
        }
        assert_eq!(html.matches("rel=\"preload\"").count(), 1);

        // Every file that is linked, or named by a font, is there.
        let files = prepared.files();
        let has = |path: &str| files.iter().any(|file| file.path == path);
        let linked = html.split("href=\"../_lsdocs/").skip(1);
        for path in linked.map(|rest| rest.split('"').next().unwrap()) {
            assert!(has(&format!("_lsdocs/{path}")), "{path}");
        }
        for file in files.iter().filter(|file| file.path.contains("/fonts/")) {
            let css = String::from_utf8_lossy(&file.output);
            for url in css.split("url(\"").skip(1) {
                let dir = file.path.rsplit_once('/').unwrap().0;
                let url = url.split('"').next().unwrap();
                assert!(has(&format!("{dir}/{url}")), "{url}");
            }
        }
    }

    /// Without settings, a site has the fonts that the theme ships, and
    /// nothing is asked of a network.
    #[test]
    fn default_build_needs_no_network() {
        let prepared = prepared(Path::new("x"), json!({})).unwrap();
        let files = font_files(&prepared);
        let count = |end: &str| files.iter().filter(|path| path.ends_with(end)).count();
        assert_eq!((count(".woff2"), count(".txt"), count(".css")), (35, 3, 3));
        assert_eq!(files.len(), 41);
        let html = page(&prepared);
        for part in [
            "text: \"Roboto Variable\", var(",
            "code: \"Roboto Mono Variable\", var(",
            "math: \"STIX Two Math\", math;",
            "/stix-two-math.",
            "<link rel=\"preload\" href=\"../_lsdocs/fonts/roboto@6.0.1/roboto-latin-wght-normal.",
        ] {
            assert!(html.contains(part), "no {part} in {html}");
        }
    }

    /// The font for formulas is large: without it, no page names it.
    #[test]
    fn formulas_in_a_font_of_the_system() {
        let prepared = prepared(Path::new("x"), json!({"font_math": "system"})).unwrap();
        assert_eq!(font_files(&prepared).len(), 38);
        let html = page(&prepared);
        assert!(
            !html.contains("--lsd-font-math") && !html.contains("stix"),
            "{html}"
        );
    }

    #[test]
    fn names_are_escaped() {
        let prepared = prepared(Path::new("x"), json!({"font_text": "a\"b<c\\d\n"})).unwrap();
        let html = page(&prepared);
        let text = r#"--lsd-font-text: "a\22 b\3c c\5c d", var("#;
        assert!(html.contains(text), "{html}");
    }

    #[test]
    fn a_bad_font_names_the_file_and_the_setting() {
        for (font, part) in [
            ("", "it is empty: write `system`"),
            ("https://example.com/a.css", "goes into `extra_css`"),
            ("fonts/none.css", "none.css"),
            ("fontsource:Inter@6.0.3", "cannot download"),
        ] {
            let error = prepared(Path::new("x"), json!({"font_code": font})).unwrap_err();
            let start = "html/settings.toml: font_code: ";
            assert!(error.starts_with(start) && error.contains(part), "{error}");
        }
        // One that the site did not write is the theme's.
        let root = project("bad");
        let mut theme = shipping(&root);
        theme.settings.insert("text".into(), "".into());
        let error = Prepared::new(&theme, None, "html/settings.toml").unwrap_err();
        assert!(
            error.starts_with("theme `mine`: theme.toml: text: "),
            "{error}"
        );
    }

    #[test]
    fn a_stylesheet_and_its_files_are_watched() {
        let root = project("watch");
        let theme = theme::load("default", Path::new(""), None).unwrap();
        let given = json!({"font_text": "fonts/a.css", "font_code": "Fira Code"});
        let paths = watched(&theme, Some(&given), &root);
        let files = ["a.css", "LICENSE", "a.woff2"].map(|name| root.join("fonts").join(name));
        assert_eq!(paths, files);
        assert!(watched(&theme, None, &root).is_empty());

        // A theme's own default is read as well.
        let mut theme = shipping(&root);
        let default = "fonts/a.css".to_owned();
        theme.settings.insert("text".into(), default.into());
        assert_eq!(watched(&theme, None, &root), files);
        let given = json!({"text": "system"});
        assert!(watched(&theme, Some(&given), &root).is_empty());
    }

    /// Knows the newest version of one font.
    struct Newest;
    impl Fontsource for Newest {
        fn whole_font(&self, _: &str, _: &str, _: Kind) -> Result<PathBuf, Failure> {
            Err(Failure::Failed("no command downloads a font".into()))
        }
        fn newest(&self, family: &str, kind: Kind) -> Result<String, Failure> {
            assert_eq!((family, kind), ("Inter", Kind::Variable));
            Ok("6.10.0".into())
        }
    }

    #[test]
    fn the_command() {
        let root = project("command");
        let file = root.join("settings.toml");
        write(
            &file,
            "theme_settings.font_text = \"fontsource:Inter@6.0.3\"",
        );
        let theme = theme::load("default", Path::new(""), None).unwrap();
        let run = |args: &[&str], theme: &Theme| {
            let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
            command(&args, theme, &file, &Newest).unwrap()
        };
        let lines = "font_text  Inter 6.0.3          6.10.0 is out\n\
                     font_code  Roboto Mono 6.0.1    shipped with the theme\n\
                     font_math  STIX Two Math 6.0.0  shipped with the theme\n";
        assert_eq!(run(&[], &theme), (lines.to_owned(), 0));
        let (out, _) = run(&["update"], &theme);
        assert!(out.ends_with(": Inter 6.0.3 -> 6.10.0\n"), "{out}");
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(
            text,
            "theme_settings.font_text = \"fontsource:Inter@6.10.0\""
        );

        let plain = theme::load("plain", Path::new(""), None).unwrap();
        for args in [&[][..], &["update"]] {
            let (out, code) = run(args, &plain);
            assert!(out.contains("`plain` has no") && code == 0, "{out}");
        }
        for theme in [&theme, &plain] {
            assert!(run(&["--help"], theme).0.contains("the site's fonts"));
        }
    }
}
