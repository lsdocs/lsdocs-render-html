//! The body writer: a document's nodes as HTML, without a page around
//! them.
//!
//! The markup is a contract between this plugin and its themes: every
//! class and attribute it emits is prefixed `lsd-` (or is a standard
//! HTML attribute), and `docs/content/reference/html-markup.md` lists
//! them. Change them with care.

use std::ops::Range;

use lsdocs_plugin_sdk::doctree::{
    Admonition, Align, Caption, CodeBlock, Collapsible, Custom, Document, Heading, ImageAlign,
    Link, LinkTarget, Node,
};
use lsdocs_plugin_sdk::relative_path;

use crate::Options;
use crate::code::{Mark, mark, text as text_of};

/// Elements a block `custom` node may ask for with `html_tag`. A `pre`
/// keeps its content's spaces and newlines; for text drawn like a code
/// block, its child is an inline `custom` node asking for `code`, as code
/// blocks are `pre` and `code`.
const BLOCK_TAGS: &[&str] = &[
    "div", "p", "h1", "h2", "h3", "h4", "h5", "h6", "section", "aside", "nav", "pre",
];

/// Elements an inline `custom` node may ask for with `html_tag`.
const INLINE_TAGS: &[&str] = &[
    "span", "abbr", "cite", "code", "dfn", "em", "kbd", "mark", "q", "samp", "small", "strong",
    "sub", "sup", "var",
];

/// Renders the document's nodes, without a page around them.
pub fn body(doc: &Document, options: &Options) -> String {
    let page = Page {
        options,
        source: &doc.source,
    };
    let mut out = String::new();
    children(&page, &doc.children, &mut out);
    out
}

/// What rendering a node needs besides the node: the options and the
/// source path of the page it is on.
struct Page<'a> {
    options: &'a Options,
    source: &'a str,
}

/// Where a document's HTML is written, relative to the output directory:
/// its source path with the extension replaced by `html`.
pub fn output_path(source: &str) -> String {
    match source.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() && !stem.ends_with('/') => format!("{stem}.html"),
        _ => format!("{source}.html"),
    }
}

/// The `href` of a link on the page `from`: built from its target if it has
/// a resolved one, else its URL (with links to `.md` files rewritten).
pub fn link_href(from: &str, link: &Link) -> String {
    match &link.target {
        // An external destination, e.g. from a resolver.
        Some(LinkTarget { url: Some(url), .. }) => url.clone(),
        Some(LinkTarget {
            document,
            anchor,
            label: None,
            url: None,
        }) if document.is_some() || anchor.is_some() => {
            let mut href = match document {
                Some(document) if document != from || anchor.is_none() => {
                    relative_path(from, &output_path(document))
                }
                _ => String::new(),
            };
            if let Some(anchor) = anchor {
                href.push('#');
                href.push_str(anchor);
            }
            href
        }
        _ => rewrite_link(&link.url),
    }
}

/// The title of an admonition that has none: `note` becomes `Note`.
fn kind_title(kind: &str) -> String {
    if kind == "seealso" {
        return "See also".into();
    }
    capitalize(&kind.replace(['-', '_'], " "))
}

/// `s` with its first letter in upper case.
fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Escapes text for HTML content and attribute values.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Rewrites a relative link to a Markdown page so it points at the page's
/// HTML output. Absolute URLs, fragments and other files are unchanged.
pub fn rewrite_link(url: &str) -> String {
    let is_external = url.starts_with("//")
        || url.starts_with('#')
        || url.split_once(':').is_some_and(|(scheme, _)| {
            !scheme.is_empty()
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        });
    if is_external {
        return url.to_owned();
    }
    let split = url.find(['#', '?']).unwrap_or(url.len());
    let (path, rest) = url.split_at(split);
    for ext in [".md", ".markdown"] {
        if let Some(stem) = path.strip_suffix(ext)
            && !stem.is_empty()
        {
            return format!("{stem}.html{rest}");
        }
    }
    url.to_owned()
}

fn children(opts: &Page<'_>, nodes: &[Node], out: &mut String) {
    let mut i = 0;
    while i < nodes.len() {
        // Consecutive footnote definitions share one `lsd-footnotes` block.
        if matches!(nodes[i], Node::FootnoteDefinition(_)) {
            let end = nodes[i..]
                .iter()
                .position(|n| !matches!(n, Node::FootnoteDefinition(_)))
                .map_or(nodes.len(), |n| i + n);
            out.push_str("<div class=\"lsd-footnotes\" role=\"doc-endnotes\">\n");
            for node in &nodes[i..end] {
                render(opts, node, out);
            }
            out.push_str("</div>\n");
            i = end;
        } else {
            render(opts, &nodes[i], out);
            i += 1;
        }
    }
}

fn wrap(opts: &Page<'_>, tag: &str, attrs: &str, nodes: &[Node], out: &mut String, newline: bool) {
    out.push_str(&format!("<{tag}{attrs}>"));
    children(opts, nodes, out);
    out.push_str(&format!("</{tag}>"));
    if newline {
        out.push('\n');
    }
}

/// A `style` attribute giving a width and height, or nothing.
fn size_style(width: Option<&str>, height: Option<&str>) -> String {
    let parts: Vec<String> = [("width", width), ("height", height)]
        .into_iter()
        .filter_map(|(name, value)| value.map(|v| format!("{name}: {v}")))
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!(" style=\"{}\"", escape(&parts.join("; ")))
    }
}

fn id_attr(id: &Option<String>) -> String {
    id.as_ref()
        .map(|id| format!(" id=\"{}\"", escape(id)))
        .unwrap_or_default()
}

fn title_attr(title: &Option<String>) -> String {
    title
        .as_ref()
        .map(|t| format!(" title=\"{}\"", escape(t)))
        .unwrap_or_default()
}

/// A heading; `anchor` is the id its `#` link points to (its section's id
/// for a section title).
fn heading(opts: &Page<'_>, n: &Heading, anchor: Option<&str>, out: &mut String) {
    let level = n.level.clamp(1, 6);
    out.push_str(&format!("<h{level}{}>", id_attr(&n.id)));
    children(opts, &n.children, out);
    if opts.options.heading_anchors
        && let Some(id) = anchor.or(n.id.as_deref())
    {
        out.push_str(&format!(
            " <a class=\"lsd-anchor\" href=\"#{}\" aria-label=\"Link to this section\">#</a>",
            escape(id)
        ));
    }
    out.push_str(&format!("</h{level}>\n"));
}

/// A code block, or a `custom:highlight` around one, with a caption
/// after it: the pair `code_figure` writes as one figure.
fn code_with_caption(nodes: &[Node]) -> Option<(&Node, &Caption)> {
    match nodes {
        [code, Node::Caption(caption)] if is_code(code) => Some((code, caption)),
        _ => None,
    }
}

fn is_code(node: &Node) -> bool {
    match node {
        Node::CodeBlock(_) => true,
        Node::Custom(n) => {
            n.kind == "highlight" && n.attrs.get("html").is_some_and(|h| h.is_string())
        }
        _ => false,
    }
}

/// A code block's info string (after the language) as options: words
/// separated by white space, each `key` or `key=value`, where the value
/// may be quoted (`title="a b.rs"`, or with `'`) to hold white space.
fn info_options(info: &str) -> Vec<(String, Option<String>)> {
    let mut options = Vec::new();
    let mut chars = info.chars().peekable();
    loop {
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        let mut key = String::new();
        while let Some(c) = chars.next_if(|c| !c.is_whitespace() && *c != '=') {
            key.push(c);
        }
        let value = if chars.next_if_eq(&'=').is_some() {
            let mut value = String::new();
            match chars.next_if(|c| *c == '"' || *c == '\'') {
                Some(quote) => {
                    for c in chars.by_ref() {
                        if c == quote {
                            break;
                        }
                        value.push(c);
                    }
                }
                None => {
                    while let Some(c) = chars.next_if(|c| !c.is_whitespace()) {
                        value.push(c);
                    }
                }
            }
            Some(value)
        } else {
            None
        };
        if key.is_empty() && value.is_none() {
            return options;
        }
        options.push((key, value));
    }
}

/// A code block (`code`: a code block, or a `custom:highlight` with its
/// HTML) as `<lsd-copy><figure class="lsd-code">`, with the language,
/// line numbers and emphasized lines as data, and its caption and title
/// (`title=` in its info), if any, as a `figcaption.lsd-code-title`
/// before the `<pre>`.
fn code_figure(
    opts: &Page<'_>,
    id: Option<&str>,
    code: &Node,
    caption: Option<&Caption>,
    out: &mut String,
) {
    let Code {
        block, language, ..
    } = Code::of(code);
    let mut attrs = String::from(" class=\"lsd-code\"");
    if let Some(id) = id {
        attrs.push_str(&format!(" id=\"{}\"", escape(id)));
    }
    if let Some(language) = language {
        attrs.push_str(&format!(" data-language=\"{}\"", escape(language)));
    }
    // The `info` of a code block: `linenos`, `lineno-start=N`,
    // `emphasize-lines=SPEC` and `title=TEXT` (Sphinx's options), or
    // MkDocs' `linenums=N` and `hl_lines="1 3-4"` (and anything else a
    // parser leaves there, which is ignored).
    let mut title = None;
    for (key, value) in info_options(block.and_then(|b| b.info.as_deref()).unwrap_or_default()) {
        match (key.as_str(), value) {
            ("linenos", None) => attrs.push_str(" data-linenos"),
            ("lineno-start", Some(n)) => {
                attrs.push_str(&format!(" data-line-start=\"{}\"", escape(&n)));
            }
            ("linenums", Some(n)) => {
                attrs.push_str(&format!(" data-linenos data-line-start=\"{}\"", escape(&n)));
            }
            ("emphasize-lines", Some(spec)) => {
                attrs.push_str(&format!(" data-lines=\"{}\"", escape(&spec)));
            }
            ("hl_lines", Some(spec)) => {
                let spec = spec.split_whitespace().collect::<Vec<_>>().join(",");
                attrs.push_str(&format!(" data-lines=\"{}\"", escape(&spec)));
            }
            ("title", Some(text)) if !text.is_empty() => title = Some(text),
            _ => {}
        }
    }
    out.push_str(&format!("<lsd-copy><figure{attrs}>"));
    // The title bar: the caption, or the `title=` text; with both, the
    // title in `strong` and the caption in a paragraph under it.
    match (title, caption) {
        (None, None) => {}
        (Some(title), None) => out.push_str(&format!(
            "<figcaption class=\"lsd-code-title\">{}</figcaption>",
            escape(&title)
        )),
        (None, Some(caption)) => wrap(
            opts,
            "figcaption",
            " class=\"lsd-code-title\"",
            &caption.children,
            out,
            false,
        ),
        (Some(title), Some(caption)) => {
            out.push_str(&format!(
                "<figcaption class=\"lsd-code-title\"><strong>{}</strong>",
                escape(&title)
            ));
            wrap(opts, "p", "", &caption.children, out, false);
            out.push_str("</figcaption>");
        }
    }
    code_html(opts, code, &[], out);
    out.push_str("</figure></lsd-copy>\n");
}

/// The code as `<pre><code>`, highlighted if it is, with the links its
/// block's children have and `names`, ranges of its text, as
/// `lsd-api-name`.
fn code_html(opts: &Page<'_>, code: &Node, names: &[Range<usize>], out: &mut String) {
    let Code {
        block,
        language,
        html,
    } = Code::of(code);
    let class = language
        .map(|l| format!(" class=\"language-{}\"", escape(l)))
        .unwrap_or_default();
    let html = match (html, block) {
        (Some(html), _) => html.trim_end_matches('\n').to_owned(),
        (None, Some(block)) => {
            format!("<pre><code{class}>{}</code></pre>", escape(&block.value))
        }
        (None, None) => return,
    };
    let Some(block) = block.filter(|b| !(b.children.is_empty() && names.is_empty())) else {
        out.push_str(&html);
        return;
    };
    let shown = text_of(&html);
    let is_shown = |text: &str| text.trim_end_matches('\n') == shown.trim_end_matches('\n');
    let mut marks = Vec::new();
    if !block.children.is_empty() {
        let mut text = String::new();
        if !links_in(opts, &block.children, &mut text, &mut marks) || !is_shown(&text) {
            out.push_str(&format!("<pre><code{class}>"));
            children(opts, &block.children, out);
            out.push_str("</code></pre>");
            return;
        }
    }
    // The names count in the block's code.
    if is_shown(&block.value) {
        for name in names {
            let free = |m: &Mark| m.range.end <= name.start || name.end <= m.range.start;
            if marks.iter().all(free) {
                marks.push(Mark {
                    range: name.clone(),
                    open: "<span class=\"lsd-api-name\">".into(),
                    close: "</span>",
                });
            }
        }
        marks.sort_by_key(|m| m.range.start);
    }
    out.push_str(&mark(&html, &marks));
}

/// A block of code: a code block, or a `custom:highlight` around one.
struct Code<'a> {
    block: Option<&'a CodeBlock>,
    language: Option<&'a str>,
    /// Its highlighted HTML, as `<pre><code>`.
    html: Option<&'a str>,
}

impl<'a> Code<'a> {
    fn of(node: &'a Node) -> Self {
        let (block, attrs) = match node {
            Node::CodeBlock(b) => (Some(b), None),
            Node::Custom(n) => (
                n.children.iter().find_map(|c| match c {
                    Node::CodeBlock(b) => Some(b),
                    _ => None,
                }),
                Some(&n.attrs),
            ),
            _ => (None, None),
        };
        let attr = |key: &str| attrs?.get(key)?.as_str();
        Code {
            block,
            language: block
                .and_then(|b| b.language.as_deref())
                .or_else(|| attr("language")),
            html: attr("html"),
        }
    }
}

/// Adds the text of `nodes` to `text` and a mark for each link in them to
/// `links`. False if they have something that is no text, such as an
/// image, which marks in the code would leave out.
fn links_in(opts: &Page<'_>, nodes: &[Node], text: &mut String, links: &mut Vec<Mark>) -> bool {
    nodes.iter().all(|node| match node {
        Node::Text(n) => {
            text.push_str(&n.value);
            true
        }
        Node::InlineCode(n) => {
            text.push_str(&n.value);
            true
        }
        Node::Link(n) => {
            let start = text.len();
            // A link in a link is not drawn: HTML has none.
            let all = links_in(opts, &n.children, text, &mut Vec::new());
            links.push(Mark {
                range: start..text.len(),
                open: format!("<a{}>", link_attrs(opts, n)),
                close: "</a>",
            });
            all
        }
        other => !other.children().is_empty() && links_in(opts, other.children(), text, links),
    })
}

/// A link's `href` and `title`.
fn link_attrs(opts: &Page<'_>, n: &Link) -> String {
    format!(
        " href=\"{}\"{}",
        escape(&link_href(opts.source, n)),
        title_attr(&n.title)
    )
}

fn render(opts: &Page<'_>, node: &Node, out: &mut String) {
    match node {
        Node::Section(n) => {
            out.push_str(&format!("<section{}>\n", id_attr(&n.id)));
            let mut rest = match n.children.split_first() {
                Some((Node::Heading(h), rest)) => {
                    heading(opts, h, n.id.as_deref(), out);
                    rest
                }
                _ => &n.children[..],
            };
            // A label on the section shares its id, which is already on
            // the `<section>`.
            if let Some((Node::ObjectTarget(t), tail)) = rest.split_first()
                && n.id.as_deref() == Some(t.id.as_str())
            {
                rest = tail;
            }
            children(opts, rest, out);
            out.push_str("</section>\n");
        }
        Node::Heading(n) => heading(opts, n, None, out),
        Node::Paragraph(n) => wrap(opts, "p", "", &n.children, out, true),
        Node::List(n) => {
            let (tag, attrs) = match (n.ordered, n.start) {
                (true, Some(start)) => ("ol", format!(" start=\"{start}\"")),
                (true, None) => ("ol", String::new()),
                (false, _) => ("ul", String::new()),
            };
            out.push_str(&format!("<{tag}{attrs}>\n"));
            children(opts, &n.children, out);
            out.push_str(&format!("</{tag}>\n"));
        }
        Node::ListItem(n) => {
            out.push_str("<li>");
            if let Some(checked) = n.checked {
                let mark = if checked { " checked" } else { "" };
                out.push_str(&format!("<input type=\"checkbox\" disabled{mark}> "));
            }
            children(opts, &n.children, out);
            out.push_str("</li>\n");
        }
        Node::BlockQuote(n) => {
            out.push_str("<blockquote>\n");
            children(opts, &n.children, out);
            out.push_str("</blockquote>\n");
        }
        Node::CodeBlock(_) => code_figure(opts, None, node, None, out),
        Node::Table(n) => {
            out.push_str("<div class=\"lsd-table\">\n<table>\n");
            // How many more rows each column is taken by a cell above.
            let mut taken: Vec<u32> = Vec::new();
            for row in &n.children {
                let Node::TableRow(row) = row else {
                    render(opts, row, out);
                    continue;
                };
                out.push_str("<tr>");
                let mut column = 0;
                for cell in &row.children {
                    while taken.get(column).is_some_and(|&rows| rows > 0) {
                        column += 1;
                    }
                    let (colspan, rowspan, stub) = match cell {
                        Node::TableCell(c) => (
                            // HTML's own limits (and a bound on `taken`).
                            c.colspan.unwrap_or(1).clamp(1, 1000),
                            c.rowspan.unwrap_or(1).clamp(1, 65534),
                            c.header,
                        ),
                        _ => (1, 1, false),
                    };
                    let (tag, mut attrs) = if row.header {
                        ("th", String::new())
                    } else if stub {
                        ("th", " scope=\"row\"".to_owned())
                    } else {
                        ("td", String::new())
                    };
                    if colspan > 1 {
                        attrs.push_str(&format!(" colspan=\"{colspan}\""));
                    }
                    if rowspan > 1 {
                        attrs.push_str(&format!(" rowspan=\"{rowspan}\""));
                    }
                    attrs.push_str(match n.align.get(column) {
                        Some(Align::Left) => " style=\"text-align: left\"",
                        Some(Align::Center) => " style=\"text-align: center\"",
                        Some(Align::Right) => " style=\"text-align: right\"",
                        _ => "",
                    });
                    wrap(opts, tag, &attrs, cell.children(), out, false);
                    let end = column + colspan as usize;
                    if taken.len() < end {
                        taken.resize(end, 0);
                    }
                    for rows in &mut taken[column..end] {
                        *rows = rowspan;
                    }
                    column = end;
                }
                // This row is done with the cells above it.
                for rows in &mut taken {
                    *rows = rows.saturating_sub(1);
                }
                out.push_str("</tr>\n");
            }
            out.push_str("</table>\n</div>\n");
        }
        Node::TableRow(n) => wrap(opts, "tr", "", &n.children, out, true),
        Node::TableCell(n) => wrap(opts, "td", "", &n.children, out, false),
        Node::ThematicBreak(_) => out.push_str("<hr>\n"),
        Node::Raw(n) => {
            if n.format == "html" {
                out.push_str(&n.value);
            }
        }
        Node::Text(n) => out.push_str(&escape(&n.value)),
        Node::Emphasis(n) => wrap(opts, "em", "", &n.children, out, false),
        Node::Strong(n) => wrap(opts, "strong", "", &n.children, out, false),
        Node::Subscript(n) => wrap(opts, "sub", "", &n.children, out, false),
        Node::Superscript(n) => wrap(opts, "sup", "", &n.children, out, false),
        Node::InlineCode(n) => out.push_str(&format!("<code>{}</code>", escape(&n.value))),
        Node::Link(n) => {
            wrap(opts, "a", &link_attrs(opts, n), &n.children, out, false);
        }
        Node::Image(n) => {
            out.push_str(&format!(
                "<img src=\"{}\" alt=\"{}\"{}",
                escape(&n.url),
                escape(&n.alt),
                title_attr(&n.title)
            ));
            if let Some(align) = n.align {
                let align = match align {
                    ImageAlign::Left => "left",
                    ImageAlign::Center => "center",
                    ImageAlign::Right => "right",
                    ImageAlign::Top => "top",
                    ImageAlign::Middle => "middle",
                    ImageAlign::Bottom => "bottom",
                };
                out.push_str(&format!(" class=\"lsd-align-{align}\""));
            }
            out.push_str(&size_style(n.width.as_deref(), n.height.as_deref()));
            out.push('>');
        }
        Node::LineBreak(_) => out.push_str("<br>\n"),
        // One that folds needs no script: it is a `details`.
        Node::Admonition(n) => {
            let (tag, title_tag, open) = match n.collapsible {
                None => ("div", "p", ""),
                Some(Collapsible::Open) => ("details", "summary", " open"),
                Some(Collapsible::Closed) => ("details", "summary", ""),
            };
            let title = n.title.clone().unwrap_or_else(|| kind_title(&n.kind));
            out.push_str(&format!(
                "<{tag} class=\"lsd-admonition\" data-kind=\"{}\"{open}>\n\
                 <{title_tag} class=\"lsd-admonition-title\">{}</{title_tag}>\n",
                escape(&n.kind),
                escape(&title)
            ));
            children(opts, &n.children, out);
            out.push_str(&format!("</{tag}>\n"));
        }
        Node::DefinitionList(n) => {
            out.push_str("<dl class=\"lsd-definition-list\">\n");
            children(opts, &n.children, out);
            out.push_str("</dl>\n");
        }
        Node::DefinitionTerm(n) => wrap(opts, "dt", "", &n.children, out, true),
        Node::DefinitionDescription(n) => wrap(opts, "dd", "", &n.children, out, true),
        Node::FootnoteReference(n) => {
            let label = escape(&n.label);
            out.push_str(&format!(
                "<sup class=\"lsd-footnote-ref\"><a href=\"#fn-{label}\" id=\"fnref-{label}\">{label}</a></sup>"
            ));
        }
        Node::FootnoteDefinition(n) => {
            let label = escape(&n.label);
            out.push_str(&format!(
                "<div class=\"lsd-footnote\" id=\"fn-{label}\">\n<p class=\"lsd-footnote-label\"><a href=\"#fnref-{label}\">{label}</a></p>\n"
            ));
            children(opts, &n.children, out);
            out.push_str("</div>\n");
        }
        // Delimited for client-side typesetting (KaTeX or MathJax). A span
        // even for display math, which may sit inside a paragraph.
        Node::Math(n) if n.display => out.push_str(&format!(
            "<span class=\"lsd-math lsd-math-display\">\\[{}\\]</span>",
            escape(&n.value)
        )),
        Node::Math(n) => out.push_str(&format!(
            "<span class=\"lsd-math lsd-math-inline\">\\({}\\)</span>",
            escape(&n.value)
        )),
        // A code block with a caption is one `lsd-code` figure.
        Node::Figure(n) if code_with_caption(&n.children).is_some() => {
            if let Some((code, caption)) = code_with_caption(&n.children) {
                code_figure(opts, n.id.as_deref(), code, Some(caption), out);
            }
        }
        Node::Figure(n) => {
            let align = match n.align {
                Some(Align::Left) => " lsd-align-left",
                Some(Align::Center) => " lsd-align-center",
                Some(Align::Right) => " lsd-align-right",
                _ => "",
            };
            out.push_str(&format!(
                "<figure class=\"lsd-figure{align}\"{}{}>\n",
                id_attr(&n.id),
                size_style(n.width.as_deref(), None)
            ));
            children(opts, &n.children, out);
            out.push_str("</figure>\n");
        }
        Node::Caption(n) => wrap(opts, "figcaption", "", &n.children, out, true),
        Node::Anchor(n) => out.push_str(&format!("<span id=\"{}\"></span>", escape(&n.id))),
        Node::ObjectTarget(n) => out.push_str(&format!("<span id=\"{}\"></span>", escape(&n.id))),
        // Left by every resolver (the host normally unwraps these and
        // reports them): its text, unlinked.
        Node::PendingReference(n) => children(opts, &n.children, out),
        // Highlighted code from `transform-highlight`: its HTML as is.
        Node::Custom(n)
            if n.kind == "highlight" && n.attrs.get("html").is_some_and(|h| h.is_string()) =>
        {
            code_figure(opts, None, node, None, out);
        }
        Node::Custom(n) if n.kind == "tab-set" => {
            out.push_str("<lsd-tabs class=\"lsd-tabs\">\n");
            children(opts, &n.children, out);
            out.push_str("</lsd-tabs>\n");
        }
        Node::Custom(n) if n.kind == "tab-item" => {
            let label = escape(
                n.attrs
                    .get("label")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default(),
            );
            out.push_str(&format!(
                "<div class=\"lsd-tab\" data-label=\"{label}\" role=\"group\" aria-label=\"{label}\">\n"
            ));
            children(opts, &n.children, out);
            out.push_str("</div>\n");
        }
        // An API item (from the API documentation framework) and its
        // parts.
        Node::Custom(n) if n.kind == "api-item" => api_item(opts, n, out),
        Node::Custom(n) if n.kind == "api-signature" => api_signature(opts, n, None, out),
        Node::Custom(n) if n.kind == "api-body" => {
            out.push_str("<div class=\"lsd-api-body\">\n");
            children(opts, &n.children, out);
            out.push_str("</div>\n");
        }
        Node::Custom(n) if n.kind == "api-field" => {
            let attrs = format!(
                " class=\"lsd-api-field\"{}",
                data_attr("data-name", n.attrs.get("name"))
            );
            wrap(opts, "div", &attrs, &n.children, out, true);
        }
        // A button (the `extras` plugin's `button-link` / `button-ref`): a
        // paragraph, aligned by `align`, whose links are `a.lsd-button`s
        // with the color, `outline` and `expand` as data.
        Node::Custom(n) if n.kind == "button" => {
            let attr = |key: &str| n.attrs.get(key).and_then(serde_json::Value::as_str);
            let flag = |key: &str| n.attrs.get(key) == Some(&serde_json::Value::Bool(true));
            let mut row = String::from(" class=\"lsd-button-row\"");
            if let Some(align) = attr("align") {
                row.push_str(&format!(" data-align=\"{}\"", escape(align)));
            }
            let mut data = String::new();
            if let Some(color) = attr("color") {
                data.push_str(&format!(" data-color=\"{}\"", escape(color)));
            }
            for key in ["outline", "expand"] {
                if flag(key) {
                    data.push_str(&format!(" data-{key}"));
                }
            }
            out.push_str(&format!("<p{row}>"));
            for child in &n.children {
                match child {
                    Node::Link(link) => {
                        let attrs =
                            format!(" class=\"lsd-button\"{}{data}", link_attrs(opts, link));
                        wrap(opts, "a", &attrs, &link.children, out, false);
                    }
                    other => render(opts, other, out),
                }
            }
            out.push_str("</p>\n");
        }
        // An icon (the `extras` plugin's role `ii`), by the CSS variable
        // that holds it.
        Node::Custom(n)
            if n.kind == "icon" && n.attrs.get("variable").is_some_and(|v| v.is_string()) =>
        {
            let attr = |key: &str| n.attrs.get(key).and_then(serde_json::Value::as_str);
            let ratio = n.attrs.get("ratio").and_then(serde_json::Value::as_f64);
            out.push_str(&format!(
                "<span class=\"lsd-ii\" style=\"--lsd-ii: var({}); --lsd-ii-ratio: {}\"",
                escape(attr("variable").unwrap_or_default()),
                ratio.unwrap_or(1.0)
            ));
            match attr("title").map(escape) {
                Some(title) => out.push_str(&format!(
                    " role=\"img\" aria-label=\"{title}\" title=\"{title}\"></span>"
                )),
                // Decoration, which screen readers pass over.
                None => out.push_str(" aria-hidden=\"true\"></span>"),
            }
        }
        // An inline custom node: a span, or one of a few inline elements.
        Node::Custom(n) if n.attrs.get("inline") == Some(&serde_json::Value::Bool(true)) => {
            let tag = n
                .attrs
                .get("html_tag")
                .and_then(serde_json::Value::as_str)
                .filter(|t| INLINE_TAGS.contains(t))
                .unwrap_or("span");
            let mut class = format!("lsd-{}", n.kind);
            for extra in n
                .attrs
                .get("classes")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_str)
            {
                class.push(' ');
                class.push_str(extra);
            }
            let mut attrs = format!(" class=\"{}\"", escape(&class));
            if let Some(title) = n.attrs.get("title").and_then(serde_json::Value::as_str) {
                attrs.push_str(&format!(" title=\"{}\"", escape(title)));
            }
            wrap(opts, tag, &attrs, &n.children, out, false);
        }
        // A block with text `content` that no plugin turned into anything
        // else (a directive nobody handles): a `div` holding a warning
        // with its `argument` and `options` (as JSON) and its content as
        // code blocks, then the children, so none of it is lost.
        Node::Custom(n)
            if n.attrs
                .get("content")
                .is_some_and(serde_json::Value::is_string) =>
        {
            let json = |key: &str| n.attrs.get(key).cloned();
            let content = n.attrs.get("content").and_then(serde_json::Value::as_str);
            unknown(
                opts,
                &custom_attrs(n),
                &format!("Unknown doc tree node \"{}\"", n.kind),
                [json("argument"), json("options")],
                content,
                &n.children,
                out,
            );
        }
        // A directive no plugin defines: as an unknown node above.
        Node::Directive(n) => unknown(
            opts,
            &format!(" class=\"lsd-directive\" data-name=\"{}\"", escape(&n.name)),
            &format!("Unknown directive \"{}\"", n.name),
            [
                n.argument.clone().map(serde_json::Value::String),
                (!n.options.is_empty())
                    .then(|| serde_json::to_value(&n.options).unwrap_or_default()),
            ],
            n.content.as_deref(),
            &n.children,
            out,
        ),
        // A role no plugin defines: its parsed text, else its text.
        Node::Role(n) if n.children.is_empty() => out.push_str(&escape(&n.text)),
        Node::Role(n) => children(opts, &n.children, out),
        Node::Custom(n) => {
            let tag = n
                .attrs
                .get("html_tag")
                .and_then(serde_json::Value::as_str)
                .filter(|t| BLOCK_TAGS.contains(t))
                .unwrap_or("div");
            wrap(opts, tag, &custom_attrs(n), &n.children, out, true);
        }
    }
}

/// ` name="value"` if `value` is text, else nothing.
fn data_attr(name: &str, value: Option<&serde_json::Value>) -> String {
    value
        .and_then(serde_json::Value::as_str)
        .map(|v| format!(" {name}=\"{}\"", escape(v)))
        .unwrap_or_default()
}

/// An API item: a block with its kind and full name as data, and the id
/// links go to. The first of its signatures links to it. One without a
/// marked signature (`api-signature`) is its children as they are.
fn api_item(opts: &Page<'_>, n: &Custom, out: &mut String) {
    let data = format!(
        "{}{}",
        data_attr("data-kind", n.attrs.get("item_kind")),
        data_attr("data-scope", n.attrs.get("name"))
    );
    let signature = n.children.iter().enumerate().find_map(|(i, c)| match c {
        Node::Custom(c) if c.kind == "api-signature" => Some((i, c)),
        _ => None,
    });
    let own_id = n.attrs.get("id").and_then(serde_json::Value::as_str);
    let Some((at, signature)) = signature else {
        let id = id_attr(&own_id.map(str::to_owned));
        let attrs = format!(" class=\"lsd-api-item\"{id}{data}");
        wrap(opts, "div", &attrs, &n.children, out, true);
        return;
    };
    let (before, after) = (&n.children[..at], &n.children[at + 1..]);
    let (id, before) = match before.split_first() {
        Some((Node::ObjectTarget(t), rest)) => (Some(t.id.as_str()), rest),
        _ => (own_id, before),
    };
    out.push_str(&format!(
        "<div class=\"lsd-api-item\"{}{data}>\n",
        id_attr(&id.map(str::to_owned))
    ));
    children(opts, before, out);
    api_signature(opts, signature, id, out);
    children(opts, after, out);
    out.push_str("</div>\n");
}

/// A signature: its code, without a code block's figure and copy button,
/// and the link to the item `id`, if any.
fn api_signature(opts: &Page<'_>, n: &Custom, id: Option<&str>, out: &mut String) {
    let names: Vec<Range<usize>> = n
        .attrs
        .get("names")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|range| match range.as_array()?.as_slice() {
            [start, end] => {
                Some(usize::try_from(start.as_u64()?).ok()?..usize::try_from(end.as_u64()?).ok()?)
            }
            _ => None,
        })
        .filter(|range| !range.is_empty())
        .collect();
    out.push_str("<div class=\"lsd-api-signature\">");
    for child in &n.children {
        if is_code(child) {
            code_html(opts, child, &names, out);
        } else {
            render(opts, child, out);
        }
    }
    if opts.options.heading_anchors
        && let Some(id) = id
    {
        out.push_str(&format!(
            "\n<a class=\"lsd-anchor\" href=\"#{}\" aria-label=\"Link to this item\">#</a>",
            escape(id)
        ));
    }
    out.push_str("</div>\n");
}

/// A block nobody handled, so none of it is lost: a `div` with `attrs`
/// holding a warning titled `title` with its argument and options (as
/// JSON) and its `content` as code blocks, then its children.
fn unknown(
    opts: &Page<'_>,
    attrs: &str,
    title: &str,
    [argument, options]: [Option<serde_json::Value>; 2],
    content: Option<&str>,
    nodes: &[Node],
    out: &mut String,
) {
    let block = |title: &str, language: Option<&str>, value: String| {
        Node::CodeBlock(CodeBlock {
            language: language.map(str::to_owned),
            info: Some(format!("title={title}")),
            value,
            ..CodeBlock::default()
        })
    };
    let mut blocks = Vec::new();
    for (key, value) in [("argument", argument), ("options", options)] {
        if let Some(value) = value {
            let json = serde_json::to_string_pretty(&value).unwrap_or_default();
            blocks.push(block(key, Some("json"), json));
        }
    }
    if let Some(content) = content {
        blocks.push(block("content", None, content.to_owned()));
    }
    out.push_str(&format!("<div{attrs}>\n"));
    let warning = Node::Admonition(Admonition {
        kind: "warning".into(),
        title: Some(title.to_owned()),
        children: blocks,
        ..Admonition::default()
    });
    render(opts, &warning, out);
    children(opts, nodes, out);
    out.push_str("</div>\n");
}

/// A block `custom` node's attributes: `lsd-KIND` as its class, and its
/// `id`, if any.
fn custom_attrs(n: &Custom) -> String {
    let mut attrs = format!(" class=\"lsd-{}\"", escape(&n.kind));
    if let Some(id) = n.attrs.get("id").and_then(serde_json::Value::as_str) {
        attrs.push_str(&format!(" id=\"{}\"", escape(id)));
    }
    attrs
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use lsdocs_plugin_sdk::doctree::{Paragraph, text};

    fn render_nodes(nodes: Vec<Node>) -> String {
        let mut doc = Document::new("a.md");
        doc.children = nodes;
        body(&doc, &Options::default())
    }

    fn cell(text_: &str) -> lsdocs_plugin_sdk::doctree::TableCell {
        lsdocs_plugin_sdk::doctree::TableCell {
            children: vec![text(text_)],
            ..Default::default()
        }
    }

    fn table(align: Vec<Align>, rows: Vec<Vec<lsdocs_plugin_sdk::doctree::TableCell>>) -> Node {
        use lsdocs_plugin_sdk::doctree::{Table, TableRow};
        Node::Table(Table {
            align,
            children: rows
                .into_iter()
                .map(|cells| {
                    Node::TableRow(TableRow {
                        children: cells.into_iter().map(Node::TableCell).collect(),
                        ..TableRow::default()
                    })
                })
                .collect(),
            ..Table::default()
        })
    }

    #[test]
    fn huge_spans_are_clamped_like_html() {
        let html = render_nodes(vec![table(
            Vec::new(),
            vec![vec![lsdocs_plugin_sdk::doctree::TableCell {
                colspan: Some(4_000_000_000),
                rowspan: Some(4_000_000_000),
                ..cell("a")
            }]],
        )]);
        assert!(
            html.contains("<td colspan=\"1000\" rowspan=\"65534\">a</td>"),
            "{html}"
        );
    }

    #[test]
    fn cell_spans() {
        let html = render_nodes(vec![table(
            Vec::new(),
            vec![vec![lsdocs_plugin_sdk::doctree::TableCell {
                colspan: Some(2),
                rowspan: Some(2),
                ..cell("a")
            }]],
        )]);
        assert!(
            html.contains("<td colspan=\"2\" rowspan=\"2\">a</td>"),
            "{html}"
        );
    }

    #[test]
    fn alignment_skips_cells_spanned_from_above() {
        let html = render_nodes(vec![table(
            vec![Align::Left, Align::Center, Align::Right],
            vec![
                vec![
                    lsdocs_plugin_sdk::doctree::TableCell {
                        rowspan: Some(2),
                        ..cell("a")
                    },
                    cell("b"),
                    cell("c"),
                ],
                vec![cell("d"), cell("e")],
            ],
        )]);
        assert!(
            html.contains("<td style=\"text-align: center\">d</td>"),
            "{html}"
        );
        assert!(
            html.contains("<td style=\"text-align: right\">e</td>"),
            "{html}"
        );
    }

    #[test]
    fn colspan_moves_the_next_cells_column() {
        let html = render_nodes(vec![table(
            vec![Align::Left, Align::Center, Align::Right],
            vec![vec![
                lsdocs_plugin_sdk::doctree::TableCell {
                    colspan: Some(2),
                    ..cell("a")
                },
                cell("b"),
            ]],
        )]);
        assert!(
            html.contains("<td style=\"text-align: right\">b</td>"),
            "{html}"
        );
    }

    #[test]
    fn stub_cells() {
        let html = render_nodes(vec![table(
            Vec::new(),
            vec![vec![
                lsdocs_plugin_sdk::doctree::TableCell {
                    header: true,
                    ..cell("k")
                },
                cell("v"),
            ]],
        )]);
        assert!(
            html.contains("<th scope=\"row\">k</th><td>v</td>"),
            "{html}"
        );
    }

    #[test]
    fn image_size_and_align() {
        use lsdocs_plugin_sdk::doctree::{Image, ImageAlign};
        let html = render_nodes(vec![Node::Image(Image {
            url: "a.png".into(),
            alt: "A".into(),
            width: Some("200px".into()),
            height: Some("50%".into()),
            align: Some(ImageAlign::Middle),
            ..Image::default()
        })]);
        assert_eq!(
            html.trim(),
            "<img src=\"a.png\" alt=\"A\" class=\"lsd-align-middle\" style=\"width: 200px; height: 50%\">"
        );
    }

    #[test]
    fn figure_width_and_align() {
        use lsdocs_plugin_sdk::doctree::Figure;
        let html = render_nodes(vec![Node::Figure(Figure {
            width: Some("60%".into()),
            align: Some(Align::Right),
            ..Figure::default()
        })]);
        assert!(
            html.contains("<figure class=\"lsd-figure lsd-align-right\" style=\"width: 60%\">"),
            "{html}"
        );
    }

    #[test]
    fn sub_and_sup() {
        use lsdocs_plugin_sdk::doctree::{Subscript, Superscript};
        let html = render_nodes(vec![Node::Paragraph(Paragraph {
            children: vec![
                Node::Subscript(Subscript {
                    children: vec![text("2")],
                    ..Subscript::default()
                }),
                Node::Superscript(Superscript {
                    children: vec![text("n")],
                    ..Superscript::default()
                }),
            ],
            ..Paragraph::default()
        })]);
        assert!(html.contains("<sub>2</sub><sup>n</sup>"), "{html}");
    }

    #[test]
    fn inline_custom_classes() {
        use lsdocs_plugin_sdk::doctree::Custom;
        let html = render_nodes(vec![Node::Custom(Custom {
            kind: "inline".into(),
            attrs: [
                ("inline".to_owned(), serde_json::json!(true)),
                ("classes".to_owned(), serde_json::json!(["red", "big"])),
            ]
            .into(),
            children: vec![text("x")],
            ..Custom::default()
        })]);
        assert!(
            html.contains("<span class=\"lsd-inline red big\">x</span>"),
            "{html}"
        );
    }

    #[test]
    fn object_target_renders_as_an_anchor() {
        use lsdocs_plugin_sdk::doctree::ObjectTarget;
        let html = render_nodes(vec![Node::ObjectTarget(ObjectTarget {
            id: "os-path-join".into(),
            domain: "py".into(),
            kind: "function".into(),
            name: "os.path.join".into(),
            ..ObjectTarget::default()
        })]);
        assert_eq!(html.trim(), "<span id=\"os-path-join\"></span>");
    }

    #[test]
    fn section_label_does_not_repeat_the_section_id() {
        use lsdocs_plugin_sdk::doctree::{Heading, ObjectTarget, Section};
        let html = render_nodes(vec![Node::Section(Section {
            id: Some("intro".into()),
            children: vec![
                Node::Heading(Heading {
                    level: 1,
                    children: vec![text("Introduction")],
                    ..Heading::default()
                }),
                Node::ObjectTarget(ObjectTarget {
                    id: "intro".into(),
                    domain: "std".into(),
                    kind: "label".into(),
                    name: "intro".into(),
                    display: Some("Introduction".into()),
                    ..ObjectTarget::default()
                }),
            ],
            ..Section::default()
        })]);
        assert_eq!(html.matches("id=\"intro\"").count(), 1, "{html}");
    }

    #[test]
    fn pending_reference_renders_its_children() {
        use lsdocs_plugin_sdk::doctree::PendingReference;
        let html = render_nodes(vec![Node::Paragraph(Paragraph {
            children: vec![Node::PendingReference(PendingReference {
                domain: "py".into(),
                role: "func".into(),
                target: "f".into(),
                children: vec![text("f()")],
                ..PendingReference::default()
            })],
            ..Paragraph::default()
        })]);
        assert_eq!(html.trim(), "<p>f()</p>");
    }

    #[test]
    fn admonitions_carry_kind_and_title() {
        use lsdocs_plugin_sdk::doctree::Admonition;
        let html = render_nodes(vec![Node::Admonition(Admonition {
            kind: "warning".into(),
            children: vec![Node::Paragraph(Paragraph {
                children: vec![text("Careful")],
                ..Paragraph::default()
            })],
            ..Admonition::default()
        })]);
        assert!(
            html.contains("<div class=\"lsd-admonition\" data-kind=\"warning\">"),
            "{html}"
        );
        assert!(
            html.contains("<p class=\"lsd-admonition-title\">Warning</p>"),
            "{html}"
        );
    }

    #[test]
    fn folding_admonitions() {
        use lsdocs_plugin_sdk::doctree::{Admonition, Collapsible};
        let html = |collapsible| {
            render_nodes(vec![Node::Admonition(Admonition {
                kind: "note".into(),
                collapsible,
                children: vec![paragraph("Body.")],
                ..Admonition::default()
            })])
        };
        let title =
            "<summary class=\"lsd-admonition-title\">Note</summary>\n<p>Body.</p>\n</details>";
        assert_eq!(
            html(Some(Collapsible::Open)).trim(),
            format!("<details class=\"lsd-admonition\" data-kind=\"note\" open>\n{title}")
        );
        assert_eq!(
            html(Some(Collapsible::Closed)).trim(),
            format!("<details class=\"lsd-admonition\" data-kind=\"note\">\n{title}")
        );
        assert!(!html(None).contains("<details"));
    }

    #[test]
    fn default_titles() {
        use lsdocs_plugin_sdk::doctree::Admonition;
        for (kind, title) in [
            ("seealso", "See also"),
            ("todo", "Todo"),
            ("reading-list", "Reading list"),
        ] {
            let html = render_nodes(vec![Node::Admonition(Admonition {
                kind: kind.into(),
                ..Admonition::default()
            })]);
            assert!(
                html.contains(&format!("<p class=\"lsd-admonition-title\">{title}</p>")),
                "{html}"
            );
        }
    }

    #[test]
    fn icons_in_text() {
        let icon = |attrs| render_nodes(vec![custom("icon", attrs, Vec::new())]);
        let variable = "--lsd-ii-material-library";
        assert_eq!(
            icon(
                serde_json::json!({"name": "material/library", "variable": variable, "ratio": 1.0})
            ),
            "<span class=\"lsd-ii\" style=\"--lsd-ii: var(--lsd-ii-material-library); \
             --lsd-ii-ratio: 1\" aria-hidden=\"true\"></span>"
        );
        assert_eq!(
            icon(serde_json::json!({
                "name": "a.svg", "variable": variable, "ratio": 1.25, "title": "The \"library\"",
            })),
            "<span class=\"lsd-ii\" style=\"--lsd-ii: var(--lsd-ii-material-library); \
             --lsd-ii-ratio: 1.25\" role=\"img\" aria-label=\"The &quot;library&quot;\" \
             title=\"The &quot;library&quot;\"></span>"
        );
        // No ratio: a square.
        let html = icon(serde_json::json!({"variable": variable}));
        assert!(html.contains("--lsd-ii-ratio: 1\""), "{html}");
        // Another plugin's node of that kind.
        let html = icon(serde_json::json!({"name": "x"}));
        assert!(html.contains("<div class=\"lsd-icon\""), "{html}");
    }

    #[test]
    fn code_blocks_are_figures() {
        use lsdocs_plugin_sdk::doctree::CodeBlock;
        let html = render_nodes(vec![Node::CodeBlock(CodeBlock {
            language: Some("rust".into()),
            value: "a < b".into(),
            ..CodeBlock::default()
        })]);
        assert_eq!(
            html,
            "<lsd-copy><figure class=\"lsd-code\" data-language=\"rust\">\
             <pre><code class=\"language-rust\">a &lt; b</code></pre></figure></lsd-copy>\n"
        );
    }

    #[test]
    fn a_title_and_a_caption_share_the_title_bar() {
        use lsdocs_plugin_sdk::doctree::{CodeBlock, Figure};
        let html = render_nodes(vec![Node::Figure(Figure {
            children: vec![
                Node::CodeBlock(CodeBlock {
                    info: Some("title=a.py".into()),
                    value: "a".into(),
                    ..CodeBlock::default()
                }),
                Node::Caption(Caption {
                    children: vec![text("Example")],
                    ..Caption::default()
                }),
            ],
            ..Figure::default()
        })]);
        assert_eq!(
            html,
            "<lsd-copy><figure class=\"lsd-code\"><figcaption class=\"lsd-code-title\">\
             <strong>a.py</strong><p>Example</p></figcaption>\
             <pre><code>a</code></pre></figure></lsd-copy>\n"
        );
    }

    #[test]
    fn info_options_take_quoted_values() {
        let options = info_options(" linenos title=\"a b.rs\"  hl_lines='1 3' x=1 =y ");
        let options: Vec<_> = options
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_deref()))
            .collect();
        assert_eq!(
            options,
            [
                ("linenos", None),
                ("title", Some("a b.rs")),
                ("hl_lines", Some("1 3")),
                ("x", Some("1")),
                ("", Some("y")),
            ]
        );
        assert!(info_options("").is_empty());
        assert_eq!(info_options("t=\"open").len(), 1);
    }

    #[test]
    fn titles_and_mkdocs_options_on_the_code_figure() {
        use lsdocs_plugin_sdk::doctree::CodeBlock;
        let html = render_nodes(vec![Node::CodeBlock(CodeBlock {
            language: Some("rust".into()),
            info: Some("title=\"src/<a>.rs\" linenums=\"3\" hl_lines=\"1 2-3\"".into()),
            value: "a".into(),
            ..CodeBlock::default()
        })]);
        assert_eq!(
            html,
            "<lsd-copy><figure class=\"lsd-code\" data-language=\"rust\" \
             data-linenos data-line-start=\"3\" data-lines=\"1,2-3\">\
             <figcaption class=\"lsd-code-title\">src/&lt;a&gt;.rs</figcaption>\
             <pre><code class=\"language-rust\">a</code></pre></figure></lsd-copy>\n"
        );
    }

    #[test]
    fn headings_link_to_themselves() {
        let html = body(&doc("a.md"), &Options::default());
        assert!(html.contains("class=\"lsd-anchor\""), "{html}");
    }

    #[test]
    fn captions_and_lines_are_data_on_the_code_figure() {
        use lsdocs_plugin_sdk::doctree::{CodeBlock, Figure};
        let html = render_nodes(vec![Node::Figure(Figure {
            id: Some("ex".into()),
            children: vec![
                Node::CodeBlock(CodeBlock {
                    language: Some("python".into()),
                    info: Some("linenos lineno-start=5 emphasize-lines=1,3-4".into()),
                    value: "a = 1".into(),
                    ..CodeBlock::default()
                }),
                Node::Caption(Caption {
                    children: vec![text("Example")],
                    ..Caption::default()
                }),
            ],
            ..Figure::default()
        })]);
        assert_eq!(
            html,
            "<lsd-copy><figure class=\"lsd-code\" id=\"ex\" data-language=\"python\" \
             data-linenos data-line-start=\"5\" data-lines=\"1,3-4\">\
             <figcaption class=\"lsd-code-title\">Example</figcaption>\
             <pre><code class=\"language-python\">a = 1</code></pre></figure></lsd-copy>\n"
        );
    }

    #[test]
    fn tabs_are_an_element_of_labelled_panels() {
        use lsdocs_plugin_sdk::doctree::Custom;
        let item = |label: &str, body: &str| {
            Node::Custom(Custom {
                kind: "tab-item".into(),
                attrs: [("label".to_owned(), serde_json::json!(label))].into(),
                children: vec![Node::Paragraph(Paragraph {
                    children: vec![text(body)],
                    ..Paragraph::default()
                })],
                ..Custom::default()
            })
        };
        let html = render_nodes(vec![Node::Custom(Custom {
            kind: "tab-set".into(),
            children: vec![item("Rust", "One"), item("C & C++", "Two")],
            ..Custom::default()
        })]);
        assert_eq!(
            html,
            "<lsd-tabs class=\"lsd-tabs\">\n\
             <div class=\"lsd-tab\" data-label=\"Rust\" role=\"group\" aria-label=\"Rust\">\n\
             <p>One</p>\n</div>\n\
             <div class=\"lsd-tab\" data-label=\"C &amp; C++\" role=\"group\" aria-label=\"C &amp; C++\">\n\
             <p>Two</p>\n</div>\n\
             </lsd-tabs>\n"
        );
    }

    #[test]
    fn tables_api_items_and_custom_kinds() {
        use lsdocs_plugin_sdk::doctree::{Custom, Table, TableRow};
        let cell = |t: &str| {
            Node::TableCell(lsdocs_plugin_sdk::doctree::TableCell {
                children: vec![text(t)],
                ..Default::default()
            })
        };
        let html = render_nodes(vec![
            Node::Table(Table {
                children: vec![Node::TableRow(TableRow {
                    header: true,
                    children: vec![cell("h")],
                    ..TableRow::default()
                })],
                ..Table::default()
            }),
            Node::Custom(Custom {
                kind: "api-item".into(),
                attrs: [
                    ("item_kind".to_owned(), serde_json::json!("function")),
                    ("name".to_owned(), serde_json::json!("pkg.f")),
                ]
                .into(),
                ..Custom::default()
            }),
            Node::Custom(Custom {
                kind: "toc".into(),
                ..Custom::default()
            }),
        ]);
        assert_eq!(
            html,
            "<div class=\"lsd-table\">\n<table>\n<tr><th>h</th></tr>\n</table>\n</div>\n\
             <div class=\"lsd-api-item\" data-kind=\"function\" data-scope=\"pkg.f\"></div>\n\
             <div class=\"lsd-toc\"></div>\n"
        );
    }

    /// A node nobody handles keeps its class and id, and shows its
    /// argument and options (as JSON) and its content in a warning.
    #[test]
    fn unknown_nodes_show_their_content_in_a_warning() {
        let html = render_nodes(vec![Node::Custom(Custom {
            kind: "example".into(),
            attrs: [
                ("argument".to_owned(), serde_json::json!("one two")),
                ("options".to_owned(), serde_json::json!({"flag": true})),
                ("id".to_owned(), serde_json::json!("x")),
                ("content".to_owned(), serde_json::json!("a < b")),
            ]
            .into(),
            ..Custom::default()
        })]);
        assert_eq!(
            html,
            "<div class=\"lsd-example\" id=\"x\">\n\
             <div class=\"lsd-admonition\" data-kind=\"warning\">\n\
             <p class=\"lsd-admonition-title\">Unknown doc tree node &quot;example&quot;</p>\n\
             <lsd-copy><figure class=\"lsd-code\" data-language=\"json\">\
             <figcaption class=\"lsd-code-title\">argument</figcaption>\
             <pre><code class=\"language-json\">&quot;one two&quot;</code></pre></figure></lsd-copy>\n\
             <lsd-copy><figure class=\"lsd-code\" data-language=\"json\">\
             <figcaption class=\"lsd-code-title\">options</figcaption>\
             <pre><code class=\"language-json\">{\n  &quot;flag&quot;: true\n}</code></pre>\
             </figure></lsd-copy>\n\
             <lsd-copy><figure class=\"lsd-code\">\
             <figcaption class=\"lsd-code-title\">content</figcaption>\
             <pre><code>a &lt; b</code></pre></figure></lsd-copy>\n\
             </div>\n</div>\n"
        );
    }

    /// A button is a paragraph around `a.lsd-button`, its options as
    /// data, its link resolved as any other.
    #[test]
    fn buttons_are_links_in_a_row() {
        use lsdocs_plugin_sdk::doctree::Link;
        let button = |attrs: serde_json::Value, link: Link| {
            Node::Custom(Custom {
                kind: "button".into(),
                attrs: serde_json::from_value(attrs).unwrap(),
                children: vec![Node::Link(link)],
                ..Custom::default()
            })
        };
        let html = render_nodes(vec![
            button(
                serde_json::json!({"color": "primary", "outline": true, "align": "center"}),
                Link {
                    url: "guide.md".into(),
                    title: Some("Read <it>".into()),
                    children: vec![text("Start")],
                    ..Link::default()
                },
            ),
            button(
                serde_json::json!({"expand": true}),
                Link {
                    url: "#x".into(),
                    target: Some(LinkTarget {
                        document: Some("b/c.rst".into()),
                        anchor: Some("x".into()),
                        label: None,
                        url: None,
                    }),
                    children: vec![text("C")],
                    ..Link::default()
                },
            ),
        ]);
        assert_eq!(
            html,
            "<p class=\"lsd-button-row\" data-align=\"center\">\
             <a class=\"lsd-button\" href=\"guide.html\" title=\"Read &lt;it&gt;\" \
             data-color=\"primary\" data-outline>Start</a></p>\n\
             <p class=\"lsd-button-row\">\
             <a class=\"lsd-button\" href=\"b/c.html#x\" data-expand>C</a></p>\n"
        );
    }

    /// Preformatted text with markup in it (a grammar, say): `pre` and
    /// `code`, as a code block, spaces and newlines kept.
    #[test]
    fn custom_preformatted_text() {
        use lsdocs_plugin_sdk::doctree::{Custom, Link, Strong};
        let code = Node::Custom(Custom {
            kind: "productions".into(),
            attrs: [
                ("inline".to_owned(), serde_json::json!(true)),
                ("html_tag".to_owned(), serde_json::json!("code")),
            ]
            .into(),
            children: vec![
                Node::Strong(Strong {
                    children: vec![text("a")],
                    ..Strong::default()
                }),
                text("   ::= "),
                Node::Link(Link {
                    url: "#b".into(),
                    children: vec![text("b")],
                    ..Link::default()
                }),
                text("\n  | <c>"),
            ],
            ..Custom::default()
        });
        let html = render_nodes(vec![Node::Custom(Custom {
            kind: "productionlist".into(),
            attrs: [("html_tag".to_owned(), serde_json::json!("pre"))].into(),
            children: vec![code],
            ..Custom::default()
        })]);
        assert_eq!(
            html,
            "<pre class=\"lsd-productionlist\"><code class=\"lsd-productions\">\
             <strong>a</strong>   ::= <a href=\"#b\">b</a>\n  | &lt;c&gt;</code></pre>\n"
        );
    }

    fn doc(source: &str) -> Document {
        let mut doc = Document::new(source);
        doc.children = vec![Node::Heading(Heading {
            level: 1,
            id: Some("t".into()),
            children: vec![text("Tom & Jerry")],
            ..Heading::default()
        })];
        doc
    }

    #[test]
    fn renders_the_shared_block_kinds() {
        use lsdocs_plugin_sdk::doctree::{
            Admonition, Anchor, Caption, DefinitionDescription, DefinitionList, DefinitionTerm,
            Figure, FootnoteDefinition, FootnoteReference, Image, Math,
        };
        let para = |nodes: Vec<Node>| {
            Node::Paragraph(Paragraph {
                children: nodes,
                ..Paragraph::default()
            })
        };
        let mut doc = Document::new("a.md");
        doc.children = vec![
            Node::Admonition(Admonition {
                kind: "warning".into(),
                children: vec![para(vec![text("Careful")])],
                ..Admonition::default()
            }),
            Node::DefinitionList(DefinitionList {
                children: vec![
                    Node::DefinitionTerm(DefinitionTerm {
                        children: vec![text("Term")],
                        ..DefinitionTerm::default()
                    }),
                    Node::DefinitionDescription(DefinitionDescription {
                        children: vec![para(vec![text("Meaning")])],
                        ..DefinitionDescription::default()
                    }),
                ],
                ..DefinitionList::default()
            }),
            para(vec![
                Node::Anchor(Anchor {
                    id: "here".into(),
                    ..Anchor::default()
                }),
                Node::Math(Math {
                    value: "a<b".into(),
                    ..Math::default()
                }),
                Node::FootnoteReference(FootnoteReference {
                    label: "1".into(),
                    ..FootnoteReference::default()
                }),
            ]),
            Node::Math(Math {
                value: "x^2".into(),
                display: true,
                ..Math::default()
            }),
            Node::Figure(Figure {
                id: Some("fig".into()),
                children: vec![
                    Node::Image(Image {
                        url: "a.png".into(),
                        alt: "A".into(),
                        ..Image::default()
                    }),
                    Node::Caption(Caption {
                        children: vec![text("An A")],
                        ..Caption::default()
                    }),
                ],
                ..Figure::default()
            }),
            Node::FootnoteDefinition(FootnoteDefinition {
                label: "1".into(),
                children: vec![para(vec![text("Note.")])],
                ..FootnoteDefinition::default()
            }),
        ];
        let expected = [
            "<div class=\"lsd-admonition\" data-kind=\"warning\">",
            "<p class=\"lsd-admonition-title\">Warning</p>",
            "<p>Careful</p>",
            "</div>",
            "<dl class=\"lsd-definition-list\">",
            "<dt>Term</dt>",
            "<dd><p>Meaning</p>",
            "</dd>",
            "</dl>",
            "<p><span id=\"here\"></span><span class=\"lsd-math lsd-math-inline\">\\(a&lt;b\\)</span>\
             <sup class=\"lsd-footnote-ref\"><a href=\"#fn-1\" id=\"fnref-1\">1</a></sup></p>",
            "<span class=\"lsd-math lsd-math-display\">\\[x^2\\]</span>\
             <figure class=\"lsd-figure\" id=\"fig\">",
            "<img src=\"a.png\" alt=\"A\"><figcaption>An A</figcaption>",
            "</figure>",
            "<div class=\"lsd-footnotes\" role=\"doc-endnotes\">",
            "<div class=\"lsd-footnote\" id=\"fn-1\">",
            "<p class=\"lsd-footnote-label\"><a href=\"#fnref-1\">1</a></p>",
            "<p>Note.</p>",
            "</div>",
            "</div>",
            "",
        ]
        .join("\n");
        assert_eq!(body(&doc, &Options::default()), expected);
    }

    #[test]
    fn footnotes_inside_sections_are_grouped() {
        use lsdocs_plugin_sdk::doctree::{FootnoteDefinition, Section};
        let def = |label: &str| {
            Node::FootnoteDefinition(FootnoteDefinition {
                label: label.into(),
                ..FootnoteDefinition::default()
            })
        };
        let html = render_nodes(vec![Node::Section(Section {
            id: Some("s".into()),
            children: vec![
                Node::Heading(Heading {
                    level: 1,
                    children: vec![text("S")],
                    ..Heading::default()
                }),
                def("1"),
                def("2"),
            ],
            ..Section::default()
        })]);
        assert_eq!(
            html.matches("<div class=\"lsd-footnotes\"").count(),
            1,
            "{html}"
        );
        let open = html.find("<div class=\"lsd-footnotes\"").unwrap();
        assert!(html[open..].contains("id=\"fn-1\""), "{html}");
        assert!(html[open..].contains("id=\"fn-2\""), "{html}");
    }

    #[test]
    fn sections_and_link_targets() {
        use lsdocs_plugin_sdk::doctree::Section;
        let target = |document: Option<&str>, anchor: Option<&str>| {
            Some(LinkTarget {
                document: document.map(Into::into),
                anchor: anchor.map(Into::into),
                label: None,
                url: None,
            })
        };
        let link = |url: &str, target: Option<LinkTarget>| Link {
            url: url.into(),
            target,
            ..Link::default()
        };
        let from = "guide/a.md";
        assert_eq!(
            link_href(from, &link("x", target(Some("ref/b.rst"), Some("s")))),
            "../ref/b.html#s"
        );
        assert_eq!(link_href(from, &link("x", target(None, Some("s")))), "#s");
        assert_eq!(
            link_href(from, &link("x", target(Some(from), Some("s")))),
            "#s"
        );
        assert_eq!(
            link_href(from, &link("x", target(Some(from), None))),
            "a.html"
        );
        // No target, or an unresolved label: the URL, `.md` rewritten.
        assert_eq!(link_href(from, &link("c.md#t", None)), "c.html#t");
        let label = Some(LinkTarget {
            label: Some("l".into()),
            ..LinkTarget::default()
        });
        assert_eq!(link_href(from, &link("c.md", label)), "c.html");

        let mut doc = Document::new(from);
        doc.children = vec![Node::Section(Section {
            id: Some("intro".into()),
            children: vec![
                Node::Heading(Heading {
                    level: 1,
                    children: vec![text("Intro")],
                    ..Heading::default()
                }),
                Node::Paragraph(Paragraph {
                    children: vec![text("Hi")],
                    ..Paragraph::default()
                }),
            ],
            ..Section::default()
        })];
        assert_eq!(
            body(&doc, &Options::default()),
            "<section id=\"intro\">\n<h1>Intro <a class=\"lsd-anchor\" href=\"#intro\" \
             aria-label=\"Link to this section\">#</a></h1>\n<p>Hi</p>\n</section>\n"
        );
    }

    #[test]
    fn highlighted_code_is_written_as_is() {
        use lsdocs_plugin_sdk::doctree::{CodeBlock, Custom};
        let mut doc = Document::new("a.md");
        let code = Node::CodeBlock(CodeBlock {
            value: "x".into(),
            ..CodeBlock::default()
        });
        doc.children = vec![
            Node::Custom(Custom {
                kind: "highlight".into(),
                attrs: [("html".to_owned(), serde_json::json!("<pre>X</pre>\n"))].into(),
                children: vec![code.clone()],
                ..Custom::default()
            }),
            // Without its HTML, the children are rendered instead.
            Node::Custom(Custom {
                kind: "highlight".into(),
                children: vec![code],
                ..Custom::default()
            }),
        ];
        assert_eq!(
            body(&doc, &Options::default()),
            "<lsd-copy><figure class=\"lsd-code\"><pre>X</pre></figure></lsd-copy>\n\
             <div class=\"lsd-highlight\"><lsd-copy><figure class=\"lsd-code\">\
             <pre><code>x</code></pre></figure></lsd-copy>\n</div>\n"
        );
    }

    /// A code block in C++ with `children`, and the same highlighted (as
    /// `html`, in the tags transform-highlight writes).
    fn cpp(value: &str, html: &str, children: Vec<Node>) -> [Node; 2] {
        let code = Node::CodeBlock(CodeBlock {
            language: Some("cpp".into()),
            value: value.into(),
            children,
            ..CodeBlock::default()
        });
        let html =
            format!("<pre class=\"highlight\"><code class=\"language-cpp\">{html}</code></pre>\n");
        let highlighted = Node::Custom(Custom {
            kind: "highlight".into(),
            attrs: [
                ("language".to_owned(), serde_json::json!("cpp")),
                ("html".to_owned(), serde_json::json!(html)),
            ]
            .into(),
            children: vec![code.clone()],
            ..Custom::default()
        });
        [code, highlighted]
    }

    fn link(url: &str, name: &str) -> Node {
        Node::Link(Link {
            url: url.into(),
            children: vec![text(name)],
            ..Link::default()
        })
    }

    #[test]
    fn links_are_drawn_in_code() {
        let [plain, highlighted] = cpp(
            "Vec<T>& f(U)\n",
            "<span class=\"hl-a\">Vec&lt;T&gt;</span>&amp; f(U)\n",
            // Its text may lack the last line break; a link may be in
            // another node.
            vec![
                link("api.md#Vec", "Vec"),
                text("<T>& f("),
                Node::Emphasis(lsdocs_plugin_sdk::doctree::Emphasis {
                    children: vec![Node::Link(Link {
                        url: "#U".into(),
                        title: Some("a \"U\"".into()),
                        children: vec![text("U")],
                        ..Link::default()
                    })],
                    ..Default::default()
                }),
                text(")"),
            ],
        );
        let figure = "<lsd-copy><figure class=\"lsd-code\" data-language=\"cpp\">";
        assert_eq!(
            render_nodes(vec![plain]),
            format!(
                "{figure}<pre><code class=\"language-cpp\"><a href=\"api.html#Vec\">Vec</a>\
                 &lt;T&gt;&amp; f(<a href=\"#U\" title=\"a &quot;U&quot;\">U</a>)\n\
                 </code></pre></figure></lsd-copy>\n"
            )
        );
        assert_eq!(
            render_nodes(vec![highlighted]),
            format!(
                "{figure}<pre class=\"highlight\"><code class=\"language-cpp\">\
                 <span class=\"hl-a\"><a href=\"api.html#Vec\">Vec</a>&lt;T&gt;</span>\
                 &amp; f(<a href=\"#U\" title=\"a &quot;U&quot;\">U</a>)\n\
                 </code></pre></figure></lsd-copy>\n"
            )
        );
    }

    /// A reference that got other text when it was resolved.
    #[test]
    fn other_text_shows_the_children() {
        for code in cpp(
            "Vec<T> f()",
            "<span class=\"hl-a\">Vec&lt;T&gt;</span> f()",
            vec![link("#Vec", "std::Vec"), text("<T> f()")],
        ) {
            assert_eq!(
                render_nodes(vec![code]),
                "<lsd-copy><figure class=\"lsd-code\" data-language=\"cpp\">\
                 <pre><code class=\"language-cpp\"><a href=\"#Vec\">std::Vec</a>\
                 &lt;T&gt; f()</code></pre></figure></lsd-copy>\n"
            );
        }
    }

    fn custom(kind: &str, attrs: serde_json::Value, children: Vec<Node>) -> Node {
        Node::Custom(Custom {
            kind: kind.into(),
            attrs: serde_json::from_value(attrs).unwrap(),
            children,
            ..Custom::default()
        })
    }

    fn paragraph(value: &str) -> Node {
        Node::Paragraph(Paragraph {
            children: vec![text(value)],
            ..Paragraph::default()
        })
    }

    fn target(id: &str) -> Node {
        Node::ObjectTarget(lsdocs_plugin_sdk::doctree::ObjectTarget {
            id: id.into(),
            ..Default::default()
        })
    }

    #[test]
    fn an_api_item() {
        let [_, class] = cpp(
            "struct Point : Base<T>",
            "<span class=\"hl-a\">struct</span> <span class=\"hl-b\">Point</span> : Base&lt;T&gt;",
            vec![
                text("struct Point : "),
                link("#geo.Base", "Base"),
                text("<T>"),
            ],
        );
        let [method, _] = cpp("bool operator<(int n)", "", Vec::new());
        let method = custom(
            "api-item",
            serde_json::json!({"item_kind": "method", "name": "geo::Point::operator<"}),
            vec![
                target("geo.Point.lt"),
                custom(
                    "api-signature",
                    serde_json::json!({"names": [[5, 14]]}),
                    vec![method],
                ),
            ],
        );
        let item = custom(
            "api-item",
            serde_json::json!({
                "item_kind": "struct", "scope": ["geo", "Point"], "domain": "cpp",
                "name": "geo::Point",
            }),
            vec![
                target("geo.Point"),
                custom(
                    "api-signature",
                    serde_json::json!({"names": [[7, 12]]}),
                    vec![class],
                ),
                custom(
                    "api-body",
                    serde_json::json!({}),
                    vec![
                        paragraph("A point."),
                        custom(
                            "api-field",
                            serde_json::json!({"name": "type-parameters"}),
                            vec![paragraph("Type parameters"), paragraph("T")],
                        ),
                        method,
                    ],
                ),
            ],
        );
        assert_eq!(
            render_nodes(vec![item]),
            "<div class=\"lsd-api-item\" id=\"geo.Point\" data-kind=\"struct\" data-scope=\"geo::Point\">\n\
             <div class=\"lsd-api-signature\"><pre class=\"highlight\"><code class=\"language-cpp\">\
             <span class=\"hl-a\">struct</span> \
             <span class=\"hl-b\"><span class=\"lsd-api-name\">Point</span></span> : \
             <a href=\"#geo.Base\">Base</a>&lt;T&gt;</code></pre>\n\
             <a class=\"lsd-anchor\" href=\"#geo.Point\" aria-label=\"Link to this item\">#</a></div>\n\
             <div class=\"lsd-api-body\">\n\
             <p>A point.</p>\n\
             <div class=\"lsd-api-field\" data-name=\"type-parameters\">\
             <p>Type parameters</p>\n<p>T</p>\n</div>\n\
             <div class=\"lsd-api-item\" id=\"geo.Point.lt\" data-kind=\"method\" data-scope=\"geo::Point::operator&lt;\">\n\
             <div class=\"lsd-api-signature\"><pre><code class=\"language-cpp\">bool \
             <span class=\"lsd-api-name\">operator&lt;</span>(int n)</code></pre>\n\
             <a class=\"lsd-anchor\" href=\"#geo.Point.lt\" aria-label=\"Link to this item\">#</a></div>\n\
             </div>\n\
             </div>\n\
             </div>\n"
        );
    }

    fn signature(value: &str) -> Node {
        let [code, _] = cpp(value, "", Vec::new());
        custom("api-signature", serde_json::json!({}), vec![code])
    }

    #[test]
    fn an_item_with_two_signatures() {
        let body = |t: &str| custom("api-body", serde_json::json!({}), vec![paragraph(t)]);
        let html = render_nodes(vec![custom(
            "api-item",
            serde_json::json!({}),
            vec![
                target("f"),
                signature("f(int)"),
                body("One."),
                signature("f(char)"),
                body("Two."),
            ],
        )]);
        assert_eq!(html.matches("lsd-anchor").count(), 1, "{html}");
        let first = html.find("f(int)").unwrap();
        let anchor = html.find("lsd-anchor").unwrap();
        assert!(
            first < anchor && anchor < html.find("One.").unwrap(),
            "{html}"
        );
        assert!(
            html.contains("f(char)</code></pre></div>\n<div class=\"lsd-api-body\">\n<p>Two."),
            "{html}"
        );
    }

    #[test]
    fn an_item_without_a_target() {
        let item = custom(
            "api-item",
            serde_json::json!({"name": "f"}),
            vec![signature("f()")],
        );
        assert_eq!(
            render_nodes(vec![item]),
            "<div class=\"lsd-api-item\" data-scope=\"f\">\n<div class=\"lsd-api-signature\">\
             <pre><code class=\"language-cpp\">f()</code></pre></div>\n</div>\n"
        );
    }

    /// Another plugin's: a `code_block` is a figure as any other.
    #[test]
    fn an_item_whose_signature_is_not_marked() {
        let [code, _] = cpp("f()", "", Vec::new());
        let item = custom(
            "api-item",
            serde_json::json!({"item_kind": "function", "name": "f"}),
            vec![target("f"), code, paragraph("Text.")],
        );
        assert_eq!(
            render_nodes(vec![item]),
            "<div class=\"lsd-api-item\" data-kind=\"function\" data-scope=\"f\">\
             <span id=\"f\"></span><lsd-copy><figure class=\"lsd-code\" data-language=\"cpp\">\
             <pre><code class=\"language-cpp\">f()</code></pre></figure></lsd-copy>\n\
             <p>Text.</p>\n</div>\n"
        );
    }

    /// Names that are no ranges, or are in a link, are left out.
    #[test]
    fn names_that_cannot_be_marked() {
        let names = [
            serde_json::json!("f"),
            serde_json::json!([3, [1], [2, 1], [-1, 1], ["a", 2], [90, 99]]),
            serde_json::json!([[2, 3]]),
        ];
        for names in names {
            let [code, _] = cpp("f(U)", "", vec![text("f("), link("#U", "U"), text(")")]);
            let html = render_nodes(vec![custom(
                "api-signature",
                serde_json::json!({"names": names}),
                vec![code],
            )]);
            assert_eq!(
                html,
                "<div class=\"lsd-api-signature\"><pre><code class=\"language-cpp\">\
                 f(<a href=\"#U\">U</a>)</code></pre></div>\n"
            );
        }
    }

    #[test]
    fn heading_anchors_can_be_turned_off() {
        let options = Options::from_value(&serde_json::json!({"heading_anchors": false}));
        assert_eq!(
            body(&doc("a.md"), &options).lines().next(),
            Some("<h1 id=\"t\">Tom &amp; Jerry</h1>")
        );
        let mut item = Document::new("a.md");
        item.children = vec![custom(
            "api-item",
            serde_json::json!({}),
            vec![target("f"), signature("f()")],
        )];
        assert!(body(&item, &Options::default()).contains("lsd-anchor"));
        assert!(!body(&item, &options).contains("lsd-anchor"));
    }

    #[test]
    fn link_rewriting() {
        assert_eq!(rewrite_link("guide.md"), "guide.html");
        assert_eq!(rewrite_link("../a/b.markdown#x"), "../a/b.html#x");
        assert_eq!(rewrite_link("page.md?q=1"), "page.html?q=1");
        assert_eq!(
            rewrite_link("https://example.com/x.md"),
            "https://example.com/x.md"
        );
        assert_eq!(
            rewrite_link("//cdn.example.com/x.md"),
            "//cdn.example.com/x.md"
        );
        assert_eq!(
            rewrite_link("mailto:me@example.com"),
            "mailto:me@example.com"
        );
        assert_eq!(rewrite_link("#section"), "#section");
        assert_eq!(rewrite_link("image.png"), "image.png");
        assert_eq!(rewrite_link(".md"), ".md");
    }
}
