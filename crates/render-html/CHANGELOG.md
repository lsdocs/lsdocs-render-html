# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0](https://github.com/lsdocs/lsdocs-render-html/compare/lsdocs-render-html/v0.1.0...lsdocs-render-html/v0.2.0) - 2027-01-02

### Added

- prompts of sessions are muted, and not copied ([#89](https://github.com/lsdocs/lsdocs-render-html/pull/89))
- formulas as MathML ([#86](https://github.com/lsdocs/lsdocs-render-html/pull/86))
- self-hosted fonts, Roboto by default ([#79](https://github.com/lsdocs/lsdocs-render-html/pull/79))
- [**breaking**] plugins draw their nodes, themes may ([#74](https://github.com/lsdocs/lsdocs-render-html/pull/74))
- *(plain)* icons in the titles of admonitions ([#71](https://github.com/lsdocs/lsdocs-render-html/pull/71))
- icons, admonitions that fold, and brand icons by name ([#69](https://github.com/lsdocs/lsdocs-render-html/pull/69))
- *(default)* a menu of sliding tiers ([#68](https://github.com/lsdocs/lsdocs-render-html/pull/68))
- API items show their scope, and are in the table of contents ([#66](https://github.com/lsdocs/lsdocs-render-html/pull/66))
- the lsdocs-render-html executable ([#50](https://github.com/lsdocs/lsdocs-render-html/pull/50))
- render cell spans, stub cells, image and figure size and alignment, sub/superscript ([#48](https://github.com/lsdocs/lsdocs-render-html/pull/48))
- protocol 1.0-rc.6, version picker, repository link, canonical links ([#45](https://github.com/lsdocs/lsdocs-render-html/pull/45))
- [**breaking**] new stage names ([#44](https://github.com/lsdocs/lsdocs-render-html/pull/44))
- render ObjectTarget as an anchor and PendingReference as its text ([#34](https://github.com/lsdocs/lsdocs-render-html/pull/34))
- *(render-html)* [**breaking**] protocol 1.0-rc.1, theme paths from the project root ([#32](https://github.com/lsdocs/lsdocs-render-html/pull/32))
- buttons ([#29](https://github.com/lsdocs/lsdocs-render-html/pull/29))
- report a theme directory's files as settings files ([#28](https://github.com/lsdocs/lsdocs-render-html/pull/28))
- *(body)* show unknown doc tree nodes in a warning ([#27](https://github.com/lsdocs/lsdocs-render-html/pull/27))
- *(body)* let block custom nodes ask for a pre ([#26](https://github.com/lsdocs/lsdocs-render-html/pull/26))
- code block line numbers, highlighted lines and titles ([#25](https://github.com/lsdocs/lsdocs-render-html/pull/25))

### Fixed

- let a site's stylesheet set the fonts and main colors ([#82](https://github.com/lsdocs/lsdocs-render-html/pull/82))
- `seealso` admonitions are purple, not gray ([#77](https://github.com/lsdocs/lsdocs-render-html/pull/77))
- no vertical scrollbar in the tab bar ([#70](https://github.com/lsdocs/lsdocs-render-html/pull/70))
- the table of contents follows links to ids with a percent sign ([#67](https://github.com/lsdocs/lsdocs-render-html/pull/67))
- a README for the PyPI package ([#51](https://github.com/lsdocs/lsdocs-render-html/pull/51))
- a section's label does not repeat the section's id ([#35](https://github.com/lsdocs/lsdocs-render-html/pull/35))

### Other

- fonts from the plugin SDK ([#88](https://github.com/lsdocs/lsdocs-render-html/pull/88))
- *(themes)* styles in parts, shared between the themes ([#73](https://github.com/lsdocs/lsdocs-render-html/pull/73))
- *(themes)* stylesheets from Sass ([#72](https://github.com/lsdocs/lsdocs-render-html/pull/72))
- bump lsdocs-plugin-sdk (protocol 0.10.0) ([#55](https://github.com/lsdocs/lsdocs-render-html/pull/55))
- bump lsdocs-plugin-sdk (protocol 0.9.0) ([#53](https://github.com/lsdocs/lsdocs-render-html/pull/53))
- [**breaking**] collections and typed syntax items ([#42](https://github.com/lsdocs/lsdocs-render-html/pull/42))
- declare hooks ([#38](https://github.com/lsdocs/lsdocs-render-html/pull/38))
- parse with lsdocs-parser-markdown's myst dialect ([#23](https://github.com/lsdocs/lsdocs-render-html/pull/23))

## [0.1.0](https://github.com/lsdocs/lsdocs-render-html/releases/tag/lsdocs-render-html/v0.1.0) - 2026-11-23

### Added

- release automation ([#3](https://github.com/lsdocs/lsdocs-render-html/pull/3))
- snapshot test on tests/site, theme tasks, README, AGENTS.md
- *(render-html)* search
- *(render-html)* the default theme's components
- *(host)* mark generated documents
- *(render-html)* the default theme
- *(render-html)* themes, their settings and assets
- *(render-html)* the lsd- markup contract
- *(host)* plugin settings in .config/ (Phase 13)
- *(sphinx-addons)* index page, toctree navigation and numbering, rubric (Phase 11)
- *(sphinx-addons)* syntax extensions and Sphinx's directives and roles (Phase 11)
- content-hash build cache (Phase 7b)
- adopt the shared document shape in plugins (Phase 6d-3 to 6d-5)
- *(doctree)* add the shared document shape (Phase 6d-1)
- highlight code blocks with transform-highlight (Phase 6c)
- add site navigation and a sitemap (Phase 6b)
- check links, fill cross-references and add backlinks (Phase 6a)
- render a real site from CommonMark with templates (Phase 4)
- add plugin SDK, host pipeline and CLI (Phase 3)

### Fixed

- *(render-html)* rewrite url() references in theme CSS
- *(render-html)* no hidden tab stop for the drawer switch
- *(render-html)* theme fixes from review
- *(render-html)* group footnotes inside sections
- settings of the wrong kind are errors; stale options wording

### Other

- *(deps)* update dependency typescript to v7 ([#8](https://github.com/lsdocs/lsdocs-render-html/pull/8))
- *(README)* link the markup contract on the site
- *(README)* links after the split
- themes
- plugin settings in .config/
- *(protocol)* rename pipeline methods (Phase 13)
- deny unwrap, expect and panic outside tests
- License lsdocs under Apache-2.0 OR MIT
- Scaffold the lsdocs workspace (roadmap Phase 0)
