//! Finds a font: in the theme, in the cache, at Fontsource or in the
//! project.

use std::path::{Path, PathBuf};
use std::sync::Once;

use fontsource_downloader::{FontSourceClient, error::FontSourceError};

use super::reference::{PREFIX, Reference};
use super::stylesheet::Stylesheet;
use crate::Theme;
use crate::assets::{OutputFile, hashed_path};

/// Where the docs say how to keep a font in the project.
const GUIDE: &str = "https://lsdocs.github.io/guide/themes.html#fonts";

/// Why Fontsource gave nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// It has no such font, or no such version.
    Missing(String),
    /// It was not reached, or its answer was of no use.
    Failed(String),
}

impl Failure {
    /// What went wrong.
    pub fn message(&self) -> &str {
        match self {
            Self::Missing(message) | Self::Failed(message) => message,
        }
    }
}

/// Where fonts that are neither in the theme nor in the cache come from.
pub trait Fontsource: Send + Sync {
    /// The directory of a whole font, with `<id>.css`, its files and its
    /// `LICENSE`.
    fn whole_font(&self, family: &str, version: &str) -> Result<PathBuf, Failure>;
    /// The newest version of a font.
    fn newest(&self, family: &str) -> Result<String, Failure>;
}

/// A font ready for the site.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Font {
    /// For `font-family`; empty for the system's fonts.
    pub name: String,
    /// Its files in the output, hashes in their names: its stylesheet
    /// first. None for a font that the site does not have.
    pub files: Vec<OutputFile>,
    /// The output path of the file to load early.
    pub preload: Option<String>,
    /// What the author should know.
    pub warnings: Vec<String>,
}

/// Where the fonts from Fontsource are kept, below the project's directory.
pub fn cache_dir(root: &Path) -> PathBuf {
    root.join(".lsdocs-cache/fonts")
}

/// Whether the theme ships this font.
pub fn is_shipped(theme: &Theme, id: &str, version: &str) -> bool {
    theme
        .assets
        .contains_key(&format!("fonts/{id}@{version}/{id}.css"))
}

/// Finds the font of a setting. Only what neither the theme nor the cache
/// has is asked of `net`. Errors go after the setting's name.
pub fn find(
    reference: &Reference,
    theme: &Theme,
    root: &Path,
    net: &dyn Fontsource,
) -> Result<Font, String> {
    match reference {
        Reference::System => Ok(Font::default()),
        Reference::Name(name) => Ok(Font {
            name: name.clone(),
            ..Font::default()
        }),
        Reference::Stylesheet(path) => of_project(path, root),
        Reference::Fontsource {
            family,
            version: None,
            ..
        } => Err(match net.newest(family) {
            Ok(newest) => format!(
                "`{PREFIX}{family}` needs a version: write `{PREFIX}{family}@{newest}`, \
                 or run `lsdocs fonts update`"
            ),
            Err(error) => format!(
                "`{PREFIX}{family}` needs a version: write `{PREFIX}{family}@<version>`. \
                 The newest one is unknown: {}",
                error.message()
            ),
        }),
        Reference::Fontsource {
            family,
            id,
            version: Some(version),
        } => {
            let name = format!("{id}@{version}");
            let sheet = format!("{id}.css");
            if is_shipped(theme, id, version) {
                let read = |file: &str| {
                    let path = normal(&format!("fonts/{name}/{file}"));
                    let bytes = theme.assets.get(&path);
                    bytes
                        .cloned()
                        .ok_or_else(|| format!("the theme has no asset `{path}`"))
                };
                return load(&name, &sheet, Some("LICENSE"), &read);
            }
            // Neither leaves the cache.
            let plain = |text: &str| {
                let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
                text.starts_with(|c: char| c.is_ascii_alphanumeric())
                    && !text.ends_with('.')
                    && text.chars().all(plain)
            };
            let cached = cache_dir(root).join(&name);
            let dir = if plain(id) && plain(version) && cached.join(&sheet).is_file() {
                cached
            } else {
                net.whole_font(family, version)
                    .map_err(|error| match error {
                        Failure::Missing(message) => message,
                        Failure::Failed(message) => format!(
                            "cannot download {family} {version} from Fontsource ({message}). \
                             To build without a network, keep the font in the project: {GUIDE}"
                        ),
                    })?
            };
            load(&name, &sheet, Some("LICENSE"), &|file| {
                read(&dir.join(file))
            })
        }
    }
}

/// The font of a stylesheet of the project.
fn of_project(path: &str, root: &Path) -> Result<Font, String> {
    let full = root.join(path);
    let dir = full.parent().unwrap_or(root);
    let name = |part: Option<&std::ffi::OsStr>| {
        part.map(|part| part.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    // A font that was copied from the cache has its license beside it. That
    // in the project's own directory is the project's.
    let license = (dir != root && dir.join("LICENSE").is_file()).then_some("LICENSE");
    load(
        &name(full.file_stem()),
        &name(full.file_name()),
        license,
        &|file| read(&dir.join(file)),
    )
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// The font of the stylesheet `sheet`, for the directory `fonts/<dir>` of
/// the output. `read` reads a file by its path from the stylesheet.
fn load(
    dir: &str,
    sheet: &str,
    license: Option<&str>,
    read: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Font, String> {
    let css = String::from_utf8(read(sheet)?)
        .map_err(|_| format!("the stylesheet {sheet} is not UTF-8"))?;
    let css = css.trim_start_matches('\u{feff}');
    let parsed = Stylesheet::read(css).map_err(|e| format!("the stylesheet {sheet} {e}"))?;

    let output = |file: &str, bytes: &[u8]| {
        let file = file.rsplit('/').next().unwrap_or(file);
        hashed_path(&format!("fonts/{}/{}", safe(dir), safe(file)), bytes)
    };
    let mut files: Vec<OutputFile> = Vec::new();
    let mut add = |file: OutputFile| {
        if !files.contains(&file) {
            files.push(file);
        }
    };
    let mut names = Vec::new();
    for file in parsed.files() {
        let decoded = decoded(file);
        let bytes = read(&decoded).map_err(|e| format!("the stylesheet {sheet}: {e}"))?;
        let path = output(&decoded, &bytes);
        names.push((file, path.clone()));
        add(OutputFile {
            path,
            output: bytes,
        });
    }
    if let Some(license) = license {
        let bytes = read(license)?;
        add(OutputFile {
            path: output("LICENSE.txt", &bytes),
            output: bytes,
        });
    }

    let path_of = |file: &str| {
        let named = names.iter().find(|(name, _)| *name == file);
        named.map(|(_, path)| path.as_str()).unwrap_or_default()
    };
    // The files are beside the stylesheet.
    let css = parsed.with_files(css, |file| {
        let path = path_of(file);
        path.rsplit('/').next().unwrap_or(path).to_owned()
    });
    files.insert(
        0,
        OutputFile {
            path: output(sheet, css.as_bytes()),
            output: css.into_bytes(),
        },
    );
    let warnings = parsed
        .elsewhere()
        .iter()
        .map(|url| {
            format!(
                "the stylesheet {sheet} names `{url}`, which readers will load from there; \
                 `extra_css` is for stylesheets that are meant to"
            )
        })
        .collect();
    Ok(Font {
        preload: parsed.preload.as_deref().map(|file| path_of(file).into()),
        name: parsed.family,
        files,
        warnings,
    })
}

/// The files that the font of a setting is read from, if it is a stylesheet
/// of the project: a change of one changes the site.
pub fn watched(reference: &Reference, root: &Path) -> Vec<PathBuf> {
    let Reference::Stylesheet(path) = reference else {
        return Vec::new();
    };
    let full = root.join(path);
    let full = std::path::absolute(&full).unwrap_or(full);
    let css = std::fs::read_to_string(&full).unwrap_or_default();
    let sheet = Stylesheet::read(css.trim_start_matches('\u{feff}')).unwrap_or_default();
    let dir = full.parent().unwrap_or(root);
    let files: Vec<PathBuf> = sheet
        .files()
        .iter()
        .map(|file| dir.join(decoded(file)))
        .collect();
    let mut watched = vec![full.clone()];
    // See `of_project`.
    if Path::new(path).components().count() > 1 {
        watched.push(dir.join("LICENSE"));
    }
    watched.extend(files);
    watched
}

/// `text` for a name in the output, which goes into URLs as it is.
fn safe(text: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '@');
    text.chars()
        .map(|c| if safe(c) { c } else { '-' })
        .collect()
}

/// A path without `.` and `..`.
fn normal(path: &str) -> String {
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// The path that a relative URL names: `My%20Font.woff2` is `My Font.woff2`.
fn decoded(url: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = url.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let code = after
            .get(..2)
            .filter(|code| first == b'%' && code.iter().all(u8::is_ascii_hexdigit))
            .and_then(|code| u8::from_str_radix(std::str::from_utf8(code).ok()?, 16).ok());
        bytes.push(code.unwrap_or(first));
        rest = if code.is_some() { &after[2..] } else { after };
    }
    String::from_utf8(bytes).unwrap_or_else(|_| url.to_owned())
}

/// Fontsource itself. What it gives is kept in a directory.
pub struct Online {
    cache: PathBuf,
}

impl Online {
    /// For the project in `root`.
    pub fn new(root: &Path) -> Self {
        Self {
            cache: cache_dir(root),
        }
    }

    /// Runs `ask` with a client, on a thread of its own: this may be called
    /// inside of a runtime, which cannot wait for another.
    fn run<T: Send>(
        &self,
        ask: impl AsyncFnOnce(FontSourceClient) -> Result<T, FontSourceError> + Send,
    ) -> Result<T, Failure> {
        static PROVIDER: Once = Once::new();
        PROVIDER.call_once(|| {
            // ring, which lsdocs has already, and not aws-lc, which needs more
            // tools to build and has what protects secrets from quantum
            // computers: font files are public.
            #[allow(deprecated)]
            let provider = rustls::crypto::ring::default_provider();
            // An error says that the program has one already.
            let _ = provider.install_default();
        });
        let work = || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| Failure::Failed(e.to_string()))?;
            runtime.block_on(async {
                let client = FontSourceClient::with_cache_root(&self.cache).map_err(failure)?;
                ask(client).await.map_err(failure)
            })
        };
        std::thread::scope(|scope| scope.spawn(work).join())
            .unwrap_or_else(|_| Err(Failure::Failed("the download stopped".into())))
    }
}

impl Fontsource for Online {
    fn whole_font(&self, family: &str, version: &str) -> Result<PathBuf, Failure> {
        self.run(async |client| client.whole_font(family, version).await)
    }

    fn newest(&self, family: &str) -> Result<String, Failure> {
        self.run(async |client| client.newest_version(family).await)
    }
}

/// An error of the library, with its first cause. Those between repeat the
/// address.
fn failure(error: FontSourceError) -> Failure {
    let first = std::error::Error::source(&error);
    let first = std::iter::successors(first, |error| error.source()).last();
    let message = match first {
        Some(first) => format!("{error}: {first}"),
        None => error.to_string(),
    };
    match error {
        FontSourceError::FontFamilyNotFound { .. } | FontSourceError::VersionNotFound { .. } => {
            Failure::Missing(message)
        }
        _ => Failure::Failed(message),
    }
}

/// No network: fonts are in the theme, in the cache or in the project.
pub struct Offline;

impl Fontsource for Offline {
    fn whole_font(&self, _: &str, _: &str) -> Result<PathBuf, Failure> {
        Err(Failure::Failed("there is no network here".into()))
    }

    fn newest(&self, _: &str) -> Result<String, Failure> {
        Err(Failure::Failed("there is no network here".into()))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;

    /// No test may ask for a font.
    struct Unused;
    impl Fontsource for Unused {
        fn whole_font(&self, family: &str, version: &str) -> Result<PathBuf, Failure> {
            panic!("asked for {family} {version}")
        }
        fn newest(&self, family: &str) -> Result<String, Failure> {
            panic!("asked for {family}")
        }
    }

    /// Gives one answer to each question.
    struct Answer(Result<PathBuf, Failure>, Result<String, Failure>);
    impl Fontsource for Answer {
        fn whole_font(&self, _: &str, _: &str) -> Result<PathBuf, Failure> {
            self.0.clone()
        }
        fn newest(&self, _: &str) -> Result<String, Failure> {
            self.1.clone()
        }
    }

    const CSS: &str = "@font-face { font-family: 'Inter Variable'; \
                       src: url(./files/a.woff2) format('woff2') }";

    fn temp(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lsdocs-fonts-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn package(dir: &Path) {
        write(&dir.join("inter.css"), CSS);
        write(&dir.join("files/a.woff2"), "A");
        write(&dir.join("LICENSE"), "OFL");
    }

    fn get(text: &str, root: &Path, net: &dyn Fontsource) -> Result<Font, String> {
        find(
            &Reference::parse(text).unwrap(),
            &Theme::default(),
            root,
            net,
        )
    }

    /// The paths, without the hashes.
    fn paths(font: &Font) -> Vec<String> {
        let plain = |file: &OutputFile| {
            let parts: Vec<&str> = file.path.split('.').collect();
            let hash = parts.len() - 2;
            assert_eq!(parts[hash].len(), 8, "{}", file.path);
            [&parts[..hash], &parts[hash + 1..]].concat().join(".")
        };
        font.files.iter().map(plain).collect()
    }

    fn inter(font: &Font) {
        assert_eq!(font.name, "Inter Variable");
        assert_eq!(
            paths(font),
            [
                "_lsdocs/fonts/inter@6.0.3/inter.css",
                "_lsdocs/fonts/inter@6.0.3/a.woff2",
                "_lsdocs/fonts/inter@6.0.3/LICENSE.txt"
            ]
        );
        assert_eq!(font.preload.as_ref(), Some(&font.files[1].path));
        let css = std::str::from_utf8(&font.files[0].output).unwrap();
        let file = font.files[1].path.rsplit('/').next().unwrap();
        assert!(css.contains(&format!("url(\"{file}\") format")), "{css}");
        assert!(font.warnings.is_empty());
    }

    #[test]
    fn shipped_font_needs_no_network() {
        let mut theme = Theme::default();
        for (path, text) in [
            ("inter.css", CSS),
            ("files/a.woff2", "A"),
            ("LICENSE", "OFL"),
        ] {
            let path = format!("fonts/inter@6.0.3/{path}");
            theme.assets.insert(path, text.into());
        }
        for text in ["fontsource:Inter@6.0.3", "fontsource:inter@6.0.3"] {
            let reference = Reference::parse(text).unwrap();
            inter(&find(&reference, &theme, Path::new("nowhere"), &Unused).unwrap());
        }
    }

    #[test]
    fn cached_font_needs_no_network() {
        let root = temp("cached");
        package(&cache_dir(&root).join("inter@6.0.3"));
        inter(&get("fontsource:Inter@6.0.3", &root, &Unused).unwrap());
    }

    #[test]
    fn downloaded_font() {
        let root = temp("downloaded");
        package(&root.join("somewhere"));
        let net = Answer(Ok(root.join("somewhere")), Ok(String::new()));
        inter(&get("fontsource:Inter@6.0.3", &root, &net).unwrap());
    }

    /// What is written into a setting names no other place on the disk.
    #[test]
    fn versions_do_not_leave_the_cache() {
        let root = temp("leave");
        package(&cache_dir(&root).join("inter@1"));
        package(&root.join("x"));
        let gone = Failure::Missing("no such version".into());
        let net = Answer(Err(gone.clone()), Err(gone));
        for text in [
            "fontsource:Inter@1/../inter@1",
            "fontsource:Inter@1/../../../x",
        ] {
            assert_eq!(get(text, &root, &net).unwrap_err(), "no such version");
        }
    }

    #[test]
    fn stylesheet_of_the_project() {
        let root = temp("project");
        write(
            &root.join("fonts/My Mono.css"),
            "\u{feff}@font-face{font-family:Mono;src:url(../shared/My%20Mono.woff2?v=1)}\n\
             @font-face{font-family:Mono;font-weight:700;src:url('b/x.woff'),url(c/x.woff)}",
        );
        write(&root.join("shared/My Mono.woff2"), "A");
        write(&root.join("fonts/b/x.woff"), "B");

        let error = get("fonts/My Mono.css", &root, &Unused).unwrap_err();
        assert!(error.contains("My Mono.css"), "{error}");
        assert!(error.contains("x.woff"), "{error}");

        write(&root.join("fonts/c/x.woff"), "C");
        let font = get("fonts/My Mono.css", &root, &Unused).unwrap();
        assert_eq!(font.name, "Mono");
        // The hashes tell the two of one name apart.
        assert_eq!(
            paths(&font),
            [
                "_lsdocs/fonts/My-Mono/My-Mono.css",
                "_lsdocs/fonts/My-Mono/My-Mono.woff2",
                "_lsdocs/fonts/My-Mono/x.woff",
                "_lsdocs/fonts/My-Mono/x.woff"
            ]
        );
        assert_ne!(font.files[2].path, font.files[3].path);
        assert_eq!(font.preload.as_ref(), Some(&font.files[1].path));
        let css = std::str::from_utf8(&font.files[0].output).unwrap();
        assert!(css.contains(".woff2\")") && !css.contains("?v=1"), "{css}");

        let reference = Reference::parse("fonts/My Mono.css").unwrap();
        let watched = watched(&reference, &root);
        assert_eq!(watched.len(), 5);
        // Its license is watched before it is there.
        assert_eq!(watched[1].file_name().unwrap(), "LICENSE");
        for path in watched.iter().filter(|path| !path.ends_with("LICENSE")) {
            assert!(path.is_absolute() && path.is_file(), "{}", path.display());
        }
        let error = get("fonts/none.css", &root, &Unused).unwrap_err();
        assert!(error.contains("none.css"), "{error}");
    }

    /// A font that an author copied from the cache has its license; that of
    /// the project itself is none of a font.
    #[test]
    fn license_of_a_kept_font() {
        let root = temp("license");
        package(&root.join("fonts/inter"));
        let font = get("fonts/inter/inter.css", &root, &Unused).unwrap();
        assert_eq!(paths(&font)[2], "_lsdocs/fonts/inter/LICENSE.txt");
        package(&root);
        assert_eq!(get("inter.css", &root, &Unused).unwrap().files.len(), 2);
    }

    #[test]
    fn name_and_system_have_no_files() {
        let root = Path::new("nowhere");
        let font = get("Comic Sans MS", root, &Unused).unwrap();
        assert_eq!(font.name, "Comic Sans MS");
        assert!(font.files.is_empty());
        assert_eq!(get("system", root, &Unused).unwrap(), Font::default());
    }

    #[test]
    fn files_of_other_sites_warn() {
        let root = temp("warn");
        write(
            &root.join("a.css"),
            "@font-face{font-family:A;src:url(https://x.org/a.woff2)}",
        );
        let font = get("a.css", &root, &Unused).unwrap();
        assert_eq!(font.files.len(), 1);
        assert_eq!(font.preload, None);
        assert_eq!(font.warnings.len(), 1);
        for part in ["a.css", "`https://x.org/a.woff2`", "`extra_css`"] {
            assert!(font.warnings[0].contains(part), "{}", font.warnings[0]);
        }
    }

    #[test]
    fn missing_version_names_the_newest() {
        let net = Answer(Ok(PathBuf::new()), Ok("6.1.0".into()));
        assert_eq!(
            get("fontsource:Inter", Path::new("x"), &net).unwrap_err(),
            "`fontsource:Inter` needs a version: write `fontsource:Inter@6.1.0`, \
             or run `lsdocs fonts update`"
        );
    }

    #[test]
    fn missing_version_without_a_network() {
        let error = get("fontsource:Inter", Path::new("x"), &Offline).unwrap_err();
        assert!(error.contains("`fontsource:Inter@<version>`"), "{error}");
        assert!(error.contains("no network"), "{error}");
    }

    #[test]
    fn failed_download_names_the_guide() {
        let error = get("fontsource:Inter@6.0.3", Path::new("x"), &Offline).unwrap_err();
        assert!(error.contains("cannot download Inter 6.0.3"), "{error}");
        assert!(error.contains("(there is no network here)"), "{error}");
        assert!(error.ends_with(GUIDE), "{error}");
        // The network is no help if there is no such version.
        let gone = Failure::Missing("the newest is 6.1.0".into());
        let net = Answer(Err(gone.clone()), Err(gone));
        let error = get("fontsource:Inter@9.0.0", Path::new("x"), &net).unwrap_err();
        assert_eq!(error, "the newest is 6.1.0");
    }

    /// The thread, its runtime and the TLS provider work, inside of a
    /// runtime too: the family is refused before anything is asked.
    #[tokio::test]
    async fn online_inside_a_runtime() {
        let root = temp("online");
        let error = Online::new(&root).newest("../x").unwrap_err();
        assert!(matches!(error, Failure::Missing(_)), "{error:?}");
    }
}
