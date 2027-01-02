#![allow(clippy::unwrap_used, clippy::panic)]

use super::{Macros, convert};

/// What is in `semantics` before the annotation.
fn content(tex: &str, display: bool) -> Result<String, String> {
    let formula = convert(tex, display, &Macros::default())?;
    let start = formula.mathml.find("<semantics>").unwrap() + "<semantics>".len();
    let end = formula.mathml.find("<annotation").unwrap();
    Ok(formula.mathml[start..end].to_owned())
}

/// Checks formulas on lines of their own.
fn display(cases: &[(&str, &str)]) {
    for (tex, mathml) in cases {
        assert_eq!(content(tex, true).as_deref(), Ok(*mathml), "{tex}");
    }
}

fn inline(cases: &[(&str, &str)]) {
    for (tex, mathml) in cases {
        assert_eq!(content(tex, false).as_deref(), Ok(*mathml), "{tex}");
    }
}

fn errors(cases: &[(&str, &str)]) {
    for (tex, error) in cases {
        assert_eq!(content(tex, true), Err((*error).to_owned()), "{tex}");
    }
}

#[test]
fn element() {
    let formula = |display| convert(" a<b\n", display, &Macros::default()).unwrap();
    assert_eq!(
        formula(true).mathml,
        "<math display=\"block\"><semantics><mrow><mi>a</mi><mo>&lt;</mo><mi>b</mi></mrow>\
         <annotation encoding=\"application/x-tex\">a&lt;b</annotation></semantics></math>"
    );
    assert!(formula(false).mathml.starts_with("<math><semantics>"));
    assert_eq!(formula(true).tag, None);
    let tag = |tex| convert(tex, true, &Macros::default()).unwrap().tag;
    assert_eq!(tag("x \\tag{2}").as_deref(), Some("(2)"));
    assert_eq!(tag("x \\tag*{<A>}").as_deref(), Some("&lt;A&gt;"));
    // The number that the directive `math` adds is that of all lines.
    assert_eq!(tag("a &= b \\\\ c &= d \\tag{3}").as_deref(), Some("(3)"));
    assert_eq!(
        tag("\\begin{align}a \\tag{1} \\\\ b \\tag{2}\\end{align}"),
        None
    );
}

#[test]
fn letters_and_numbers() {
    inline(&[
        ("x", "<mi>x</mi>"),
        ("3.14", "<mn>3.14</mn>"),
        ("3.", "<mrow><mn>3</mn><mi>.</mi></mrow>"),
        ("\\alpha", "<mi>\u{3b1}</mi>"),
        ("\\Gamma", "<mi mathvariant=\"normal\">\u{393}</mi>"),
        ("\\mathbb{R}", "<mi>\u{211d}</mi>"),
        ("\\mathcal L", "<mi>\u{2112}</mi>"),
        (
            "\\mathbf{x1}",
            "<mrow><mi>\u{1d431}</mi><mn>\u{1d7cf}</mn></mrow>",
        ),
        ("\\boldsymbol\\theta", "<mi>\u{1d73d}</mi>"),
        ("\\mathrm{d}", "<mi mathvariant=\"normal\">d</mi>"),
        ("\\mathrm{max}", "<mi>max</mi>"),
        ("\\mathit{ab}", "<mi>\u{1d44e}\u{1d44f}</mi>"),
        ("{\\bf x} y", "<mrow><mi>\u{1d431}</mi><mi>y</mi></mrow>"),
        (
            "\u{3b1}\u{2264}",
            "<mrow><mi>\u{3b1}</mi><mo lspace=\"0.2778em\" rspace=\"0\">\u{2264}</mo></mrow>",
        ),
        ("", "<mrow></mrow>"),
    ]);
}

#[test]
fn scripts() {
    inline(&[
        ("x^2_1", "<msubsup><mi>x</mi><mn>1</mn><mn>2</mn></msubsup>"),
        // One digit.
        (
            "x^12",
            "<mrow><msup><mi>x</mi><mn>1</mn></msup><mn>2</mn></mrow>",
        ),
        (
            "x'",
            "<msup><mi>x</mi><mpadded scriptlevel=\"+0\" voffset=\"-0.3em\" height=\"0.8em\"><mo lspace=\"0\" rspace=\"0\">\u{2032}</mo></mpadded></msup>",
        ),
        (
            "x'^2",
            "<msup><mi>x</mi><mrow><mpadded scriptlevel=\"-1\" voffset=\"-0.3em\" height=\"0.8em\"><mo lspace=\"0\" rspace=\"0\">\u{2032}</mo></mpadded><mn>2</mn></mrow></msup>",
        ),
        ("{}^2", "<msup><mrow></mrow><mn>2</mn></msup>"),
        ("^2", "<msup><mrow></mrow><mn>2</mn></msup>"),
        ("a_\\text{in}", "<msub><mi>a</mi><mtext>in</mtext></msub>"),
        (
            "x_\\mathrm{a b}",
            "<msub><mi>x</mi><mrow><mi mathvariant=\"normal\">a</mi><mi mathvariant=\"normal\">b</mi></mrow></msub>",
        ),
        // No spaces around the sign in a script.
        (
            "x_{i=0}",
            "<msub><mi>x</mi><mrow><mi>i</mi><mo lspace=\"0\" rspace=\"0\">=</mo><mn>0</mn></mrow></msub>",
        ),
    ]);
    errors(&[
        (
            "x^a^b",
            "two `^` after one another: put the first in braces",
        ),
        (
            "x_a_b",
            "two `_` after one another: put the first in braces",
        ),
        ("x^a'", "a prime after `^`: put it before, or in the braces"),
        ("x^", "`^` lacks what it is for"),
        ("{x_}", "`_` lacks what it is for"),
    ]);
}

#[test]
fn spaces() {
    inline(&[
        (
            "a - 1",
            "<mrow><mi>a</mi><mo>\u{2212}</mo><mn>1</mn></mrow>",
        ),
        // A sign, not a difference.
        (
            "a = -1",
            "<mrow><mi>a</mi><mo>=</mo><mo lspace=\"0\" rspace=\"0\">\u{2212}</mo><mn>1</mn></mrow>",
        ),
        (
            "-1",
            "<mrow><mo lspace=\"0\" rspace=\"0\">\u{2212}</mo><mn>1</mn></mrow>",
        ),
        (
            "(-1)",
            "<mrow><mo stretchy=\"false\">(</mo><mo lspace=\"0\" rspace=\"0\">\u{2212}</mo><mn>1</mn><mo stretchy=\"false\">)</mo></mrow>",
        ),
        (
            "a, b",
            "<mrow><mi>a</mi><mo lspace=\"0\" rspace=\"0.1667em\">,</mo><mi>b</mi></mrow>",
        ),
        (
            "2\\log x",
            "<mrow><mn>2</mn><mspace width=\"0.1667em\"/><mi>log</mi><mspace width=\"0.1667em\"/><mi>x</mi></mrow>",
        ),
        (
            "\\log(x)",
            "<mrow><mi>log</mi><mo stretchy=\"false\">(</mo><mi>x</mi><mo stretchy=\"false\">)</mo></mrow>",
        ),
        (
            "a\\,b",
            "<mrow><mi>a</mi><mspace width=\"0.167em\"/><mi>b</mi></mrow>",
        ),
        (
            "a\\!b",
            "<mrow><mi>a</mi><mspace style=\"margin-left:-0.167em\"/><mi>b</mi></mrow>",
        ),
        (
            "a\\hspace{1cm}b",
            "<mrow><mi>a</mi><mspace width=\"2.845em\"/><mi>b</mi></mrow>",
        ),
        (
            "a\\mkern18mu b",
            "<mrow><mi>a</mi><mspace width=\"1em\"/><mi>b</mi></mrow>",
        ),
        // What a color begins with is still between two things.
        (
            "a \\color{red} - b",
            "<mrow><mi>a</mi><mspace width=\"0.2222em\"/><mrow style=\"color:red\"><mo lspace=\"0\" rspace=\"0.2222em\">\u{2212}</mo><mi>b</mi></mrow></mrow>",
        ),
    ]);
}

#[test]
fn large_operators() {
    let sum = "<mo largeop=\"true\" lspace=\"0\" rspace=\"0\">\u{2211}</mo>";
    let below = "<mrow><mi>i</mi><mo lspace=\"0\" rspace=\"0\">=</mo><mn>0</mn></mrow>";
    display(&[
        (
            "\\sum_{i=0}^n i",
            &format!(
                "<mrow><munderover>{sum}{below}<mi>n</mi></munderover><mspace width=\"0.1667em\"/><mi>i</mi></mrow>"
            ),
        ),
        (
            "\\sum\\nolimits_i",
            &format!("<msub>{sum}<mi>i</mi></msub>"),
        ),
        ("\\max_x", "<munder><mi>max</mi><mi>x</mi></munder>"),
        (
            "\\operatorname*{arg\\,max}_x",
            "<munder><mrow><mi>arg</mi><mspace width=\"0.167em\"/><mi>max</mi></mrow><mi>x</mi></munder>",
        ),
        ("\\operatorname{k-NN}", "<mi>k-NN</mi>"),
        (
            "\\int_0^1",
            "<msubsup><mo largeop=\"true\" lspace=\"0\" rspace=\"0\">\u{222b}</mo><mn>0</mn><mn>1</mn></msubsup>",
        ),
    ]);
    inline(&[
        (
            "\\sum_i^n",
            &format!("<msubsup>{sum}<mi>i</mi><mi>n</mi></msubsup>"),
        ),
        (
            "\\sum\\limits_i",
            "<munder><mo movablelimits=\"false\" largeop=\"true\" lspace=\"0\" rspace=\"0\">\u{2211}</mo><mi>i</mi></munder>",
        ),
    ]);
}

#[test]
fn fractions_and_roots() {
    inline(&[
        ("\\frac12", "<mfrac><mn>1</mn><mn>2</mn></mfrac>"),
        ("{a \\over b}", "<mfrac><mi>a</mi><mi>b</mi></mfrac>"),
        ("\\sqrt x", "<msqrt><mi>x</mi></msqrt>"),
        ("\\sqrt[3]{x}", "<mroot><mi>x</mi><mn>3</mn></mroot>"),
        (
            "\\binom nk",
            "<mrow><mo form=\"prefix\" fence=\"true\" stretchy=\"true\" symmetric=\"true\">(</mo><mfrac linethickness=\"0\"><mi>n</mi><mi>k</mi></mfrac><mo form=\"postfix\" fence=\"true\" stretchy=\"true\" symmetric=\"true\">)</mo></mrow>",
        ),
        (
            "\\dfrac12",
            "<mstyle displaystyle=\"true\" scriptlevel=\"0\"><mfrac><mn>1</mn><mn>2</mn></mfrac></mstyle>",
        ),
    ]);
}

#[test]
fn brackets() {
    inline(&[
        (
            "\\left( a \\middle| b \\right.",
            "<mrow><mo form=\"prefix\" fence=\"true\" stretchy=\"true\" symmetric=\"true\">(</mo><mi>a</mi><mo form=\"infix\" fence=\"true\" stretchy=\"true\" symmetric=\"true\" lspace=\"0\" rspace=\"0\">|</mo><mi>b</mi></mrow>",
        ),
        (
            "|x|",
            "<mrow><mo stretchy=\"false\" lspace=\"0\" rspace=\"0\">|</mo><mi>x</mi><mo stretchy=\"false\" lspace=\"0\" rspace=\"0\">|</mo></mrow>",
        ),
        (
            "\\big(",
            "<mo stretchy=\"true\" symmetric=\"true\" minsize=\"1.2em\" maxsize=\"1.2em\">(</mo>",
        ),
        (
            "\\left<\\right>",
            "<mrow><mo form=\"prefix\" fence=\"true\" stretchy=\"true\" symmetric=\"true\" lspace=\"0\" rspace=\"0\">\u{27e8}</mo><mo form=\"postfix\" fence=\"true\" stretchy=\"true\" symmetric=\"true\" lspace=\"0\" rspace=\"0\">\u{27e9}</mo></mrow>",
        ),
    ]);
    errors(&[
        ("\\left( a", "`\\left` without its `\\right`"),
        ("{\\left( a}", "`\\left` without its `\\right`"),
        ("a \\right)", "`\\right` without its `\\left`"),
        ("\\left x \\right)", "`x` is no bracket"),
        ("{a", "a `{` without its `}`"),
        ("a}", "a `}` without its `{`"),
    ]);
}

#[test]
fn texts() {
    inline(&[
        (
            "\\text{if $x$ is <b>}",
            "<mrow><mtext>if\u{a0}</mtext><mi>x</mi><mtext>\u{a0}is &lt;b&gt;</mtext></mrow>",
        ),
        ("\\text{`mean'}", "<mtext>\u{2018}mean\u{2019}</mtext>"),
        ("\\text{a\\_b 50\\% --}", "<mtext>a_b 50% \u{2013}</mtext>"),
        ("\\texttt{a--b}", "<mtext>\u{1d68a}--\u{1d68b}</mtext>"),
        ("\\text{a \\textbf{b}}", "<mtext>a \u{1d41b}</mtext>"),
        ("\\text{}", "<mtext></mtext>"),
    ]);
    errors(&[
        ("\\text{\\foo}", "unknown command `\\foo` in `\\text`"),
        ("\\text{a", "the argument of `\\text` has no `}`"),
        ("\\text{$a}", "a formula in a text has no `$`"),
        ("\\text", "`\\text` lacks an argument"),
    ]);
}

#[test]
fn relations_struck_out() {
    inline(&[
        (
            "a \\not\\in b",
            "<mrow><mi>a</mi><mo lspace=\"0.2778em\" rspace=\"0.2778em\">\u{2209}</mo><mi>b</mi></mrow>",
        ),
        (
            "a \\not\\prec b",
            "<mrow><mi>a</mi><mo lspace=\"0.2778em\" rspace=\"0.2778em\">\u{227a}\u{338}</mo><mi>b</mi></mrow>",
        ),
    ]);
    errors(&[
        ("\\not", "`\\not` lacks its relation"),
        ("\\not x", "`\\not` before what is no relation"),
    ]);
}

#[test]
fn tables() {
    let cells = |tex: &str| {
        let mathml = content(tex, true).unwrap_or_else(|e| panic!("{tex}: {e}"));
        let styles = mathml.split("<mtd style=\"").skip(1);
        let styles: Vec<String> = styles
            .map(|rest| rest.split('"').next().unwrap().to_owned())
            .collect();
        (mathml.matches("<mtr>").count(), styles)
    };
    // `a &= b`: no space between the columns, and that of the sign.
    display(&[(
        "a &= b",
        "<mtable displaystyle=\"true\" style=\"line-height:1\"><mtr><mtd style=\"text-align:right;text-align:-webkit-right;padding:0 0 0 0\"><mspace width=\"0\" height=\"0.7em\" depth=\"0.3em\"/><mi>a</mi></mtd><mtd style=\"text-align:left;padding:0 0 0 0\"><mo>=</mo><mi>b</mi></mtd></mtr></mtable>",
    )]);
    let (rows, styles) = cells("\\begin{array}{l|c} a & b \\\\ \\hline c & d \\\\ \\end{array}");
    assert_eq!(rows, 2);
    assert_eq!(
        styles,
        [
            "text-align:left;padding:0 0.5em 0.1em 0;border-right:.05em solid",
            "padding:0 0 0.1em 0.5em",
            "text-align:left;padding:0.1em 0.5em 0 0;border-right:.05em solid;border-top:.05em solid",
            "padding:0.1em 0 0 0.5em;border-top:.05em solid",
        ]
    );
    // Two pairs have a space between them.
    let (_, styles) = cells("a &= b & c &= d");
    assert!(styles[1].ends_with("padding:0 1em 0 0"), "{styles:?}");
    assert!(styles[2].ends_with("padding:0 0 0 1em"), "{styles:?}");
    // A length after `\\`, and a bracket that is none.
    assert_eq!(cells("a \\\\[1em] b").1[0], "padding:0 0 1.25em 0");
    assert!(content("a \\\\ [b]", true).unwrap().contains(">[</mo>"));
    assert!(content("a \\\\[b]", true).unwrap().contains(">[</mo>"));
    // A blank line starts a row, but not in braces or inline.
    assert_eq!(cells("a\n\nb").0, 2);
    assert_eq!(cells("\\alpha\n\nb").0, 2);
    assert_eq!(cells("{a\n\nb}").0, 0);
    assert_eq!(
        content("a\n\nb", false).as_deref(),
        Ok("<mrow><mi>a</mi><mi>b</mi></mrow>")
    );
    let brackets = content("\\begin{bmatrix}1&2\\end{bmatrix}", true).unwrap();
    assert!(brackets.contains(">[</mo><mtable "), "{brackets}");
    let cases = content("\\begin{cases}1 & x\\\\2\\end{cases}", true).unwrap();
    assert!(cases.contains(">{</mo><mtable "), "{cases}");
    assert!(!cases.contains('}'), "{cases}");
    errors(&[
        ("\\begin{matrix} a", "`\\begin{matrix}` without its `\\end`"),
        ("\\begin{matrix} a \\end{array}", "`matrix` ends as `array`"),
        ("\\begin{foo} a \\end{foo}", "unknown environment `foo`"),
        ("{a & b}", "`&` outside of a table before the `}`"),
        (
            "\\begin{array}{c} a & b \\end{array}",
            "a row of `array` has more columns than it names",
        ),
        (
            "\\begin{array}{p} a \\end{array}",
            "`array` has no column `p`: only `l`, `c`, `r`, `|`",
        ),
        ("a \\hline", "`\\hline` that is not at the start of a row"),
    ]);
}

#[test]
fn macros() {
    let given = Macros::new([
        ("\\R", "\\mathbb{R}"),
        ("\\norm", "\\left\\| #1 \\right\\|"),
        ("\\pair", "(#2, #1)"),
    ])
    .unwrap();
    let with = |tex| convert(tex, false, &given).map(|f| f.mathml);
    assert!(
        with("x \\in \\R^n")
            .unwrap()
            .contains("<msup><mi>\u{211d}</mi><mi>n</mi></msup>")
    );
    assert!(
        with("\\norm{x}")
            .unwrap()
            .contains("\u{2016}</mo><mi>x</mi>")
    );
    assert!(
        with("\\pair{a}b")
            .unwrap()
            .contains("<mi>b</mi><mo lspace=\"0\" rspace=\"0.1667em\">,</mo><mi>a</mi>")
    );
    assert_eq!(with("\\norm"), Err("`\\norm` lacks an argument".into()));
    assert!(
        Macros::new([("R", "x")])
            .unwrap_err()
            .starts_with("`R` is no name for a macro")
    );

    inline(&[
        (
            "\\newcommand{\\v}[1]{\\mathbf{#1}} \\v x",
            "<mi>\u{1d431}</mi>",
        ),
        (
            "\\newcommand\\v[2][a]{#1#2} \\v b \\v[c]d",
            "<mrow><mi>a</mi><mi>b</mi><mi>c</mi><mi>d</mi></mrow>",
        ),
        (
            "\\def\\x#1#2{#2#1} \\x ab",
            "<mrow><mi>b</mi><mi>a</mi></mrow>",
        ),
        (
            "\\DeclareMathOperator{\\rank}{rank} \\rank",
            "<mi>rank</mi>",
        ),
    ]);
    errors(&[
        (
            "\\def\\x{\\x\\x}\\x",
            "the macro `\\x` never ends, or makes too much",
        ),
        (
            "\\def\\x{\\y}\\def\\y{\\x}\\x",
            "the macro `\\y` never ends, or makes too much",
        ),
        ("#1", "`#1` outside of a macro"),
        (
            "\\newcommand{x}{y}",
            "`\\newcommand` lacks the name of a macro",
        ),
    ]);
}

/// The macros of OpenCV's documentation, in a project's settings.
#[test]
fn macros_of_a_project() {
    let given = Macros::new([
        (
            "\\fork",
            "\\left\\{\\begin{array}{l l}#1 & \\mbox{#2}\\\\#3 & \\mbox{#4}\\\\\\end{array}\\right.",
        ),
        (
            "\\vecthree",
            "\\begin{bmatrix}#1\\\\#2\\\\#3\\end{bmatrix}",
        ),
    ])
    .unwrap();
    let tex = "\\fork{0}{if \\(x > 1\\)}{\\vecthree{a}{b}{c}}{otherwise}";
    let mathml = convert(tex, true, &given).unwrap().mathml;
    assert!(
        mathml.contains("<mtext>if\u{a0}</mtext><mrow><mi>x</mi><mo>&gt;</mo>"),
        "{mathml}"
    );
    assert_eq!(mathml.matches("<mtr>").count(), 5, "{mathml}");
}

#[test]
fn unknown() {
    errors(&[
        ("\\ce{H2O}", "unknown command `\\ce`"),
        ("a \\& \\@", "unknown command `\\@`"),
        ("\\frac{a}", "`\\frac` lacks an argument"),
        ("\\sqrt", "`\\sqrt` lacks an argument"),
        ("\\R", "unknown command `\\R`"),
        ("a $ b", "`$` inside of a formula"),
        ("\\color{red;x:y}a", "`\\color` has no color `red;x:y`"),
        (
            "\\textcolor{\"><b>}a",
            "`\\textcolor` has no color `\"><b>`",
        ),
    ]);
}

/// Two ways to write the same formula.
fn same(cases: &[(&str, &str)]) {
    for (tex, other) in cases {
        for display in [true, false] {
            let other = content(other, display);
            assert!(other.is_ok(), "{other:?}");
            assert_eq!(content(tex, display), other, "{tex}");
        }
    }
}

/// An environment takes only the options that it has: else a bracket is
/// what the formula begins with.
#[test]
fn brackets_at_the_start_of_an_environment() {
    for name in [
        "align", "aligned", "split", "gather", "gathered", "matrix", "pmatrix", "multline",
    ] {
        for inner in ["[x] = 1", "[A, B] = 1"] {
            let tex = format!("\\begin{{{name}}} {inner} \\end{{{name}}}");
            let mathml = content(&tex, true).unwrap();
            assert!(mathml.contains(">[</mo>"), "{tex}: {mathml}");
        }
    }
    let bmatrix = content("\\begin{bmatrix} [c] & d \\end{bmatrix}", true).unwrap();
    assert!(bmatrix.contains("<mi>c</mi>"), "{bmatrix}");
    same(&[
        (
            "\\begin{aligned}[t] a \\end{aligned}",
            "\\begin{aligned} a \\end{aligned}",
        ),
        (
            "\\begin{matrix*}[c] a \\end{matrix*}",
            "\\begin{matrix} a \\end{matrix}",
        ),
    ]);
    errors(&[
        (
            "\\begin{cases*} 1 & if $x$ \\end{cases*}",
            "unknown environment `cases*`",
        ),
        (
            "\\begin{aligned*} 1 \\end{aligned*}",
            "unknown environment `aligned*`",
        ),
    ]);
}

/// A macro without braces is a whole argument, but not for a script, as in
/// TeX.
#[test]
fn macros_as_arguments() {
    let dx = "\\def\\dx{dx}\\def\\dy{dy}";
    for (tex, other) in [
        ("\\frac\\dy\\dx", "\\frac{dy}{dx}"),
        ("\\sqrt\\dx", "\\sqrt{dx}"),
        ("\\binom\\dx 2", "\\binom{dx}{2}"),
        ("\\hat\\dx", "\\hat{dx}"),
        ("\\mathbf\\dx", "\\mathbf{dx}"),
        ("\\text\\dx", "\\text{dx}"),
        ("\\operatorname\\dx", "\\operatorname{dx}"),
        ("x^\\dx", "x^dx"),
    ] {
        same(&[(&format!("{dx}{tex}"), other)]);
    }
    errors(&[
        (
            "\\newcommand{\\x}[1]{#1 + #2}\\x a",
            "the macro `\\x` has no argument `#2`",
        ),
        (
            "\\def\\x{a #1}\\x b",
            "the macro `\\x` has no argument `#1`",
        ),
        (
            "\\DeclareMathOperator{\\x}{#1 a}",
            "the macro `\\x` has no argument `#1`",
        ),
    ]);
}

/// All that is before `\over` in the group is above the line.
#[test]
fn over_after_a_switch() {
    same(&[
        (
            "{a {\\bf b} \\over {\\bf c}}",
            "\\frac{a \\mathbf b}{\\mathbf c}",
        ),
        ("{a \\bf b \\over c}", "{a {\\bf b} \\over {\\bf c}}"),
        ("{x \\rm d \\over y}", "{x {\\rm d} \\over {\\rm y}}"),
        (
            "{a \\color{red} b \\over c}",
            "{a {\\color{red} b} \\over {\\color{red} c}}",
        ),
        (
            "{x \\scriptstyle y \\over z}",
            "{x {\\scriptstyle y} \\over z}",
        ),
    ]);
    errors(&[
        (
            "a \\over b \\over c",
            "two of `\\over` and the like in one group",
        ),
        (
            "a \\over \\bf b \\choose c",
            "two of `\\over` and the like in one group",
        ),
    ]);
}

#[test]
fn places_of_scripts() {
    for display in [true, false] {
        for (tex, start) in [
            ("\\underbrace{a+b}_{n}", "<munder><munder accentunder"),
            ("\\overbrace{x}\\limits^n", "<mover><mover accent"),
            ("\\mathop{\\overline{x}}\\limits_i", "<munder><mover accent"),
            ("\\hat{x}\\limits_i", "<munder><mover accent"),
        ] {
            let mathml = content(tex, display).unwrap();
            assert!(mathml.starts_with(start), "{tex}: {mathml}");
            assert!(!mathml.contains("movablelimits"), "{mathml}");
        }
    }
    let under = content("\\underset{i}{\\sum}", false).unwrap();
    assert!(
        under.starts_with("<munder><mo movablelimits=\"false\""),
        "{under}"
    );
    let boxed = content("\\boxed{\\sum_i x}", false).unwrap();
    assert!(
        boxed.contains(" displaystyle=\"true\"") && boxed.contains("<munder>"),
        "{boxed}"
    );
}

#[test]
fn numbers_and_stacks() {
    let formula = convert(
        "\\tag{1} \\sum_{\\substack{i \\\\ j}} x",
        true,
        &Macros::default(),
    );
    let formula = formula.unwrap();
    assert_eq!(formula.tag.as_deref(), Some("(1)"));
    assert!(!formula.mathml.contains("(1)"), "{}", formula.mathml);
    content("\\xrightarrow[\\substack{[0,1] \\\\ b}]{x}", true).unwrap();
}

/// What was left out without a word.
#[test]
fn details() {
    inline(&[
        ("\\smash[b]{x}", "<mpadded depth=\"0\"><mi>x</mi></mpadded>"),
        (
            "\\hskip 1em plus 1em minus 2pt x",
            "<mrow><mspace width=\"1em\"/><mi>x</mi></mrow>",
        ),
        (
            "a \u{2212} b",
            "<mrow><mi>a</mi><mo>\u{2212}</mo><mi>b</mi></mrow>",
        ),
    ]);
    same(&[
        ("a\u{b7}b", "a \\cdot b"),
        ("\\color{Red} x", "\\color{red} x"),
    ]);
    let rule = content("\\rule[1em]{2em}{1em}", false).unwrap();
    assert!(rule.contains("voffset=\"1em\""), "{rule}");
    // A sign in a cell of its own, and not a difference.
    let cell = content("\\begin{matrix}1 & \\color{red}-1\\end{matrix}", true).unwrap();
    assert!(
        cell.contains("lspace=\"0\" rspace=\"0\">\u{2212}"),
        "{cell}"
    );
    // A line above a row goes on over the cells that it does not have.
    let array = "\\begin{array}{cc} \\hline a \\\\ b & c \\end{array}";
    let array = content(array, true).unwrap();
    assert_eq!(array.matches("<mtd").count(), 4, "{array}");
    assert_eq!(array.matches("border-top").count(), 2, "{array}");
    errors(&[
        ("\\color{notacolor} x", "`\\color` has no color `notacolor`"),
        (
            "a_\\bf x",
            "`\\bf` as an argument: put it in braces, with what it is for",
        ),
    ]);
}

#[test]
fn blank_lines() {
    let rows = |tex| content(tex, true).unwrap().matches("<mtr>").count();
    assert_eq!(rows("a % c\n\nb"), 2);
    assert_eq!(rows("a \\\\[1em]\n\nb"), 2);
    assert_eq!(rows("a \\\\*\n\nb"), 2);
    assert_eq!(rows("\\newcommand{\\x}{y}\n\n\\x"), 0);
    assert_eq!(rows("a \\\\\n\n"), 0);
    assert!(
        content("\\left( a\n\nb \\right)", true)
            .unwrap_err()
            .contains("a blank line")
    );
}

/// Formulas of every kind, one in a line, and how they look: in the
/// snapshot, a change to any of them shows.
#[test]
fn formulas() {
    let mut out = String::new();
    for tex in include_str!("formulas.txt").lines() {
        let mathml = content(tex, true).unwrap_or_else(|e| format!("error: {e}"));
        out.push_str(&format!("{tex}\n{mathml}\n\n"));
    }
    insta::assert_snapshot!(out);
}

/// Long input takes time and space that grow with it, and no faster.
#[test]
fn long_input() {
    let start = std::time::Instant::now();
    let length = |tex: &str| content(tex, true).unwrap().len();
    length(&"\\,".repeat(50_000));
    length(&format!("{}]", "\\\\[".repeat(33_000)));
    let tags = format!("{}a{}", "&".repeat(5_000), "\\\\\\tag1".repeat(600));
    assert!(length(&tags) < 2_000_000);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

/// However deep, there is an answer, and not an overflow.
#[test]
fn deep() {
    for (open, close) in [
        ("{", "}"),
        ("\\sqrt ", ""),
        ("\\sqrt{", "}"),
        ("x^{", "}"),
        ("\\left(", "\\right)"),
        ("\\text{", "}"),
        ("\\text{$", "$}"),
        ("\\begin{matrix}", "\\end{matrix}"),
        ("\\frac{a}{", "}"),
        ("\\not", ""),
        ("\\hat ", ""),
        ("\\displaystyle{", "}"),
        ("\\color{red}", ""),
        ("\\textstyle\\displaystyle ", ""),
        ("\\bf ", ""),
        ("{a \\over ", "}"),
        ("\\sqrt[", "]x"),
        ("\\substack{", "}"),
    ] {
        let tex = |n| format!("{}x{}", open.repeat(n), close.repeat(n));
        let error = content(&tex(5000), true).unwrap_err();
        assert!(error.contains("nests more than"), "{open}: {error}");
        if !matches!(open, "\\not") {
            content(&tex(5), true).unwrap_or_else(|e| panic!("{open}: {e}"));
        }
    }
}

/// Whether every element is closed, in the right order.
fn well_formed(xml: &str) -> bool {
    let mut open = Vec::new();
    let mut rest = xml;
    while let Some(at) = rest.find(['<', '>', '&']) {
        rest = &rest[at..];
        if rest.starts_with('&') {
            let end = rest.find(';').unwrap_or(0);
            if !matches!(&rest[1..end.max(1)], "lt" | "gt" | "amp" | "quot" | "#39") {
                return false;
            }
            rest = &rest[end..];
            continue;
        }
        let Some(end) = rest.find('>').filter(|_| rest.starts_with('<')) else {
            return false;
        };
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            if open.pop() != Some(name) {
                return false;
            }
        } else if !tag.ends_with('/') {
            if tag.matches('"').count() % 2 == 1 {
                return false;
            }
            open.push(tag.split(' ').next().unwrap());
        }
    }
    open.is_empty()
}

const PARTS: &[&str] = &[
    "a",
    "12",
    ".",
    " ",
    "\n\n",
    "{",
    "}",
    "{",
    "}",
    "^",
    "_",
    "'",
    "&",
    "\\\\",
    "[",
    "]",
    "$",
    "#",
    "#1",
    "<",
    "\"",
    "-",
    "+",
    "=",
    ",",
    "|",
    "~",
    "%\n",
    "\\",
    "\u{e9}",
    "\u{2264}",
    "\u{1f600}",
    "\\frac",
    "\\sqrt",
    "\\left(",
    "\\right)",
    "\\middle|",
    "\\begin{matrix}",
    "\\end{matrix}",
    "\\begin{array}{l|c}",
    "\\end{array}",
    "\\begin{cases}",
    "\\end{cases}",
    "\\hline",
    "\\text{",
    "\\textbf{",
    "\\mathbf",
    "\\bf",
    "\\displaystyle",
    "\\color{red}",
    "\\sum",
    "\\limits",
    "\\log",
    "\\not",
    "\\in",
    "\\over",
    "\\hat",
    "\\underbrace",
    "\\big",
    "\\tag{1}",
    "\\def\\x#1{#1#1}",
    "\\x",
    "\\newcommand\\y[1][b]{\\x{#1}}",
    "\\y",
    "\\operatorname{",
    "\\xrightarrow",
    "\\hspace{1em}",
    "\\kern",
    "\\substack{",
    "\\pmod",
    "\\cancel",
    "\\label{a}",
    "\\genfrac",
    "\\hdotsfor{2}",
    "\\begin{aligned}",
    "\\end{aligned}",
    "\\overbrace",
    "\\mathop",
    "\\overset",
    "\\smash",
    "\\choose",
    "\\boxed{",
    "\\rule",
    "\\smash[b]",
    "\\'",
];

/// Any input has an answer: MathML that is well-formed, or a message.
#[test]
fn random_input() {
    let rounds: u64 = std::env::var("MATH_ROUNDS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(5_000);
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below as u64) as usize
    };
    let mut converted = 0;
    for _ in 0..rounds {
        let length = 1 + next(12);
        let tex: String = (0..length).map(|_| PARTS[next(PARTS.len())]).collect();
        match convert(&tex, next(2) == 0, &Macros::default()) {
            Ok(formula) => {
                converted += 1;
                assert!(well_formed(&formula.mathml), "{tex}\n{}", formula.mathml);
            }
            Err(error) => assert!(!error.is_empty(), "{tex}"),
        }
    }
    assert!(converted > rounds / 50, "{converted}");
}

/// Converts the formulas of a file, by hand: a JSON list of objects with
/// `tex`, `display` and `set`. Writes their MathML to `<file>.out.json`.
#[test]
#[ignore = "needs a file with formulas, in MATH_FORMULAS"]
fn formulas_of_a_file() {
    let file = std::env::var("MATH_FORMULAS").unwrap();
    let mut list: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    for entry in list.as_array_mut().unwrap() {
        let tex = entry["tex"].as_str().unwrap().to_owned();
        let display = entry["display"].as_bool().unwrap();
        match convert(&tex, display, &Macros::default()) {
            Ok(formula) => {
                assert!(well_formed(&formula.mathml), "{tex}");
                entry["mathml"] = formula.mathml.into();
            }
            Err(error) => entry["error"] = error.into(),
        }
    }
    std::fs::write(format!("{file}.out.json"), list.to_string()).unwrap();
}
