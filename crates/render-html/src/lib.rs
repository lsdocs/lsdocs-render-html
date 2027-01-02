//! First-party HTML renderer plugin.
//!
//! Renders each document's body to HTML, then places it in a theme's page
//! template (minijinja). Two themes are built in: `default`, the
//! flagship, and `plain`, one stylesheet with the page's table of
//! contents as a drop-down menu. A site picks one in the plugin's
//! settings: for
//!
//! ```toml
//! [[plugins]]
//! name = "html"
//! builtin = "render-html"
//! ```
//!
//! in `lsdocs.toml`, `.config/lsdocs/html/settings.toml` holds
//!
//! ```toml
//! theme = "plain"                     # a built-in theme, or a directory
//! overrides = "theme-overrides"       # templates and assets replacing the theme's
//! theme_settings = { footer = "..." } # the theme's settings (its `theme.toml`)
//! ```
//!
//! | Setting | Default | Meaning |
//! |---|---|---|
//! | `theme` | `"default"` | A built-in theme's name, else a theme directory, relative to the project directory. |
//! | `theme_settings` | none | Settings for the theme, each declared (with its default) in the theme's `theme.toml`. |
//! | `overrides` | none | A directory (relative to the project directory) whose `templates/` and `assets/` are layered on the theme's, file by file. |
//! | `heading_anchors` | `true` | Add a `#` link to each heading, and each API item's signature, with an id. |
//! | `math` | `"mathml"` | How formulas are written: `"mathml"`, which browsers draw without a script, or `"source"`, LaTeX between `\(` and `\)` or `\[` and `\]`, for a script such as MathJax. |
//! | `math_macros` | none | LaTeX macros for every formula, such as `"\\R" = "\\mathbb{R}"`. The highest `#1` to `#9` says how many arguments one has. |
//! | `sitemap` | `true` | Write `sitemap.xml`. Without an absolute `base_url`, `true` given explicitly is a warning. |
//!
//! A theme is a directory of `theme.toml` (its `[settings]`, with their
//! defaults), `templates/` (with `page.html`, the template each page is
//! rendered with) and `assets/` (copied to the output). An override's
//! template can extend the one it replaces as `theme/<path>`
//! (`{% extends "theme/page.html" %}`) and replace one block.
//!
//! Templates see:
//!
//! | Variable | Value |
//! |---|---|
//! | `content` | The rendered body (already HTML). |
//! | `page.title` | `title` front matter, else the first heading, else the source path. |
//! | `page.source` | The source path, e.g. `guide/intro.md`. |
//! | `page.url` | The output path, from the site root, e.g. `guide/intro.html`. |
//! | `page.metadata` | All metadata (front matter, and what transformers added). |
//! | `page.root` | Relative path from this page to the site root, e.g. `../`. |
//! | `page.canonical` | The page's absolute URL (an `index.html` page's ends in its folder), when `site.base_url` is absolute; else undefined. |
//! | `page.nav` | Site navigation from `transform-nav`, if it ran (`items`, `prev`, `next`). |
//! | `page.toc` | The page's sections and API items from `transform-toc`, if any (`[{id, title, level, children}]`; an item has no `level`, and may have a `name`, the full one, and a `kind`, such as `class`). |
//! | `page.previous`, `page.next` | The neighboring pages in the navigation (`title`, `source`), if any. |
//! | `site.title`, `site.base_url` | From `[site]` in `lsdocs.toml`; in a versioned build `base_url` ends in the version's folder. |
//! | `site.version` | In a versioned build, the `versions` entry (`version`, `title`, `aliases`, `versions`: every version's `{version, title, aliases}`, and `list`: the URL of `versions.json` relative to the page); else undefined. |
//! | `theme` | The theme's settings: its defaults, with `theme_settings` on top. |
//! | `lsdocs.version` | lsdocs' version. |
//! | `search_index` | `_lsdocs/search.json`, if the theme uses search (`search = true` in its `theme.toml`). |
//!
//! They have the filters `link` (a link to a source file becomes a link to
//! its output: `{{ item.url | link }}`) and `page_url` (a source path
//! becomes the relative URL of its output: `{{ item.source | page_url }}`)
//! and `url` (a path from the site root becomes a URL relative to the
//! page, and URLs stay as they are: `{{ theme.logo | url }}`), and the
//! functions `asset(path)`, the relative URL of the theme's asset
//! `path` (under `assets/`), and `asset_importmap()`, an import map from
//! each JavaScript module's unhashed URL to its hashed one, so that a
//! theme's modules import each other by their plain relative names.
//! `pack_icon(name)` is the SVG of an icon of `lsdocs-icons`
//! (`material/library`), in place and hidden from screen readers;
//! `class="..."` gives it a class. It has no size and is black unless the
//! theme's CSS says otherwise (`width`, `fill: currentColor`). The test `pack_icon` says whether a
//! name is one for it (`{% if name is pack_icon %}`).
//!
//! Assets are written to `_lsdocs/`, each name carrying a hash of the
//! file's contents (`_lsdocs/js/main.1a2b3c4d.js`), by the hook `files`
//! (see below); templates refer to them through `asset()` only.
//!
//! The body's markup is a contract with themes: classes and data
//! attributes prefixed `lsd-`, listed in `docs/content/reference/html-markup.md`.
//! The `tokens` of a `custom:highlight` node from `transform-highlight`
//! are `span`s with a class (`hl-...`) for each part of their scope, in an
//! `lsd-code` figure; the themes color them. Links in a code block (its `children`) are put into the
//! highlighted HTML. A `custom:api-item` is an `lsd-api-item` holding an
//! `lsd-api-signature` and an `lsd-api-body`, from its nodes of those
//! kinds, its id being that of the `object_target` it starts with. Other
//! `custom` nodes are a `div` (or the block
//! element their `html_tag` names: `p`, `h1` to `h6`, `section`, `aside`,
//! `nav`) with their kind, prefixed `lsd-`, as its class (and their `id`
//! attribute as its id) around their children, or, with the attribute
//! `inline: true`, a `span` (or the element their `html_tag` names, among
//! `abbr`, `code`, `kbd` and other inline elements) with their `title`
//! attribute as its title.
//!
//! What a plugin draws itself (the protocol's `host/render`), such as the
//! tabs, buttons and icons of `extras`, is that plugin's HTML, unless the
//! theme has a template for it: `templates/nodes/<kind>.html` draws the
//! nodes `custom:<kind>`. It sees `attrs` (the node's attributes),
//! `content` (its children, already HTML), `page.source`, `theme` and
//! `lsdocs`, and has the functions and filters other templates have. A
//! node without children that neither draws, and that has no `html_tag`,
//! is a warning.
//!
//! Relative links to other Markdown pages (`guide.md#setup`) are rewritten
//! to their HTML output (`guide.html#setup`), in the body and through the
//! `link` filter in templates.
//!
//! A theme with `search = true` in its `theme.toml` gets a search index,
//! `_lsdocs/search.json` (not hashed; see [`search`]): every page's
//! sections with their text, except pages whose front matter says
//! `search: false`. Each page's entry travels in its render result's
//! `data`, so cached pages keep theirs.
//!
//! After every page is rendered, the plugin writes `sitemap.xml` if the
//! site has an absolute `base_url`. Pages whose front matter says
//! `sitemap: false` are left out.
//!
//! A theme's `theme.toml` may name settings that are fonts (`fonts =
//! ["font_text", "font_code", "font_math"]`, that of the text first). Such a
//! setting is a font of Fontsource (`fontsource:Inter@6.0.3`), a stylesheet of the
//! project with `@font-face` rules (`fonts/mono.css`), `system`, or the
//! name of any other font. Templates see the name to put between quotes
//! in `font-family`, escaped for that, or an empty text for `system`. The
//! stylesheets of the fonts, and a preload of the text font, are linked where the stylesheets
//! of other plugins are, before them. The files go to `_lsdocs/fonts/`. A
//! theme may ship fonts in `assets/fonts/<id>@<version>/` (`<id>.css`, its
//! files and `LICENSE`); they are written only if a setting names them.
//! Other fonts of Fontsource are downloaded once, to
//! `.lsdocs-cache/fonts/`. The command `lsdocs fonts` lists the fonts, and
//! `lsdocs fonts update` writes the newest versions into the settings.
//!
//! Other plugins add stylesheets and scripts to every page by writing the
//! collection [`HTML_ASSETS`] (`html-assets`, entries
//! [`HtmlAsset`]: `{path, kind}`, `kind` being `css` or `js`), which the
//! renderer reads: each entry, in entry order, is linked from every page
//! (a `css` as `<link rel="stylesheet">`, a `js` as `<script src defer>`),
//! relative to the page. Scripts go just before `</head>`; stylesheets go
//! where the theme's `<head>` has the comment `<!--lsd-plugin-css-->` (in
//! the built-in themes, after the theme's and before the site's), or else
//! before `</head>`. The files themselves are
//! the writer's to write (through the host's `files` collection).
//!
//! A plugin building versioned docs (the `versions` builtin, or one
//! replacing it) writes the collection [`VERSIONS`] (`versions`, one
//! [`VersionsInfo`]), which the renderer reads into `site.version`;
//! without a writer the build is unversioned.
//!
//! Pages are rendered by the `render` request, which is not a hook; it
//! reads `html-assets` and `versions` and writes each page's search entry to
//! `html-search-entries` (see [`search`]) and the files of what plugins
//! drew on it to `html-drawn-files`. The files no single page makes
//! (the assets, the search index, the sitemap, and each drawn file once)
//! are written by one hook, `files`, in builds of `html`: project scope,
//! stage `index`, reading the host's `pages` collection (every rendered
//! page, with its metadata), `html-search-entries` and
//! `html-drawn-files`, and writing the host's `files` collection.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use lsdocs_plugin_sdk::config::{Kind, recommended, settings_toml_keys};
use lsdocs_plugin_sdk::doctree::Document;
use lsdocs_plugin_sdk::hooks::{
    Collection, EntryOf, FILES, Hook, PAGES, ProjectOutput, RenderResultExt, RunProject,
};
use lsdocs_plugin_sdk::html::{escape, output_path, rewrite_link};
use lsdocs_plugin_sdk::protocol::{
    ConfigInfo, Data, Diagnostic, FileContent, FileEntry, ProjectInfo, RenderFormat, RenderParams,
    RenderResult, RenderedPage, Severity, SiteInfo, Stage,
};
use lsdocs_plugin_sdk::shape::{File, OutputPath};
use lsdocs_plugin_sdk::{
    Context, Plugin, PluginError, PluginResult, Renderer, Shape, relative_path,
};
use minijinja::value::{Kwargs, Serde};
use minijinja::{Environment, ErrorKind, State, Value, context};
use serde::{Deserialize, Serialize};

pub mod assets;
mod body;
mod code;
pub mod fonts;
pub mod math;
pub mod search;
pub mod theme;
pub mod versions;

pub use versions::{ListedVersion, VERSIONS, VersionsInfo};

pub use assets::{Assets, OutputFile};
pub use body::body;
use fonts::Fonts;
use fonts::source::Fontsource;
pub use theme::Theme;

/// The theme used unless the settings name another.
pub const DEFAULT_THEME: &str = "default";

/// The template each page is rendered with.
const TEMPLATE_NAME: &str = "page.html";

/// A settings value (JSON-like).
type Json = lsdocs_plugin_sdk::doctree::Value;

/// A stylesheet or script linked from every page: an entry of
/// [`HTML_ASSETS`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Shape)]
pub struct HtmlAsset {
    /// The file's path in the output directory, e.g. `ext/style.css`.
    pub path: OutputPath,
    /// What it is, which says how it is linked.
    pub kind: AssetKind,
}

/// The kind of an [`HtmlAsset`]: `css` or `js` on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Shape)]
#[serde(rename_all = "lowercase")]
pub enum AssetKind {
    /// A stylesheet: `<link rel="stylesheet">`.
    Css,
    /// A script: `<script src defer>`.
    Js,
}

/// The collection `html-assets`: stylesheets and scripts other plugins
/// add to every page. The renderer reads it.
pub const HTML_ASSETS: Collection<HtmlAsset> = Collection::new("html-assets");

/// The files that what plugins draw in the pages names (an icon's SVG,
/// say): the renderer writes them, as it is given them, and the hook
/// `files` has each written once.
const DRAWN_FILES: Collection<FileEntry> = Collection::new("html-drawn-files");

/// The plugin, as registered with the host.
pub fn plugin() -> Plugin {
    // The renderer and the hook `files` share the prepared theme.
    let html = Html::default();
    Plugin::new("render-html", env!("CARGO_PKG_VERSION"))
        .settings(|c| {
            let mut loaded = settings_toml_keys(
                c,
                &[
                    ("theme", Kind::String),
                    ("theme_settings", Kind::Table),
                    ("overrides", Kind::String),
                    ("heading_anchors", Kind::Bool),
                    ("math", Kind::String),
                    ("math_macros", Kind::Table),
                    ("sitemap", Kind::Bool),
                ],
            )?;
            MathOutput::read(&loaded.settings).map_err(|e| {
                let file = loaded.files.first().map(String::as_str);
                let file = Path::new(&c.dir).join(file.unwrap_or_default());
                format!("{}: {e}", file.display())
            })?;
            // A theme directory's files count as settings files: the
            // host's cache keys cover them, and `lsdocs serve` restarts
            // the plugin (reloading the theme) when one changes.
            let root = Path::new(&c.dir).parent().unwrap_or(Path::new(""));
            let spec = loaded
                .settings
                .get("theme")
                .and_then(|t| t.as_str())
                .unwrap_or(DEFAULT_THEME);
            let overrides = loaded
                .settings
                .get("overrides")
                .and_then(|o| o.as_str())
                .map(Path::new);
            let watched = theme::watched(spec, root, overrides);
            let fonts = theme::load(spec, root, overrides)
                .map(|theme| fonts::watched(&theme, loaded.settings.get("theme_settings"), root))
                .unwrap_or_default();
            loaded.files.extend(
                watched
                    .iter()
                    .chain(&fonts)
                    .map(|p| p.to_string_lossy().into_owned()),
            );
            Ok(loaded)
        })
        .renderer(html.clone())
        .hook(
            // Every rendered page (and its search entry) in, output files
            // out.
            Hook::project("files", Stage::Index)
                .reads(&PAGES)
                .reads(&search::SEARCH_ENTRIES)
                .reads(&DRAWN_FILES)
                .writes(&FILES)
                .formats(&["html"]),
            Files { html },
        )
        .command(
            "fonts",
            "List the site's fonts, or update their versions",
            fonts_command,
        )
        .cache_key(cache_key)
}

/// The command `fonts` (see [`fonts::command`]).
fn fonts_command(args: Vec<String>, _cwd: PathBuf, ctx: &Context) -> i32 {
    let root = ctx.project().root.as_deref().unwrap_or_default();
    let net = fonts::source::Online::new(Path::new(root));
    let file = settings_file(ctx.config());
    let result = load_theme(ctx.settings(), ctx.project())
        .map_err(|e| format!("{file}: {e}"))
        .and_then(|theme| fonts::command::run(&args, &theme, Path::new(&file), &net));
    match result {
        Ok((text, code)) => {
            print!("{text}");
            code
        }
        Err(error) => {
            eprintln!("error: {error}");
            1
        }
    }
}

/// The cache key: a digest of the theme with its overrides, since pages
/// depend on them. If they cannot be loaded, nothing is cached (rendering
/// will report the error).
fn cache_key(setup: &lsdocs_plugin_sdk::Setup) -> Option<String> {
    let theme = load_theme(&setup.settings, &setup.params.project).ok()?;
    Some(format!("theme {}", theme.digest()))
}

/// Loads the theme the settings name, with their overrides.
fn load_theme(settings: &Json, project: &ProjectInfo) -> Result<Theme, String> {
    let root = Path::new(project.root.as_deref().unwrap_or_default());
    let spec = settings
        .get("theme")
        .and_then(|t| t.as_str())
        .unwrap_or(DEFAULT_THEME);
    let overrides = settings
        .get("overrides")
        .and_then(|o| o.as_str())
        .map(Path::new);
    theme::load(spec, root, overrides)
}

/// The plugin's settings file, for messages.
fn settings_file(config: &ConfigInfo) -> String {
    Path::new(&config.dir)
        .join(recommended(config, "settings.toml"))
        .display()
        .to_string()
}

/// The HTML renderer. The theme is loaded on first use, since it comes
/// from the plugin's settings. Clones share the loaded theme.
#[derive(Debug, Default, Clone)]
pub struct Html {
    prepared: Arc<OnceLock<Result<Prepared, String>>>,
}

impl Html {
    /// The theme, ready to render with.
    fn prepared(&self, ctx: &Context) -> PluginResult<&Prepared> {
        self.prepared
            .get_or_init(|| {
                let file = settings_file(ctx.config());
                let theme = load_theme(ctx.settings(), ctx.project())
                    .map_err(|e| format!("{file}: {e}"))?;
                let root = Path::new(ctx.project().root.as_deref().unwrap_or_default());
                Prepared::with_fonts(
                    &theme,
                    ctx.settings().get("theme_settings"),
                    &file,
                    root,
                    &fonts::source::Online::new(root),
                )
            })
            .as_ref()
            .map_err(|e| PluginError::new(e.clone()))
    }

    /// The files no single page makes, from every rendered page: the
    /// theme's assets, the search index (if the theme uses search) and
    /// the sitemap (if wanted and possible).
    fn files(
        &self,
        pages: &[RenderedPage],
        entries: &[EntryOf<search::SearchEntry>],
        ctx: &Context,
        out: &mut ProjectOutput,
    ) -> PluginResult<()> {
        let prepared = self.prepared(ctx)?;
        for file in prepared.files() {
            write_file(ctx, out, file)?;
        }
        for message in &prepared.fonts.warnings {
            out.diagnostic(Diagnostic {
                severity: Severity::Warning,
                message: message.clone(),
                code: Some("font".into()),
                ..Diagnostic::default()
            });
        }
        if prepared.search {
            write_file(
                ctx,
                out,
                OutputFile {
                    path: search::PATH.into(),
                    output: search::index(pages, entries).into_bytes(),
                },
            )?;
        }
        let wanted = ctx.settings().get("sitemap").and_then(|v| v.as_bool());
        if wanted == Some(false) {
            return Ok(());
        }
        let site = ctx.site();
        match absolute_base(&site) {
            Some(base) => write_file(
                ctx,
                out,
                OutputFile {
                    path: "sitemap.xml".into(),
                    output: sitemap(base, pages).into_bytes(),
                },
            )?,
            None if wanted == Some(true) => out.diagnostic(Diagnostic {
                severity: Severity::Warning,
                message: "the sitemap needs an absolute `base_url` (http:// or https://); \
                          not writing sitemap.xml"
                    .into(),
                code: Some("sitemap".into()),
                ..Diagnostic::default()
            }),
            None => {}
        }
        Ok(())
    }
}

/// Writes `file` to the stash and adds it to the host's `files`
/// collection.
fn write_file(ctx: &Context, out: &mut ProjectOutput, file: OutputFile) -> PluginResult<()> {
    let content = ctx.stash().write(&file.path, &file.output)?;
    out.add(&FILES, FileEntry::new(file.path, content.0))
}

/// The hook `files`: writes [`Html::files`] after rendering.
struct Files {
    html: Html,
}

impl RunProject for Files {
    async fn run(&self, out: &mut ProjectOutput, ctx: &Context) -> PluginResult<()> {
        let pages = ctx.entries(&PAGES)?;
        let pages: Vec<RenderedPage> = pages.iter().map(|p| p.value.clone()).collect();
        let entries = ctx.entries(&search::SEARCH_ENTRIES)?;
        self.html.files(&pages, &entries, ctx, out)?;
        let drawn = ctx.entries(&DRAWN_FILES)?;
        // Pages that show one icon name one file. Two that differ stay, for
        // the host to tell of.
        let mut written: HashMap<&str, &FileContent> = HashMap::new();
        for file in drawn.iter().map(|e| &e.value) {
            if let Some(earlier) = written.get(file.path.as_str()) {
                let read = |content: &FileContent| ctx.stash().read(&File(content.clone()));
                if **earlier == file.content || read(earlier)? == read(&file.content)? {
                    continue;
                }
            }
            written.insert(&file.path, &file.content);
            out.add(&FILES, file.clone())?;
        }
        Ok(())
    }
}

impl Renderer for Html {
    fn formats(&self) -> Vec<RenderFormat> {
        vec!["html".into()]
    }

    /// The kinds the theme has templates for.
    fn draws_itself(&self, ctx: &Context) -> Vec<String> {
        // `render` reports the error of a theme that cannot be loaded. Not
        // `prepared`, which may download fonts.
        load_theme(ctx.settings(), ctx.project())
            .map(|theme| nodes(&theme))
            .unwrap_or_default()
    }

    fn reads(&self) -> Vec<Data> {
        vec![HTML_ASSETS.data(), VERSIONS.data()]
    }

    fn writes(&self) -> Vec<Data> {
        vec![search::SEARCH_ENTRIES.data(), DRAWN_FILES.data()]
    }

    async fn render(&self, params: RenderParams, ctx: &Context) -> PluginResult<RenderResult> {
        let prepared = self.prepared(ctx)?;
        let options = Options::from_value(ctx.settings());
        let assets = ctx.entries(&HTML_ASSETS)?;
        let assets: Vec<HtmlAsset> = assets.iter().map(|a| a.value.clone()).collect();
        let version = ctx.entries(&VERSIONS)?.first().map(|e| e.value.clone());
        let page = render_checked(
            prepared.env(),
            &params.document,
            &ctx.site(),
            version.as_ref(),
            &options,
        )?;
        let mut result = RenderResult {
            output: link_assets(
                prepared.fonts.link(page.html, &params.document.source),
                &params.document.source,
                &assets,
            )
            .into_bytes(),
            extension: "html".into(),
            ..RenderResult::default()
        };
        for file in ctx.drawn_files() {
            result.add(&DRAWN_FILES, file.clone())?;
        }
        for (span, error) in page.formulas {
            result.diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                message: format!("formula not typeset: {error}"),
                source: Some(params.document.source.clone()),
                span,
                code: Some("math".into()),
                ..Diagnostic::default()
            });
        }
        for kind in page.lost {
            result.diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                message: format!(
                    "no plugin draws `custom:{kind}` nodes in `html`, and one without children \
                     is not shown"
                ),
                code: Some("undrawn-node".into()),
                ..Diagnostic::default()
            });
        }
        if prepared.search {
            // The page's entry in the search index, cached with the page
            // and read by the hook `files`.
            result.add(&search::SEARCH_ENTRIES, search::entry(&params.document))?;
        }
        Ok(result)
    }
}

/// Rendering options, from the plugin's settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Add a `#` link to each heading, and each API item, that has an id.
    pub heading_anchors: bool,
    /// How formulas are written.
    pub math: MathOutput,
}

/// How formulas are written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MathOutput {
    /// As MathML, with the macros of the project.
    Mathml(math::Macros),
    /// As LaTeX between delimiters, for a script.
    Source,
}

impl Default for MathOutput {
    fn default() -> Self {
        Self::Mathml(math::Macros::default())
    }
}

impl MathOutput {
    /// Reads `math` and `math_macros` from the plugin's settings.
    fn read(settings: &Json) -> Result<Self, String> {
        let mut given = Vec::new();
        if let Some(Json::Object(table)) = settings.get("math_macros") {
            for (name, body) in table {
                let body = body
                    .as_str()
                    .ok_or_else(|| format!("math_macros: `{name}` must be a string"))?;
                given.push((name.as_str(), body));
            }
        }
        let macros = math::Macros::new(given).map_err(|e| format!("math_macros: {e}"))?;
        match settings.get("math").and_then(|v| v.as_str()) {
            None | Some("mathml") => Ok(Self::Mathml(macros)),
            Some("source") => Ok(Self::Source),
            Some(other) => Err(format!(
                "`math` must be \"mathml\" or \"source\", not \"{other}\""
            )),
        }
    }
}

impl Default for Options {
    fn default() -> Self {
        Self {
            heading_anchors: true,
            math: MathOutput::default(),
        }
    }
}

impl Options {
    /// Reads the options from the plugin's settings; missing or
    /// mistyped ones keep their defaults.
    pub fn from_value(value: &Json) -> Self {
        let defaults = Self::default();
        Self {
            heading_anchors: value
                .get("heading_anchors")
                .and_then(|v| v.as_bool())
                .unwrap_or(defaults.heading_anchors),
            math: MathOutput::read(value).unwrap_or(defaults.math),
        }
    }
}

/// A theme ready to render with: its templates in an environment that
/// holds its settings, and its assets.
#[derive(Debug)]
pub struct Prepared {
    env: Environment<'static>,
    assets: Arc<Assets>,
    fonts: Fonts,
    /// Whether the theme uses search (`search` in its `theme.toml`).
    pub search: bool,
}

impl Prepared {
    /// [`Prepared::with_fonts`] without a project and without a network: its
    /// fonts are the theme's, or without files.
    pub fn new(theme: &Theme, theme_settings: Option<&Json>, file: &str) -> Result<Self, String> {
        let net = fonts::source::Offline;
        Self::with_fonts(theme, theme_settings, file, Path::new(""), &net)
    }

    /// Prepares `theme` with the site's settings for it (`theme_settings`,
    /// checked against the theme's; they are in `file`, for messages). The
    /// fonts they name are in the project, `root`, or come from `net`.
    pub fn with_fonts(
        theme: &Theme,
        theme_settings: Option<&Json>,
        file: &str,
        root: &Path,
        net: &dyn Fontsource,
    ) -> Result<Self, String> {
        let mut values = theme::settings(&theme.settings, theme_settings, file)?;
        if theme.name == DEFAULT_THEME {
            theme::check_default_theme(&mut values, file)?;
        }
        let fonts = Fonts::find(theme, &mut values, theme_settings, file, root, net)?;
        let assets = Arc::new(Assets::new(&fonts::other_assets(theme)));
        let mut env = Environment::new();
        // Escaped here, not by minijinja, which would also escape every `/`.
        env.add_filter("link", |url: String| {
            Value::from_safe_string(escape(&rewrite_link(&url)))
        });
        // The URL of a document's output, by its source path, relative to the
        // page being rendered.
        env.add_filter("page_url", |state: &State, source: String| {
            Value::from_safe_string(escape(&relative_path(
                &page_source(state),
                &output_path(&source),
            )))
        });
        // A path from the site root becomes a URL relative to the page being
        // rendered; URLs (with a scheme, or starting with `/` or `#`) are
        // kept.
        env.add_filter("url", |state: &State, url: String| {
            Value::from_safe_string(escape(&site_url(&page_source(state), &url)))
        });
        let urls = Arc::clone(&assets);
        env.add_function(
            "asset",
            move |state: &State, path: String| -> Result<Value, minijinja::Error> {
                match urls.url(&page_source(state), &path) {
                    Some(url) => Ok(Value::from_safe_string(escape(&url))),
                    None => Err(minijinja::Error::new(
                        ErrorKind::InvalidOperation,
                        format!("the theme has no asset `{path}`"),
                    )),
                }
            },
        );
        let maps = Arc::clone(&assets);
        env.add_function("asset_importmap", move |state: &State| {
            Value::from_safe_string(
                maps.importmap(&page_source(state))
                    .map(|map| format!("<script type=\"importmap\">{map}</script>"))
                    .unwrap_or_default(),
            )
        });
        // Whether a name is for `pack_icon`: an image in a directory named
        // as a pack is not (no icon has a `.` in its name).
        env.add_test("pack_icon", |name: &str| theme::is_pack_icon(name));
        env.add_function(
            "pack_icon",
            |name: String, kwargs: Kwargs| -> Result<Value, minijinja::Error> {
                let class: Option<String> = kwargs.get("class")?;
                kwargs.assert_all_used()?;
                let icon = lsdocs_icons::find(&name).ok_or_else(|| {
                    minijinja::Error::new(
                        ErrorKind::InvalidOperation,
                        format!("no icon pack has an icon `{name}`"),
                    )
                })?;
                Ok(Value::from_safe_string(inline_svg(
                    icon.svg,
                    class.as_deref(),
                )))
            },
        );
        env.add_global("theme", Value::from(Serde(&values)));
        env.add_global("lsdocs", context! { version => env!("CARGO_PKG_VERSION") });
        if theme.search {
            env.add_global("search_index", search::PATH);
        }
        for (name, source) in &theme.templates {
            env.add_template_owned(name.clone(), source.clone())
                .map_err(|e| format!("theme `{}`: invalid template {name}: {e}", theme.name))?;
        }
        Ok(Self {
            env,
            assets,
            fonts,
            search: theme.search,
        })
    }

    /// The template environment.
    pub fn env(&self) -> &Environment<'static> {
        &self.env
    }

    /// The files to write: the theme's assets, and the fonts in use.
    pub fn files(&self) -> Vec<OutputFile> {
        let mut files = self.assets.files();
        files.extend(self.fonts.files.iter().cloned());
        files
    }
}

/// The kinds a theme draws itself (`custom:<kind>`): those with a template
/// `nodes/<kind>.html`.
fn nodes(theme: &Theme) -> Vec<String> {
    theme
        .templates
        .keys()
        .filter_map(|name| name.strip_prefix("nodes/")?.strip_suffix(".html"))
        .map(|kind| format!("custom:{kind}"))
        .collect()
}

/// The source path of the page being rendered (empty outside a page).
fn page_source(state: &State) -> String {
    state
        .lookup("page")
        .and_then(|page| page.get_attr("source").ok())
        .and_then(|s| s.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// `svg`, a pack's icon, as an element of a page, with the class `class`:
/// decoration (`aria-hidden`), without what only a file needs (the
/// namespace, an id) and without its title, which would show on hover.
fn inline_svg(svg: &str, class: Option<&str>) -> String {
    let Some((root, inner)) = svg
        .split_once("<svg")
        .and_then(|(_, rest)| rest.split_once('>'))
    else {
        return svg.to_owned();
    };
    let mut out = String::from("<svg");
    if let Some(class) = class {
        out.push_str(&format!(" class=\"{}\"", escape(class)));
    }
    out.push_str(" aria-hidden=\"true\"");
    // `name="value"` by name and value.
    let mut parts = root.split('"');
    while let (Some(name), Some(value)) = (parts.next(), parts.next()) {
        let name = name.trim().trim_end_matches('=');
        if !matches!(name, "xmlns" | "id" | "role" | "class" | "aria-hidden") {
            out.push_str(&format!(" {name}=\"{value}\""));
        }
    }
    out.push('>');
    match inner
        .split_once("<title>")
        .and_then(|(before, rest)| Some((before, rest.split_once("</title>")?.1)))
    {
        Some((before, after)) => {
            out.push_str(before);
            out.push_str(after);
        }
        None => out.push_str(inner),
    }
    out
}

/// `url` as a link from the page whose source is `from`: a path from the
/// site root (`images/logo.svg`) becomes relative to the page; a URL with
/// a scheme (`https:`, `mailto:`), or one starting with `/`, `#` or `?`,
/// is kept.
fn site_url(from: &str, url: &str) -> String {
    let scheme = url.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    });
    if url.is_empty() || scheme || url.starts_with(['/', '#', '?']) {
        url.to_owned()
    } else {
        relative_path(from, url)
    }
}

/// Where a theme's `<head>` has the stylesheets of [`HTML_ASSETS`].
pub(crate) const PLUGIN_CSS: &str = "<!--lsd-plugin-css-->";

/// `html`, a page rendered from the source `source`, with a link to each
/// of `assets`, in order, with URLs relative to the page. Stylesheets
/// (`<link rel="stylesheet">`) replace the comment `<!--lsd-plugin-css-->`
/// in the head; scripts (`<script defer>`), and stylesheets if there is no
/// such comment, go just before `</head>` (at the end if there is none).
pub fn link_assets(mut html: String, source: &str, assets: &[HtmlAsset]) -> String {
    let (mut css, mut js) = (String::new(), String::new());
    for asset in assets {
        let url = escape(&relative_path(source, &asset.path.0));
        match asset.kind {
            AssetKind::Css => css.push_str(&format!("<link rel=\"stylesheet\" href=\"{url}\">\n")),
            AssetKind::Js => js.push_str(&format!("<script src=\"{url}\" defer></script>\n")),
        }
    }
    let end = html.find("</head>").unwrap_or(html.len());
    let marker = html[..end].find(PLUGIN_CSS);
    // The later place first, so that the earlier one stays where it is.
    html.insert_str(end, &js);
    match marker {
        Some(at) => html.replace_range(at..at + PLUGIN_CSS.len(), css.trim_end()),
        None => html.insert_str(end, &css),
    }
    html
}

/// Renders a full page with the given template environment, in an
/// unversioned build.
pub fn render_page(
    env: &Environment<'_>,
    doc: &Document,
    site: &SiteInfo,
    options: &Options,
) -> Result<String, minijinja::Error> {
    render_page_with(env, doc, site, None, options)
}

/// Renders a full page with the given template environment; `version`
/// is the `versions` entry of a versioned build.
pub fn render_page_with(
    env: &Environment<'_>,
    doc: &Document,
    site: &SiteInfo,
    version: Option<&VersionsInfo>,
    options: &Options,
) -> Result<String, minijinja::Error> {
    render_checked(env, doc, site, version, options).map(|page| page.html)
}

/// [`render_page_with`], and what the author should know.
fn render_checked(
    env: &Environment<'_>,
    doc: &Document,
    site: &SiteInfo,
    version: Option<&VersionsInfo>,
    options: &Options,
) -> Result<body::Body, minijinja::Error> {
    let mut body = body::body_with(doc, options, env)?;
    let content = std::mem::take(&mut body.html);
    let depth = doc.source.matches('/').count();
    let root = "../".repeat(depth);
    // URLs are escaped here: minijinja would also escape every `/`.
    let canonical = absolute_base(site).map(|base| {
        Value::from_safe_string(escape(&format!(
            "{base}/{}",
            url_path(directory_url(&output_path(&doc.source)))
        )))
    });
    let version = version.map(|v| {
        context! {
            version => &v.version,
            title => &v.title,
            aliases => &v.aliases,
            list => Value::from_safe_string(escape(&format!("{root}{}", v.list))),
            versions => Value::from(Serde(&v.versions)),
        }
    });
    let nav = doc.metadata.get("nav");
    let neighbor = |key: &str| {
        nav.and_then(|nav| nav.get(key))
            .filter(|page| page.is_object())
            .map(|page| Value::from(Serde(page)))
    };
    body.html = env.get_template(TEMPLATE_NAME)?.render(context! {
        content => Value::from_safe_string(content),
        page => context! {
            title => doc.title().unwrap_or_else(|| doc.source.clone()),
            source => &doc.source,
            // Escaped here: minijinja would also escape every `/`.
            url => Value::from_safe_string(escape(&output_path(&doc.source))),
            metadata => Value::from(Serde(&doc.metadata)),
            nav => nav.map(|nav| Value::from(Serde(nav))),
            toc => doc.metadata.get("toc").map(|toc| Value::from(Serde(toc))),
            previous => neighbor("prev"),
            next => neighbor("next"),
            // Only ever `../` repeated, so it needs no escaping.
            root => Value::from_safe_string(root),
            canonical => canonical,
        },
        site => context! {
            title => &site.title,
            base_url => &site.base_url,
            version => version,
        },
    })?;
    Ok(body)
}

/// Renders a page with the built-in default theme and default options.
pub fn page(doc: &Document, site: &SiteInfo) -> Result<String, String> {
    let theme = theme::load(DEFAULT_THEME, Path::new(""), None)?;
    let prepared = Prepared::new(&theme, None, "settings")?;
    render_page(prepared.env(), doc, site, &Options::default()).map_err(|e| e.to_string())
}

/// The site's `base_url` without its trailing `/`, if it is absolute
/// (`http://` or `https://`).
fn absolute_base(site: &SiteInfo) -> Option<&str> {
    site.base_url
        .as_deref()
        .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
        .map(|url| url.trim_end_matches('/'))
}

/// A page's path as linked: an `index.html` page by its directory.
fn directory_url(path: &str) -> &str {
    match path.strip_suffix("index.html") {
        Some(dir) if dir.is_empty() || dir.ends_with('/') => dir,
        _ => path,
    }
}

/// A sitemap (sitemaps.org protocol) of the rendered pages, with URLs under
/// `base`. `index.html` pages are listed by their directory URL.
pub fn sitemap(base: &str, pages: &[RenderedPage]) -> String {
    let base = base.trim_end_matches('/');
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for page in pages {
        if page.metadata.get("sitemap").and_then(|v| v.as_bool()) == Some(false) {
            continue;
        }
        out.push_str(&format!(
            "  <url><loc>{}</loc></url>\n",
            escape(&format!("{base}/{}", url_path(directory_url(&page.path))))
        ));
    }
    out.push_str("</urlset>\n");
    out
}

/// Percent-encodes a path for use in a URL, leaving `/` and unreserved
/// characters as they are.
fn url_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use lsdocs_plugin_sdk::doctree::{Heading, Link, Node, Paragraph, text};
    use lsdocs_plugin_sdk::protocol::{
        CollectionParams, Entry, FormatInfo, HookProjectParams, HookProjectResult, InitializeParams,
    };

    fn site() -> SiteInfo {
        SiteInfo {
            title: Some("Site".into()),
            ..SiteInfo::default()
        }
    }

    fn doc(source: &str) -> Document {
        let mut doc = Document::new(source);
        doc.children = vec![
            Node::Heading(Heading {
                level: 1,
                id: Some("t".into()),
                children: vec![text("Tom & Jerry")],
                ..Heading::default()
            }),
            Node::Paragraph(Paragraph {
                children: vec![
                    text("<script> "),
                    Node::Link(Link {
                        url: "other.md#part".into(),
                        children: vec![text("other")],
                        ..Link::default()
                    }),
                ],
                ..Paragraph::default()
            }),
        ];
        doc
    }

    fn temp(label: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("lsdocs-render-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// Renders `doc` with the theme `spec` (and overrides) under `root`.
    fn render_with(
        spec: &str,
        root: &Path,
        overrides: Option<&str>,
        doc: &Document,
    ) -> Result<String, String> {
        let theme = theme::load(spec, root, overrides.map(Path::new))?;
        let prepared = Prepared::new(&theme, None, "settings.toml")?;
        render_page(prepared.env(), doc, &site(), &Options::default()).map_err(|e| e.to_string())
    }

    #[test]
    fn canonical_from_absolute_base_url() {
        let mut site = site();
        site.base_url = Some("https://x.org/2.1/".into());
        let html = page(&doc("guide/a.md"), &site).unwrap();
        assert!(
            html.contains("<link rel=\"canonical\" href=\"https://x.org/2.1/guide/a.html\">"),
            "{html}"
        );
        let html = page(&doc("index.md"), &site).unwrap();
        assert!(
            html.contains("<link rel=\"canonical\" href=\"https://x.org/2.1/\">"),
            "{html}"
        );
        for base in [Some("/docs/"), None] {
            site.base_url = base.map(Into::into);
            let html = page(&doc("guide/a.md"), &site).unwrap();
            assert!(!html.contains("rel=\"canonical\""), "{base:?}: {html}");
        }
    }

    #[test]
    fn versions_entry_reaches_templates() {
        let root = temp("versions");
        write(
            &root.join("over/templates/page.html"),
            "{% if site.version %}{{ site.version.version }} {{ site.version.list }} \
             {{ site.version.versions | length }}{% else %}none{% endif %}",
        );
        let theme = theme::load("default", &root, Some(Path::new("over"))).unwrap();
        let prepared = Prepared::new(&theme, None, "settings.toml").unwrap();
        let version = VersionsInfo {
            version: "2.1".into(),
            title: "2.1".into(),
            aliases: vec!["latest".into()],
            list: "../versions.json".into(),
            versions: vec![ListedVersion {
                version: "2.1".into(),
                title: "2.1".into(),
                aliases: vec!["latest".into()],
            }],
        };
        let html = render_page_with(
            prepared.env(),
            &doc("guide/a.md"),
            &site(),
            Some(&version),
            &Options::default(),
        )
        .unwrap();
        assert_eq!(html, "2.1 ../../versions.json 1");
        let html = render_page(
            prepared.env(),
            &doc("guide/a.md"),
            &site(),
            &Options::default(),
        )
        .unwrap();
        assert_eq!(html, "none");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rtd_meta_on_every_page() {
        for source in ["index.md", "guide/a.md"] {
            let html = page(&doc(source), &site()).unwrap();
            assert!(
                html.contains("<meta name=\"readthedocs-addons-api-version\" content=\"1\">"),
                "{html}"
            );
        }
    }

    #[test]
    fn renders_a_page_and_escapes() {
        let html = page(&doc("a.md"), &site()).unwrap();
        assert!(
            html.contains("<title>Tom &amp; Jerry | Site</title>"),
            "{html}"
        );
        assert!(
            html.contains("<h1 id=\"t\">Tom &amp; Jerry <a class=\"lsd-anchor\" href=\"#t\" aria-label=\"Link to this section\">#</a></h1>\n<p>&lt;script&gt; <a href=\"other.html#part\">other</a></p>\n"),
            "{html}"
        );
        assert!(
            html.contains("<a class=\"lsd-title\" href=\"index.html\"><span>Site</span></a>"),
            "{html}"
        );
    }

    #[test]
    fn nested_pages_link_home_relatively() {
        let html = page(&doc("guide/deep/a.md"), &site()).unwrap();
        assert!(
            html.contains("href=\"../../index.html\"><span>Site</span></a>"),
            "{html}"
        );
    }

    #[test]
    fn renders_a_bare_page() {
        let mut bare = Document::new("a.md");
        bare.children = vec![Node::Paragraph(Paragraph {
            children: vec![text("Just text.")],
            ..Paragraph::default()
        })];
        let root = temp("bare");
        for spec in ["default", "plain"] {
            let html = render_with(spec, &root, None, &bare).unwrap();
            assert!(html.contains("<p>Just text.</p>"), "{spec}: {html}");
            assert!(!html.contains("<nav"), "{spec}: {html}");
            assert!(
                !html.contains("page-toc") && !html.contains("lsd-toc-sidebar"),
                "{spec}: {html}"
            );
            assert!(!html.contains("<details"), "{spec}: {html}");
            // Only the default theme has scripts.
            assert_eq!(
                html.contains("importmap"),
                spec == "default",
                "{spec}: {html}"
            );
            assert!(!html.contains("lsd-drawer"), "{spec}: {html}");
        }
        // With a toc and nav, the same templates show them.
        let mut full = bare.clone();
        full.metadata.insert(
            "toc".into(),
            serde_json::json!([{"id": "a", "title": "A", "level": 2, "children": [
                {"id": "b", "title": "B <i>", "level": 3, "children": []}
            ]}]),
        );
        full.metadata.insert(
            "nav".into(),
            serde_json::json!({
                "items": [{"title": "Home", "url": "a.md", "source": "a.md", "current": true}],
                "prev": null,
                "next": {"title": "Next", "url": "b.md", "source": "b.md"},
            }),
        );
        let plain = render_with("plain", &root, None, &full).unwrap();
        assert!(plain.contains("<details class=\"page-toc\">"), "{plain}");
        assert!(plain.contains("<a href=\"#b\">B &lt;i&gt;</a>"), "{plain}");
        assert!(
            plain.contains("<a class=\"next\" href=\"b.html\">Next &rarr;</a>"),
            "{plain}"
        );
        assert!(!plain.contains("class=\"prev\""), "{plain}");
        let default = render_with("default", &root, None, &full).unwrap();
        assert!(
            default.contains("<nav class=\"lsd-toc-sidebar\" aria-label=\"On this page\">"),
            "{default}"
        );
        assert!(default.contains("aria-current=\"page\""), "{default}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn overrides_replace_one_block() {
        let root = temp("override");
        write(
            &root.join("over/templates/page.html"),
            "{% extends \"theme/page.html\" %}\
             {% block footer %}<footer>Mine</footer>{% endblock %}",
        );
        for spec in ["default", "plain"] {
            let html = render_with(spec, &root, Some("over"), &doc("a.md")).unwrap();
            assert!(html.contains("<footer>Mine</footer>"), "{spec}: {html}");
            assert!(!html.contains("Built with lsdocs"), "{spec}: {html}");
            let home = match spec {
                "plain" => "<a href=\"index.html\">Site</a></header>",
                _ => "<a class=\"lsd-title\" href=\"index.html\"><span>Site</span></a>",
            };
            assert!(html.contains(home), "{spec}: {html}");
            assert!(html.contains("<p>&lt;script&gt; "), "{spec}: {html}");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_import_map_precedes_head_overrides() {
        let root = temp("headorder");
        write(
            &root.join("over/templates/page.html"),
            "{% extends \"theme/page.html\" %}             {% block head %}<script type=\"module\" src=\"mine.js\"></script>{% endblock %}",
        );
        let html = render_with("default", &root, Some("over"), &doc("a.md")).unwrap();
        let map = html.find("type=\"importmap\"").unwrap();
        let mine = html.find("mine.js").unwrap();
        assert!(map < mine, "{html}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[tokio::test]
    async fn theme_settings_are_validated() {
        let root = temp("settings");
        let config = root.join(".config");
        write(
            &config.join("lsdocs/html/settings.toml"),
            "theme = \"mine\"\ntheme_settings = { colour = \"x\" }\n",
        );
        write(
            &root.join("mine/theme.toml"),
            "[settings]\ncolor = \"red\"\n",
        );
        write(
            &root.join("mine/templates/page.html"),
            "{{ theme.color }} {{ lsdocs.version }} {{ page.url }}",
        );
        let plugin = plugin();
        let setup = lsdocs_plugin_sdk::testing::setup(
            &plugin,
            InitializeParams {
                project: ProjectInfo {
                    root: Some(root.to_string_lossy().into_owned()),
                    ..ProjectInfo::default()
                },
                config: ConfigInfo {
                    dir: config.to_string_lossy().into_owned(),
                    name: "html".into(),
                },
                ..InitializeParams::default()
            },
        );
        let ctx = lsdocs_plugin_sdk::testing::context(&setup);
        let params = RenderParams {
            document: doc("a.md"),
            format: FormatInfo::default(),
        };
        let err = Html::default()
            .render(params, &ctx)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("`colour`"), "{err}");
        assert!(err.contains("settings.toml"), "{err}");

        let theme = theme::load("mine", &root, None).unwrap();
        let good = Prepared::new(&theme, Some(&serde_json::json!({"color": "blue"})), "f").unwrap();
        let out =
            render_page(good.env(), &doc("guide/a.md"), &site(), &Options::default()).unwrap();
        assert_eq!(
            out,
            format!("blue {} guide/a.html", env!("CARGO_PKG_VERSION"))
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn asset_urls_are_relative() {
        let root = temp("assets");
        write(&root.join("t/theme.toml"), "");
        write(
            &root.join("t/templates/page.html"),
            "{{ asset('main.css') }}|{{ asset_importmap() }}",
        );
        write(&root.join("t/assets/main.css"), "body {}");
        let hash = &blake3::hash(b"body {}").to_hex()[..8];
        let nested = render_with("t", &root, None, &doc("guide/a.md")).unwrap();
        assert_eq!(nested, format!("../_lsdocs/main.{hash}.css|"));
        let top = render_with("t", &root, None, &doc("a.md")).unwrap();
        assert_eq!(top, format!("_lsdocs/main.{hash}.css|"));

        write(
            &root.join("t/templates/page.html"),
            "{{ asset('nope.css') }}",
        );
        let err = render_with("t", &root, None, &doc("a.md")).unwrap_err();
        assert!(err.contains("`nope.css`"), "{err}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn modules_get_an_import_map() {
        let root = temp("importmap");
        write(&root.join("t/theme.toml"), "");
        write(
            &root.join("t/templates/page.html"),
            "{{ asset_importmap() }}",
        );
        write(&root.join("t/assets/js/main.js"), "import './state.js';");
        write(&root.join("t/assets/js/state.js"), "export {};");
        let main = assets::hashed_path("js/main.js", b"import './state.js';");
        let state = assets::hashed_path("js/state.js", b"export {};");
        let html = render_with("t", &root, None, &doc("guide/a.md")).unwrap();
        let json = html
            .strip_prefix("<script type=\"importmap\">")
            .and_then(|rest| rest.strip_suffix("</script>"))
            .unwrap();
        let map: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(
            map["imports"]["../_lsdocs/js/main.js"],
            format!("../{main}")
        );
        assert_eq!(
            map["imports"]["../_lsdocs/js/state.js"],
            format!("../{state}")
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn sitemaps_list_page_urls() {
        let page = |path: &str, metadata: serde_json::Value| RenderedPage {
            source: String::new(),
            path: path.into(),
            metadata: serde_json::from_value(metadata).unwrap(),
        };
        let pages = vec![
            page("guide/index.html", serde_json::json!({})),
            page("guide/a b.html", serde_json::json!({})),
            page("hidden.html", serde_json::json!({"sitemap": false})),
            page("index.html", serde_json::json!({})),
            page("reindex.html", serde_json::json!({})),
        ];
        assert_eq!(
            sitemap("https://example.com/docs/", &pages),
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n\
             \x20 <url><loc>https://example.com/docs/guide/</loc></url>\n\
             \x20 <url><loc>https://example.com/docs/guide/a%20b.html</loc></url>\n\
             \x20 <url><loc>https://example.com/docs/</loc></url>\n\
             \x20 <url><loc>https://example.com/docs/reindex.html</loc></url>\n\
             </urlset>\n"
        );
    }

    #[test]
    fn templates_can_rewrite_links() {
        let theme = theme::load(DEFAULT_THEME, Path::new(""), None).unwrap();
        let prepared = Prepared::new(&theme, None, "f").unwrap();
        let out = prepared
            .env()
            .render_str(
                "{{ 'a/b.md#x' | link }} {{ 'https://x.org/y.md?a&b' | link }}",
                (),
            )
            .unwrap();
        assert_eq!(out, "a/b.html#x https://x.org/y.md?a&amp;b");
    }

    #[test]
    fn cache_key_follows_the_theme() {
        let dir = temp("key");
        let init = |options: serde_json::Value| {
            lsdocs_plugin_sdk::Setup::with_settings(
                InitializeParams {
                    project: ProjectInfo {
                        root: Some(dir.to_string_lossy().into_owned()),
                        ..ProjectInfo::default()
                    },
                    ..InitializeParams::default()
                },
                options,
            )
        };
        let custom = init(serde_json::json!({"theme": "t"}));
        assert_eq!(cache_key(&custom), None, "unreadable: no caching");
        write(&dir.join("t/theme.toml"), "");
        write(&dir.join("t/templates/page.html"), "a");
        let first = cache_key(&custom).unwrap();
        write(&dir.join("t/templates/page.html"), "b");
        let second = cache_key(&custom).unwrap();
        assert_ne!(second, first);
        write(&dir.join("t/assets/x.css"), "b");
        assert_ne!(cache_key(&custom).unwrap(), second);
        let overridden = init(serde_json::json!({"theme": "t", "overrides": "o"}));
        assert_eq!(cache_key(&overridden), None, "missing overrides");
        let built_in = cache_key(&init(serde_json::Value::Null)).unwrap();
        assert_eq!(cache_key(&init(serde_json::Value::Null)).unwrap(), built_in);
        assert_ne!(
            cache_key(&init(serde_json::json!({"theme": "plain"}))).unwrap(),
            built_in
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A theme directory and the overrides are settings files (so `lsdocs
    /// serve` restarts the plugin when they change); built-in themes are
    /// not.
    #[test]
    fn theme_directories_are_settings_files() {
        let dir = temp("watched");
        let setup = || {
            plugin()
                .setup(&InitializeParams {
                    config: lsdocs_plugin_sdk::protocol::ConfigInfo {
                        dir: dir.join(".config").to_string_lossy().into_owned(),
                        name: "html".into(),
                    },
                    ..InitializeParams::default()
                })
                .unwrap()
                .config_files
        };
        let builtin = setup();
        assert!(
            builtin.iter().all(|f| !Path::new(f).is_absolute()),
            "{builtin:?}"
        );
        write(
            &dir.join(".config/lsdocs/html/settings.toml"),
            "theme = \"t\"\noverrides = \"o\"\n",
        );
        write(&dir.join("t/theme.toml"), "");
        write(&dir.join("t/templates/page.html"), "a");
        write(&dir.join("o/assets/x.css"), "b");
        let files = setup();
        let abs = std::path::absolute(&dir).unwrap();
        for path in [
            "t",
            "t/theme.toml",
            "t/templates",
            "t/templates/page.html",
            "t/assets",
            "o",
            "o/templates",
            "o/assets",
            "o/assets/x.css",
        ] {
            let path = path
                .split('/')
                .fold(abs.clone(), |p, part| p.join(part))
                .to_string_lossy()
                .into_owned();
            assert!(files.contains(&path), "{path} not in {files:?}");
        }
        // So do the stylesheet of a font and its files.
        write(
            &dir.join(".config/lsdocs/html/settings.toml"),
            "[theme_settings]\nfont_code = \"mono.css\"\n",
        );
        write(
            &dir.join("mono.css"),
            "@font-face { font-family: M; src: url(m.woff2) }",
        );
        let files = setup();
        for name in ["mono.css", "m.woff2"] {
            let path = abs.join(name).to_string_lossy().into_owned();
            assert!(files.contains(&path), "{path} not in {files:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_toc_lists_items() {
        let item = |id: &str, kind: &str, children: Vec<serde_json::Value>| {
            serde_json::json!({
                "id": id, "title": id, "name": format!("p.{id}<T>"), "kind": kind,
                "children": children,
            })
        };
        let render = |theme: &str, toc: serde_json::Value| {
            let mut doc = doc("a.md");
            doc.metadata.insert("toc".into(), toc);
            let html = render_with(theme, Path::new(""), None, &doc).unwrap();
            let (_, toc) = html.split_once("On this page").unwrap();
            toc[..toc.find("</nav>").or(toc.find("</details>")).unwrap()].to_owned()
        };
        let badge = |group: &str, kind: &str, letter: &str| {
            format!(
                "<span class=\"lsd-toc-badge\" data-group=\"{group}\" role=\"img\" \
                 title=\"{kind}\" aria-label=\"{kind}\">{letter}</span>"
            )
        };
        let methods = vec![item("m", "method", Vec::new())];
        let toc = serde_json::json!([
            {"id": "s", "title": "S", "level": 2, "children": [
                item("c", "class", methods.clone()),
                {"id": "h", "title": "H", "level": 3, "children": [
                    {"id": "i", "title": "I", "level": 4, "children": []},
                ]},
            ]},
            item("t", "type alias", Vec::new()),
            item("mod", "module", Vec::new()),
            item("r", "re-export", Vec::new()),
            {"id": "n", "title": "N", "children": []},
        ]);
        let html = render("default", toc.clone());
        for badge in [
            badge("data", "class", "C"),
            badge("procedure", "method", "M"),
            badge("alias", "type alias", "T"),
            badge("other", "module", "M"),
            badge("other", "re-export", "R"),
        ] {
            assert!(html.contains(&badge), "{badge}: {html}");
        }
        assert_eq!(html.matches("lsd-toc-badge").count(), 5, "{html}");
        assert!(
            html.contains(&format!(
                "<a href=\"#c\" title=\"p.c&lt;T&gt;\">{}c</a>",
                badge("data", "class", "C")
            )),
            "{html}"
        );
        // Of the nested lists, those of S and of the class hold items.
        assert_eq!(
            html.matches("<div class=\"lsd-tier lsd-toc-items\">")
                .count(),
            2
        );
        assert!(html.contains("<a href=\"#h\">H</a>\n<ul>"), "{html}");
        // The plain theme lists the same, without badges.
        let plain = render("plain", toc);
        assert!(plain.contains("<a href=\"#c\">c</a>"), "{plain}");
        assert!(!plain.contains("lsd-toc"), "{plain}");

        // Without items.
        let html = render(
            "default",
            serde_json::json!([{"id": "a", "title": "A", "level": 2, "children": [
                {"id": "b", "title": "B", "level": 3, "children": []},
            ]}]),
        );
        assert!(
            !html.contains("lsd-toc-items") && !html.contains("lsd-toc-badge"),
            "{html}"
        );

        // The list of the only top entry is open, those in it are not.
        let html = render(
            "default",
            serde_json::json!([item("mod", "module", vec![item("c", "class", methods)])]),
        );
        let (first, rest) = html.split_once("#c").unwrap();
        assert!(!first.contains("lsd-toc-items"), "{html}");
        assert!(
            rest.contains("<div class=\"lsd-tier lsd-toc-items\">"),
            "{html}"
        );
    }

    /// A page with every part of the default theme's chrome: navigation,
    /// neighbors, a table of contents, and a link in its content.
    fn full_doc(source: &str) -> Document {
        let mut full = doc(source);
        full.children.push(Node::Paragraph(Paragraph {
            children: vec![Node::Link(Link {
                url: "https://example.org/in-content".into(),
                children: vec![text("out")],
                ..Link::default()
            })],
            ..Paragraph::default()
        }));
        full.metadata.insert(
            "toc".into(),
            serde_json::json!([{"id": "a", "title": "A", "level": 2, "children": []}]),
        );
        full.metadata.insert(
            "nav".into(),
            serde_json::json!({
                "items": [
                    {"title": "Home", "url": "index.md", "source": "index.md"},
                    {"title": "Guide", "open": true, "children": [
                        {"title": "A", "url": "guide/a.md", "source": "guide/a.md", "current": true},
                    ]},
                ],
                "prev": {"title": "Home", "url": "index.md", "source": "index.md"},
                "next": {"title": "B", "url": "guide/b.md", "source": "guide/b.md"},
            }),
        );
        full
    }

    /// Renders `doc` with the built-in default theme and `settings`.
    fn render_default(settings: serde_json::Value, doc: &Document) -> Result<String, String> {
        let theme = theme::load(DEFAULT_THEME, Path::new(""), None)?;
        let prepared = Prepared::new(&theme, Some(&settings), "html/settings.toml")?;
        render_page(prepared.env(), doc, &site(), &Options::default()).map_err(|e| e.to_string())
    }

    /// The page `source`, titled `title`, with a table of contents and the
    /// navigation: a home page, a landing page (`guide/index.md`) with two
    /// pages, one of them a section in turn, and a group.
    fn menu_doc(source: &str, title: &str) -> Document {
        let mut page = doc(source);
        page.metadata
            .insert("title".into(), serde_json::json!(title));
        page.metadata.insert(
            "toc".into(),
            serde_json::json!([
                {"id": "a", "title": "A", "level": 2, "children": [
                    {"id": "b", "title": "B", "level": 3, "children": []},
                ]},
                {"id": "c", "title": "C", "level": 2, "children": [
                    {"id": "k", "title": "K", "name": "m.K", "kind": "class", "children": [
                        {"id": "f", "title": "f", "name": "m.K.f", "kind": "method", "children": []},
                    ]},
                ]},
            ]),
        );
        let item = |title: &str, at: &str, children: Vec<serde_json::Value>| {
            let mut item = serde_json::json!({"title": title});
            if !at.is_empty() {
                item["source"] = at.into();
                if at == source {
                    item["current"] = true.into();
                }
            }
            if !children.is_empty() {
                if at == source
                    || children
                        .iter()
                        .any(|c| c["current"] == true || c["open"] == true)
                {
                    item["open"] = true.into();
                }
                item["children"] = children.into();
            }
            item
        };
        page.metadata.insert(
            "nav".into(),
            serde_json::json!({"items": [
                item("Home", "index.md", vec![]),
                item("Guide <b> & \"c\" {title}", "guide/index.md", vec![
                    item("Install", "guide/install.md", vec![]),
                    item("Deep", "guide/deep/index.md", vec![
                        item("Down", "guide/deep/down.md", vec![]),
                    ]),
                ]),
                item("Reference", "", vec![item("Cli", "cli.md", vec![])]),
            ]}),
        );
        page
    }

    /// The ids of the checked boxes of the menu's tiers.
    fn open_tiers(html: &str) -> Vec<&str> {
        html.split("<input class=\"lsd-tier-toggle\"")
            .skip(1)
            .map(|rest| &rest[..rest.find('>').unwrap()])
            .filter(|input| input.ends_with(" checked"))
            .map(|input| input.split("id=\"").nth(1).unwrap())
            .map(|id| &id[..id.find('"').unwrap()])
            .collect()
    }

    const MENU_PAGES: [&str; 5] = [
        "index.md",
        "guide/install.md",
        "guide/index.md",
        "guide/deep/down.md",
        "genindex.md",
    ];

    #[test]
    fn the_contents_are_titled_with_the_page() {
        let page = menu_doc("guide/install.md", "A <b> & \"c\"");
        let title = |settings| {
            let html = render_default(settings, &page).unwrap();
            assert!(
                html.contains("<nav class=\"lsd-toc-sidebar\" aria-label=\"On this page\">"),
                "{html}"
            );
            let (_, title) = html.split_once("<p class=\"lsd-toc-title").unwrap();
            title[..title.find("</p>").unwrap()].to_owned()
        };
        let own = title(serde_json::json!({"toc_title_is_page_title": true}));
        assert!(
            own.contains("<span>A &lt;b&gt; &amp; &quot;c&quot;</span>"),
            "{own}"
        );
        assert!(!own.contains("On this page"), "{own}");
        let default = title(serde_json::json!({}));
        assert!(default.contains("<span>On this page</span>"), "{default}");
    }

    #[test]
    fn the_contents_are_in_the_page_once() {
        for integrate in [false, true] {
            for (source, nav) in MENU_PAGES
                .map(|s| (s, true))
                .into_iter()
                .chain([("a.md", false)])
            {
                let mut page = menu_doc(source, "T");
                if !nav {
                    page.metadata.remove("nav");
                }
                // The contents' tiers are not counted with the pages'.
                if source == "guide/index.md" {
                    page.metadata.insert(
                        "toc".into(),
                        serde_json::json!([{"id": "a", "title": "A", "level": 2}]),
                    );
                }
                let html =
                    render_default(serde_json::json!({"toc_integrate": integrate}), &page).unwrap();
                let at = format!("{source}, {integrate}: {html}");
                assert_eq!(html.matches("<lsd-toc>").count(), 1, "{at}");
                // Without other pages, the contents are the whole menu.
                assert_eq!(
                    html.matches("id=\"lsd-contents\"").count(),
                    usize::from(nav),
                    "{at}"
                );
                let mut ids = std::collections::BTreeSet::new();
                for id in html.split(" id=\"").skip(1) {
                    let id = &id[..id.find('"').unwrap()];
                    assert!(ids.insert(id), "{id} twice: {at}");
                }
                // Every label is of a box.
                for id in html.split(" for=\"").skip(1) {
                    let id = &id[..id.find('"').unwrap()];
                    assert!(ids.contains(id), "no {id}: {at}");
                }
            }
        }
    }

    #[test]
    fn integrated_contents_are_below_the_current_page() {
        let render = |source: &str, integrate: bool| {
            let page = menu_doc(source, "T");
            let html =
                render_default(serde_json::json!({"toc_integrate": integrate}), &page).unwrap();
            let start = html.find("<nav class=\"lsd-nav\"").unwrap();
            let end = html.find("<main").unwrap();
            html[start..end].to_owned()
        };
        // In the page's row: no other row starts or ends in between.
        let html = render("guide/install.md", true);
        let (_, row) = html.split_once("aria-current=\"page\"").unwrap();
        let (row, _) = row.split_once("<lsd-toc>").unwrap();
        assert!(!row.contains("<li") && !row.contains("</li>"), "{html}");
        // A landing page's, before the pages below it.
        let html = render("guide/index.md", true);
        let (_, row) = html.split_once("aria-current=\"page\"").unwrap();
        let (row, rest) = row.split_once("<lsd-toc>").unwrap();
        assert!(!row.contains("<li") && !row.contains("</li>"), "{html}");
        assert!(rest.contains("Install"), "{html}");
        // Of a page that is not in the navigation: first.
        let html = render("genindex.md", true);
        let (before, _) = html.split_once("<lsd-toc>").unwrap();
        assert_eq!(before.matches("<li").count(), 1, "{html}");
        // Without the setting, after the navigation.
        for source in MENU_PAGES {
            let html = render(source, false);
            let (before, _) = html.split_once("<lsd-toc>").unwrap();
            assert!(before.contains("</nav>"), "{html}");
        }
    }

    #[test]
    fn a_replaced_navigation_leaves_the_contents() {
        let root = temp("nav-override");
        write(
            &root.join("over/templates/page.html"),
            "{% extends \"theme/page.html\" %}{% block nav %}<nav>Mine</nav>{% endblock %}",
        );
        let theme = theme::load(DEFAULT_THEME, &root, Some(Path::new("over"))).unwrap();
        for integrate in [false, true] {
            let settings = serde_json::json!({"toc_integrate": integrate});
            let prepared = Prepared::new(&theme, Some(&settings), "settings").unwrap();
            let page = menu_doc("guide/install.md", "T");
            let html = render_page(prepared.env(), &page, &site(), &Options::default()).unwrap();
            assert_eq!(html.matches("<lsd-toc>").count(), 1, "{integrate}: {html}");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rows_say_what_they_open() {
        let html =
            render_default(serde_json::json!({}), &menu_doc("guide/install.md", "T")).unwrap();
        // A page: a link alone.
        assert!(
            html.contains("<li><a href=\"../index.html\">Home</a></li>"),
            "{html}"
        );
        // A landing page: a link, and apart from it a box, its button and
        // the tier, whose title is a link too.
        let row = "<li class=\"lsd-nav-section\"><a href=\"deep/index.html\">Deep</a>\
                   <input class=\"lsd-tier-toggle\" type=\"checkbox\" id=\"lsd-nav-2\" \
                   autocomplete=\"off\" aria-label=\"Pages in Deep\">\
                   <label class=\"lsd-tier-open\" for=\"lsd-nav-2\"><svg ";
        assert!(html.contains(row), "{html}");
        let (_, tier) = html.split_once(row).unwrap();
        let (_, tier) = tier
            .split_once("<div class=\"lsd-tier\">\n<div class=\"lsd-tier-bar\">")
            .unwrap();
        assert!(
            tier.starts_with("<label class=\"lsd-tier-back\" for=\"lsd-nav-2\"><svg "),
            "{tier}"
        );
        let (bar, _) = tier.split_once("</div>").unwrap();
        assert!(
            bar.ends_with("</label><a href=\"deep/index.html\">Deep</a>"),
            "{bar}"
        );
        // A group: no link, its title in the labels.
        assert!(
            html.contains(
                "<li class=\"lsd-nav-section\"><input class=\"lsd-tier-toggle\" type=\"checkbox\" \
                 id=\"lsd-nav-3\" autocomplete=\"off\" aria-label=\"Pages in Reference\">\
                 <label class=\"lsd-tier-open lsd-tier-row\" for=\"lsd-nav-3\">\
                 <span>Reference</span><svg "
            ),
            "{html}"
        );
        let (_, tier) = html
            .split_once("<label class=\"lsd-tier-back\" for=\"lsd-nav-3\">")
            .unwrap();
        let (back, _) = tier.split_once("</label></div>").unwrap();
        assert!(back.ends_with("<span>Reference</span>"), "{back}");
    }

    #[test]
    fn the_menu_opens_at_the_current_page() {
        for (source, open) in [
            ("index.md", &[][..]),
            ("guide/install.md", &["lsd-nav-1"]),
            ("guide/index.md", &["lsd-nav-1"]),
            ("guide/deep/down.md", &["lsd-nav-1", "lsd-nav-2"]),
            ("cli.md", &["lsd-nav-3"]),
            ("genindex.md", &[]),
        ] {
            let html = render_default(serde_json::json!({}), &menu_doc(source, "T")).unwrap();
            assert_eq!(open_tiers(&html), open, "{source}: {html}");
        }
    }

    #[test]
    fn the_contents_can_be_opened_from_every_page() {
        let button = "<input class=\"lsd-tier-toggle\" type=\"checkbox\" id=\"lsd-contents\" \
                      autocomplete=\"off\" aria-label=\"On this page\">\
                      <label class=\"lsd-tier-open";
        for integrate in [false, true] {
            let render = |source: &str| {
                render_default(
                    serde_json::json!({"toc_integrate": integrate}),
                    &menu_doc(source, "T"),
                )
                .unwrap()
            };
            // In the page's row.
            let html = render("guide/install.md");
            assert!(
                html.contains(&format!("aria-current=\"page\">Install</a>{button}\" for")),
                "{html}"
            );
            // At the end of the bar of a landing page's tier.
            let html = render("guide/index.md");
            let (before, after) = html.split_once(button).unwrap();
            let (_, bar) = before.rsplit_once("<div class=\"lsd-tier-bar\">").unwrap();
            assert!(bar.contains("aria-current=\"page\""), "{html}");
            assert!(after[after.find("</label>").unwrap()..].starts_with("</label></div>"));
            // In a row of its own.
            let html = render("genindex.md");
            assert!(
                html.contains(&format!(
                    "<li class=\"lsd-nav-page\">{button} lsd-tier-row\" \
                     for=\"lsd-contents\"><span>T</span>"
                )),
                "{html}"
            );
        }
        // A page without contents has none.
        let mut page = menu_doc("genindex.md", "T");
        page.metadata.remove("toc");
        for page in [page, {
            let mut page = menu_doc("guide/install.md", "T");
            page.metadata.insert("toc".into(), serde_json::json!([]));
            page
        }] {
            let html = render_default(serde_json::json!({"toc_integrate": true}), &page).unwrap();
            assert!(
                !html.contains("lsd-contents") && !html.contains("lsd-nav-page"),
                "{html}"
            );
        }
    }

    #[test]
    fn members_have_tiers() {
        let html =
            render_default(serde_json::json!({}), &menu_doc("guide/install.md", "T")).unwrap();
        // C holds a class, which holds a method. A holds a heading.
        for (id, name) in [("lsd-toc-1", "C"), ("lsd-toc-2", "K")] {
            assert!(
                html.contains(&format!(
                    "<input class=\"lsd-tier-toggle\" type=\"checkbox\" id=\"{id}\" \
                     autocomplete=\"off\" aria-label=\"Members of {name}\">"
                )),
                "{html}"
            );
            assert!(
                html.contains(&format!("<label class=\"lsd-tier-back\" for=\"{id}\">")),
                "{html}"
            );
        }
        assert!(!html.contains("lsd-toc-3"), "{html}");
        assert!(!html.contains("Members of A"), "{html}");
        // The page's only entry holds the list of the first tier.
        let mut page = menu_doc("guide/install.md", "T");
        page.metadata.insert(
            "toc".into(),
            serde_json::json!([{"id": "m", "title": "m", "kind": "module", "children": [
                {"id": "K", "title": "K", "kind": "class", "children": [
                    {"id": "f", "title": "f", "kind": "method", "children": []},
                ]},
            ]}]),
        );
        let html = render_default(serde_json::json!({}), &page).unwrap();
        assert!(html.contains("aria-label=\"Members of K\""), "{html}");
        assert!(!html.contains("aria-label=\"Members of m\""), "{html}");
    }

    #[test]
    fn names_of_tiers_are_escaped() {
        let html =
            render_default(serde_json::json!({}), &menu_doc("guide/install.md", "T")).unwrap();
        let title = "Guide &lt;b&gt; &amp; &quot;c&quot; {title}";
        assert!(
            html.contains(&format!("aria-label=\"Pages in {title}\"")),
            "{html}"
        );
        assert!(html.contains(&format!(">{title}</a>")), "{html}");
        assert!(!html.contains("Guide <b>"), "{html}");
    }

    #[test]
    fn picker_in_versioned_header() {
        let theme = theme::load(DEFAULT_THEME, Path::new(""), None).unwrap();
        let prepared = Prepared::new(&theme, None, "settings").unwrap();
        let version = VersionsInfo {
            version: "2.1".into(),
            title: "2.1".into(),
            aliases: vec![],
            list: "../versions.json".into(),
            versions: vec![ListedVersion {
                version: "2.1".into(),
                title: "Two \"one\" 'x' <y>".into(),
                aliases: vec![],
            }],
        };
        let html = render_page_with(
            prepared.env(),
            &doc("guide/a.md"),
            &site(),
            Some(&version),
            &Options::default(),
        )
        .unwrap();
        let at = html.find("<lsd-versions").unwrap();
        let element = &html[at..at + html[at..].find('>').unwrap()];
        assert!(
            element.contains("data-list=\"../../versions.json\""),
            "{element}"
        );
        assert!(element.contains("data-current=\"2.1\""), "{element}");
        assert!(element.contains("data-page=\"guide/a.html\""), "{element}");
        assert!(element.contains("data-fallback='[{"), "{element}");
        // In single quotes, and parses back as the list.
        let fallback = &element[element.find("data-fallback='").unwrap() + 15..];
        let fallback = &fallback[..fallback.find('\'').unwrap()];
        let parsed: serde_json::Value = serde_json::from_str(fallback).unwrap();
        assert_eq!(parsed[0]["title"], "Two \"one\" 'x' <y>");
        assert!(element.contains(" hidden"), "{element}");
        assert!(html.find("<lsd-search").unwrap() < at, "{html}");
        assert!(at < html.find("<lsd-palette").unwrap(), "{html}");
    }

    #[test]
    fn picker_without_versions_has_no_list() {
        let html = page(&doc("a.md"), &site()).unwrap();
        let at = html.find("<lsd-versions").unwrap();
        let element = &html[at..at + html[at..].find('>').unwrap()];
        assert!(!element.contains("data-list"), "{element}");
        assert!(element.contains("data-page=\"a.html\""), "{element}");
    }

    #[test]
    fn repo_link_follows_setting() {
        let html = render_default(serde_json::json!({}), &doc("a.md")).unwrap();
        assert!(!html.contains("lsd-repo"), "{html}");
        let cases = [
            ("https://github.com/lsdocs/lsdocs", "github"),
            ("https://gitlab.com/a/b", "gitlab"),
            ("https://codeberg.org/a/b", "codeberg"),
            ("https://bitbucket.org/a/b", "bitbucket"),
            ("https://git.example.com/a/b", "code"),
        ];
        for (url, icon) in cases {
            let html = render_default(serde_json::json!({"repo_url": url}), &doc("a.md")).unwrap();
            let link = format!("<a class=\"lsd-repo\" href=\"{url}\" title=\"Repository\">");
            let at = html.find(&link);
            assert!(at.is_some(), "{url}: {html}");
            let at = at.unwrap();
            assert!(html.find("<lsd-search").unwrap() < at, "{html}");
            assert!(
                html[at..].contains(&format!("data-icon=\"{icon}\"")),
                "{url}: {}",
                &html[at..at + 400]
            );
        }
    }

    #[test]
    fn repo_url_must_be_a_string() {
        let err = render_default(serde_json::json!({"repo_url": 1}), &doc("a.md")).unwrap_err();
        assert!(err.contains("`repo_url` must be"), "{err}");
    }

    #[test]
    fn default_theme_settings_reach_the_page() {
        let html = render_default(
            serde_json::json!({
                "primary": "teal",
                "accent": "#123456",
                "scheme": "dark",
                "language": "de",
                "font_text": "Inter",
                "font_code": "system",
                "logo": "images/logo.svg",
                "favicon": "images/icon.png",
                "extra_css": ["css/extra.css"],
                "extra_js": ["https://example.com/x.js"],
                "social": [{"icon": "mail", "link": "mailto:a@example.com"}],
                "footer": "Copyright &copy; Us",
                "edit_url": "https://example.com/edit/main/{path}",
            }),
            &full_doc("guide/a.md"),
        )
        .unwrap();
        assert!(html.contains("--lsd-primary: #009485;"), "{html}");
        assert!(html.contains("--lsd-accent: #123456;"), "{html}");
        assert!(
            html.contains("<html lang=\"de\" data-lsd-scheme=\"dark\""),
            "{html}"
        );
        assert!(
            html.contains("localStorage.getItem(\"lsd-scheme\")"),
            "{html}"
        );
        assert!(
            html.contains("--lsd-font-text: \"Inter\", var(--lsd-font-system);"),
            "{html}"
        );
        assert!(html.contains("src=\"../images/logo.svg\""), "{html}");
        assert!(
            html.contains("<link rel=\"icon\" href=\"../images/icon.png\">"),
            "{html}"
        );
        assert!(
            html.contains("<link rel=\"stylesheet\" href=\"../css/extra.css\">"),
            "{html}"
        );
        assert!(
            html.contains("<script src=\"https://example.com/x.js\" defer></script>"),
            "{html}"
        );
        assert!(html.contains("href=\"mailto:a@example.com\""), "{html}");
        assert!(html.contains("Copyright &copy; Us"), "{html}");
        assert!(
            html.contains("href=\"https://example.com/edit/main/guide/a.md\""),
            "{html}"
        );
        // A generated page has no source file to edit.
        let mut generated = full_doc("guide/a.md");
        generated
            .metadata
            .insert("generated".into(), serde_json::json!(true));
        let html = render_default(
            serde_json::json!({"edit_url": "https://example.com/edit/{path}"}),
            &generated,
        )
        .unwrap();
        assert!(!html.contains("lsd-edit"), "{html}");
        // Without settings: no edit link, logo or extra files.
        let html = render_default(serde_json::json!({}), &full_doc("guide/a.md")).unwrap();
        assert!(html.contains("--lsd-primary: #4051b5;"), "{html}");
        assert!(!html.contains("lsd-edit"), "{html}");
        assert!(!html.contains("<img"), "{html}");
        assert!(!html.contains("rel=\"icon\""), "{html}");
    }

    /// A stylesheet of the site or of a plugin can set what the settings
    /// set: that is in a layer, and not on an element.
    #[test]
    fn a_stylesheet_wins_over_the_settings() {
        let html = render_default(
            serde_json::json!({
                "primary": "rgb(0 0 0 / 50%)",
                "accent": "red</style>",
                "extra_css": ["css/extra.css"],
            }),
            &doc("a.md"),
        )
        .unwrap();
        let (_, tag) = html.split_once("<html").unwrap();
        let (tag, _) = tag.split_once('>').unwrap();
        assert!(!tag.contains("style"), "{tag}");
        let (before, style) = html.split_once("<style>").unwrap();
        let (style, after) = style.split_once("</style>").unwrap();
        assert!(style.starts_with("@layer lsd-base { :root {"), "{style}");
        assert!(style.ends_with("} }"), "{style}");
        // As written: nothing in `<style>` is read as HTML.
        assert!(
            style.contains("--lsd-primary: rgb(0 0 0 / 50%);"),
            "{style}"
        );
        assert!(style.contains("--lsd-accent: red/style>;"), "{style}");
        // A typo in a color does not cost the fonts.
        assert!(
            style.find("-font-code") < style.find("-primary:"),
            "{style}"
        );
        // The first layer of a page comes first of all, so the theme's
        // stylesheet, which has their order, goes before.
        assert!(before.contains("content."), "{before}");
        assert!(after.contains("css/extra.css"), "{after}");
    }

    #[test]
    fn default_theme_settings_are_checked_inside() {
        let file = "html/settings.toml";
        for (settings, key) in [
            (serde_json::json!({"social": [{"icon": "mail"}]}), "social"),
            (
                serde_json::json!({"social": [{"icon": "mail", "link": "x", "url": "y"}]}),
                "social",
            ),
            (serde_json::json!({"social": ["mail"]}), "social"),
            (serde_json::json!({"extra_css": [1]}), "extra_css"),
            (serde_json::json!({"extra_js": [{}]}), "extra_js"),
        ] {
            let err = render_default(settings.clone(), &doc("a.md")).unwrap_err();
            assert!(
                err.contains(&format!("`{key}`")) && err.contains(file),
                "{settings}: {err}"
            );
        }
    }

    #[test]
    fn no_third_party_requests() {
        let full = full_doc("guide/a.md");
        let html = render_default(serde_json::json!({}), &full).unwrap();
        let content = body(&full, &Options::default());
        assert!(content.contains("https://example.org/in-content"));
        let chrome = html.replace(&content, "");
        for scheme in ["http:", "https:", "//"] {
            let hits: Vec<_> = chrome
                .match_indices(scheme)
                .map(|(at, _)| &chrome[at.saturating_sub(40)..(at + 40).min(chrome.len())])
                .collect();
            assert!(hits.is_empty(), "{scheme}: {hits:#?}");
        }
        let theme = theme::load(DEFAULT_THEME, Path::new(""), None).unwrap();
        for (path, bytes) in &theme.assets {
            let text = String::from_utf8_lossy(bytes).replace(['"', '\''], "");
            for request in ["url(http", "url(//", "@import"] {
                assert!(!text.contains(request), "{path}: {request}");
            }
        }
    }

    #[test]
    fn the_drawer_switch_takes_focus_only_where_it_shows() {
        let theme = theme::load(DEFAULT_THEME, Path::new(""), None).unwrap();
        let css = String::from_utf8(theme.assets["theme.css"].clone()).unwrap();
        let css = css.split_whitespace().collect::<Vec<_>>().join(" ");
        // Neither do the checkboxes of the menu's tiers.
        let (page, menu) = css.split_once("@layer lsd-menu").unwrap();
        let hidden = page
            .split_once(" .lsd-tier-toggle, .lsd-tier-open:not(.lsd-tier-row)")
            .unwrap()
            .1;
        assert!(hidden[..hidden.find('}').unwrap()].ends_with("{ display: none; "));
        assert!(menu.contains(" .lsd-tier-toggle { display: block;"));
        let (wide, narrow) = css
            .split_once("@media screen and (width < 76.25em)")
            .unwrap();
        // Hidden (so out of the tab order) by default, ...
        let rule = &wide[wide.find(".lsd-drawer-toggle {").unwrap()..];
        let rule = &rule[..rule.find('}').unwrap()];
        assert!(rule.contains("visibility: hidden;"), "{rule}");
        // ... shown with its button below 76.25em, and hidden again
        // where the button is (no navigation, 60em to 76.25em).
        let (middle, small) = narrow
            .split_once(" @media screen and (width < 60em)")
            .unwrap();
        assert!(middle.contains(".lsd-drawer-toggle { visibility: visible; }"));
        assert!(
            middle.contains("body:not(:has(.lsd-nav)) .lsd-drawer-toggle { visibility: hidden; }")
        );
        assert!(
            small.contains("body:not(:has(.lsd-nav)) .lsd-drawer-toggle { visibility: visible; }")
        );
    }

    /// Delivers the collection `name` with `entries` (and their sources),
    /// as the host does.
    async fn deliver(
        plugin: &Plugin,
        ctx: &Context,
        name: &str,
        entries: Vec<(Option<&str>, serde_json::Value)>,
    ) {
        let entries = entries
            .into_iter()
            .map(|(source, value)| Entry {
                from: "render-html".into(),
                source: source.map(Into::into),
                value,
            })
            .collect();
        plugin
            .collection(
                CollectionParams {
                    name: name.into(),
                    entries,
                    format: FormatInfo::default(),
                },
                ctx,
            )
            .await
            .unwrap();
    }

    /// A file of the hook result's `files` entries: its path and bytes
    /// (read from the stash).
    #[derive(Debug)]
    struct Written {
        path: String,
        output: Vec<u8>,
    }

    /// The files `result` writes, in order.
    fn written(ctx: &Context, result: &HookProjectResult) -> Vec<Written> {
        result
            .entries
            .get("files")
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|e| {
                let entry: FileEntry = serde_json::from_value(e.clone()).unwrap();
                let output = ctx
                    .stash()
                    .read(&lsdocs_plugin_sdk::shape::File(entry.content))
                    .unwrap();
                Written {
                    path: entry.path,
                    output,
                }
            })
            .collect()
    }

    /// Runs the hook `files` after rendering `pages` (with the search
    /// entries `entries`), as the host does: the `pages` and
    /// `html-search-entries` collections first.
    async fn files_with(
        plugin: &Plugin,
        ctx: &Context,
        pages: Vec<RenderedPage>,
        entries: Vec<(Option<&str>, serde_json::Value)>,
    ) -> (HookProjectResult, Vec<Written>) {
        let pages = pages
            .iter()
            .map(|p| (None, serde_json::to_value(p).unwrap()))
            .collect();
        deliver(plugin, ctx, "pages", pages).await;
        deliver(plugin, ctx, "html-search-entries", entries).await;
        deliver(plugin, ctx, "html-drawn-files", vec![]).await;
        let result = plugin
            .hook_project(
                HookProjectParams {
                    hook: "files".into(),
                    format: FormatInfo::default(),
                },
                ctx,
            )
            .await
            .unwrap();
        let files = written(ctx, &result);
        (result, files)
    }

    /// [`files_with`] without search entries.
    async fn files(
        plugin: &Plugin,
        ctx: &Context,
        pages: Vec<RenderedPage>,
    ) -> (HookProjectResult, Vec<Written>) {
        files_with(plugin, ctx, pages, vec![]).await
    }

    /// The setup of [`plugin`] with `settings` and `site`, and a stash.
    fn setup_with(settings: serde_json::Value, site: SiteInfo) -> lsdocs_plugin_sdk::Setup {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        lsdocs_plugin_sdk::Setup::with_settings(
            InitializeParams {
                site,
                stash: temp(&format!("stash-{n}")).to_string_lossy().into_owned(),
                ..InitializeParams::default()
            },
            settings,
        )
    }

    #[tokio::test]
    async fn files_writes_the_assets() {
        let setup = setup_with(
            serde_json::json!({"theme": "plain", "sitemap": false}),
            SiteInfo::default(),
        );
        let ctx = lsdocs_plugin_sdk::testing::context(&setup);
        let (_, files) = files(&plugin(), &ctx, vec![]).await;
        let paths: Vec<_> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths.len(), 1, "{paths:?}");
        // No search index for a theme without search.
        assert!(!paths.contains(&search::PATH), "{paths:?}");
        assert!(
            paths[0].starts_with("_lsdocs/plain.") && paths[0].ends_with(".css"),
            "{paths:?}"
        );
    }

    /// The plugin takes fonts from the project that it is for, writes them,
    /// links them and says what is odd about them.
    #[tokio::test]
    async fn fonts_of_the_project() {
        let root = temp("project-fonts");
        write(
            &root.join("mono.css"),
            "@font-face { font-family: M; src: url(m.woff2), url(https://x.org/m.ttf) }",
        );
        write(&root.join("m.woff2"), "M");
        let mut setup = setup_with(
            serde_json::json!({"theme_settings": {"font_code": "mono.css"}, "sitemap": false}),
            SiteInfo::default(),
        );
        setup.params.project.root = Some(root.to_string_lossy().into_owned());
        let ctx = lsdocs_plugin_sdk::testing::context(&setup);
        let plugin = plugin();
        deliver(&plugin, &ctx, "html-assets", vec![]).await;
        deliver(&plugin, &ctx, "versions", vec![]).await;
        let params = RenderParams {
            document: doc("a.md"),
            format: FormatInfo::default(),
        };
        let page = plugin.render(params, &ctx).await.unwrap();
        let page = String::from_utf8(page.output).unwrap();
        let (result, files) = files(&plugin, &ctx, vec![]).await;

        let sheet = files.iter().find(|f| f.path.contains("/fonts/mono/mono."));
        let link = format!("<link rel=\"stylesheet\" href=\"{}\">", sheet.unwrap().path);
        assert!(page.contains(&link), "{page}");
        assert!(files.iter().any(|f| f.path.contains("/fonts/mono/m.")));
        let messages: Vec<&str> = result
            .diagnostics
            .iter()
            .map(|d| d.message.as_str())
            .collect();
        assert_eq!(messages.len(), 1, "{messages:?}");
        assert!(messages[0].contains("https://x.org/m.ttf"), "{messages:?}");
    }

    #[tokio::test]
    async fn the_default_theme_gets_a_search_index() {
        let setup = setup_with(serde_json::json!({"sitemap": false}), SiteInfo::default());
        let ctx = lsdocs_plugin_sdk::testing::context(&setup);
        let plugin = plugin();
        deliver(&plugin, &ctx, "html-assets", vec![]).await;
        deliver(&plugin, &ctx, "versions", vec![]).await;
        let rendered = plugin
            .render(
                RenderParams {
                    document: doc("a.md"),
                    format: FormatInfo::default(),
                },
                &ctx,
            )
            .await
            .unwrap();
        let entry = serde_json::to_value(search::entry(&doc("a.md"))).unwrap();
        assert_eq!(
            rendered.entries.get("html-search-entries"),
            Some(&vec![entry.clone()])
        );
        let page = String::from_utf8(rendered.output).unwrap();
        assert!(
            page.contains("data-index=\"_lsdocs/search.json\""),
            "{page}"
        );
        let (_, files) = files_with(
            &plugin,
            &ctx,
            vec![RenderedPage {
                source: "a.md".into(),
                path: "a.html".into(),
                ..Default::default()
            }],
            vec![(Some("a.md"), entry)],
        )
        .await;
        let index = files.iter().find(|f| f.path == search::PATH).unwrap();
        let index: serde_json::Value = serde_json::from_slice(&index.output).unwrap();
        assert_eq!(index["pages"][0]["url"], "a.html");
        assert_eq!(index["pages"][0]["title"], "Tom & Jerry");
    }

    /// The sitemap is written with an absolute `base_url`; without one,
    /// asking for it is a warning, and not asking is silent.
    #[tokio::test]
    async fn files_writes_the_sitemap() {
        let pages = || {
            vec![RenderedPage {
                source: "index.md".into(),
                path: "index.html".into(),
                ..Default::default()
            }]
        };
        let site = |base: Option<&str>| SiteInfo {
            base_url: base.map(Into::into),
            ..SiteInfo::default()
        };
        let run = |settings: serde_json::Value, site: SiteInfo| async move {
            let setup = setup_with(settings, site);
            let ctx = lsdocs_plugin_sdk::testing::context(&setup);
            files(&plugin(), &ctx, pages()).await
        };
        let theme = || serde_json::json!({"theme": "plain"});
        let (with, with_files) = run(theme(), site(Some("https://example.com/"))).await;
        let map = with_files.iter().find(|f| f.path == "sitemap.xml").unwrap();
        assert_eq!(
            map.output,
            sitemap("https://example.com/", &pages()).into_bytes()
        );
        assert!(with.diagnostics.is_empty(), "{:?}", with.diagnostics);
        // The sitemap comes after the assets.
        assert_eq!(with_files.last().unwrap().path, "sitemap.xml");

        let (asked, asked_files) = run(
            serde_json::json!({"theme": "plain", "sitemap": true}),
            site(Some("docs/")),
        )
        .await;
        assert!(asked_files.iter().all(|f| f.path != "sitemap.xml"));
        assert_eq!(asked.diagnostics.len(), 1, "{:?}", asked.diagnostics);
        assert_eq!(asked.diagnostics[0].severity, Severity::Warning);
        assert_eq!(asked.diagnostics[0].code.as_deref(), Some("sitemap"));

        let (silent, silent_files) = run(theme(), site(None)).await;
        assert!(silent_files.iter().all(|f| f.path != "sitemap.xml"));
        assert!(silent.diagnostics.is_empty(), "{:?}", silent.diagnostics);

        let (_, off_files) = run(
            serde_json::json!({"theme": "plain", "sitemap": false}),
            site(Some("https://example.com/")),
        )
        .await;
        assert!(off_files.iter().all(|f| f.path != "sitemap.xml"));
    }

    /// Each `html-assets` entry is linked from every page, in entry
    /// order, relative to the page, before `</head>`.
    #[tokio::test]
    async fn pages_link_the_html_assets() {
        let setup = setup_with(serde_json::json!({"theme": "plain"}), SiteInfo::default());
        let ctx = lsdocs_plugin_sdk::testing::context(&setup);
        let plugin = plugin();
        deliver(
            &plugin,
            &ctx,
            "html-assets",
            vec![
                (None, serde_json::json!({"path": "ext/b.js", "kind": "js"})),
                (
                    None,
                    serde_json::json!({"path": "ext/a&b.css", "kind": "css"}),
                ),
            ],
        )
        .await;
        deliver(&plugin, &ctx, "versions", vec![]).await;
        let rendered = plugin
            .render(
                RenderParams {
                    document: doc("guide/a.md"),
                    format: FormatInfo::default(),
                },
                &ctx,
            )
            .await
            .unwrap();
        let page = String::from_utf8(rendered.output).unwrap();
        let script = "<script src=\"../ext/b.js\" defer></script>\n</head>";
        assert!(page.contains(script), "{page}");
        let style = "<link rel=\"stylesheet\" href=\"../ext/a&amp;b.css\">";
        assert!(page.contains(style), "{page}");
        assert_eq!(page.matches("ext/").count(), 2, "{page}");
    }

    fn custom(kind: &str, attrs: serde_json::Value, children: Vec<Node>) -> Node {
        Node::Custom(lsdocs_plugin_sdk::doctree::Custom {
            kind: kind.into(),
            attrs: serde_json::from_value(attrs).unwrap(),
            children,
            ..Default::default()
        })
    }

    /// Renders `nodes` with `settings` in the project at `root`, with what
    /// the extras draw.
    async fn render_nodes(
        root: &Path,
        settings: serde_json::Value,
        nodes: Vec<Node>,
    ) -> PluginResult<RenderResult> {
        let mut setup = setup_with(settings, SiteInfo::default());
        setup.params.project.root = Some(root.to_string_lossy().into_owned());
        let plugin = plugin();
        let extras = vec![lsdocs_extras_plugin::plugin()];
        let ctx = lsdocs_plugin_sdk::testing::context_with_plugins(&plugin, &setup, extras);
        deliver(&plugin, &ctx, "html-assets", vec![]).await;
        deliver(&plugin, &ctx, "versions", vec![]).await;
        let mut document = Document::new("guide/a.md");
        document.children = nodes;
        let format = FormatInfo::default();
        plugin.render(RenderParams { document, format }, &ctx).await
    }

    /// A theme's template for a kind is used in place of what its plugin
    /// draws, the site's own before the theme's.
    #[tokio::test]
    async fn a_theme_draws_a_node() {
        let root = temp("nodes");
        write(
            &root.join("mine/theme.toml"),
            "[settings]\ncolor = \"red\"\n",
        );
        write(&root.join("mine/templates/page.html"), "{{ content }}");
        write(
            &root.join("mine/templates/nodes/button.html"),
            "<b style=\"{{ theme.color }}\" title=\"{{ attrs.color }}\">{{ content }}\
             {{ 'x.css' | url }}</b>",
        );
        let nodes = || {
            let link = Node::Link(Link {
                url: "b.md".into(),
                children: vec![text("B & b")],
                ..Link::default()
            });
            let button = custom("button", serde_json::json!({"color": "<blue>"}), vec![link]);
            let tab = custom("tab-item", serde_json::json!({"label": "T"}), vec![button]);
            vec![custom("tab-set", serde_json::json!({}), vec![tab])]
        };
        let page = |result: RenderResult| String::from_utf8(result.output).unwrap();
        let settings = serde_json::json!({"theme": "mine"});
        let result = render_nodes(&root, settings, nodes()).await.unwrap();
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        assert_eq!(
            page(result),
            "<lsd-tabs class=\"lsd-tabs\">\n\
             <div class=\"lsd-tab\" data-label=\"T\" role=\"group\" aria-label=\"T\">\n\
             <b style=\"red\" title=\"&lt;blue&gt;\"><a href=\"b.html\">B &amp; b</a>\
             ../x.css</b></div>\n</lsd-tabs>\n"
        );

        write(
            &root.join("own/templates/nodes/button.html"),
            "[{% include 'theme/nodes/button.html' %}]",
        );
        write(
            &root.join("own/templates/nodes/tab-item.html"),
            "{{ attrs.label }}: {{ content }}",
        );
        let settings = serde_json::json!({"theme": "mine", "overrides": "own"});
        let html = page(render_nodes(&root, settings, nodes()).await.unwrap());
        assert!(html.contains("T: [<b style"), "{html}");

        // A template that fails fails the page.
        write(
            &root.join("own/templates/nodes/button.html"),
            "{{ attrs.a.b }}",
        );
        let settings = serde_json::json!({"theme": "mine", "overrides": "own"});
        let error = render_nodes(&root, settings, nodes()).await.unwrap_err();
        assert!(error.to_string().contains("nodes/button.html"), "{error}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_formula_that_is_not_understood_is_a_warning() {
        let formula = Node::Math(lsdocs_plugin_sdk::doctree::Math {
            value: "\\qty{1}".into(),
            span: Some(lsdocs_plugin_sdk::doctree::Span::new(3, 9)),
            ..Default::default()
        });
        let result = render_nodes(Path::new(""), serde_json::json!({}), vec![formula])
            .await
            .unwrap();
        let [warning] = result.diagnostics.as_slice() else {
            panic!("{:?}", result.diagnostics);
        };
        assert_eq!(
            warning.message,
            "formula not typeset: unknown command `\\qty`"
        );
        assert_eq!(warning.severity, Severity::Warning);
        assert_eq!(warning.code.as_deref(), Some("math"));
        assert_eq!(
            warning.span.as_ref().map(|s| (s.start, s.end)),
            Some((3, 9))
        );
        assert!(warning.source.is_some());
    }

    #[test]
    fn settings_of_formulas() {
        let read = |settings| MathOutput::read(&settings);
        assert_eq!(read(serde_json::json!({})), Ok(MathOutput::default()));
        assert_eq!(
            read(serde_json::json!({"math": "source"})),
            Ok(MathOutput::Source)
        );
        let wrong = |settings, error: &str| {
            let read = read(settings).unwrap_err();
            assert!(read.starts_with(error), "{read}");
        };
        wrong(
            serde_json::json!({"math": "katex"}),
            "`math` must be \"mathml\" or \"source\", not \"katex\"",
        );
        wrong(
            serde_json::json!({"math_macros": {"R": "x"}}),
            "math_macros: `R` is no name for a macro",
        );
        wrong(
            serde_json::json!({"math_macros": {"\\R": 1}}),
            "math_macros: `\\R` must be a string",
        );
    }

    /// A node that shows nothing is a warning, once for each kind.
    #[tokio::test]
    async fn a_node_nobody_draws() {
        let empty = |kind: &str| custom(kind, serde_json::json!({}), Vec::new());
        let nodes = vec![
            empty("diagram"),
            empty("diagram"),
            custom("note", serde_json::json!({}), vec![text("shown")]),
            custom("line", serde_json::json!({"html_tag": "div"}), Vec::new()),
            empty("toc"),
            custom("mark", serde_json::json!({"inline": true}), Vec::new()),
            custom("tab-set", serde_json::json!({}), Vec::new()),
            // Its text is shown in the page, in a warning.
            custom("sample", serde_json::json!({"content": "x"}), Vec::new()),
        ];
        let result = render_nodes(Path::new(""), serde_json::json!({}), nodes)
            .await
            .unwrap();
        let messages: Vec<&str> = result
            .diagnostics
            .iter()
            .map(|d| d.message.as_str())
            .collect();
        assert_eq!(
            messages,
            ["diagram", "mark"].map(|kind| format!(
                "no plugin draws `custom:{kind}` nodes in `html`, and one without children is \
                 not shown"
            ))
        );
        let page = String::from_utf8(result.output).unwrap();
        assert!(page.contains("<div class=\"lsd-diagram\"></div>"), "{page}");
    }

    /// A file that several pages name is written once.
    #[tokio::test]
    async fn drawn_files_are_written_once() {
        let setup = setup_with(
            serde_json::json!({"theme": "plain", "sitemap": false}),
            SiteInfo::default(),
        );
        let ctx = lsdocs_plugin_sdk::testing::context(&setup);
        let plugin = plugin();
        for name in ["pages", "html-search-entries"] {
            deliver(&plugin, &ctx, name, vec![]).await;
        }
        let file = |page, path: &str, content: FileContent| {
            let file = FileEntry::new(path, content);
            (Some(page), serde_json::to_value(file).unwrap())
        };
        let bytes = |bytes: &[u8]| FileContent::Bytes(bytes.to_vec());
        // The stash of another plugin that draws the same icon.
        let stashed = ctx.stash().write("other/a.svg", b"svg").unwrap().0;
        let drawn = vec![
            file("a.md", "_icons/a.svg", bytes(b"svg")),
            file("b.md", "_icons/a.svg", bytes(b"svg")),
            file("b.md", "_icons/a.svg", stashed),
            file("b.md", "_icons/b.svg", bytes(b"svg")),
            // Another file: the host tells of two with one path.
            file("c.md", "_icons/b.svg", bytes(b"other")),
        ];
        deliver(&plugin, &ctx, "html-drawn-files", drawn).await;
        let params = HookProjectParams {
            hook: "files".into(),
            format: FormatInfo::default(),
        };
        let result = plugin.hook_project(params, &ctx).await.unwrap();
        let paths: Vec<_> = written(&ctx, &result)
            .into_iter()
            .map(|f| f.path)
            .filter(|path| path.starts_with("_icons/"))
            .collect();
        assert_eq!(paths, ["_icons/a.svg", "_icons/b.svg", "_icons/b.svg"]);
    }

    #[test]
    fn extra_css_is_last() {
        let assets = [
            HtmlAsset {
                path: "ext/icons.css".into(),
                kind: AssetKind::Css,
            },
            HtmlAsset {
                path: "ext/b.js".into(),
                kind: AssetKind::Js,
            },
        ];
        let html = render_default(
            serde_json::json!({"extra_css": ["mine.css"]}),
            &doc("guide/a.md"),
        )
        .unwrap();
        let bare = link_assets(html.clone(), "guide/a.md", &[]);
        assert!(!bare.contains("lsd-plugin-css"), "{bare}");
        let html = link_assets(html, "guide/a.md", &assets);
        let at = |text: &str| html.find(text).unwrap();
        assert!(at("_lsdocs/theme.") < at("href=\"../ext/icons.css\""));
        assert!(at("href=\"../ext/icons.css\"") < at("href=\"../mine.css\""));
        assert!(html.contains("<script src=\"../ext/b.js\" defer></script>\n</head>"));
        assert!(!html.contains("lsd-plugin-css"), "{html}");

        // What a site puts in the block `head` of `plain` is last there.
        let mut theme = theme::load("plain", Path::new(""), None).unwrap();
        theme.templates.insert(
            "page.html".into(),
            "{% extends 'theme/page.html' %}{% block head %}<link href=\"mine.css\">{% endblock %}"
                .into(),
        );
        let prepared = Prepared::new(&theme, None, "settings.toml").unwrap();
        let html = render_page(prepared.env(), &doc("a.md"), &site(), &Options::default()).unwrap();
        let html = link_assets(html, "a.md", &assets);
        let at = |text: &str| html.find(text).unwrap();
        assert!(at("_lsdocs/plain.") < at("ext/icons.css"));
        assert!(at("ext/icons.css") < at("mine.css"));
    }

    #[test]
    fn stylesheets_go_to_the_end_of_the_head_without_a_marker() {
        let css = [HtmlAsset {
            path: "a.css".into(),
            kind: AssetKind::Css,
        }];
        assert_eq!(
            link_assets("<head><x></head>".into(), "a.md", &css),
            "<head><x><link rel=\"stylesheet\" href=\"a.css\">\n</head>"
        );
        // Text of the page is neither a marker nor the head's end.
        let mut titled = doc("a.md");
        titled.metadata.insert(
            "title".into(),
            serde_json::json!("</head><!--lsd-plugin-css-->"),
        );
        let html = link_assets(page(&titled, &site()).unwrap(), "a.md", &css);
        let at = |text: &str| html.find(text).unwrap();
        assert!(
            at("_lsdocs/theme.") < at("href=\"a.css\"") && at("href=\"a.css\"") < at("</head>")
        );

        let page = "<head></head><body><!--lsd-plugin-css--></body>";
        assert_eq!(
            link_assets(page.into(), "a.md", &css),
            "<head><link rel=\"stylesheet\" href=\"a.css\">\n</head>\
             <body><!--lsd-plugin-css--></body>"
        );
    }

    #[test]
    fn social_icons() {
        let social = |entry: serde_json::Value| {
            render_default(serde_json::json!({"social": [entry]}), &doc("a.md"))
        };
        let html =
            social(serde_json::json!({"icon": "simple/mastodon", "link": "https://m.example/@a"}))
                .unwrap();
        assert!(
            html.contains(
                "<a href=\"https://m.example/@a\" title=\"Mastodon\" aria-label=\"Mastodon\">\
                 <svg class=\"lsd-icon lsd-icon-brand\" aria-hidden=\"true\" viewBox=\"0 0 24 24\">\
                 <path d=\"M23.268"
            ),
            "{html}"
        );
        let html = social(serde_json::json!({
            "icon": "simple/mastodon", "link": "x", "title": "Follow \"us\"",
        }))
        .unwrap();
        assert!(
            html.contains("title=\"Follow &#34;us&#34;\"")
                || html.contains("title=\"Follow &quot;us&quot;\""),
            "{html}"
        );
        // An empty title is none.
        let html = social(serde_json::json!({"icon": "simple/mastodon", "link": "x", "title": ""}))
            .unwrap();
        assert!(html.contains("aria-label=\"Mastodon\""), "{html}");
        // The theme's own, a brand of the header, an image, a URL, and an
        // image in a directory named as a pack.
        let html = social(serde_json::json!({"icon": "mail", "link": "x"})).unwrap();
        assert!(html.contains("title=\"mail\""), "{html}");
        assert!(html.contains("<path d=\"M5 5h14"), "{html}");
        let html = social(serde_json::json!({"icon": "github", "link": "x"})).unwrap();
        assert!(html.contains("<path d=\"M12 .297"), "{html}");
        for image in ["images/a.svg", "https://a.example/b.png", "simple/a.svg"] {
            let html = social(serde_json::json!({"icon": image, "link": "x"})).unwrap();
            assert!(
                html.contains(&format!("<img class=\"lsd-icon\" src=\"{image}\"")),
                "{html}"
            );
        }
        for (entry, part) in [
            (
                serde_json::json!({"icon": "simple/nope", "link": "x"}),
                "`simple/nope`",
            ),
            (
                serde_json::json!({"icon": "mail", "link": "x", "title": 1}),
                "title",
            ),
        ] {
            let err = social(entry).unwrap_err();
            assert!(err.contains("`social`") && err.contains(part), "{err}");
        }
    }

    #[test]
    fn pack_icon_in_templates() {
        let render = |template: &str| {
            let mut theme = theme::load("plain", Path::new(""), None).unwrap();
            theme.templates.insert("page.html".into(), template.into());
            let prepared = Prepared::new(&theme, None, "settings.toml").unwrap();
            render_page(prepared.env(), &doc("a.md"), &site(), &Options::default())
        };
        // Without what only a file needs: a namespace, an id, a title that
        // shows on hover.
        let html = render("{{ pack_icon('material/library') }}").unwrap();
        assert!(
            html.starts_with("<svg aria-hidden=\"true\" viewBox=\"0 0 24 24\"><path "),
            "{html}"
        );
        let html = render("{{ pack_icon('simple/github', class='a \"b') }}").unwrap();
        assert!(
            html.starts_with(
                "<svg class=\"a &quot;b\" aria-hidden=\"true\" viewBox=\"0 0 24 24\"><path "
            ),
            "{html}"
        );
        // Font Awesome's credit stays.
        let html = render("{{ pack_icon('fontawesome/brands/rust') }}").unwrap();
        assert!(html.contains("Font Awesome Free"), "{html}");
        for name in ["simple/nope", "nope", "images/a.svg"] {
            let err = render(&format!("{{{{ pack_icon('{name}') }}}}")).unwrap_err();
            assert!(err.to_string().contains(&format!("`{name}`")), "{err}");
        }
    }

    #[test]
    fn html_asset_kinds_are_lowercase() {
        let asset = HtmlAsset {
            path: "x.css".into(),
            kind: AssetKind::Css,
        };
        assert_eq!(
            serde_json::to_value(&asset).unwrap(),
            serde_json::json!({"path": "x.css", "kind": "css"})
        );
        assert_eq!(
            serde_json::to_value(AssetKind::Js).unwrap(),
            serde_json::json!("js")
        );
    }

    #[test]
    fn declares_hooks() {
        let plugin = plugin();
        let setup = plugin.setup(&InitializeParams::default()).unwrap();
        let caps = plugin.capabilities_for(&setup);
        let search_entries = serde_json::json!({
            "collection": {
                "name": "html-search-entries",
                "shape": { "record": {
                    "title": "string",
                    "sections": { "list": { "record": {
                        "id": "string",
                        "title": "string",
                        "text": "string",
                    } } },
                } },
            }
        });
        let files = |name: &str| {
            serde_json::json!({ "collection": {
                "name": name,
                "shape": { "record": {
                    "path": "output-path",
                    "content": "file",
                    "base": { "optional": { "enum": ["outside"] } },
                } },
            } })
        };
        assert_eq!(
            serde_json::to_value(&caps.hooks).unwrap(),
            serde_json::json!([
                {
                    "id": "files",
                    "scope": "project",
                    "stage": "index",
                    "reads": [
                        { "collection": {
                            "name": "pages",
                            "shape": { "record": {
                                "source": "source",
                                "path": "output-path",
                                "metadata": { "map": "any" },
                            } },
                        } },
                        search_entries,
                        files("html-drawn-files"),
                    ],
                    "writes": [files("files")],
                    "formats": ["html"],
                },
            ])
        );
        assert_eq!(
            serde_json::to_value(&caps.defines).unwrap(),
            serde_json::json!({})
        );
        assert_eq!(
            serde_json::to_value(&caps.render).unwrap(),
            serde_json::json!({
                "formats": [{ "name": "html" }],
                "reads": [
                    { "collection": {
                        "name": "html-assets",
                        "shape": { "record": {
                            "path": "output-path",
                            "kind": { "enum": ["css", "js"] },
                        } },
                    } },
                    { "collection": {
                        "name": "versions",
                        "shape": { "record": {
                            "version": "string",
                            "title": "string",
                            "aliases": { "list": "string" },
                            "list": "string",
                            "versions": { "list": { "record": {
                                "version": "string",
                                "title": "string",
                                "aliases": { "list": "string" },
                            } } },
                        } },
                    } },
                ],
                "writes": [search_entries, files("html-drawn-files")],
            })
        );
    }
}
