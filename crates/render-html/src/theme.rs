//! Themes: loading one (built in, or a directory), layering overrides on
//! it, and checking a site's settings for it against its `theme.toml`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// A loaded theme.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Theme {
    /// The theme as named in the settings (a built-in name, or a directory).
    pub name: String,
    /// Templates, by path under `templates/` (`page.html`). Each of the
    /// theme's own templates is also there as `theme/<path>`, so an
    /// override can extend the template it replaces.
    pub templates: BTreeMap<String, String>,
    /// Assets, by path under `assets/` (`js/main.js`).
    pub assets: BTreeMap<String, Vec<u8>>,
    /// The `[settings]` of `theme.toml`: each setting's default.
    pub settings: toml::Table,
    /// `search` in `theme.toml`: whether the theme uses the search index
    /// (`_lsdocs/search.json`), so it is written.
    pub search: bool,
    /// `fonts` in `theme.toml`: the settings that name fonts (see
    /// [`crate::fonts`]), that of the text first.
    pub fonts: Vec<String>,
}

/// The built-in themes, embedded by `build.rs`.
mod built_in {
    include!(concat!(env!("OUT_DIR"), "/themes.rs"));
}

impl Theme {
    /// A digest of the theme (its files and its defaults), for cache keys.
    pub fn digest(&self) -> String {
        let mut hasher = blake3::Hasher::new();
        let mut add = |bytes: &[u8]| {
            hasher.update(&(bytes.len() as u64).to_le_bytes());
            hasher.update(bytes);
        };
        add(self.name.as_bytes());
        for (path, text) in &self.templates {
            add(path.as_bytes());
            add(text.as_bytes());
        }
        for (path, bytes) in &self.assets {
            add(path.as_bytes());
            add(bytes);
        }
        add(self.settings.to_string().as_bytes());
        add(&[u8::from(self.search)]);
        add(self.fonts.join(" ").as_bytes());
        hasher.finalize().to_hex()[..16].to_owned()
    }

    /// Adds a file of a theme's directory (`templates/...` or
    /// `assets/...`; others are left out). `original` says the file is the
    /// theme's own, not an override's.
    fn add(&mut self, path: &str, bytes: Vec<u8>, original: bool) -> Result<(), String> {
        if let Some(name) = path.strip_prefix("templates/") {
            let text =
                String::from_utf8(bytes).map_err(|_| format!("template {path} is not UTF-8"))?;
            if original {
                self.templates.insert(format!("theme/{name}"), text.clone());
            }
            self.templates.insert(name.to_owned(), text);
        } else if let Some(name) = path.strip_prefix("assets/") {
            self.assets.insert(name.to_owned(), bytes);
        }
        Ok(())
    }
}

/// The built-in themes' names.
pub fn built_in_names() -> Vec<&'static str> {
    built_in::BUILT_IN.iter().map(|(name, _)| *name).collect()
}

/// Loads `spec`, a built-in theme's name or else a directory relative to
/// `root`, then layers `overrides` (a directory relative to `root`, of
/// `templates/` and `assets/`) on it, file by file.
pub fn load(spec: &str, root: &Path, overrides: Option<&Path>) -> Result<Theme, String> {
    let mut theme = Theme {
        name: spec.to_owned(),
        ..Theme::default()
    };
    let files = match built_in::BUILT_IN.iter().find(|(name, _)| *name == spec) {
        Some((_, files)) => files
            .iter()
            .map(|(path, bytes)| ((*path).to_owned(), bytes.to_vec()))
            .collect(),
        None => {
            let dir = root.join(spec);
            if !dir.is_dir() {
                return Err(format!(
                    "theme `{spec}` is neither a built-in theme ({}) nor a directory ({})",
                    built_in_names().join(", "),
                    dir.display()
                ));
            }
            let manifest = dir.join("theme.toml");
            if !manifest.is_file() {
                return Err(format!(
                    "theme `{spec}`: {} has no theme.toml",
                    dir.display()
                ));
            }
            let mut files = vec![(
                "theme.toml".to_owned(),
                std::fs::read(&manifest)
                    .map_err(|e| format!("cannot read {}: {e}", manifest.display()))?,
            )];
            read_files(&dir, &mut files)?;
            files
        }
    };
    for (path, bytes) in files {
        if path == "theme.toml" {
            let manifest = manifest(spec, &bytes)?;
            theme.settings = manifest.settings;
            theme.search = manifest.search;
            theme.fonts = manifest.fonts;
        } else {
            theme.add(&path, bytes, true)?;
        }
    }
    if let Some(overrides) = overrides {
        let dir = root.join(overrides);
        if !dir.is_dir() {
            return Err(format!(
                "the theme overrides {} are not a directory",
                dir.display()
            ));
        }
        let mut files = Vec::new();
        read_files(&dir, &mut files)?;
        for (path, bytes) in files {
            theme.add(&path, bytes, false)?;
        }
    }
    if !theme.templates.contains_key("page.html") {
        return Err(format!("theme `{spec}` has no templates/page.html"));
    }
    Ok(theme)
}

/// What `theme.toml` declares. It may have no other keys.
struct Manifest {
    settings: toml::Table,
    /// Default: false.
    search: bool,
    /// Names of settings whose defaults are strings. Default: none.
    fonts: Vec<String>,
}

/// Reads a `theme.toml`.
fn manifest(spec: &str, bytes: &[u8]) -> Result<Manifest, String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| format!("theme `{spec}`: theme.toml is not UTF-8"))?;
    let mut table: toml::Table =
        toml::from_str(text).map_err(|e| format!("theme `{spec}`: theme.toml: {e}"))?;
    let settings = match table.remove("settings") {
        None => toml::Table::new(),
        Some(toml::Value::Table(settings)) => settings,
        Some(_) => {
            return Err(format!(
                "theme `{spec}`: theme.toml: `settings` must be a table"
            ));
        }
    };
    let search = match table.remove("search") {
        None => false,
        Some(toml::Value::Boolean(search)) => search,
        Some(_) => {
            return Err(format!(
                "theme `{spec}`: theme.toml: `search` must be a boolean"
            ));
        }
    };
    let fonts = match table.remove("fonts") {
        None => Some(Vec::new()),
        Some(toml::Value::Array(names)) => names
            .iter()
            .map(|name| name.as_str().map(str::to_owned))
            .collect(),
        Some(_) => None,
    };
    let Some(fonts) = fonts else {
        return Err(format!(
            "theme `{spec}`: theme.toml: `fonts` must be an array of names of settings"
        ));
    };
    if let Some(name) = fonts
        .iter()
        .find(|name| !settings.get(*name).is_some_and(toml::Value::is_str))
    {
        return Err(format!(
            "theme `{spec}`: theme.toml: `fonts` names `{name}`, which is no setting \
             with a string"
        ));
    }
    if let Some(key) = table.keys().next() {
        return Err(format!(
            "theme `{spec}`: theme.toml: unknown key `{key}` (known: fonts, search, settings)"
        ));
    }
    if let Some((key, _)) = settings.iter().find(|(_, value)| value.is_datetime()) {
        return Err(format!(
            "theme `{spec}`: theme.toml: setting `{key}` is a date, which settings cannot be"
        ));
    }
    Ok(Manifest {
        settings,
        search,
        fonts,
    })
}

/// What the theme is read from, so a change to any of it can reload the
/// theme: for a directory theme (and for the overrides), the directory,
/// its `theme.toml`, its `templates` and `assets` directories (whether or
/// not they exist) and everything in them, as absolute paths. Directories
/// are listed so a watcher sees files added or removed. None for a
/// built-in theme without overrides.
pub fn watched(spec: &str, root: &Path, overrides: Option<&Path>) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            let is_dir = path.is_dir();
            out.push(path.clone());
            if is_dir {
                walk(&path, out);
            }
        }
    }
    let mut dirs = Vec::new();
    if !built_in::BUILT_IN.iter().any(|(name, _)| *name == spec) {
        dirs.push((root.join(spec), true));
    }
    if let Some(overrides) = overrides {
        dirs.push((root.join(overrides), false));
    }
    let mut out = Vec::new();
    for (dir, is_theme) in dirs {
        let dir = std::path::absolute(&dir).unwrap_or(dir);
        out.push(dir.clone());
        if is_theme {
            out.push(dir.join("theme.toml"));
        }
        for sub in ["templates", "assets"] {
            let sub = dir.join(sub);
            out.push(sub.clone());
            walk(&sub, &mut out);
        }
    }
    out
}

/// Every file under `dir`'s `templates/` and `assets/`, as
/// `templates/<path>` and `assets/<path>`.
fn read_files(dir: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
        let cannot = |e: std::io::Error| format!("cannot read {}: {e}", dir.display());
        let mut paths = Vec::new();
        for entry in std::fs::read_dir(dir).map_err(cannot)? {
            paths.push(entry.map_err(cannot)?.path());
        }
        paths.sort();
        for path in paths {
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                return Err(format!("{}: file names must be UTF-8", path.display()));
            };
            let rel = format!("{prefix}/{name}");
            if path.is_dir() {
                walk(&path, &rel, out)?;
            } else {
                let bytes = std::fs::read(&path)
                    .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
                out.push((rel, bytes));
            }
        }
        Ok(())
    }
    for sub in ["templates", "assets"] {
        let path = dir.join(sub);
        if path.is_dir() {
            walk(&path, sub, out)?;
        }
    }
    Ok(())
}

/// What a setting's default says its values must be.
fn kind(value: &toml::Value) -> &'static str {
    match value {
        toml::Value::String(_) => "a string",
        toml::Value::Integer(_) => "an integer",
        toml::Value::Float(_) => "a number",
        toml::Value::Boolean(_) => "a boolean",
        toml::Value::Array(_) => "an array",
        toml::Value::Table(_) => "a table",
        toml::Value::Datetime(_) => "a date",
    }
}

/// Whether `value` is of the kind of the default `default`.
fn same_kind(default: &toml::Value, value: &Value) -> bool {
    match default {
        toml::Value::String(_) => value.is_string(),
        toml::Value::Integer(_) => value.is_i64() || value.is_u64(),
        toml::Value::Float(_) => value.is_number(),
        toml::Value::Boolean(_) => value.is_boolean(),
        toml::Value::Array(_) => value.is_array(),
        toml::Value::Table(_) => value.is_object(),
        toml::Value::Datetime(_) => false,
    }
}

/// The theme's settings for templates: its defaults, with `given` (the
/// site's `theme_settings`) on top. A setting the theme does not declare,
/// or one of another kind than its default, is an error naming `file`.
pub fn settings(
    defaults: &toml::Table,
    given: Option<&Value>,
    file: &str,
) -> Result<Value, String> {
    let mut merged = serde_json::to_value(defaults).map_err(|e| format!("{file}: {e}"))?;
    let Some(given) = given else {
        return Ok(merged);
    };
    let Some(given) = given.as_object() else {
        return Err(format!("{file}: `theme_settings` must be a table"));
    };
    for (key, value) in given {
        let Some(default) = defaults.get(key) else {
            let known: Vec<&str> = defaults.keys().map(String::as_str).collect();
            return Err(format!(
                "{file}: unknown theme setting `{key}` in `theme_settings` (the theme's: {})",
                if known.is_empty() {
                    "none".to_owned()
                } else {
                    known.join(", ")
                }
            ));
        };
        if !same_kind(default, value) {
            return Err(format!(
                "{file}: theme setting `{key}` must be {}",
                kind(default)
            ));
        }
        if let Some(merged) = merged.as_object_mut() {
            merged.insert(key.clone(), value.clone());
        }
    }
    Ok(merged)
}

/// Whether `name` is meant as an icon of a pack (`simple/mastodon`), not
/// as a path or URL of an image: no icon has a `.` in its name.
pub fn is_pack_icon(name: &str) -> bool {
    lsdocs_icons::is_pack_name(name) && !name.contains('.')
}

/// Checks the insides of the built-in `default` theme's array settings,
/// whose defaults (empty) cannot say what their elements are:
/// `extra_css` and `extra_js` are strings, `social` tables of an `icon`, a
/// `link` and, if wanted, a `title` (strings). An entry of `social`
/// without a title gets its icon's. An error names `file`.
pub fn check_default_theme(values: &mut Value, file: &str) -> Result<(), String> {
    for key in ["extra_css", "extra_js"] {
        let strings = |v: &Value| {
            v.as_array()
                .is_some_and(|all| all.iter().all(Value::is_string))
        };
        if !values.get(key).is_none_or(strings) {
            return Err(format!(
                "{file}: theme setting `{key}` must be an array of strings"
            ));
        }
    }
    let social = values.get_mut("social").and_then(Value::as_array_mut);
    for entry in social.into_iter().flatten() {
        let icon = entry.as_object().and_then(|entry| {
            let known = |(key, value): (&String, &Value)| {
                matches!(key.as_str(), "icon" | "link" | "title") && value.is_string()
            };
            (entry.contains_key("link") && entry.iter().all(known))
                .then(|| entry.get("icon")?.as_str().map(str::to_owned))?
        });
        let Some(icon) = icon else {
            return Err(format!(
                "{file}: theme setting `social` must be an array of tables of an `icon`, \
                 a `link` and optionally a `title` (strings), e.g. \
                 {{ icon = \"mail\", link = \"mailto:...\" }}"
            ));
        };
        let title = match lsdocs_icons::find(&icon) {
            Some(found) => found.title,
            None if is_pack_icon(&icon) => {
                return Err(format!(
                    "{file}: theme setting `social`: no icon pack has an icon `{icon}`"
                ));
            }
            None => icon,
        };
        if let Some(entry) = entry.as_object_mut() {
            let given = entry.get("title").and_then(Value::as_str);
            if given.is_none_or(str::is_empty) {
                entry.insert("title".into(), Value::String(title));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn temp(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("lsdocs-theme-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// The icon each kind of admonition has in a theme's stylesheet, but for
    /// those with the one of `note`, which every other kind has too.
    fn kind_icons(theme: &str, stylesheet: &str) -> BTreeMap<String, String> {
        let theme = load(theme, Path::new(""), None).unwrap();
        let css = String::from_utf8(theme.assets[stylesheet].clone()).unwrap();
        assert!(css.contains(" mask: var(--lsd-kind-icon)"), "{stylesheet}");
        let mut icons = BTreeMap::new();
        for rule in css.split('}') {
            let Some((selector, style)) = rule.rsplit_once('{') else {
                continue;
            };
            let Some((_, icon)) = style.split_once("--lsd-kind-icon: var(--") else {
                continue;
            };
            let icon = icon.split(')').next().unwrap();
            let icon = icon.trim_start_matches("lsd-").to_owned();
            if icon == "icon-note" {
                continue;
            }
            for kind in selector.split("data-kind=").skip(1) {
                let kind = kind.split(']').next().unwrap();
                icons.insert(kind.to_owned(), icon.clone());
            }
        }
        icons
    }

    /// What the themes share (`themes/shared/`) is none.
    #[test]
    fn built_in_names_are_themes() {
        assert_eq!(built_in_names(), ["default", "plain"]);
    }

    #[test]
    fn the_built_in_themes_give_a_kind_the_same_icon() {
        let icons = kind_icons("default", "content.css");
        assert_eq!(icons["tip"], "icon-tip");
        assert_eq!(icons, kind_icons("plain", "plain.css"));
    }

    #[test]
    fn loads_built_in_and_directory_themes() {
        let root = temp("load");
        let plain = load("plain", &root, None).unwrap();
        assert_eq!(plain.name, "plain");
        for name in [
            "base.html",
            "page.html",
            "theme/base.html",
            "theme/page.html",
        ] {
            assert!(plain.templates.contains_key(name), "{name}");
        }
        assert!(plain.assets.contains_key("plain.css"));
        assert!(load("default", &root, None).is_ok());

        write(
            &root.join("mine/theme.toml"),
            "[settings]\ncolor = \"red\"\n",
        );
        write(&root.join("mine/templates/page.html"), "{{ content }}");
        write(&root.join("mine/assets/js/main.js"), "export {};\n");
        write(&root.join("mine/src/main.ts"), "export {};\n");
        let mine = load("mine", &root, None).unwrap();
        assert_eq!(mine.name, "mine");
        assert_eq!(mine.templates["page.html"], "{{ content }}");
        assert_eq!(mine.assets.keys().collect::<Vec<_>>(), ["js/main.js"]);
        assert_eq!(mine.settings["color"].as_str(), Some("red"));

        let missing = load("nope", &root, None).unwrap_err();
        assert!(
            missing.contains("`nope`") && missing.contains("plain"),
            "{missing}"
        );
        write(&root.join("bare/templates/page.html"), "x");
        let bare = load("bare", &root, None).unwrap_err();
        assert!(bare.contains("theme.toml"), "{bare}");
        write(&root.join("odd/theme.toml"), "colour = 1\n");
        write(&root.join("odd/templates/page.html"), "x");
        let odd = load("odd", &root, None).unwrap_err();
        assert!(odd.contains("`colour`"), "{odd}");
        write(
            &root.join("odd/theme.toml"),
            "search = \"yes\"
",
        );
        let odd = load("odd", &root, None).unwrap_err();
        assert!(odd.contains("`search`"), "{odd}");
        write(
            &root.join("odd/theme.toml"),
            "search = true
",
        );
        assert!(load("odd", &root, None).unwrap().search);
        assert!(!mine.search && !plain.search);
        assert!(load("default", &root, None).unwrap().search);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn overrides_are_layered_file_by_file() {
        let root = temp("layer");
        write(&root.join("over/templates/page.html"), "new");
        write(&root.join("over/templates/extra.html"), "extra");
        write(&root.join("over/assets/plain.css"), "body {}");
        let theme = load("plain", &root, Some(Path::new("over"))).unwrap();
        assert_eq!(theme.templates["page.html"], "new");
        assert_eq!(theme.templates["extra.html"], "extra");
        assert_ne!(theme.templates["theme/page.html"], "new");
        assert!(theme.templates["base.html"].contains("<!doctype html>"));
        assert_eq!(theme.assets["plain.css"], b"body {}");
        let missing = load("plain", &root, Some(Path::new("gone"))).unwrap_err();
        assert!(missing.contains("gone"), "{missing}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn theme_settings_are_validated() {
        let defaults: toml::Table = toml::from_str("color = \"red\"\nsize = 1\n").unwrap();
        let file = ".config/lsdocs/html/settings.toml";
        let unknown =
            settings(&defaults, Some(&serde_json::json!({"colour": "x"})), file).unwrap_err();
        assert!(
            unknown.contains("`colour`") && unknown.contains(file),
            "{unknown}"
        );
        let kind = settings(&defaults, Some(&serde_json::json!({"color": 1})), file).unwrap_err();
        assert!(
            kind.contains("`color`") && kind.contains("a string"),
            "{kind}"
        );
        let not_table = settings(&defaults, Some(&serde_json::json!(3)), file).unwrap_err();
        assert!(not_table.contains("theme_settings"), "{not_table}");
        assert_eq!(
            settings(&defaults, Some(&serde_json::json!({"color": "blue"})), file).unwrap(),
            serde_json::json!({"color": "blue", "size": 1})
        );
        assert_eq!(
            settings(&defaults, None, file).unwrap(),
            serde_json::json!({"color": "red", "size": 1})
        );
    }

    #[test]
    fn fonts_of_a_manifest() {
        let read = |text: &str| manifest("mine", text.as_bytes());
        let text = "fonts = [\"a\"]\n[settings]\na = \"system\"\nb = 1";
        assert_eq!(read(text).unwrap().fonts, ["a"]);
        assert!(read("").unwrap().fonts.is_empty());
        for (text, part) in [
            ("fonts = \"a\"", "must be an array"),
            ("fonts = [1]", "must be an array"),
            ("fonts = [\"a\"]", "names `a`"),
            ("fonts = [\"b\"]\n[settings]\nb = 1", "names `b`"),
        ] {
            let error = read(text).err().unwrap();
            assert!(error.contains(part), "{text}: {error}");
        }
    }
}
