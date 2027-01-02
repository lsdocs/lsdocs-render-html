//! The commands that stand for one character or for the name of a function,
//! and the alphabets.

use std::collections::HashMap;
use std::sync::LazyLock;

use super::write::Class;

/// Names and code points, by what they are in a formula.
const TABLE: &[(Kind, &str)] = &[
    (
        Kind::Letter,
        "alpha 3B1 beta 3B2 gamma 3B3 delta 3B4 epsilon 3F5 varepsilon 3B5 zeta 3B6 eta 3B7 \
         theta 3B8 vartheta 3D1 iota 3B9 kappa 3BA varkappa 3F0 lambda 3BB mu 3BC nu 3BD xi 3BE \
         omicron 3BF pi 3C0 varpi 3D6 rho 3C1 varrho 3F1 sigma 3C3 varsigma 3C2 tau 3C4 \
         upsilon 3C5 phi 3D5 varphi 3C6 chi 3C7 psi 3C8 omega 3C9 digamma 3DD partial 2202 \
         imath 131 jmath 237 Gamma 393 Delta 394 Theta 398 Lambda 39B Xi 39E Pi 3A0 Sigma 3A3 \
         Upsilon 3A5 Phi 3A6 Psi 3A8 Omega 3A9 nabla 2207",
    ),
    (
        Kind::Ord,
        "varGamma 1D6E4 varDelta 1D6E5 varTheta 1D6E9 varLambda 1D6EC varXi 1D6EF varPi 1D6F1 \
         varSigma 1D6F4 varUpsilon 1D6F6 varPhi 1D6F7 varPsi 1D6F9 varOmega 1D6FA infty 221E \
         hbar 210F hslash 210F ell 2113 Re 211C Im 2111 wp 2118 aleph 2135 beth 2136 gimel 2137 \
         daleth 2138 emptyset 2205 varnothing 2205 angle 2220 measuredangle 2221 \
         sphericalangle 2222 triangle 25B3 top 22A4 bot 22A5 surd 221A flat 266D natural 266E \
         sharp 266F clubsuit 2663 diamondsuit 2662 heartsuit 2661 spadesuit 2660 prime 2032 \
         backprime 2035 complement 2201 eth F0 Finv 2132 Game 2141 mho 2127 Bbbk 1D55C \
         bigstar 2605 blacksquare 25A0 square 25A1 Box 25A1 Diamond 25C7 lozenge 25CA \
         blacklozenge 29EB triangledown 25BD blacktriangle 25B4 blacktriangledown 25BE \
         checkmark 2713 maltese 2720 degree B0 S A7 P B6 pounds A3 yen A5 copyright A9 \
         circledR AE circledS 24C8 diagup 2571 diagdown 2572 vdots 22EE % 25 $ 24 # 23 _ 5F",
    ),
    (
        // Written as `mo`: `\not` may come before them.
        Kind::Sign(Class::Ord),
        "exists 2203 nexists 2204 forall 2200 neg AC lnot AC vert 7C | 2016 Vert 2016 \
         backslash 5C & 26",
    ),
    (
        Kind::Sign(Class::Inner),
        "dots 2026 ldots 2026 dotsc 2026 dotso 2026 cdots 22EF dotsb 22EF dotsm 22EF dotsi 22EF \
         ddots 22F1 iddots 22F0",
    ),
    (
        Kind::Sign(Class::Bin),
        "pm B1 mp 2213 times D7 div F7 cdot 22C5 centerdot 22C5 ast 2217 star 22C6 circ 2218 \
         bullet 2022 cap 2229 cup 222A uplus 228E sqcap 2293 sqcup 2294 vee 2228 lor 2228 \
         wedge 2227 land 2227 setminus 2216 smallsetminus 2216 wr 2240 amalg 2A3F diamond 22C4 \
         bigtriangleup 25B3 bigtriangledown 25BD triangleleft 25C1 triangleright 25B7 lhd 22B2 \
         rhd 22B3 unlhd 22B4 unrhd 22B5 oplus 2295 ominus 2296 otimes 2297 oslash 2298 \
         odot 2299 bigcirc 25EF dagger 2020 dag 2020 ddagger 2021 ddag 2021 dotplus 2214 \
         ltimes 22C9 rtimes 22CA leftthreetimes 22CB rightthreetimes 22CC Cap 22D2 \
         doublecap 22D2 Cup 22D3 doublecup 22D3 curlywedge 22CF curlyvee 22CE barwedge 22BC \
         veebar 22BB doublebarwedge 2A5E boxplus 229E boxminus 229F boxtimes 22A0 boxdot 22A1 \
         circledast 229B circledcirc 229A circleddash 229D divideontimes 22C7 intercal 22BA",
    ),
    (
        Kind::Sign(Class::Rel),
        "leq 2264 le 2264 geq 2265 ge 2265 neq 2260 ne 2260 equiv 2261 sim 223C simeq 2243 \
         approx 2248 cong 2245 propto 221D varpropto 221D prec 227A succ 227B preceq 2AAF \
         succeq 2AB0 preccurlyeq 227C succcurlyeq 227D ll 226A gg 226B lll 22D8 ggg 22D9 \
         lt 3C gt 3E subset 2282 supset 2283 nsubset 2284 nsupset 2285 subseteq 2286 \
         supseteq 2287 nsubseteq 2288 nsupseteq 2289 subsetneq 228A supsetneq 228B \
         varsubsetneq 228A varsupsetneq 228B sqsubset 228F sqsupset 2290 sqsubseteq 2291 \
         sqsupseteq 2292 Subset 22D0 Supset 22D1 subseteqq 2AC5 supseteqq 2AC6 subsetneqq 2ACB \
         supsetneqq 2ACC in 2208 notin 2209 ni 220B owns 220B mid 2223 nmid 2224 shortmid 2223 \
         parallel 2225 nparallel 2226 shortparallel 2225 perp 27C2 vdash 22A2 dashv 22A3 \
         models 22A7 vDash 22A8 Vdash 22A9 Vvdash 22AA nvdash 22AC nvDash 22AD nVdash 22AE \
         nVDash 22AF smile 2323 smallsmile 2323 frown 2322 smallfrown 2322 asymp 224D \
         doteq 2250 doteqdot 2251 Doteq 2251 bowtie 22C8 Join 22C8 leqslant 2A7D geqslant 2A7E \
         leqq 2266 geqq 2267 lneq 2A87 gneq 2A88 lneqq 2268 gneqq 2269 nless 226E ngtr 226F \
         nleq 2270 ngeq 2271 nleqslant 2270 ngeqslant 2271 lesssim 2272 gtrsim 2273 \
         lessapprox 2A85 gtrapprox 2A86 lnsim 22E6 gnsim 22E7 lnapprox 2A89 gnapprox 2A8A \
         lessgtr 2276 gtrless 2277 lesseqgtr 22DA gtreqless 22DB lesseqqgtr 2A8B \
         gtreqqless 2A8C lessdot 22D6 gtrdot 22D7 eqslantless 2A95 eqslantgtr 2A96 \
         approxeq 224A thickapprox 2248 thicksim 223C backsim 223D backsimeq 22CD bumpeq 224F \
         Bumpeq 224E circeq 2257 eqcirc 2256 eqsim 2242 triangleq 225C risingdotseq 2253 \
         fallingdotseq 2252 coloneqq 2254 coloneq 2254 eqqcolon 2255 precsim 227E succsim 227F \
         precapprox 2AB7 succapprox 2AB8 curlyeqprec 22DE curlyeqsucc 22DF precneqq 2AB5 \
         succneqq 2AB6 precnsim 22E8 succnsim 22E9 precnapprox 2AB9 succnapprox 2ABA nprec 2280 \
         nsucc 2281 npreceq 22E0 nsucceq 22E1 nsim 2241 ncong 2247 trianglelefteq 22B4 \
         trianglerighteq 22B5 vartriangleleft 22B2 vartriangleright 22B3 ntriangleleft 22EA \
         ntriangleright 22EB ntrianglelefteq 22EC ntrianglerighteq 22ED blacktriangleleft 25C0 \
         blacktriangleright 25B6 vartriangle 25B5 between 226C pitchfork 22D4 therefore 2234 \
         because 2235 backepsilon 3F6 \
         leftarrow 2190 gets 2190 rightarrow 2192 to 2192 uparrow 2191 downarrow 2193 \
         leftrightarrow 2194 updownarrow 2195 Leftarrow 21D0 Rightarrow 21D2 Uparrow 21D1 \
         Downarrow 21D3 Leftrightarrow 21D4 Updownarrow 21D5 longleftarrow 27F5 \
         longrightarrow 27F6 longleftrightarrow 27F7 Longleftarrow 27F8 Longrightarrow 27F9 \
         Longleftrightarrow 27FA implies 27F9 impliedby 27F8 iff 27FA mapsto 21A6 \
         longmapsto 27FC hookleftarrow 21A9 hookrightarrow 21AA nearrow 2197 searrow 2198 \
         swarrow 2199 nwarrow 2196 leadsto 21DD rightsquigarrow 21DD leftrightsquigarrow 21AD \
         leftharpoonup 21BC leftharpoondown 21BD rightharpoonup 21C0 rightharpoondown 21C1 \
         rightleftharpoons 21CC leftrightharpoons 21CB upharpoonleft 21BF upharpoonright 21BE \
         restriction 21BE downharpoonleft 21C3 downharpoonright 21C2 nleftarrow 219A \
         nrightarrow 219B nleftrightarrow 21AE nLeftarrow 21CD nRightarrow 21CF \
         nLeftrightarrow 21CE leftleftarrows 21C7 rightrightarrows 21C9 upuparrows 21C8 \
         downdownarrows 21CA leftrightarrows 21C6 rightleftarrows 21C4 twoheadleftarrow 219E \
         twoheadrightarrow 21A0 leftarrowtail 21A2 rightarrowtail 21A3 looparrowleft 21AB \
         looparrowright 21AC curvearrowleft 21B6 curvearrowright 21B7 circlearrowleft 21BA \
         circlearrowright 21BB Lsh 21B0 Rsh 21B1 Lleftarrow 21DA Rrightarrow 21DB \
         dashleftarrow 21E0 dashrightarrow 21E2 multimap 22B8",
    ),
    (
        Kind::Sign(Class::Open),
        "{ 7B lbrace 7B lbrack 5B lparen 28 langle 27E8 lfloor 230A lceil 2308 lvert 7C \
         lVert 2016 ulcorner 231C llcorner 231E lgroup 27EE lmoustache 23B0 llbracket 27E6",
    ),
    (
        Kind::Sign(Class::Close),
        "} 7D rbrace 7D rbrack 5D rparen 29 rangle 27E9 rfloor 230B rceil 2309 rvert 7C \
         rVert 2016 urcorner 231D lrcorner 231F rgroup 27EF rmoustache 23B1 rrbracket 27E7",
    ),
    (Kind::Sign(Class::Punct), "colon 3A ldotp 2E cdotp 22C5"),
    (
        Kind::Big { limits: true },
        "sum 2211 prod 220F coprod 2210 bigcap 22C2 bigcup 22C3 bigvee 22C1 bigwedge 22C0 \
         bigodot 2A00 bigoplus 2A01 bigotimes 2A02 biguplus 2A04 bigsqcup 2A06",
    ),
    (
        Kind::Big { limits: false },
        "int 222B iint 222C iiint 222D iiiint 2A0C oint 222E oiint 222F oiiint 2230 smallint 222B",
    ),
];

/// Names of functions: those whose scripts stay at the side, and those
/// whose scripts go below and above in a displayed formula.
const SIDE: &str = "arccos arcsin arctan arg cos cosh cot coth csc deg dim exp hom ker lg ln log \
                    sec sin sinh tan tanh";
const BELOW: &str = "det gcd inf lim max min Pr sup";

/// What a command of [`find`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A letter, which an alphabet changes.
    Letter,
    /// An ordinary character.
    Ord,
    /// An operator, a relation, a bracket and so on.
    Sign(Class),
    /// A large operator, and whether scripts go below and above it.
    Big { limits: bool },
}

static BY_NAME: LazyLock<HashMap<&str, (Kind, char)>> = LazyLock::new(|| {
    let mut names = HashMap::new();
    for (kind, list) in TABLE {
        let mut words = list.split_ascii_whitespace();
        while let (Some(name), Some(code)) = (words.next(), words.next()) {
            if let Some(c) = u32::from_str_radix(code, 16).ok().and_then(char::from_u32) {
                names.insert(name, (*kind, c));
            }
        }
    }
    names
});

static BY_CHAR: LazyLock<HashMap<char, Kind>> = LazyLock::new(|| {
    // In the order of the table, for characters with several names.
    let mut chars = HashMap::new();
    for (_, list) in TABLE {
        for name in list.split_ascii_whitespace().step_by(2) {
            if let Some((kind, c)) = find(name) {
                chars.entry(c).or_insert(kind);
            }
        }
    }
    chars
});

/// The character of the command `name`.
pub fn find(name: &str) -> Option<(Kind, char)> {
    BY_NAME.get(name).copied()
}

/// What a character that is no ASCII is.
pub fn of_char(c: char) -> Option<Kind> {
    BY_CHAR.get(&c).copied()
}

/// The name of a function as it is shown, and whether its scripts go below
/// and above it.
pub fn function(name: &str) -> Option<(&str, bool)> {
    let has = |list: &str| list.split_ascii_whitespace().any(|n| n == name);
    match name {
        "liminf" => Some(("lim inf", true)),
        "limsup" => Some(("lim sup", true)),
        "injlim" => Some(("inj lim", true)),
        "projlim" => Some(("proj lim", true)),
        _ if has(SIDE) => Some((name, false)),
        _ if has(BELOW) => Some((name, true)),
        _ => None,
    }
}

/// A relation that is struck out, where there is a character for it.
pub fn negated(c: char) -> Option<char> {
    Some(match c {
        '=' => '\u{2260}',
        '<' => '\u{226e}',
        '>' => '\u{226f}',
        '\u{2203}' => '\u{2204}',
        '\u{2208}' => '\u{2209}',
        '\u{220b}' => '\u{220c}',
        '\u{2223}' => '\u{2224}',
        '\u{2225}' => '\u{2226}',
        '\u{223c}' => '\u{2241}',
        '\u{2245}' => '\u{2247}',
        '\u{2248}' => '\u{2249}',
        '\u{2261}' => '\u{2262}',
        '\u{2264}' => '\u{2270}',
        '\u{2265}' => '\u{2271}',
        '\u{2282}' => '\u{2284}',
        '\u{2283}' => '\u{2285}',
        '\u{2286}' => '\u{2288}',
        '\u{2287}' => '\u{2289}',
        '\u{2190}' => '\u{219a}',
        '\u{2192}' => '\u{219b}',
        _ => return None,
    })
}

/// An alphabet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Font {
    /// Letters are italic, one by one.
    Default,
    /// Upright, as words.
    Normal,
    Italic,
    Bold,
    BoldItalic,
    Script,
    Fraktur,
    Double,
    Sans,
    Mono,
}

impl Font {
    /// The character for `c` in this alphabet, or `c` if it has none.
    pub fn map(self, c: char) -> char {
        // The first capital, small letter and digit; Greek capital and small
        // letter. 0 where there are none.
        let (upper, lower, digit, greek_upper, greek) = match self {
            Self::Default | Self::Normal => return c,
            Self::Italic => (0x1d434, 0x1d44e, 0, 0x1d6e2, 0x1d6fc),
            Self::Bold => (0x1d400, 0x1d41a, 0x1d7ce, 0x1d6a8, 0x1d6c2),
            Self::BoldItalic => (0x1d468, 0x1d482, 0x1d7ce, 0x1d71c, 0x1d736),
            Self::Script => (0x1d49c, 0x1d4b6, 0, 0, 0),
            Self::Fraktur => (0x1d504, 0x1d51e, 0, 0, 0),
            Self::Double => (0x1d538, 0x1d552, 0x1d7d8, 0, 0),
            Self::Sans => (0x1d5a0, 0x1d5ba, 0x1d7e2, 0, 0),
            Self::Mono => (0x1d670, 0x1d68a, 0x1d7f6, 0, 0),
        };
        // Letters that Unicode had before these alphabets.
        let early = match (self, c) {
            (Self::Italic, 'h') => 0x210e,
            (Self::Script, 'B') => 0x212c,
            (Self::Script, 'E') => 0x2130,
            (Self::Script, 'F') => 0x2131,
            (Self::Script, 'H') => 0x210b,
            (Self::Script, 'I') => 0x2110,
            (Self::Script, 'L') => 0x2112,
            (Self::Script, 'M') => 0x2133,
            (Self::Script, 'R') => 0x211b,
            (Self::Script, 'e') => 0x212f,
            (Self::Script, 'g') => 0x210a,
            (Self::Script, 'o') => 0x2134,
            (Self::Fraktur, 'C') => 0x212d,
            (Self::Fraktur, 'H') => 0x210c,
            (Self::Fraktur, 'I') => 0x2111,
            (Self::Fraktur, 'R') => 0x211c,
            (Self::Fraktur, 'Z') => 0x2128,
            (Self::Double, 'C') => 0x2102,
            (Self::Double, 'H') => 0x210d,
            (Self::Double, 'N') => 0x2115,
            (Self::Double, 'P') => 0x2119,
            (Self::Double, 'Q') => 0x211a,
            (Self::Double, 'R') => 0x211d,
            (Self::Double, 'Z') => 0x2124,
            _ => 0,
        };
        let code = c as u32;
        let from = |start: u32, first: char| {
            if start == 0 {
                0
            } else {
                start + code - first as u32
            }
        };
        let mapped = match c {
            _ if early != 0 => early,
            'A'..='Z' => from(upper, 'A'),
            'a'..='z' => from(lower, 'a'),
            '0'..='9' => from(digit, '0'),
            // U+03A2 is no letter.
            '\u{391}'..='\u{3a9}' if c != '\u{3a2}' => from(greek_upper, '\u{391}'),
            '\u{3b1}'..='\u{3c9}' => from(greek, '\u{3b1}'),
            // The forms after the small letters, in Unicode's order there.
            _ if greek != 0 => match "\u{2202}\u{3f5}\u{3d1}\u{3f0}\u{3d5}\u{3f1}\u{3d6}"
                .chars()
                .position(|form| form == c)
            {
                Some(at) => greek + 25 + at as u32,
                None if c == '\u{2207}' => greek_upper + 25,
                None => 0,
            },
            _ => 0,
        };
        match mapped {
            0 => c,
            code => char::from_u32(code).unwrap_or(c),
        }
    }
}

/// The names that CSS has for colors.
pub const COLORS: &[&str] = &[
    "aliceblue",
    "antiquewhite",
    "aqua",
    "aquamarine",
    "azure",
    "beige",
    "bisque",
    "black",
    "blanchedalmond",
    "blue",
    "blueviolet",
    "brown",
    "burlywood",
    "cadetblue",
    "chartreuse",
    "chocolate",
    "coral",
    "cornflowerblue",
    "cornsilk",
    "crimson",
    "cyan",
    "darkblue",
    "darkcyan",
    "darkgoldenrod",
    "darkgray",
    "darkgreen",
    "darkgrey",
    "darkkhaki",
    "darkmagenta",
    "darkolivegreen",
    "darkorange",
    "darkorchid",
    "darkred",
    "darksalmon",
    "darkseagreen",
    "darkslateblue",
    "darkslategray",
    "darkslategrey",
    "darkturquoise",
    "darkviolet",
    "deeppink",
    "deepskyblue",
    "dimgray",
    "dimgrey",
    "dodgerblue",
    "firebrick",
    "floralwhite",
    "forestgreen",
    "fuchsia",
    "gainsboro",
    "ghostwhite",
    "gold",
    "goldenrod",
    "gray",
    "green",
    "greenyellow",
    "grey",
    "honeydew",
    "hotpink",
    "indianred",
    "indigo",
    "ivory",
    "khaki",
    "lavender",
    "lavenderblush",
    "lawngreen",
    "lemonchiffon",
    "lightblue",
    "lightcoral",
    "lightcyan",
    "lightgoldenrodyellow",
    "lightgray",
    "lightgreen",
    "lightgrey",
    "lightpink",
    "lightsalmon",
    "lightseagreen",
    "lightskyblue",
    "lightslategray",
    "lightslategrey",
    "lightsteelblue",
    "lightyellow",
    "lime",
    "limegreen",
    "linen",
    "magenta",
    "maroon",
    "mediumaquamarine",
    "mediumblue",
    "mediumorchid",
    "mediumpurple",
    "mediumseagreen",
    "mediumslateblue",
    "mediumspringgreen",
    "mediumturquoise",
    "mediumvioletred",
    "midnightblue",
    "mintcream",
    "mistyrose",
    "moccasin",
    "navajowhite",
    "navy",
    "oldlace",
    "olive",
    "olivedrab",
    "orange",
    "orangered",
    "orchid",
    "palegoldenrod",
    "palegreen",
    "paleturquoise",
    "palevioletred",
    "papayawhip",
    "peachpuff",
    "peru",
    "pink",
    "plum",
    "powderblue",
    "purple",
    "rebeccapurple",
    "red",
    "rosybrown",
    "royalblue",
    "saddlebrown",
    "salmon",
    "sandybrown",
    "seagreen",
    "seashell",
    "sienna",
    "silver",
    "skyblue",
    "slateblue",
    "slategray",
    "slategrey",
    "snow",
    "springgreen",
    "steelblue",
    "tan",
    "teal",
    "thistle",
    "tomato",
    "turquoise",
    "violet",
    "wheat",
    "white",
    "whitesmoke",
    "yellow",
    "yellowgreen",
];
