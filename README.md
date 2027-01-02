# lsdocs-render-html

Part of [lsdocs](https://github.com/lsdocs), a documentation processor
built on an LSP-style protocol, whose parsers, transformers and renderers
are plugins.

`crates/render-html` (`lsdocs-render-html`, builtin `render-html`): the
HTML renderer. Page bodies follow the `lsd-` markup contract; themes are
templates (minijinja) plus assets: the built-in `default` (the flagship,
with TypeScript components and search) and `plain`, or a theme directory,
with overrides. It is also an executable (`lsdocs-render-html`, see
`crates/render-html/README.md`). Theme development (`nur gen theme`,
`nur test theme`) is in `crates/render-html/THEMES.md`; the lsdocs
documentation (https://lsdocs.github.io, "Themes" and "HTML markup")
covers using and writing themes.

## Collections

The renderer reads two collections other plugins can write, and the
crate exports their entry types (`HtmlAsset`, with `AssetKind`, and the
handle `HTML_ASSETS`; `VersionsInfo`, with `ListedVersion`, and the
handle `VERSIONS`):

- `html-assets`: stylesheets and scripts added to every page. Each entry
  is `{path: output-path, kind: "css" | "js"}`, e.g.
  `{"path": "ext/style.css", "kind": "css"}`. Every page links each
  entry, in entry order, with a URL relative to the page: a `js` as
  `<script src defer>` just before `</head>`, a `css` as
  `<link rel="stylesheet" href>` where the theme's `<head>` has the
  comment `<!--lsd-plugin-css-->`, else just before `</head>`. The
  built-in themes have it after their own stylesheets and before the
  site's (`extra_css`), which so have the last word. The writer writes the file itself, through the
  host's `files` collection. Write it before render (a project hook of
  a stage up to `layout`).
- `versions`: in a versioned build, one entry from the plugin building
  versions (the `versions` builtin, or one replacing it): `{version,
  title, aliases, list, versions: [{version, title, aliases}]}`, `list`
  being the URL of mike's `versions.json` relative to the version's
  folder. Templates get it as `site.version`; the `default` theme's
  version picker reads the list it names. Without it the build is
  unversioned.

It also uses `html-search-entries` (`{title, sections: [{id, title,
text}]}`), which the renderer writes (one entry per page, with a theme
that uses search) and its hook `files` reads, `html-drawn-files` (files
that what plugins draw in a page names, which the hook writes once each),
and the host's `pages` (read) and `files` (written) collections.

## Known limitations

Items marked `[ ]` under TODO are also limitations until done.

- The `default` theme draws code blocks' line numbers and emphasized
  lines with its script (the body writer leaves them as `data-`
  attributes), so they are not shown without JavaScript. The bands
  assume lines of one height (`pre` does not wrap) and use the CSS `lh`
  unit.
- A code block's title bar (`figcaption.lsd-code-title`, before the
  code) shows its caption (`:caption:`) or `title=` from its fence's info
  string (MkDocs' syntax, quotes optional); with both, the title is in
  `strong` and the caption in a paragraph under it. MkDocs' `linenums`
  and `hl_lines` are read from the info string too.
- A directive node no plugin replaced is drawn as a
  `div.lsd-directive` (`data-name` its name) holding a warning
  admonition, titled `Unknown directive "NAME"`, as below; a role node
  no plugin replaced is its parsed text (else its text). A link whose
  resolved target has a `url` links there.
- A block `custom` node with text `content` that no plugin handled is
  drawn as its `div.lsd-KIND` holding
  a warning admonition, titled `Unknown doc tree node "KIND"`, with code
  blocks titled `argument` and `options` (their values as JSON, if set)
  and `content` (plain). A `custom` node with neither `content` nor
  children is an empty element and a warning, unless a plugin or the theme
  (`templates/nodes/KIND.html`) draws it.
- A command of LaTeX that the converter does not know (`\ce`, `\SI`) is a
  warning, and the page shows that formula's LaTeX. So is `array` with
  columns other than `l`, `c`, `r` and `|` (`p{2em}`, `@{}`).
- A macro that a formula defines holds to the end of that formula, also if
  a group in it defines it. A negative space after a row (`\\[-1em]`) is
  none: a table's rows cannot overlap.
- Chrome does not lengthen the arrows of `\xrightarrow` and
  `\overrightarrow` in STIX Two Math; Firefox does. It is the same for the
  tilde of `\widetilde`.
- As with an image, a line can break between an icon and the punctuation
  after it.
- Printed, an admonition that folds is open in browsers with
  `::details-content`; in others it prints as the reader left it.
- Links in a code block (its `children`) are put into its highlighted
  HTML if the texts are the same. If not (a reference that got other text
  when it was resolved), the children are shown without highlighting, and
  the name of an API item in its signature is not marked.
- An API item's signature wraps. Its wrapped lines are indented only in
  browsers with `text-indent: hanging each-line`.
- The `default` theme's table of contents shows the lists of API items
  around the one being read, and all of them without JavaScript. The
  letters of its badges are for the kinds lsdocs' own API plugins write;
  any other kind gets its first letter.
- The theme (and overrides) are loaded once per session. A theme
  directory's files and directories, and the overrides', are reported as
  settings files (`config_files`, absolute paths), so the host's cache
  keys cover them and `lsdocs serve` restarts the plugins, reloading the
  theme, when one changes. Built-in themes report none.
- Pages come from the `render` request. The files no single page makes
  (the theme's assets, `_lsdocs/search.json`, `sitemap.xml`) come from
  one hook, `files` (project scope, stage `index`), which reads the
  host's `pages` collection and the renderer's `html-search-entries`
  and `html-drawn-files` and writes the host's `files` collection (content in the plugin's
  stash). It is declared even when another renderer comes first in the
  config and renders the pages; it then still writes these files.

- The `default` theme's version picker checks that the current page
  exists in the chosen version with a `HEAD` request; a host that
  refuses `HEAD` sends readers to that version's home page. Over
  `file://` the list cannot be fetched: the picker shows the versions
  known when the page was built.
- The version picker takes ReadTheDocs' versions from the
  `readthedocs-addons-data-ready` event; if RTD's script fires it
  before the theme's scripts run, the picker stays hidden on that page.
  lsdocs' own list (the `versions` plugin) always wins over RTD's.

## TODO

- [ ] A language picker from ReadTheDocs' `projects.translations` (and
      lsdocs' own translations, once i18n builds exist).

From the flagship theme's plan (Phase 13):

- [~] Content components themes style. Done: content tabs (`tab-set` /
      `tab-item` directives, sphinx-design's names, in the `extras`
      plugin, for both parsers), buttons (`button-link` / `button-ref`,
      the same way), copy buttons, line numbers, highlighted lines
      and code block titles, icons (the role `ii` of `extras`) and
      admonitions that fold. Not done, and on the TODO list: emoji, MkDocs-style `===` tab blocks, and MkDocs' button syntax
      (`[text](url){ .md-button }`, which needs attribute lists in the
      Markdown parser).
- [ ] Instant navigation, code annotations, navigation tabs.
