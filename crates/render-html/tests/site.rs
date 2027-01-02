//! Renders `tests/site` with both built-in themes and snapshots every page,
//! so markup and template changes show up in review. The pages are parsed
//! with lsdocs-parser-markdown; navigation, toc, a tab set and a page of
//! API items are added by hand (they come from other plugins).
//!
//! After an intended change, update the snapshots with
//! `INSTA_UPDATE=always cargo test --test site` and review the diff.

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use lsdocs_plugin_sdk::doctree::{
    Admonition, CodeBlock, Collapsible, Custom, DefinitionDescription, DefinitionList,
    DefinitionTerm, Document, Heading, Link, List, ListItem, Node, ObjectTarget, Paragraph,
    Section, Strong, Table, TableCell, TableRow, text,
};
use lsdocs_plugin_sdk::protocol::{
    CollectionParams, FormatInfo, InitializeParams, RenderParams, RenderResult, SiteInfo,
};
use lsdocs_plugin_sdk::{Setup, testing};
use lsdocs_render_html::search::SearchEntry;
use serde_json::{Value, json};

fn site_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/site")
}

fn parse(source: &str) -> Document {
    let text = std::fs::read_to_string(site_dir().join(source)).unwrap();
    let (doc, diagnostics) = lsdocs_parser_markdown::myst::parse(source, &text);
    assert!(diagnostics.is_empty(), "{source}: {diagnostics:?}");
    doc
}

/// The pages, with what other plugins would add.
fn pages() -> Vec<Document> {
    // transform-nav's shape: links by `url` (relative to the page) and
    // `source`.
    let nav = |current: &str, prev: Option<&str>, next: Option<&str>| {
        let rel = |source: &str| {
            if current.contains('/') {
                format!("../{source}")
            } else {
                source.to_owned()
            }
        };
        let title = |source: &str| {
            if source == "index.md" {
                "Test site"
            } else {
                "Setup"
            }
        };
        let link =
            |p: Option<&str>| p.map(|s| json!({"title": title(s), "url": rel(s), "source": s}));
        json!({
            "items": [
                {"title": "Test site", "url": rel("index.md"), "source": "index.md", "current": current == "index.md"},
                // A group: no page of its own.
                {"title": "Guide", "open": current == "guide/setup.md", "children": [
                    {"title": "Setup", "url": rel("guide/setup.md"), "source": "guide/setup.md", "current": current == "guide/setup.md"},
                ]},
                // A landing page.
                {"title": "API", "url": rel("api.md"), "source": "api.md", "current": current == "api.md", "open": current == "api.md", "children": [
                    {"title": "More", "url": rel("more.md"), "source": "more.md"},
                ]},
            ],
            "prev": link(prev),
            "next": link(next),
        })
    };
    let mut index = parse("index.md");
    index
        .metadata
        .insert("nav".into(), nav("index.md", None, Some("guide/setup.md")));
    index.metadata.insert(
        "toc".into(),
        json!([{"id": "code", "title": "Code", "level": 2, "children": [
            {"id": "deeper", "title": "Deeper", "level": 3, "children": []}
        ]}]),
    );
    let tab = |label: &str, body: &str| {
        let mut item = Custom {
            kind: "tab-item".into(),
            children: vec![Node::Paragraph(Paragraph {
                children: vec![text(body)],
                ..Paragraph::default()
            })],
            ..Custom::default()
        };
        item.attrs.insert("label".into(), json!(label));
        Node::Custom(item)
    };
    index.children.push(Node::Custom(Custom {
        kind: "tab-set".into(),
        children: vec![tab("Rust", "cargo build"), tab("Python", "uv sync")],
        ..Custom::default()
    }));
    // An icon (from the extras plugin) and admonitions that fold.
    index.children.push(paragraph(vec![
        text("Pick a book "),
        custom(
            "icon",
            json!({"name": "material/library", "variable": "--lsd-ii-material-library", "ratio": 1.0}),
            Vec::new(),
        ),
        text("."),
    ]));
    for (kind, collapsible) in [("tip", Collapsible::Open), ("seealso", Collapsible::Closed)] {
        index.children.push(Node::Admonition(Admonition {
            kind: kind.into(),
            collapsible: Some(collapsible),
            children: vec![paragraph(vec![text("It folds.")])],
            ..Admonition::default()
        }));
    }
    let mut setup = parse("guide/setup.md");
    setup
        .metadata
        .insert("nav".into(), nav("guide/setup.md", Some("index.md"), None));
    let mut api = api_page();
    api.metadata.insert("nav".into(), nav("api.md", None, None));
    vec![index, setup, api, drawn_page()]
}

/// A page of nodes that plugins draw, in each other and in other nodes.
fn drawn_page() -> Document {
    let set = |children| custom("tab-set", json!({}), children);
    let tab = |label: &str, children| custom("tab-item", json!({"label": label}), children);
    let button = |attrs: Value, url: &str, label: &str| {
        custom(
            "button",
            attrs,
            vec![Node::Link(Link {
                url: url.into(),
                children: vec![text(label)],
                ..Link::default()
            })],
        )
    };
    let icon = |attrs: Value| {
        let mut all =
            json!({"name": "material/library", "variable": "--lsd-ii-library", "ratio": 1.25});
        for (key, value) in attrs.as_object().unwrap() {
            all[key] = value.clone();
        }
        custom("icon", all, Vec::new())
    };
    let session = highlighted(
        "console",
        json!([
            ["punctuation.separator.prompt.shell", ["$ "]],
            [
                "source.shell.bash",
                [["support.function", ["echo"]], " a\n"]
            ],
            "a\n",
        ]),
        CodeBlock {
            language: Some("console".into()),
            value: "$ echo a\na\n".into(),
            ..CodeBlock::default()
        },
    );
    let code = highlighted(
        "rust",
        json!([
            ["storage.type", ["fn"]],
            " ",
            ["entity.name.function", ["new"]],
            "() -> ",
            [
                "support",
                [
                    "Vec",
                    ["punctuation", ["<"]],
                    "&str",
                    ["punctuation", [">"]]
                ]
            ],
            "\n",
        ]),
        CodeBlock {
            language: Some("rust".into()),
            value: "fn new() -> Vec<&str>\n".into(),
            children: vec![
                text("fn new() -> "),
                Node::Link(Link {
                    url: "api.md#vec".into(),
                    children: vec![text("Vec<&str>")],
                    ..Link::default()
                }),
                text("\n"),
            ],
            ..CodeBlock::default()
        },
    );
    let list = Node::List(List {
        children: vec![
            Node::ListItem(ListItem {
                children: vec![button(
                    json!({"color": "primary"}),
                    "guide/setup.md",
                    "Set up",
                )],
                ..ListItem::default()
            }),
            Node::ListItem(ListItem {
                children: vec![paragraph(vec![
                    text("With "),
                    icon(json!({"title": "A \"library\""})),
                    text("."),
                ])],
                ..ListItem::default()
            }),
        ],
        ..List::default()
    });
    let table = Node::Table(Table {
        children: vec![Node::TableRow(TableRow {
            children: vec![
                Node::TableCell(TableCell {
                    children: vec![text("cell")],
                    ..TableCell::default()
                }),
                Node::TableCell(TableCell {
                    children: vec![button(
                        json!({"align": "center", "outline": true, "expand": true}),
                        "https://example.com/a.md?b&c",
                        "Out",
                    )],
                    ..TableCell::default()
                }),
            ],
            ..TableRow::default()
        })],
        ..Table::default()
    });
    let signature = custom(
        "api-signature",
        json!({"names": [[3, 6]]}),
        vec![code.clone()],
    );
    let mut doc = Document::new("drawn.md");
    doc.children = vec![Node::Section(Section {
        id: Some("drawn".into()),
        children: vec![
            Node::Heading(Heading {
                level: 1,
                children: vec![icon(json!({"title": "Library"})), text(" Drawn")],
                ..Heading::default()
            }),
            set(vec![
                tab(
                    "Out & in",
                    vec![
                        paragraph(vec![text("Outer.")]),
                        set(vec![tab("In", vec![list, code])]),
                    ],
                ),
                tab("Table", vec![table]),
            ]),
            signature,
            session,
        ],
        ..Section::default()
    })];
    doc
}

/// Code as transform-highlight leaves it.
fn highlighted(language: &str, tokens: Value, code: CodeBlock) -> Node {
    custom(
        "highlight",
        json!({"language": language, "tokens": tokens}),
        vec![Node::CodeBlock(code)],
    )
}

fn custom(kind: &str, attrs: Value, children: Vec<Node>) -> Node {
    Node::Custom(Custom {
        kind: kind.into(),
        attrs: serde_json::from_value(attrs).unwrap(),
        children,
        ..Custom::default()
    })
}

fn paragraph(children: Vec<Node>) -> Node {
    Node::Paragraph(Paragraph {
        children,
        ..Paragraph::default()
    })
}

fn strong(value: &str) -> Node {
    Node::Strong(Strong {
        children: vec![text(value)],
        ..Strong::default()
    })
}

/// An API item as the API documentation framework writes it, with the code
/// of its signature highlighted (by transform-highlight).
fn api_item(kind: &str, name: &str, code: CodeBlock, tokens: Value, body: Vec<Node>) -> Node {
    let own = name.rsplit('.').next().unwrap();
    let at = code.value.find(own).unwrap();
    let code = highlighted("python", tokens, code);
    let path: Vec<&str> = name.split('.').collect();
    custom(
        "api-item",
        json!({
            "item_kind": kind, "scope": path, "domain": "py", "name": name,
            "toc": {"title": own, "name": name, "kind": kind},
        }),
        vec![
            Node::ObjectTarget(ObjectTarget {
                id: format!("py.{name}"),
                ..ObjectTarget::default()
            }),
            custom(
                "api-signature",
                json!({"names": [[at, at + own.len()]]}),
                vec![code],
            ),
            custom("api-body", json!({}), body),
        ],
    )
}

fn python(value: &str, children: Vec<Node>) -> CodeBlock {
    CodeBlock {
        language: Some("python".into()),
        value: value.into(),
        children,
        ..CodeBlock::default()
    }
}

/// A page of API items: a class with two methods, one of which has a
/// parameter whose type links to the class.
fn api_page() -> Document {
    let field = |name: &str, title: &str, term: Vec<Node>, description: &str| {
        custom(
            "api-field",
            json!({"name": name}),
            vec![
                paragraph(vec![strong(title)]),
                Node::DefinitionList(DefinitionList {
                    children: vec![
                        Node::DefinitionTerm(DefinitionTerm {
                            children: term,
                            ..DefinitionTerm::default()
                        }),
                        Node::DefinitionDescription(DefinitionDescription {
                            children: vec![paragraph(vec![text(description)])],
                            ..DefinitionDescription::default()
                        }),
                    ],
                    ..DefinitionList::default()
                }),
            ],
        )
    };
    let distance = api_item(
        "method",
        "geo.Point.distance",
        python(
            "def distance(other: Point) -> float",
            vec![
                text("def distance(other: "),
                Node::Link(Link {
                    url: "#py.geo.Point".into(),
                    children: vec![text("Point")],
                    ..Link::default()
                }),
                text(") -> float"),
            ],
        ),
        json!([
            ["storage", ["def"]],
            " ",
            ["entity.name", ["distance"]],
            "(",
            ["variable.parameter", ["other"]],
            ": Point) -> ",
            ["support", ["float"]],
        ]),
        vec![
            paragraph(vec![text("How far another point is.")]),
            field(
                "parameters",
                "Parameters",
                vec![strong("other"), text(" (Point)")],
                "The other point.",
            ),
            field("returns", "Returns", vec![text("")], "The distance."),
        ],
    );
    let norm = api_item(
        "method",
        "geo.Point.norm",
        python("def norm() -> float", Vec::new()),
        json!([
            ["storage", ["def"]],
            " ",
            ["entity.name", ["norm"]],
            "() -> ",
            ["support", ["float"]],
        ]),
        vec![paragraph(vec![text("How far it is from the origin.")])],
    );
    let class = api_item(
        "class",
        "geo.Point",
        python("class Point(x: float, y: float)", Vec::new()),
        json!([
            ["storage", ["class"]],
            " ",
            ["entity.name", ["Point"]],
            "(",
            ["variable.parameter", ["x"]],
            ": ",
            ["support", ["float"]],
            ", ",
            ["variable.parameter", ["y"]],
            ": ",
            ["support", ["float"]],
            ")",
        ]),
        vec![
            paragraph(vec![text("A point in the plane.")]),
            distance,
            norm,
        ],
    );
    let section = |id: &str, level: u8, title: &str, children: Vec<Node>| {
        let heading = Node::Heading(Heading {
            level,
            children: vec![text(title)],
            ..Heading::default()
        });
        Node::Section(Section {
            id: Some(id.into()),
            children: [vec![heading], children].concat(),
            ..Section::default()
        })
    };
    let mut doc = Document::new("api.md");
    doc.children = vec![section(
        "api",
        1,
        "API",
        vec![
            section("about", 2, "About", vec![paragraph(vec![text("Points.")])]),
            section("classes", 2, "Classes", vec![class]),
        ],
    )];
    // As transform-toc writes it: entries of items have no `level`.
    doc.metadata.insert(
        "toc".into(),
        json!([
            {"id": "about", "title": "About", "level": 2, "children": []},
            {"id": "classes", "title": "Classes", "level": 2, "children": [
                {"id": "py.geo.Point", "title": "Point", "name": "geo.Point", "kind": "class", "children": [
                    {"id": "py.geo.Point.distance", "title": "distance",
                     "name": "geo.Point.distance", "kind": "method", "children": []},
                    {"id": "py.geo.Point.norm", "title": "norm",
                     "name": "geo.Point.norm", "kind": "method", "children": []},
                ]},
            ]},
        ]),
    );
    doc
}

/// What the plugin with the theme `name` makes of the pages, which have
/// nodes that the extras draw.
fn render(name: &str) -> Vec<(String, RenderResult)> {
    let setup = Setup::with_settings(
        InitializeParams {
            site: SiteInfo {
                title: Some("Test site".into()),
                ..SiteInfo::default()
            },
            ..InitializeParams::default()
        },
        json!({"theme": name}),
    );
    let plugin = lsdocs_render_html::plugin();
    let extras = vec![lsdocs_extras_plugin::plugin()];
    let ctx = testing::context_with_plugins(&plugin, &setup, extras);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    runtime.block_on(async {
        for name in ["html-assets", "versions"] {
            let params = CollectionParams {
                name: name.into(),
                entries: Vec::new(),
                format: FormatInfo::default(),
            };
            plugin.collection(params, &ctx).await.unwrap();
        }
        let mut out = Vec::new();
        for document in pages() {
            let name = document.source.replace('/', "__");
            let format = FormatInfo::default();
            let params = RenderParams { document, format };
            out.push((name, plugin.render(params, &ctx).await.unwrap()));
        }
        out
    })
}

#[test]
fn renders_the_test_site() {
    for theme_name in ["default", "plain"] {
        for (name, page) in render(theme_name) {
            assert!(page.diagnostics.is_empty(), "{:?}", page.diagnostics);
            let html = String::from_utf8(page.output).unwrap();
            insta::assert_snapshot!(format!("{theme_name}__{name}"), html);
        }
    }
}

#[test]
fn search_entry_of_a_drawn_page() {
    let pages = render("default");
    let (_, page) = pages.iter().find(|(name, _)| name == "drawn.md").unwrap();
    let entry = &page.entries["html-search-entries"][0];
    let entry: SearchEntry = serde_json::from_value(entry.clone()).unwrap();
    insta::assert_snapshot!(serde_json::to_string_pretty(&entry).unwrap());
}
