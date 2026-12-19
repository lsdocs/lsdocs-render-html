# render-html

lsdocs' HTML renderer: it writes each page with a theme, the theme's
assets, a search index for themes that ask for one, and `sitemap.xml`.
Using themes is covered by "Themes" in the lsdocs documentation
(https://lsdocs.github.io); working on the built-in themes, in
[THEMES.md](https://github.com/lsdocs/lsdocs-render-html/blob/main/crates/render-html/THEMES.md).

## The executable

lsdocs has the plugin built in. The `lsdocs-render-html` executable is the
same plugin on its own, for a version other than the one built into
lsdocs: install it with `cargo binstall lsdocs-render-html`,
`pip install lsdocs-render-html` or `npm install -g @lsdocs/render-html`,
then use it in place of the built-in with

```toml
[[plugins]]
name = "html"
command = ["lsdocs-render-html", "run-plugin"]
```

It has no commands of its own. `--version` prints the plugin's version and
protocol version.

Source: https://github.com/lsdocs/lsdocs-render-html. License: Apache-2.0 OR MIT.
