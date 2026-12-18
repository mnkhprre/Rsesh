//! Writing documents as JSesh 7.11 writes them.
//!
//! JSesh 7.11 (the released desktop application) saves a document by
//! parsing its Manuel de Codage into its own model (`jsesh.mdc.model`, built
//! by `MDCModelBuilder`) and writing that model back with `MdCModelWriter`,
//! after a `JSesh_Info 1.0` header written from `DocumentPreferences`. Its
//! model keeps much of the text as it was typed: redundant parentheses,
//! `` ` `` rather than `Ff1`, consecutive text blocks, and so on, which the
//! current JSesh normalises away.
//!
//! This module reproduces that output: [`body_711`] turns a Manuel de Codage
//! text into the body 7.11 would save for it, and [`header_711`] writes the
//! header. The grammar of 7.11 is the one of [`crate::parser`] (the last CUP
//! grammar, which the recursive-descent parser was checked against, differs
//! from 7.11's only in Java syntax), so this module works on the literal AST.
//!
//! The text is read with the lexer of 7.11, which knows no circular
//! enclosure (`<G` is a cartouche followed by the sign `G`). Constructs
//! that JSesh 7.11 doesn't know (`%zone`, `%tab`, insertions, stacks,
//! kerning, running annotations, `[(` and `[?` brackets read as brackets) make [`body_711`] return `None`: such a text can't come from
//! 7.11, and the caller keeps the current JSesh writing for it.

use crate::parser::ast::*;
use crate::parser::parser::{MDCParser, MdcParserOptions};
use crate::parser::symbols::{PhilologyKind, ToggleType};

/// `TopItemState`: is an item red, is it shaded?
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct State {
    red: bool,
    shaded: bool,
}

/// What `MdCModelWriter` needs to know of a top item.
#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Plain,
    /// A line break or a page break: toggles are closed before it, and no
    /// `-` follows it.
    Break,
    /// A superscript: no `-` follows it.
    Superscript,
}

#[derive(Debug, Clone, PartialEq)]
struct Item {
    text: String,
    state: State,
    kind: Kind,
}

/// A construct JSesh 7.11 can't read.
struct Unsupported;

type R<T> = Result<T, Unsupported>;

/// `MDCModelBuilder`, from the AST, and `MdCModelWriter`'s writing of each
/// element. The builder's current state lives across the whole parse (and
/// across the lines of a line-by-line reading, as in 7.11).
#[derive(Default)]
struct Builder {
    state: State,
}

impl Builder {
    fn toggle(&mut self, t: ToggleType) {
        let s = &mut self.state;
        match t {
            ToggleType::Black => s.red = false,
            ToggleType::BlackRed => s.red = !s.red,
            ToggleType::Red => s.red = true,
            ToggleType::ShadingOff => s.shaded = false,
            ToggleType::ShadingOn => s.shaded = true,
            ToggleType::ShadingToggle => s.shaded = !s.shaded,
            ToggleType::Lacuna | ToggleType::LineLacuna | ToggleType::Omit => {}
        }
    }

    fn top_items(&mut self, list: &AstTopItemList, out: &mut Vec<Item>) -> R<()> {
        for item in &list.items {
            // `addToTop` gives an item the state current once it has been
            // read entirely (toggles inside it included).
            let (text, kind) = match item {
                AstTopItem::Cadrat(c) => (self.cadrat(c)?, Kind::Plain),
                AstTopItem::AlphabeticText(t) => (alphabetic_text(t), Kind::Plain),
                AstTopItem::StartHieroglyphicText(_) => continue,
                AstTopItem::Toggle(t) => {
                    self.toggle(t.toggle_type);
                    continue;
                }
                AstTopItem::Superscript(s) => (superscript(&s.text), Kind::Superscript),
                AstTopItem::LineBreak(b) => {
                    let mut t = "!".to_string();
                    if b.skip != 100 {
                        t.push_str(&format!("={}%", b.skip));
                    }
                    t.push('\n');
                    (t, Kind::Break)
                }
                AstTopItem::PageBreak(_) => ("!!\n".to_string(), Kind::Break),
                AstTopItem::AbsoluteTab(t) => (format!("?{}", t.stop_width), Kind::Plain),
                AstTopItem::HRule(h) => (
                    format!("{{{}{},{}}}", h.line_type, h.start_pos, h.end_pos),
                    Kind::Plain,
                ),
                AstTopItem::Tab(_) | AstTopItem::Zone(_) | AstTopItem::RunningAnnotation(_) => {
                    return Err(Unsupported)
                }
            };
            out.push(Item {
                text,
                state: self.state,
                kind,
            });
        }
        Ok(())
    }

    /// The elements of a `BasicItemList`, joined by `-`; toggles only change
    /// the state.
    fn basic_items(&mut self, list: &AstBasicItemList) -> R<String> {
        let mut parts = Vec::new();
        for item in &list.items {
            match item {
                AstBasicItem::Cadrat(c) => parts.push(self.cadrat(c)?),
                AstBasicItem::AlphabeticText(t) => parts.push(alphabetic_text(t)),
                AstBasicItem::StartHieroglyphicText(_) => {}
                AstBasicItem::Toggle(t) => self.toggle(t.toggle_type),
            }
        }
        Ok(parts.join("-"))
    }

    fn cadrat(&mut self, c: &AstCadrat) -> R<String> {
        let mut boxes = Vec::new();
        for hbox in &c.h_boxes {
            let mut elements = Vec::new();
            for e in &hbox.elements {
                elements.push(self.inner_group(e)?);
            }
            boxes.push(elements.join("*"));
        }
        let mut result = boxes.join(":");
        result.push_str(&shading_code(c.shading));
        Ok(result)
    }

    fn inner_group(&mut self, g: &AstInnerGroup) -> R<String> {
        Ok(match g {
            AstInnerGroup::Hieroglyph(h) => hieroglyph(h),
            AstInnerGroup::Cartouche(c) => self.cartouche(c)?,
            AstInnerGroup::Ligature(l) => l.hieroglyphs.iter().map(hieroglyph).collect::<Vec<_>>().join("&"),
            AstInnerGroup::SubCadrat(s) => format!("({})", self.basic_items(&s.content)?),
            AstInnerGroup::Overwrite(o) => format!("{}##{}", hieroglyph(&o.first), hieroglyph(&o.second)),
            AstInnerGroup::Philology(p) => {
                let (open, close) = philology_codes(p.opening_kind)?;
                // `MdCModelWriter` writes JSESH1, where editorial marks are
                // signs.
                format!("({open}-{}-{close})", self.basic_items(&p.content)?)
            }
            AstInnerGroup::AbsoluteGroup(a) => {
                // `AbsoluteGroup.addHieroglyph` puts a shading sign after the
                // shading signs already there, before the other signs.
                let mut signs: Vec<&AstHieroglyph> = Vec::new();
                for h in &a.hieroglyphs {
                    if is_shading_sign(h) {
                        let i = signs.iter().take_while(|s| is_shading_sign(s)).count();
                        signs.insert(i, h);
                    } else {
                        signs.push(h);
                    }
                }
                signs.into_iter().map(hieroglyph).collect::<Vec<_>>().join("**")
            }
            AstInnerGroup::ComplexLigature(l) => {
                let mut t = String::new();
                if let Some(before) = &l.before_group {
                    t.push_str(&self.inner_group(before)?);
                    t.push_str("^^^");
                }
                t.push_str(&hieroglyph(&l.hieroglyph));
                if let Some(after) = &l.after_group {
                    t.push_str("&&&");
                    t.push_str(&self.inner_group(after)?);
                }
                t
            }
            AstInnerGroup::Insert(_) | AstInnerGroup::Stack(_) | AstInnerGroup::Kerning(_) => {
                return Err(Unsupported)
            }
        })
    }

    fn cartouche(&mut self, c: &AstCartouche) -> R<String> {
        if c.cartouche_type == AstCartoucheType::CircularEnclosure {
            return Err(Unsupported);
        }
        let code = if c.cartouche_type == AstCartoucheType::Cartouche {
            String::new()
        } else {
            c.cartouche_type.code().to_string()
        };
        let (start_part, end_part) = (c.start_part.digit(), c.end_part.digit());
        let (start, end) = if start_part == 1 && end_part == 2 {
            (format!("<{}-", code.to_uppercase()), "->".to_string())
        } else {
            (format!("<{code}{start_part}-"), format!("-{code}{end_part}>"))
        };
        Ok(format!("{start}{}{end}", self.basic_items(&c.content)?))
    }
}

/// `getOpenCodeForPhilology` / `getCloseCodeForPhilology`.
fn philology_codes(kind: PhilologyKind) -> R<(&'static str, &'static str)> {
    Ok(match kind {
        PhilologyKind::ErasedSigns => ("[[", "]]"),
        PhilologyKind::EditorAddition => ("[&", "&]"),
        PhilologyKind::EditorSuperfluous => ("[{", "}]"),
        PhilologyKind::PreviouslyReadable => ("[\"", "\"]"),
        PhilologyKind::ScribeAddition => ("['", "']"),
        PhilologyKind::MinorAddition | PhilologyKind::Dubious => return Err(Unsupported),
    })
}

/// `ShadingCode.toString("#", shading)`.
fn shading_code(shading: i32) -> String {
    let mut t = String::new();
    if shading != 0 {
        t.push('#');
        for (bit, digit) in [(1, '1'), (2, '2'), (4, '3'), (8, '4')] {
            if shading & bit != 0 {
                t.push(digit);
            }
        }
    }
    t
}

/// `new AlphabeticText` then `visitAlphabeticText`. A transliteration
/// (`+t`) is converted from the old Windows encoding first. The writer's
/// first replacement, meant to double the backslashes, replaces each
/// backslash by itself; only `+` is protected.
fn alphabetic_text(t: &AstAlphabeticText) -> String {
    let text = if t.script_code == "t" {
        convert_windows_transliteration(&t.text)
    } else {
        t.text.clone()
    };
    format!("+{}{}+s", t.script_code, text.replace('+', "\\+"))
}

/// `TransliterationUtilities.convertWindowsTranslitteration`.
fn convert_windows_transliteration(entry: &str) -> String {
    let mut t = entry.to_string();
    for (from, to) in [
        ("!", "^h"),
        ("@", "^H"),
        ("#", "^x"),
        ("\u{a3}", "^X"),
        ("%", "^s"),
        ("&", "^t"),
        ("\u{df}", "^T"),
        ("*", "^T"),
        ("\"", "^d"),
        ("c", "s"),
    ] {
        t = t.replace(from, to);
    }
    t
}

/// `addTextSuperscriptToTopItemList` (removes the `\` before `\` and `-`)
/// then `visitSuperScript` (puts them back before every `\` and `-`).
fn superscript(raw: &str) -> String {
    let mut text = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && matches!(chars.peek(), Some('\\') | Some('-')) {
            text.push(chars.next().unwrap());
        } else {
            text.push(c);
        }
    }
    format!("|{}-", text.replace('\\', "\\\\").replace('-', "\\-"))
}

/// The modifiers of a 7.11 `Hieroglyph` (`ModifiersList`).
struct Modifiers {
    reversed: bool,
    scale: i32,
    angle: i32,
    others: Vec<(String, Option<i32>)>,
}

impl Modifiers {
    /// `includeModifier`.
    fn include(&mut self, name: &str, value: Option<i32>) {
        match (name, value) {
            ("", None) => self.reversed = true,
            ("", Some(v)) => self.scale = v,
            ("r", Some(v)) => self.angle = (360 - v.wrapping_mul(90)) % 360,
            ("t", Some(v)) => {
                self.angle = (360 - v.wrapping_mul(90)) % 360;
                self.reversed = true;
            }
            ("R", Some(v)) => {
                self.angle = v % 360;
                if self.angle < 0 {
                    self.angle += 360;
                }
            }
            ("s", Some(v)) => {
                let mut scale = 100.0f64;
                for _ in 0..v {
                    scale /= 1.4142136;
                }
                self.scale = scale as i32;
            }
            _ => {
                // `addAux`: a modifier replaces the one of the same name and
                // arity.
                match self
                    .others
                    .iter_mut()
                    .find(|(n, v)| n == name && v.is_some() == value.is_some())
                {
                    None => self.others.push((name.to_string(), value)),
                    Some(existing) => {
                        if value.is_some() {
                            existing.1 = value;
                        }
                    }
                }
            }
        }
    }
}

/// `Hieroglyph.isShadingSign`.
fn is_shading_sign(h: &AstHieroglyph) -> bool {
    use crate::parser::symbols::PlainSignSubType as P;
    matches!(
        h.sign_type,
        crate::parser::symbols::SignSubType::Plain(
            P::HorizontalShade | P::VerticalShade | P::FullShade | P::QuarterShade
        )
    )
}

/// `Hieroglyph.setCode`.
fn sign_code(code: &str) -> String {
    if let Some(rest) = code.strip_prefix('J') {
        format!("Aa{rest}")
    } else if code == "Ff2" {
        "V49A".to_string()
    } else {
        code.to_string()
    }
}

/// `buildHieroglyph`, `setHieroglyphPosition` and `visitHieroglyph`.
fn hieroglyph(h: &AstHieroglyph) -> String {
    let mut m = Modifiers {
        reversed: false,
        scale: 100,
        angle: 0,
        others: Vec::new(),
    };
    for modifier in &h.modifiers.modifiers {
        m.include(&modifier.name, modifier.value);
    }
    // The AST gives {{0,0,100}} when there is no explicit position, which
    // gives the same model.
    let (x, y) = (h.x, h.y);
    if (h.x, h.y, h.scale) != (0, 0, 100) {
        m.scale = h.scale;
    }
    let mut t = String::new();
    if h.is_grammar {
        t.push('=');
    }
    t.push_str(&sign_code(&h.code));
    if m.reversed {
        t.push('\\');
    }
    let explicit_position = x != 0 || y != 0;
    if !explicit_position && m.scale != 100 {
        t.push_str(&format!("\\{}", m.scale));
    }
    if m.angle != 0 {
        t.push_str(&format!("\\R{}", m.angle));
    }
    for (name, value) in &m.others {
        t.push('\\');
        t.push_str(name);
        if let Some(v) = value {
            t.push_str(&v.to_string());
        }
    }
    if explicit_position {
        t.push_str(&format!("{{{{{x},{y},{}}}}}", m.scale));
    }
    match h.ending_code {
        WordEnding::WordEnd => t.push('_'),
        WordEnding::SentenceEnd => t.push_str("__"),
        WordEnding::None => {}
    }
    t
}

/// `visitTopItemList` and `fixToggles`.
fn write_items(items: &[Item]) -> String {
    write_lines(items).concat()
}

/// [`write_items`], cut after each line or page break. Each line is written
/// alone: toggles are closed at the breaks and the next item gets no `-`.
fn write_lines(items: &[Item]) -> Vec<String> {
    let mut lines = Vec::new();
    let mut out = String::new();
    let mut state = State::default();
    let mut red_closer = false;
    let mut wants_minus = true;
    for (i, item) in items.iter().enumerate() {
        if i > 0 && wants_minus {
            out.push('-');
        }
        wants_minus = true;
        // Toggles are closed at line and page breaks, for HieroTeX.
        let new_state = if item.kind == Kind::Break {
            State::default()
        } else {
            item.state
        };
        red_closer = fix_toggles(&mut out, state, new_state, red_closer);
        out.push_str(&item.text);
        if item.kind != Kind::Plain {
            wants_minus = false;
        }
        if item.kind == Kind::Break {
            lines.push(std::mem::take(&mut out));
        }
        state = new_state;
    }
    fix_toggles(&mut out, state, State::default(), red_closer);
    if !out.is_empty() {
        lines.push(out);
    }
    lines
}

fn fix_toggles(out: &mut String, state: State, new_state: State, mut red_closer: bool) -> bool {
    if new_state.red != state.red || new_state.shaded != state.shaded {
        let close_gray = !new_state.shaded && state.shaded;
        let open_gray = new_state.shaded && !state.shaded;
        let close_red = !new_state.red && state.red;
        let open_red = new_state.red && !state.red;
        if close_gray && close_red {
            out.push_str(if red_closer { "$b-#e-" } else { "#e-$b-" });
        } else if close_gray {
            if state.red && red_closer {
                out.push_str("$b-#e-$r-");
                red_closer = true;
            } else {
                out.push_str("#e-");
            }
        } else if close_red {
            if state.shaded && !red_closer {
                out.push_str("#e-$b-#b-");
                red_closer = false;
            } else {
                out.push_str("$b-");
            }
        }
        if open_gray {
            out.push_str("#b-");
            red_closer = false;
        }
        if open_red {
            out.push_str("$r-");
            red_closer = true;
        }
    }
    red_closer
}

/// The body JSesh 7.11 writes when it saves a document whose Manuel de
/// Codage is `mdc` (header removed), read with editorial marks as signs or
/// not (`.gly` or `.hie`). `None` if `mdc` uses a construct 7.11 doesn't
/// know.
///
/// As in 7.11's `MDCDocumentReader`, a text with a syntax error is read line
/// by line, and each wrong line becomes an error message, a line break, the
/// line as text and another line break.
pub fn body_711(mdc: &str, philology_as_signs: bool) -> Option<String> {
    Some(write_items(&items_711(mdc, philology_as_signs)?))
}

/// [`body_711`], cut after each line or page break.
fn lines_711(mdc: &str, philology_as_signs: bool) -> Option<Vec<String>> {
    Some(write_lines(&items_711(mdc, philology_as_signs)?))
}

fn items_711(mdc: &str, philology_as_signs: bool) -> Option<Vec<Item>> {
    crate::parser::lexer::with_jsesh_711_lexing(|| items_711_aux(mdc, philology_as_signs))
}

fn items_711_aux(mdc: &str, philology_as_signs: bool) -> Option<Vec<Item>> {
    let parser = MDCParser::with_options(MdcParserOptions { philology_as_signs });
    let mut builder = Builder::default();
    let mut items = Vec::new();
    match parser.parse(mdc) {
        Ok(ast) => builder.top_items(&ast.top_items, &mut items).ok()?,
        Err(_) => {
            // The lines are read by a new `MDCParserModelGenerator`, which
            // reads editorial marks as signs whatever the dialect.
            let line_parser = MDCParser::with_options(MdcParserOptions {
                philology_as_signs: true,
            });
            // `split("\n|\r|\r\n")`: "\r\n" ends two lines.
            for line in mdc.split(['\n', '\r']) {
                match line_parser.parse(line) {
                    Ok(ast) => builder.top_items(&ast.top_items, &mut items).ok()?,
                    Err(e) => {
                        let plain = State::default();
                        let text = |script: &str, t: &str| Item {
                            text: alphabetic_text(&AstAlphabeticText {
                                script_code: script.to_string(),
                                text: t.to_string(),
                            }),
                            state: plain,
                            kind: Kind::Plain,
                        };
                        let line_break = Item {
                            text: "!\n".to_string(),
                            state: plain,
                            kind: Kind::Break,
                        };
                        items.push(text("b", &format!("Error in file: {e}")));
                        items.push(line_break.clone());
                        items.push(text("l", line));
                        items.push(line_break);
                    }
                }
            }
        }
    }
    Some(items)
}

/// The properties of 7.11's `DocumentPreferences`, in the order its
/// `HashMap` gives them, with their default values.
pub const HEADER_KEYS_711: [(&str, &str); 12] = [
    ("JSesh_use_lines_for_shading", "false"),
    ("JSesh_max_quadrant_width", "22.0"),
    ("JSesh_line_skip", "6.0"),
    ("JSesh_small_skip", "2.0"),
    ("JSesh_column_skip", "8.0"),
    ("JSesh_standard_sign_height", "18.0"),
    ("JSesh_small_body_scale_limit", "12.0"),
    ("JSesh_cartouche_line_width", "1.0"),
    ("JSesh_small_sign_centered", "false"),
    ("JSesh_page_direction", "LEFT_TO_RIGHT"),
    ("JSesh_max_quadrantHeight", "18.0"),
    ("JSesh_page_orientation", "HORIZONTAL"),
];

/// The value 7.11's `DocumentPreferences.fromStringMap` then
/// `getStringRepresentation` give for `key`, read as `text`. `None` when
/// 7.11 can't read it (it then fails to open the file).
pub fn header_value_711(key: &str, text: &str) -> Option<String> {
    let default = HEADER_KEYS_711.iter().find(|(k, _)| *k == key)?.1;
    match key {
        "JSesh_page_direction" => matches!(text, "LEFT_TO_RIGHT" | "RIGHT_TO_LEFT").then(|| text.to_string()),
        "JSesh_page_orientation" => matches!(text, "HORIZONTAL" | "VERTICAL").then(|| text.to_string()),
        "JSesh_use_lines_for_shading" | "JSesh_small_sign_centered" => Some(
            match text {
                "1" => true,
                "0" => false,
                t => t.eq_ignore_ascii_case("true"),
            }
            .to_string(),
        ),
        _ => {
            let _ = default;
            java_parse_double(text).map(crate::svg_sign_source::java_double_to_string)
        }
    }
}

/// `Double.parseDouble`, for the values found in headers.
fn java_parse_double(text: &str) -> Option<f64> {
    let t = text.trim_matches(|c: char| c <= ' ');
    let t = t.strip_suffix(['d', 'D', 'f', 'F']).unwrap_or(t);
    match t {
        "NaN" => Some(f64::NAN),
        "Infinity" | "+Infinity" => Some(f64::INFINITY),
        "-Infinity" => Some(f64::NEG_INFINITY),
        _ => {
            if t.chars().any(|c| c.is_ascii_alphabetic() && !matches!(c, 'e' | 'E')) {
                return None;
            }
            t.parse::<f64>().ok()
        }
    }
}

/// The 12 values of 7.11's header for a document read from a file with the
/// properties `properties` (`JSeshInfoReader`: the last value of a key wins,
/// and a value stops at the first space).
pub fn header_values_711(properties: &[(String, String)]) -> Vec<(String, String)> {
    HEADER_KEYS_711
        .iter()
        .map(|(key, default)| {
            let value = properties
                .iter()
                .rev()
                .find(|(k, _)| k == key)
                .and_then(|(_, v)| header_value_711(key, v.split(' ').next().unwrap_or("")))
                .unwrap_or_else(|| default.to_string());
            (key.to_string(), value)
        })
        .collect()
}

/// A 7.11 header (`JSesh_Info 1.0` and the 12 values), followed by
/// `extra` properties, which 7.11 reads and ignores.
pub fn header_711(values: &[(String, String)], extra: &[(String, String)]) -> String {
    let mut t = "++JSesh_Info 1.0 +s\n".to_string();
    for (key, value) in values.iter().chain(extra) {
        t.push_str(&format!("++{key} {value} +s\n"));
    }
    t
}

/// The text a document was read from: what JSesh 7.11 would have parsed
/// when opening it, and which it would write again as it read it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Source711 {
    /// The Manuel de Codage, header removed.
    pub body: String,
    /// The properties of the header.
    pub properties: Vec<(String, String)>,
    /// How the body was read.
    pub dialect: crate::mdcreader::MdcDialect,
    pub philology_as_signs: bool,
}

/// The lines of `items`: the items up to and including each line or page
/// break, then the last items.
fn line_ranges(items: &[crate::model::TopItem]) -> Vec<std::ops::Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (i, item) in items.iter().enumerate() {
        if item.is_break() {
            lines.push(start..i + 1);
            start = i + 1;
        }
    }
    if start < items.len() {
        lines.push(start..items.len());
    }
    lines
}

/// The current JSesh writing of each line of `items`.
fn model_lines(items: &[crate::model::TopItem]) -> Vec<String> {
    line_ranges(items).into_iter().map(|r| write_line(&items[r])).collect()
}

fn write_line(items: &[crate::model::TopItem]) -> String {
    let text = crate::model::HieroglyphicText {
        top_items: items.to_vec(),
        metadata: Default::default(),
    };
    let mut t = crate::writer::to_mdc_with_options(&text, true);
    while t.ends_with('\n') {
        t.pop();
    }
    t
}

/// Pairs of equal elements of `a` and `b` (a longest common subsequence;
/// only the common prefix and suffix for very long texts).
fn matching_lines(a: &[String], b: &[String]) -> Vec<(usize, usize)> {
    let prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let suffix = a[prefix..]
        .iter()
        .rev()
        .zip(b[prefix..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let mut pairs: Vec<(usize, usize)> = (0..prefix).map(|i| (i, i)).collect();
    let (a_mid, b_mid) = (&a[prefix..a.len() - suffix], &b[prefix..b.len() - suffix]);
    if a_mid.len() * b_mid.len() <= 4_000_000 {
        let (n, m) = (a_mid.len(), b_mid.len());
        let mut table = vec![0u32; (n + 1) * (m + 1)];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                table[i * (m + 1) + j] = if a_mid[i] == b_mid[j] {
                    table[(i + 1) * (m + 1) + j + 1] + 1
                } else {
                    table[(i + 1) * (m + 1) + j].max(table[i * (m + 1) + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n && j < m {
            if a_mid[i] == b_mid[j] {
                pairs.push((prefix + i, prefix + j));
                i += 1;
                j += 1;
            } else if table[(i + 1) * (m + 1) + j] >= table[i * (m + 1) + j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    pairs.extend((0..suffix).map(|k| (a.len() - suffix + k, b.len() - suffix + k)));
    pairs
}

/// The body JSesh 7.11 would save for the document `text`, read from
/// `source` (if it was read from a file) and edited since.
///
/// 7.11 writes again the text it read, keeping what its model keeps, and
/// writes each line alone (toggles are closed at line breaks). So the lines
/// left as they were are written as 7.11 writes them in `source`; the other
/// ones, which can only be known through the current model, are written by
/// [`crate::writer`] first.
///
/// `None` if the document uses something 7.11 can't write.
pub fn document_body_711(
    text: &crate::model::HieroglyphicText,
    source: Option<&Source711>,
) -> Option<String> {
    let current = model_lines(&text.top_items);
    let rewrite = |lines: &[String]| body_711(&lines.join("\n"), true);
    let Some(source) = source else {
        return rewrite(&current);
    };
    let original = crate::mdcreader::parse_mdc_structural_with_recovery(
        &source.body,
        source.dialect,
        source.philology_as_signs,
    );
    let original_lines = model_lines(&original.text.top_items);
    if current == original_lines {
        return body_711(&source.body, source.philology_as_signs);
    }
    let source_711 = lines_711(&source.body, source.philology_as_signs);
    let Some(source_711) = source_711.filter(|l| !original.had_errors && l.len() == original_lines.len())
    else {
        // The lines of 7.11 can't be matched with those of the model.
        return rewrite(&current);
    };
    // Each line of the text matched with a line of the source, or, if it
    // was changed, with the line it replaces (the same rank between two
    // matched lines).
    let matched = matching_lines(&current, &original_lines);
    let mut lines: Vec<Option<String>> = vec![None; current.len()];
    let mut replaced: Vec<Option<usize>> = vec![None; current.len()];
    let mut previous = (0, 0);
    for &(i, j) in matched.iter().chain(std::iter::once(&(current.len(), original_lines.len()))) {
        for k in 0..(i - previous.0).min(j - previous.1) {
            replaced[previous.0 + k] = Some(previous.1 + k);
        }
        if i < current.len() {
            lines[i] = Some(source_711[j].clone());
        }
        previous = (i + 1, j + 1);
    }
    let ranges = line_ranges(&text.top_items);
    let mut body = String::new();
    for (i, line) in lines.into_iter().enumerate() {
        let line = match line {
            Some(l) => l,
            None => replaced[i]
                .and_then(|j| edited_line(&text.top_items[ranges[i].clone()], &source_711[j], source))
                .map_or_else(|| rewrite(std::slice::from_ref(&current[i])), Some)?,
        };
        body.push_str(&line);
    }
    Some(body)
}

/// The 7.11 items of `segment`, a line as 7.11 wrote it, grouped by the
/// item of the current model each gives (several texts in a row are one
/// item there), with the current writing of that item.
fn line_units(segment: &str, source: &Source711) -> Option<Vec<(String, Vec<Item>)>> {
    let items = items_711(segment, source.philology_as_signs)?;
    if write_items(&items) != segment {
        return None;
    }
    let parse = |t: &str| {
        let r = crate::mdcreader::parse_mdc_structural_with_recovery(
            t,
            source.dialect,
            source.philology_as_signs,
        );
        (!r.had_errors).then_some(r.text.top_items)
    };
    let model = parse(segment)?;
    let mut units: Vec<(String, Vec<Item>)> = Vec::new();
    for k in 1..=items.len() {
        let count = parse(&write_items(&items[..k]))?.len();
        if count == units.len() + 1 {
            units.push((String::new(), vec![items[k - 1].clone()]));
        } else if count == units.len() && !units.is_empty() {
            units.last_mut()?.1.push(items[k - 1].clone());
        } else {
            return None;
        }
    }
    if units.len() != model.len() {
        return None;
    }
    for (unit, item) in units.iter_mut().zip(&model) {
        unit.0 = write_line(std::slice::from_ref(item));
    }
    Some(units)
}

/// The line 7.11 would write for `items`, a line of the current model which
/// replaces the line `segment` of the source: the items left as they were
/// are written as 7.11 wrote them, the other ones are written by
/// [`crate::writer`] first.
fn edited_line(
    items: &[crate::model::TopItem],
    segment: &str,
    source: &Source711,
) -> Option<String> {
    let units = line_units(segment, source)?;
    let keys: Vec<String> = items.iter().map(|i| write_line(std::slice::from_ref(i))).collect();
    let unit_keys: Vec<String> = units.iter().map(|u| u.0.clone()).collect();
    let mut chosen = vec![None; keys.len()];
    for (k, u) in matching_lines(&keys, &unit_keys) {
        chosen[k] = Some(u);
    }
    let mut out = Vec::new();
    for (k, unit) in chosen.into_iter().enumerate() {
        match unit {
            Some(u) => out.extend(units[u].1.iter().cloned()),
            None => out.extend(items_711(&keys[k], true)?),
        }
    }
    Some(write_items(&out))
}

/// The 12 values of the header of a document read with the properties
/// `original` and whose preferences are now `current`: a value not changed
/// since keeps the text 7.11 would give it, a changed one is computed from
/// the current preferences.
pub fn document_header_values_711(
    original: &[(String, String)],
    current: &crate::document_preferences::DocumentPreferences,
) -> Vec<(String, String)> {
    use crate::document_preferences::{document_preferences_from_map, document_preferences_to_map};
    let before = document_preferences_to_map(&document_preferences_from_map(original));
    let now = document_preferences_to_map(current);
    let get = |map: &[(String, String)], key: &str| map.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    header_values_711(original)
        .into_iter()
        .map(|(key, value)| {
            let (b, n) = (get(&before, &key), get(&now, &key));
            match n {
                Some(n) if Some(&n) != b.as_ref() => {
                    let v = header_value_711(&key, &n).unwrap_or(value);
                    (key, v)
                }
                _ => (key, value),
            }
        })
        .collect()
}

/// The properties written after the 12 values of a 7.11 header so that
/// the preferences changed since the document was read (with the
/// properties `original`) are not lost when the current JSesh reads the
/// file again: those of the current header format that the 12 values don't
/// give back (the page, the layout settings 7.11 didn't have...). 7.11
/// ignores them. None if the preferences didn't change, as 7.11 would
/// write.
pub fn extra_header_properties_711(
    original: &[(String, String)],
    values: &[(String, String)],
    current: &crate::document_preferences::DocumentPreferences,
) -> Vec<(String, String)> {
    use crate::document_preferences::{document_preferences_from_map, document_preferences_to_map};
    let wanted = document_preferences_to_map(current);
    if wanted == document_preferences_to_map(&document_preferences_from_map(original)) {
        return Vec::new();
    }
    let read_back = |extra: &[(String, String)]| {
        let mut all = values.to_vec();
        all.extend_from_slice(extra);
        document_preferences_to_map(&document_preferences_from_map(&all))
    };
    let back = read_back(&[]);
    if back == wanted {
        return Vec::new();
    }
    let legacy: Vec<&str> = HEADER_KEYS_711.iter().map(|(k, _)| *k).collect();
    let extra: Vec<(String, String)> = wanted
        .iter()
        .filter(|(k, v)| !legacy.contains(&k.as_str()) && back.iter().find(|(bk, _)| bk == k).map(|(_, bv)| bv) != Some(v))
        .cloned()
        .collect();
    if read_back(&extra) == wanted {
        extra
    } else {
        // The unit changed: the whole current header is needed.
        wanted.into_iter().filter(|(k, _)| !legacy.contains(&k.as_str())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_jsesh_711_keeps() {
        let cases = [
            ("n:(t*Z1)-`-`", "n:(t*Z1)-`-`"),
            ("(([[-t-]]))", "(([[-t-]]))"),
            ("+lA+s-+lB\\+C+s", "+lA+s-+lB\\+C+s"),
            ("+l\\\\red+s", "+l\\red+s"),
            ("A1\\R-90", "A1\\R270"),
            ("A1\\r1", "A1\\R270"),
            ("A1\\s1", "A1\\70"),
            ("A1{{0,0,50}}", "A1\\50"),
            ("+tabc!+s", "+tabs^h+s"),
            ("Aa1**/**h/**A1", "/**h/**Aa1**A1"),
            ("J1-Ff2", "Aa1-V49A"),
        ];
        for (input, expected) in cases {
            assert_eq!(body_711(input, true).as_deref(), Some(expected), "{input}");
        }
    }

    #[test]
    fn closes_toggles_at_line_breaks() {
        assert_eq!(body_711("$r-A1-!\nA2", true).unwrap(), "$r-A1-$b-!\n$r-A2$b-");
    }

    #[test]
    fn rejects_what_jsesh_711_cannot_read() {
        assert_eq!(body_711("%tab", true), None);
    }

    #[test]
    fn header_defaults_and_values() {
        let values = header_values_711(&[
            ("JSesh_column_skip".to_string(), "10".to_string()),
            ("JSesh_use_lines_for_shading".to_string(), "1".to_string()),
        ]);
        assert_eq!(values[0], ("JSesh_use_lines_for_shading".to_string(), "true".to_string()));
        assert_eq!(values[4], ("JSesh_column_skip".to_string(), "10.0".to_string()));
        assert_eq!(values[1].1, "22.0");
    }

    fn source(body: &str) -> Source711 {
        Source711 {
            body: body.to_string(),
            properties: Vec::new(),
            dialect: crate::mdcreader::MdcDialect::Jsesh1,
            philology_as_signs: true,
        }
    }

    fn model(body: &str) -> crate::model::HieroglyphicText {
        crate::mdcreader::parse_mdc_structural_with_recovery(body, crate::mdcreader::MdcDialect::Jsesh1, true).text
    }

    #[test]
    fn edited_documents_keep_what_was_not_edited() {
        // Checked with JSesh 7.11: it keeps both texts and the parentheses.
        let body = "+bA+s-+bB+s-(A1:B1)-C1-!\nD1-(E1:F1)";
        let src = source(body);
        let mut text = model(body);
        assert_eq!(document_body_711(&text, Some(&src)).as_deref(), Some(body));
        let c1 = text
            .top_items
            .iter()
            .position(|i| write_line(std::slice::from_ref(i)) == "C1")
            .unwrap();
        text.top_items.remove(c1);
        assert_eq!(
            document_body_711(&text, Some(&src)).as_deref(),
            Some("+bA+s-+bB+s-(A1:B1)-!\nD1-(E1:F1)")
        );
        // A new document is written from the model.
        assert_eq!(document_body_711(&model("A1-B1"), None).as_deref(), Some("A1-B1"));
    }

    #[test]
    fn unchanged_preferences_add_nothing_to_the_header() {
        use crate::document_preferences::document_preferences_from_map;
        let original = vec![("JSesh_column_skip".to_string(), "10".to_string())];
        let prefs = document_preferences_from_map(&original);
        let values = document_header_values_711(&original, &prefs);
        assert_eq!(values[4].1, "10.0");
        assert!(extra_header_properties_711(&original, &values, &prefs).is_empty());
    }
}
