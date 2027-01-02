# Working on render-html's built-in themes

Using themes is covered by "Themes" in the lsdocs documentation
(https://lsdocs.github.io); this file is about working on the built-in
themes.

## Layout

- `src/`: the renderer, the theme loader (`theme.rs`), assets and search.
- `themes/default/`: the flagship theme. `templates/`, `assets/` (the
  compiled CSS, and the compiled JavaScript in `assets/js/`), `theme.toml`,
  the Sass sources in `styles/`, and the TypeScript sources in `src/` with
  their tests in `test/`.
- `themes/plain/`: the simple theme, one stylesheet, from `styles/` too.
- `themes/shared/styles/`: Sass that both use; not a theme.
- `build.rs` embeds both into the plugin: `theme.toml`, `templates/` and
  `assets/`.

## The themes' stylesheets

Each `styles/<name>.scss` is compiled to `assets/<name>.css` by
[sasso](https://github.com/momiji-rs/sasso), an npm package. Like the
scripts, the compiled files are checked in. Sass is for the built-in themes
only: a theme directory has its CSS in `assets/`, made in whatever way its
author likes.

The `default` theme's `content.scss` and `theme.scss` list their parts, in
`styles/content/` and `styles/theme/`, each about one topic. Its breakpoints
are in `_breakpoints.scss`, and text for screen readers is in
`_hidden.scss`. `themes/shared/styles/` has what both themes
need: the admonitions' icons with the kinds that have each, the mask that
draws an icon, and formulas.

A part is loaded by its path in the theme's `styles/`, or in `themes/`:

```scss
@use "breakpoints";
@use "shared/styles/icons";
```

A part with the same name beside the one that loads it comes first, so give
parts in different directories different names, or load them by a longer path.

The sources are standard Sass: `@use`, no `@import`. What a site, a setting
or the color scheme changes is a `--lsd-` property; a Sass variable is for
what is fixed, such as a breakpoint.

Browsers and Sass give a rule nested in a list of selectors a different
specificity: nest only where the list's selectors are equally specific.

## The default theme's scripts

The components (palette, copy button, tabs, table-of-contents
highlighting, search) are TypeScript in `themes/default/src/`, compiled
by `tsc` alone, with no bundler, to `themes/default/assets/js/`. The
compiled output and the vendored `@preact/signals-core`
(`src/vendor/`) are checked in, so building lsdocs or a site needs no
Node.js. Node.js is only needed to change the themes' scripts or styles:

```sh
nur gen theme    # compile the styles and src/*.ts, vendor the signals library
nur test theme   # fail if the checked-in output is stale; run node --test
```

Never edit `assets/js/` or `assets/*.css` by hand. `nur ci` runs `nur test theme`.

## The look

The `default` theme's look follows
[zensical-ui](https://github.com/zensical/ui) (MIT licensed): its colors,
layout and components. We took the look, not the code: the templates,
CSS and scripts are our own. Its markup targets the `lsd-` contract that
every parser's output is rendered to ("HTML markup" in the lsdocs
documentation, https://lsdocs.github.io).

## Browser baseline

The `default` theme uses `light-dark()`, relative color syntax, `:has()`, import maps and module workers, with no fallbacks:
2024-era evergreen browsers. Search needs http(s), not `file://`.
