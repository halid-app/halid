//! File name templates (FR-EXP-04): text with tokens in braces, each
//! replaced by a frame's own value when it's exported.
//!
//! Every token is declared once ([`Token`]): its name, its kind (only a
//! number takes a width, `{frame:02}`), and what it reads from a frame's
//! [`Naming`]. The parser, its errors, the catalog's token list and the
//! UI's token labels all follow that one declaration.
//!
//! **The name rule** (the user's decision, SPEC §14.1): every name is
//! lowercase, with underscores. In each folder and file name, any character
//! outside `a–z`, `0–9` and `_` becomes `_`, runs of `_` become one, and
//! none are left at either end. A token's value is made safe before it
//! joins the name, so a `/` in a roll's name never makes a folder: only a
//! `/` typed in the template does.

use std::collections::BTreeSet;

use halid_core::model::Date;
use serde::{Deserialize, Serialize};

#[cfg(feature = "ts")]
use ts_rs::TS;

/// A token of the template (FR-EXP-04), named as the template writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum Token {
    /// The RAW file's name, without its extension.
    Original,
    /// The roll's name.
    Roll,
    /// The film stock's name.
    Stock,
    /// The scan's number in its roll.
    Scan,
    /// The variant's name.
    Variant,
    /// The frame's number on the roll (file order, as the edge print).
    Frame,
    /// The frame's place in this export, from 1.
    N,
    /// The roll's first shot date.
    ShotDate,
    ScanDate,
}

/// What a token's value is: text, or a number, which takes a width.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum TokenKind {
    Text,
    Number,
}

/// A token as the catalog carries it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct TokenSpec {
    pub token: Token,
    /// As the template writes it, without braces: `shotDate`.
    pub name: String,
    pub kind: TokenKind,
}

/// What a frame's name is made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Naming {
    pub roll: String,
    pub stock: Option<String>,
    /// The scan's number in its roll, from 1.
    pub scan: u32,
    pub variant: String,
    /// The frame's number on the roll, from 1.
    pub frame: u32,
    /// Its place in the export, from 1.
    pub n: u32,
    pub shot_date: Option<Date>,
    pub scan_date: Option<Date>,
    /// The RAW file's name, with its extension (`DSC_0751.NEF`).
    pub file: String,
}

/// A token's value for a frame.
enum Value {
    Text(String),
    Number(u32),
}

impl Token {
    pub const ALL: [Token; 9] = [
        Token::Original,
        Token::Roll,
        Token::Stock,
        Token::Scan,
        Token::Variant,
        Token::Frame,
        Token::N,
        Token::ShotDate,
        Token::ScanDate,
    ];

    /// Its name in a template: its name in the contract.
    pub fn name(self) -> String {
        crate::contract::contract_name(self)
    }

    pub fn kind(self) -> TokenKind {
        match self {
            Token::Scan | Token::Frame | Token::N => TokenKind::Number,
            Token::Original
            | Token::Roll
            | Token::Stock
            | Token::Variant
            | Token::ShotDate
            | Token::ScanDate => TokenKind::Text,
        }
    }

    pub fn spec(self) -> TokenSpec {
        TokenSpec {
            token: self,
            name: self.name(),
            kind: self.kind(),
        }
    }

    fn read(self, n: &Naming) -> Value {
        let date = |d: Option<Date>| Value::Text(d.map(|d| d.to_string()).unwrap_or_default());
        match self {
            Token::Original => Value::Text(
                std::path::Path::new(&n.file)
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| n.file.clone()),
            ),
            Token::Roll => Value::Text(n.roll.clone()),
            Token::Stock => Value::Text(n.stock.clone().unwrap_or_default()),
            Token::Scan => Value::Number(n.scan),
            Token::Variant => Value::Text(n.variant.clone()),
            Token::Frame => Value::Number(n.frame),
            Token::N => Value::Number(n.n),
            Token::ShotDate => date(n.shot_date),
            Token::ScanDate => date(n.scan_date),
        }
    }

    /// Its value for a frame, as it goes into a name.
    pub fn value(self, n: &Naming) -> String {
        Part::Token {
            token: self,
            width: None,
        }
        .value(n)
    }

    fn named(name: &str) -> Option<Token> {
        Token::ALL.into_iter().find(|t| t.name() == name)
    }
}

/// What's wrong with a template, and where: characters `start..end`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct TemplateError {
    pub problem: TemplateProblem,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TemplateProblem {
    /// No token has this name; the nearest one, if any is near.
    UnknownToken {
        name: String,
        suggestion: Option<Token>,
    },
    /// A `{` that's never closed.
    Unclosed,
    /// A `}` with no `{`.
    StrayClose,
    /// A width on a token that isn't a number: `{roll:02}`.
    WidthOnText { token: Token },
    /// A width that isn't 1 to 9 digits' worth: `{frame:x}`.
    BadWidth { token: Token },
    /// The name comes out empty.
    Empty,
}

/// How the CLI and logs say it. The UI has its own words for it.
impl std::fmt::Display for TemplateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.problem {
            TemplateProblem::UnknownToken {
                name,
                suggestion: Some(t),
            } => write!(
                f,
                "unknown token {{{name}}}: did you mean {{{}}}?",
                t.name()
            )?,
            TemplateProblem::UnknownToken {
                name,
                suggestion: None,
            } => write!(f, "unknown token {{{name}}}")?,
            TemplateProblem::Unclosed => write!(f, "a {{ is never closed")?,
            TemplateProblem::StrayClose => write!(f, "a }} has no {{")?,
            TemplateProblem::WidthOnText { token } => {
                write!(f, "{{{}}} is text and takes no width", token.name())?
            }
            TemplateProblem::BadWidth { token } => write!(
                f,
                "{{{}}} takes a width from 1 to 9, as {{{}:02}}",
                token.name(),
                token.name()
            )?,
            TemplateProblem::Empty => return write!(f, "the name comes out empty"),
        }
        write!(f, " (characters {}–{})", self.start + 1, self.end)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    Token { token: Token, width: Option<u8> },
}

impl Part {
    fn value(&self, n: &Naming) -> String {
        match self {
            Part::Text(t) => t.clone(),
            Part::Token { token, width } => match token.read(n) {
                Value::Text(t) => safe(&t),
                Value::Number(v) => format!("{v:0w$}", w = width.unwrap_or(0) as usize),
            },
        }
    }
}

/// A parsed template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    parts: Vec<Part>,
}

/// The longest a folder or file name gets, before its extension.
const MAX_SEGMENT: usize = 200;

/// Windows' reserved device names, which no file may have.
const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// The name rule for one folder or file name: lowercase; anything outside
/// `a–z`, `0–9` and `_` becomes `_`; runs of `_` become one; none at
/// either end.
pub fn safe(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = if c.is_ascii_lowercase() || c.is_ascii_digit() {
            c
        } else {
            '_'
        };
        if !(c == '_' && (out.is_empty() || out.ends_with('_'))) {
            out.push(c);
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    out
}

/// The edit distance between two names, for "did you mean".
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let next = (prev + usize::from(ca.to_lowercase().ne(cb.to_lowercase())))
                .min(row[j] + 1)
                .min(row[j + 1] + 1);
            prev = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

fn error(problem: TemplateProblem, start: usize, end: usize) -> TemplateError {
    TemplateError {
        problem,
        start: start as u32,
        end: end as u32,
    }
}

impl Template {
    pub fn parse(text: &str) -> Result<Self, TemplateError> {
        let chars: Vec<char> = text.chars().collect();
        let mut parts = Vec::new();
        let mut literal = String::new();
        let mut i = 0;
        while i < chars.len() {
            match chars[i] {
                '{' => {
                    let Some(close) = chars[i + 1..]
                        .iter()
                        .position(|&c| c == '}')
                        .map(|k| i + 1 + k)
                    else {
                        return Err(error(TemplateProblem::Unclosed, i, chars.len()));
                    };
                    let inner: String = chars[i + 1..close].iter().collect();
                    if let Some(open) = chars[i + 1..close].iter().position(|&c| c == '{') {
                        // A brace opened inside another: the first one is never closed.
                        return Err(error(TemplateProblem::Unclosed, i, i + 1 + open));
                    }
                    let (name, width) = match inner.split_once(':') {
                        Some((n, w)) => (n, Some(w)),
                        None => (inner.as_str(), None),
                    };
                    let Some(token) = Token::named(name) else {
                        let suggestion = Token::ALL
                            .into_iter()
                            .map(|t| (distance(name, &t.name()), t))
                            .filter(|(d, _)| *d <= 2)
                            .min()
                            .map(|(_, t)| t);
                        return Err(error(
                            TemplateProblem::UnknownToken {
                                name: name.into(),
                                suggestion,
                            },
                            i,
                            close + 1,
                        ));
                    };
                    let width = match width {
                        None => None,
                        Some(_) if token.kind() == TokenKind::Text => {
                            return Err(error(TemplateProblem::WidthOnText { token }, i, close + 1))
                        }
                        Some(w) => match w.parse::<u8>() {
                            Ok(n)
                                if (1..=9).contains(&n)
                                    && w.chars().all(|c| c.is_ascii_digit()) =>
                            {
                                Some(n)
                            }
                            _ => {
                                return Err(error(
                                    TemplateProblem::BadWidth { token },
                                    i,
                                    close + 1,
                                ))
                            }
                        },
                    };
                    if !literal.is_empty() {
                        parts.push(Part::Text(std::mem::take(&mut literal)));
                    }
                    parts.push(Part::Token { token, width });
                    i = close + 1;
                }
                '}' => return Err(error(TemplateProblem::StrayClose, i, i + 1)),
                c => {
                    literal.push(c);
                    i += 1;
                }
            }
        }
        if !literal.is_empty() {
            parts.push(Part::Text(literal));
        }
        let template = Self { parts };
        // Nothing a frame could fill: "", "___", "/".
        if !template
            .parts
            .iter()
            .any(|p| matches!(p, Part::Token { .. }))
            && template.segments_of(&template.raw(None)).is_empty()
        {
            return Err(error(TemplateProblem::Empty, 0, chars.len()));
        }
        Ok(template)
    }

    /// The text before the name rule: each token's value made safe, the
    /// template's own text as typed (its `/` making folders).
    fn raw(&self, naming: Option<&Naming>) -> String {
        self.parts
            .iter()
            .map(|p| {
                naming.map_or_else(
                    || {
                        if let Part::Text(t) = p {
                            t.clone()
                        } else {
                            String::new()
                        }
                    },
                    |n| p.value(n),
                )
            })
            .collect()
    }

    /// The folders and file name a raw name makes, each by the name rule;
    /// empty ones left out, reserved ones made safe, each at most
    /// [`MAX_SEGMENT`].
    fn segments_of(&self, raw: &str) -> Vec<String> {
        raw.split('/')
            .map(safe)
            .filter(|s| !s.is_empty())
            .map(|mut s| {
                s.truncate(MAX_SEGMENT);
                let s = s.trim_end_matches('_').to_owned();
                if RESERVED.contains(&s.as_str()) {
                    format!("{s}_file")
                } else {
                    s
                }
            })
            .collect()
    }

    /// A frame's name without its extension: folders, then the file name,
    /// joined by `/`.
    pub fn render(&self, naming: &Naming) -> Result<String, TemplateError> {
        let segments = self.segments_of(&self.raw(Some(naming)));
        if segments.is_empty() {
            return Err(error(TemplateProblem::Empty, 0, 0));
        }
        Ok(segments.join("/"))
    }
}

/// Names that clash within one export get `_2`, `_3`, in order: the first
/// keeps its name, and no new name takes one already there.
pub fn without_clashes(names: Vec<String>) -> Vec<String> {
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let all: BTreeSet<String> = names.iter().cloned().collect();
    names
        .into_iter()
        .map(|name| {
            let mut out = name.clone();
            let mut k = 2;
            while taken.contains(&out) || (out != name && all.contains(&out)) {
                out = format!("{name}_{k}");
                k += 1;
            }
            taken.insert(out.clone());
            out
        })
        .collect()
}

/// What the Export tab shows for a frame: each token's value, and the
/// name the template gives it, or what's wrong (`name_preview`, §9.3); and
/// where its scan's files would go.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct NamePreview {
    pub tokens: Vec<TokenValue>,
    /// The file name, extension included, when the template works.
    pub name: Option<String>,
    pub error: Option<TemplateError>,
    /// The destination (FR-EXP-10); none while "A folder…" has none.
    pub destination: Option<std::path::PathBuf>,
    /// Whether it can be written to, once the shell has checked.
    pub writable: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct TokenValue {
    pub token: Token,
    pub value: String,
}

/// A frame's preview for a template and an extension (`tif`, `jpg`).
pub fn preview(template: &str, naming: &Naming, extension: &str) -> NamePreview {
    let tokens = Token::ALL
        .into_iter()
        .map(|token| TokenValue {
            token,
            value: token.value(naming),
        })
        .collect();
    match Template::parse(template).and_then(|t| t.render(naming)) {
        Ok(name) => NamePreview {
            tokens,
            name: Some(format!("{name}.{extension}")),
            error: None,
            destination: None,
            writable: None,
        },
        Err(e) => NamePreview {
            tokens,
            name: None,
            error: Some(e),
            destination: None,
            writable: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn portra(frame: u32) -> Naming {
        Naming {
            roll: "Portra 400 · Aug 2026".into(),
            stock: Some("Kodak Portra 400".into()),
            scan: 2,
            variant: "neutral".into(),
            frame,
            n: 1,
            shot_date: Some(Date::new(2026, 8, 12).unwrap()),
            scan_date: Some(Date::new(2026, 9, 2).unwrap()),
            file: "_1122907.RW2".into(),
        }
    }

    fn name(template: &str, n: &Naming) -> String {
        Template::parse(template).unwrap().render(n).unwrap()
    }

    #[test]
    fn every_token_reads_its_value() {
        let n = portra(7);
        let values: Vec<(String, String)> = Token::ALL
            .into_iter()
            .map(|t| (t.name(), t.value(&n)))
            .collect();
        let want = [
            ("original", "1122907"),
            ("roll", "portra_400_aug_2026"),
            ("stock", "kodak_portra_400"),
            ("scan", "2"),
            ("variant", "neutral"),
            ("frame", "7"),
            ("n", "1"),
            ("shotDate", "2026_08_12"),
            ("scanDate", "2026_09_02"),
        ];
        assert_eq!(values, want.map(|(a, b)| (a.to_string(), b.to_string())));
    }

    #[test]
    fn the_v7_examples() {
        let n = portra(7);
        assert_eq!(name("{roll}_{frame:02}", &n), "portra_400_aug_2026_07");
        assert_eq!(
            name("{stock}_{shotDate}_{n:02}", &n),
            "kodak_portra_400_2026_08_12_01"
        );
        assert_eq!(name("{original}", &n), "1122907");
        assert_eq!(
            name(
                "{original}",
                &Naming {
                    file: "DSC_0751.NEF".into(),
                    ..n.clone()
                }
            ),
            "dsc_0751"
        );
    }

    #[test]
    fn the_name_rule_holds_for_typed_text_and_values() {
        let n = portra(12);
        assert_eq!(
            name("Roll - {roll}  ({frame})", &n),
            "roll_portra_400_aug_2026_12"
        );
        assert_eq!(
            safe("  Ünïcode—Ägfa / Vista!  "),
            "n_code_gfa_vista",
            "letters outside a–z go too"
        );
        assert_eq!(safe("__a__b__"), "a_b");
    }

    #[test]
    fn a_slash_in_the_template_makes_a_folder_and_one_in_a_value_doesnt() {
        let n = Naming {
            roll: "Trip/Day 1".into(),
            ..portra(3)
        };
        assert_eq!(name("{roll}/{frame:02}", &n), "trip_day_1/03");
        assert_eq!(
            name("/exports//{frame}/", &n),
            "exports/3",
            "empty folders go"
        );
    }

    #[test]
    fn empty_values_write_nothing_and_an_empty_name_is_an_error() {
        let n = Naming {
            stock: None,
            shot_date: None,
            ..portra(5)
        };
        assert_eq!(name("{stock}_{frame}", &n), "5");
        let t = Template::parse("{stock}").unwrap();
        assert_eq!(t.render(&n).unwrap_err().problem, TemplateProblem::Empty);
        for empty in ["", "___", "/", " - "] {
            assert_eq!(
                Template::parse(empty).unwrap_err().problem,
                TemplateProblem::Empty,
                "{empty:?}"
            );
        }
    }

    #[test]
    fn errors_say_what_and_where() {
        let e = Template::parse("{rol}_{frame:02}").unwrap_err();
        assert_eq!(
            e,
            TemplateError {
                problem: TemplateProblem::UnknownToken {
                    name: "rol".into(),
                    suggestion: Some(Token::Roll)
                },
                start: 0,
                end: 5
            }
        );
        let e = Template::parse("x_{nonsense}").unwrap_err();
        assert_eq!(
            e.problem,
            TemplateProblem::UnknownToken {
                name: "nonsense".into(),
                suggestion: None
            }
        );
        assert_eq!((e.start, e.end), (2, 12));
        assert_eq!(
            Template::parse("{roll}_{frame").unwrap_err(),
            TemplateError {
                problem: TemplateProblem::Unclosed,
                start: 7,
                end: 13
            }
        );
        assert_eq!(
            Template::parse("{ro{ll}").unwrap_err(),
            TemplateError {
                problem: TemplateProblem::Unclosed,
                start: 0,
                end: 3
            }
        );
        assert_eq!(
            Template::parse("roll}").unwrap_err(),
            TemplateError {
                problem: TemplateProblem::StrayClose,
                start: 4,
                end: 5
            }
        );
        assert_eq!(
            Template::parse("{roll:02}").unwrap_err().problem,
            TemplateProblem::WidthOnText { token: Token::Roll }
        );
        for bad in [
            "{frame:x}",
            "{frame:0}",
            "{frame:}",
            "{frame:12}",
            "{frame:+2}",
        ] {
            assert_eq!(
                Template::parse(bad).unwrap_err().problem,
                TemplateProblem::BadWidth {
                    token: Token::Frame
                },
                "{bad}"
            );
        }
        // Positions count characters, not bytes.
        assert_eq!(Template::parse("·{x}").unwrap_err().start, 1);
        assert_eq!(
            Template::parse("{rol}_{frame:02}").unwrap_err().to_string(),
            "unknown token {rol}: did you mean {roll}? (characters 1–5)"
        );
    }

    #[test]
    fn widths_pad_numbers() {
        let n = portra(7);
        assert_eq!(name("{frame:3}", &n), "007");
        assert_eq!(name("{frame:02}", &portra(123)), "123", "never cut");
        assert_eq!(name("s{scan}", &n), "s2");
    }

    #[test]
    fn reserved_names_and_long_ones_are_made_safe() {
        let n = Naming {
            roll: "CON".into(),
            ..portra(1)
        };
        assert_eq!(name("{roll}", &n), "con_file");
        assert_eq!(name("{roll}/x", &n), "con_file/x");
        let long = Naming {
            roll: "a".repeat(500),
            ..portra(1)
        };
        assert_eq!(name("{roll}", &long).len(), 200);
    }

    #[test]
    fn clashes_get_numbers_in_order() {
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            without_clashes(names(&["a", "b", "a", "a"])),
            names(&["a", "b", "a_2", "a_3"])
        );
        // A number that's another frame's own name is skipped.
        assert_eq!(
            without_clashes(names(&["a", "a", "a_2"])),
            names(&["a", "a_3", "a_2"])
        );
        assert_eq!(
            without_clashes(names(&["dsc_0001", "dsc_0001", "dsc_0002"])),
            names(&["dsc_0001", "dsc_0001_2", "dsc_0002"])
        );
    }

    /// Every name a template gives is lowercase with underscores, in
    /// folders made only by the template's own `/`.
    #[test]
    fn every_rendered_name_follows_the_rule() {
        let pattern = |s: &str| {
            s.split('/').all(|seg| {
                !seg.is_empty()
                    && !seg.starts_with('_')
                    && !seg.ends_with('_')
                    && !seg.contains("__")
                    && seg
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            })
        };
        let pieces = [
            "{roll}",
            "{stock}",
            "{original}",
            "{frame:02}",
            "{n}",
            "{shotDate}",
            "/",
            " ",
            "-",
            "Ä",
            "·",
            "_",
            "x",
            "{variant}",
            "{scan:3}",
            "{scanDate}",
        ];
        let names = [
            "Portra 400 · Aug 2026",
            "A/B\\C:D*E?F\"G<H>I|J",
            "  ",
            "über—Ägfa",
            "CON",
            "...",
            "日本",
        ];
        let mut rng = halid_core::synth::SplitMix64(31);
        let mut pick = |n: usize| (rng.next_f32() * n as f32) as usize % n;
        for _ in 0..2000 {
            let template: String = (0..1 + pick(6))
                .map(|_| pieces[pick(pieces.len())])
                .collect();
            let n = Naming {
                roll: names[pick(names.len())].into(),
                variant: names[pick(names.len())].into(),
                file: format!("{}.NEF", names[pick(names.len())]),
                ..portra(1 + pick(40) as u32)
            };
            let Ok(t) = Template::parse(&template) else {
                continue;
            };
            if let Ok(rendered) = t.render(&n) {
                assert!(pattern(&rendered), "{template:?} → {rendered:?}");
            }
        }
    }

    #[test]
    fn a_preview_lists_every_token_and_the_name() {
        let p = preview("{roll}_{frame:02}", &portra(7), "tif");
        assert_eq!(p.tokens.len(), Token::ALL.len());
        assert_eq!(p.name.as_deref(), Some("portra_400_aug_2026_07.tif"));
        let bad = preview("{rol}", &portra(7), "tif");
        assert_eq!((bad.name, bad.error.map(|e| e.end)), (None, Some(5)));
    }
}
