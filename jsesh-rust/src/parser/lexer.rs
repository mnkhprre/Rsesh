//! Hand-written stateful scanner for the Manuel de Codage.
//!
//! Faithful port of `jsesh.parser.lexer.MdcLexicon` / `MdcLexer` (Java), as
//! mirrored by `jsesh-js/packages/core/src/parser/lexer.ts`.
//!
//! As in the Java `mdwlexer`, the **longest match wins**, and on a tie the
//! token type declared first (its order is the one of `MdcTokenType`) wins.
//! The scanner has two states: `Initial`, and `Properties` for the arguments of
//! `%zone[...]`, `%tab[...]`, `%insert[...]`, `%stack(...)`-style constructs
//! and `{{...}}` sign groups.

use crate::parser::symbols::*;

/// Matcher signature: returns the match length at `pos`, if any.
type Matcher = fn(&[char], usize) -> Option<usize>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LexState {
    Initial,
    Properties,
}

/// Internal token types, in the same declaration order as the Java/TS
/// `MdcTokenType` (that order is the tie-break rule).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenType {
    // Initial state
    PageEnd,
    Semicolon,
    LineEnd,
    AbsoluteTab,
    Tab,
    HRuleThin,
    HRuleWide,
    AlphabeticText,
    Zone,
    Quadrat,
    Insert,
    Stack,
    HKern,
    VKern,
    Haplography,
    Lacuna,
    RunningHaplography,
    RunningLacuna,
    StartHieroglyphs,
    TextSuper,
    WordEndCandidate,
    SentenceEndCandidate,
    Separator,
    ShadingToggleLiteral,
    HashDashOrSpaces,
    HashAlone,
    ShadingOn,
    ShadingOff,
    ToggleRed,
    ToggleBlack,
    ToggleLacuna,
    ToggleLineLacuna,
    ToggleOmit,
    ToggleBlackRed,
    Shading,
    Colon,
    Star,
    OpenBrace,
    OldCartouchePlain,
    OldCartoucheTypedPart,
    OldCartoucheTyped,
    OldCartouchePart,
    CartoucheStartTypedPart,
    CartoucheStartTyped,
    CartoucheStartPart,
    CartoucheEndDefault,
    CartoucheEndTypedPart,
    CartoucheEndTyped,
    CartoucheEndPart,
    PhilErasedSignsBegin,
    PhilEditorSuperfluousBegin,
    PhilPreviouslyReadableBegin,
    PhilScribeAdditionBegin,
    PhilEditorAdditionBegin,
    PhilErasedSignsEnd,
    PhilEditorSuperfluousEnd,
    PhilPreviouslyReadableEnd,
    PhilScribeAdditionEnd,
    PhilEditorAdditionEnd,
    PhilMinorAdditionEnd,
    PhilMinorAdditionBegin,
    PhilDubiousEnd,
    PhilDubiousBegin,
    LParen,
    RParen,
    OverwriteDoubleHash,
    Amp,
    GrammarEquals,
    ModifierQuestion,
    ModifierR,
    ModifierGeneric,
    SignBacktick,
    SignRedPoint,
    SignBlackPoint,
    SignSmallText,
    SignCode,
    SignHalfSpace,
    SignFullSpace,
    SignFullShade,
    SignVerticalShade,
    SignQuarterShade,
    SignHorizontalShade,
    DoubleAmp,
    LigAfter,
    LigBefore,
    DoubleLeftCurly,
    // Properties state
    DoubleRightCurly,
    CloseBrace,
    Comma,
    Equal,
    PropertyInteger,
    PropertyIdentifier,
    // Both states
    Unknown,
}

impl TokenType {
    fn rank(self) -> u16 {
        self as u16
    }
}

// ---------------------------------------------------------------------------
// Character helpers
// ---------------------------------------------------------------------------

fn is_true_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '_')
}

/// `ESPSO` in the reference lexer: extra spacing characters allowed around
/// structural tokens.
fn is_espso(c: char) -> bool {
    is_true_space(c) || c == '-'
}

fn match_lit(chars: &[char], pos: usize, lit: &str) -> Option<usize> {
    let mut i = pos;
    for ch in lit.chars() {
        if chars.get(i) != Some(&ch) {
            return None;
        }
        i += 1;
    }
    Some(i - pos)
}

fn starts_with(chars: &[char], pos: usize, lit: &str) -> bool {
    match_lit(chars, pos, lit).is_some()
}

fn one_of(c: char, set: &str) -> bool {
    set.contains(c)
}

// ---------------------------------------------------------------------------
// Individual matchers (longest match is resolved by the rule table)
// ---------------------------------------------------------------------------

fn match_any_character(chars: &[char], pos: usize) -> Option<usize> {
    if pos < chars.len() {
        Some(1)
    } else {
        None
    }
}

fn match_page_end(chars: &[char], pos: usize) -> Option<usize> {
    if !starts_with(chars, pos, "!!") {
        return None;
    }
    let mut i = pos + 2;
    while i < chars.len() && is_espso(chars[i]) {
        i += 1;
    }
    Some(i - pos)
}

fn match_line_end(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) != Some(&'!') {
        return None;
    }
    let mut i = pos + 1;
    // Optional `=[0-9]+%` line-skip annotation.
    if chars.get(i) == Some(&'=') {
        let mut j = i + 1;
        let digits_start = j;
        while j < chars.len() && chars[j].is_ascii_digit() {
            j += 1;
        }
        if j > digits_start && chars.get(j) == Some(&'%') {
            i = j + 1;
        }
    }
    while i < chars.len() && is_espso(chars[i]) {
        i += 1;
    }
    Some(i - pos)
}

fn match_absolute_tab(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) != Some(&'?') {
        return None;
    }
    let mut i = pos + 1;
    let start = i;
    while i < chars.len() && chars[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        None
    } else {
        Some(i - pos)
    }
}

fn match_hrule(chars: &[char], pos: usize, kind: char) -> Option<usize> {
    if chars.get(pos) != Some(&'{') || chars.get(pos + 1) != Some(&kind) {
        return None;
    }
    let mut i = pos + 2;
    let start = i;
    while i < chars.len() && chars[i].is_ascii_digit() {
        i += 1;
    }
    if i == start || chars.get(i) != Some(&',') {
        return None;
    }
    i += 1;
    let start = i;
    while i < chars.len() && chars[i].is_ascii_digit() {
        i += 1;
    }
    if i == start || chars.get(i) != Some(&'}') {
        return None;
    }
    Some(i + 1 - pos)
}

fn m_hrule_thin(chars: &[char], pos: usize) -> Option<usize> {
    match_hrule(chars, pos, 'l')
}

fn m_hrule_wide(chars: &[char], pos: usize) -> Option<usize> {
    match_hrule(chars, pos, 'L')
}

/// `"+"[a-rt-z+](\+|[^+]|"+"[^a-z+])*`.
fn match_alphabetic_text(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) != Some(&'+') {
        return None;
    }
    let start = *chars.get(pos + 1)?;
    // `[a-rt-z+]`: lowercase letters except 's', or '+'.
    // Note: start='s' is handled separately (as StartHieroglyphs).
    if !((start.is_ascii_lowercase() && start != 's') || start == '+') {
        return None;
    }
    let mut i = pos + 2;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && chars.get(i + 1) == Some(&'+') {
            i += 2;
        } else if c != '+' {
            i += 1;
        } else if i + 1 < chars.len() && !(chars[i + 1].is_ascii_lowercase() || chars[i + 1] == '+')
        {
            // '+' not followed by lowercase/+ => consume as content
            i += 2;
        } else {
            break;
        }
    }
    Some(i - pos)
}

fn count_dots(chars: &[char], pos: usize) -> usize {
    let mut n = 0;
    while chars.get(pos + n) == Some(&'.') {
        n += 1;
    }
    n
}

/// Tail of a legacy running line: `("-" dots ("-" dots)*)? "-" mark`, with
/// `dots` matching one or two dots.
fn running_line_tail(chars: &[char], i: usize, mark: char) -> Option<usize> {
    if chars.get(i) == Some(&'-') && chars.get(i + 1) == Some(&mark) {
        return Some(i + 2);
    }
    if chars.get(i) == Some(&'-') {
        for dots in [2usize, 1] {
            if count_dots(chars, i + 1) >= dots {
                if let Some(end) = running_line_tail(chars, i + 1 + dots, mark) {
                    return Some(end);
                }
            }
        }
    }
    None
}

/// Legacy running haplography (`^-..-^`) or lacuna (`?-..-?`).
fn match_running_line(chars: &[char], pos: usize, mark: char) -> Option<usize> {
    if chars.get(pos) != Some(&mark) || chars.get(pos + 1) != Some(&'-') {
        return None;
    }
    for dots in [2usize, 1] {
        if count_dots(chars, pos + 2) >= dots {
            if let Some(end) = running_line_tail(chars, pos + 2 + dots, mark) {
                return Some(end - pos);
            }
        }
    }
    None
}

fn m_running_haplography(chars: &[char], pos: usize) -> Option<usize> {
    match_running_line(chars, pos, '^')
}

fn m_running_lacuna(chars: &[char], pos: usize) -> Option<usize> {
    match_running_line(chars, pos, '?')
}

/// `\|(?:[^-\\]|\\[\s\S])*\\?`.
fn match_text_super(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) != Some(&'|') {
        return None;
    }
    let mut i = pos + 1;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            if i + 1 < chars.len() {
                i += 2;
            } else {
                break;
            }
        } else if c != '-' {
            i += 1;
        } else {
            break;
        }
    }
    if chars.get(i) == Some(&'\\') {
        i += 1;
    }
    Some(i - pos)
}

/// `-${ESPSO}`.
fn match_separator(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) != Some(&'-') {
        return None;
    }
    let mut i = pos + 1;
    while i < chars.len() && is_espso(chars[i]) {
        i += 1;
    }
    Some(i - pos)
}

/// Match a semicolon as a separator token.
fn match_semicolon(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) == Some(&';') {
        Some(1)
    } else {
        None
    }
}

/// `-#-?`.
fn match_shading_toggle_literal(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) != Some(&'-') || chars.get(pos + 1) != Some(&'#') {
        return None;
    }
    let mut i = pos + 2;
    if chars.get(i) == Some(&'-') {
        i += 1;
    }
    Some(i - pos)
}

/// `#(?:-| +)`.
fn match_hash_dash_or_spaces(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) != Some(&'#') {
        return None;
    }
    let mut i = pos + 1;
    if chars.get(i) == Some(&'-') {
        return Some(i + 1 - pos);
    }
    let start = i;
    while i < chars.len() && chars[i] == ' ' {
        i += 1;
    }
    if i > start {
        Some(i - pos)
    } else {
        None
    }
}

fn m_shading_on(chars: &[char], pos: usize) -> Option<usize> {
    match_shading_on_off(chars, pos, 'b')
}

fn m_shading_off(chars: &[char], pos: usize) -> Option<usize> {
    match_shading_on_off(chars, pos, 'e')
}

/// `-?#b` or `-?#e`.
fn match_shading_on_off(chars: &[char], pos: usize, which: char) -> Option<usize> {
    let mut i = pos;
    if chars.get(i) == Some(&'-') {
        i += 1;
    }
    if chars.get(i) != Some(&'#') {
        return None;
    }
    i += 1;
    if chars.get(i) != Some(&which) {
        return None;
    }
    Some(i + 1 - pos)
}

/// `#1?2?3?4?`.
fn match_shading(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) != Some(&'#') {
        return None;
    }
    let mut i = pos + 1;
    for digit in ['1', '2', '3', '4'] {
        if chars.get(i) == Some(&digit) {
            i += 1;
        }
    }
    Some(i - pos)
}

fn match_old_cartouche_typed_part(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) != Some(&'<') {
        return None;
    }
    let a = *chars.get(pos + 1)?;
    let b = *chars.get(pos + 2)?;
    if one_of(a, "SFH") && one_of(b, "bme") {
        Some(3)
    } else {
        None
    }
}

thread_local! {
    /// Lex as JSesh 7.11 did? See [`with_jsesh_711_lexing`].
    static JSESH_711: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Run `f` with the lexer of JSesh 7.11, which didn't know the circular
/// enclosures (`<G`, `<g1`, `g>`...): there, `<G` is the start of a
/// cartouche followed by the sign `G`. Used by [`crate::mdc711`].
pub fn with_jsesh_711_lexing<T>(f: impl FnOnce() -> T) -> T {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            JSESH_711.with(|c| c.set(self.0));
        }
    }
    let _reset = Reset(JSESH_711.with(|c| c.replace(true)));
    f()
}

/// The letters of the typed enclosures (`<S`, `<s1`...).
fn typed_letters(upper: bool) -> &'static str {
    match (JSESH_711.with(|c| c.get()), upper) {
        (false, true) => "SFHG",
        (false, false) => "sfhg",
        (true, true) => "SFH",
        (true, false) => "sfh",
    }
}

fn match_old_cartouche_typed(chars: &[char], pos: usize) -> Option<usize> {
    let a = *chars.get(pos + 1)?;
    if chars.get(pos) == Some(&'<') && one_of(a, typed_letters(true)) {
        Some(2)
    } else {
        None
    }
}

fn match_old_cartouche_part(chars: &[char], pos: usize) -> Option<usize> {
    let a = *chars.get(pos + 1)?;
    if chars.get(pos) == Some(&'<') && one_of(a, "bme") {
        Some(2)
    } else {
        None
    }
}

fn match_cartouche_start_typed_part(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) != Some(&'<') {
        return None;
    }
    let a = *chars.get(pos + 1)?;
    let b = *chars.get(pos + 2)?;
    if one_of(a, typed_letters(false)) && one_of(b, "0123") {
        Some(3)
    } else {
        None
    }
}

fn match_cartouche_start_typed(chars: &[char], pos: usize) -> Option<usize> {
    let a = *chars.get(pos + 1)?;
    if chars.get(pos) == Some(&'<') && one_of(a, typed_letters(false)) {
        Some(2)
    } else {
        None
    }
}

fn match_cartouche_start_part(chars: &[char], pos: usize) -> Option<usize> {
    let a = *chars.get(pos + 1)?;
    if chars.get(pos) == Some(&'<') && one_of(a, "012") {
        Some(2)
    } else {
        None
    }
}

fn match_cartouche_end_typed_part(chars: &[char], pos: usize) -> Option<usize> {
    let a = *chars.get(pos)?;
    let b = *chars.get(pos + 1)?;
    if one_of(a, typed_letters(false)) && one_of(b, "0123") && chars.get(pos + 2) == Some(&'>') {
        Some(3)
    } else {
        None
    }
}

fn match_cartouche_end_typed(chars: &[char], pos: usize) -> Option<usize> {
    let a = *chars.get(pos)?;
    if one_of(a, typed_letters(false)) && chars.get(pos + 1) == Some(&'>') {
        Some(2)
    } else {
        None
    }
}

fn match_cartouche_end_part(chars: &[char], pos: usize) -> Option<usize> {
    let a = *chars.get(pos)?;
    if one_of(a, "012") && chars.get(pos + 1) == Some(&'>') {
        Some(2)
    } else {
        None
    }
}

/// `"\\[A-Za-z]*[0-9]*"` (generic sign modifier).
fn match_modifier_generic(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) != Some(&'\\') {
        return None;
    }
    let mut i = pos + 1;
    while i < chars.len() && chars[i].is_ascii_alphabetic() {
        i += 1;
    }
    while i < chars.len() && chars[i].is_ascii_digit() {
        i += 1;
    }
    Some(i - pos)
}

/// `\\R-?[0-9]*` (rotation modifier).
fn match_modifier_r(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) != Some(&'\\') || chars.get(pos + 1) != Some(&'R') {
        return None;
    }
    let mut i = pos + 2;
    if chars.get(i) == Some(&'-') {
        i += 1;
    }
    while i < chars.len() && chars[i].is_ascii_digit() {
        i += 1;
    }
    Some(i - pos)
}

fn m_modifier_r(chars: &[char], pos: usize) -> Option<usize> {
    match_modifier_r(chars, pos)
}

fn m_modifier_generic(chars: &[char], pos: usize) -> Option<usize> {
    match_modifier_generic(chars, pos)
}

/// `"(?:[^"\\\]]|\\.)*"`.
fn match_sign_small_text(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) != Some(&'"') {
        return None;
    }
    let mut i = pos + 1;
    loop {
        let c = *chars.get(i)?;
        if c == '"' {
            return Some(i + 1 - pos);
        }
        if c == '\\' {
            if i + 1 >= chars.len() {
                return None;
            }
            i += 2;
        } else if c != ']' {
            i += 1;
        } else {
            return None;
        }
    }
}

/// `(?:[A-Z]|Aa)[0-9]+A*`.
fn match_gardiner_code(chars: &[char], pos: usize) -> Option<usize> {
    if let Some(len) = match_gardiner_upper(chars, pos) {
        return Some(len);
    }
    match_gardiner_aa(chars, pos)
}

fn match_gardiner_upper(chars: &[char], pos: usize) -> Option<usize> {
    let c = *chars.get(pos)?;
    if !c.is_ascii_uppercase() {
        return None;
    }
    let mut i = pos + 1;
    let start = i;
    while i < chars.len() && chars[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return None;
    }
    while i < chars.len() && chars[i] == 'A' {
        i += 1;
    }
    Some(i - pos)
}

fn match_gardiner_aa(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) != Some(&'A') || chars.get(pos + 1) != Some(&'a') {
        return None;
    }
    let mut i = pos + 2;
    let start = i;
    while i < chars.len() && chars[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return None;
    }
    while i < chars.len() && chars[i] == 'A' {
        i += 1;
    }
    Some(i - pos)
}

/// `[@a-zA-Z0-9]+`.
fn match_word_code(chars: &[char], pos: usize) -> Option<usize> {
    let mut i = pos;
    while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '@') {
        i += 1;
    }
    if i > pos {
        Some(i - pos)
    } else {
        None
    }
}

/// `@.`.
fn match_at_any(chars: &[char], pos: usize) -> Option<usize> {
    if chars.get(pos) == Some(&'@') && pos + 1 < chars.len() {
        Some(2)
    } else {
        None
    }
}

/// `longestOf((?:[A-Z]|Aa)[0-9]+A*, [@a-zA-Z0-9]+, @.)`.
fn match_sign_code(chars: &[char], pos: usize) -> Option<usize> {
    let mut best = 0;
    if let Some(len) = match_gardiner_code(chars, pos) {
        best = best.max(len);
    }
    if let Some(len) = match_word_code(chars, pos) {
        best = best.max(len);
    }
    if let Some(len) = match_at_any(chars, pos) {
        best = best.max(len);
    }
    if best > 0 {
        Some(best)
    } else {
        None
    }
}

/// `[A-Za-z_][A-Za-z0-9_]*`.
fn match_property_identifier(chars: &[char], pos: usize) -> Option<usize> {
    let c = *chars.get(pos)?;
    if !(c.is_ascii_alphabetic() || c == '_') {
        return None;
    }
    let mut i = pos + 1;
    while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
        i += 1;
    }
    Some(i - pos)
}

fn match_property_integer(chars: &[char], pos: usize) -> Option<usize> {
    let mut i = pos;
    while i < chars.len() && chars[i].is_ascii_digit() {
        i += 1;
    }
    if i > pos {
        Some(i - pos)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Literal matchers
// ---------------------------------------------------------------------------

macro_rules! lit_fn {
    ($name:ident, $lit:expr) => {
        fn $name(chars: &[char], pos: usize) -> Option<usize> {
            match_lit(chars, pos, $lit)
        }
    };
}

lit_fn!(m_zone, "%zone");
lit_fn!(m_tab, "%tab");
lit_fn!(m_quadrat, "%quadrat");
lit_fn!(m_insert, "%insert");
lit_fn!(m_stack, "%stack");
lit_fn!(m_hkern, "%hkern");
lit_fn!(m_vkern, "%vkern");
lit_fn!(m_haplography, "%haplography");
lit_fn!(m_lacuna, "%lacuna");
lit_fn!(m_start_hieroglyphs, "+s");
lit_fn!(m_hash_alone, "#");
lit_fn!(m_toggle_red, "$r");
lit_fn!(m_toggle_black, "$b");
lit_fn!(m_toggle_lacuna, "?");
lit_fn!(m_toggle_line_lacuna, "??");
lit_fn!(m_toggle_omit, "^");
lit_fn!(m_toggle_black_red, "$");
lit_fn!(m_colon, ":");
lit_fn!(m_star, "*");
lit_fn!(m_open_brace, "[");
lit_fn!(m_old_cartouche_plain, "<");
lit_fn!(m_cartouche_end_default, ">");
lit_fn!(m_phil_erased_begin, "[[");
lit_fn!(m_phil_editor_superfluous_begin, "[{");
lit_fn!(m_phil_previously_readable_begin, "[\"");
lit_fn!(m_phil_scribe_addition_begin, "['");
lit_fn!(m_phil_editor_addition_begin, "[&");
lit_fn!(m_phil_erased_end, "]]");
lit_fn!(m_phil_editor_superfluous_end, "}]");
lit_fn!(m_phil_previously_readable_end, "\"]");
lit_fn!(m_phil_scribe_addition_end, "']");
lit_fn!(m_phil_editor_addition_end, "&]");
lit_fn!(m_phil_minor_addition_end, ")]");
lit_fn!(m_phil_minor_addition_begin, "[(");
lit_fn!(m_phil_dubious_end, "?]");
lit_fn!(m_phil_dubious_begin, "[?");
lit_fn!(m_lparen, "(");
lit_fn!(m_rparen, ")");
lit_fn!(m_overwrite_double_hash, "##");
lit_fn!(m_amp, "&");
lit_fn!(m_grammar_equals, "=");
lit_fn!(m_modifier_question, "\\?");
lit_fn!(m_sign_backtick, "`");
lit_fn!(m_sign_red_point, "o");
lit_fn!(m_sign_black_point, "O");
lit_fn!(m_sign_half_space, ".");
lit_fn!(m_sign_full_space, "..");
lit_fn!(m_sign_full_shade, "//");
lit_fn!(m_sign_vertical_shade, "v/");
lit_fn!(m_sign_quarter_shade, "/");
lit_fn!(m_sign_horizontal_shade, "h/");
lit_fn!(m_lig_after, "&&&");
lit_fn!(m_double_left_curly, "{{");
lit_fn!(m_double_right_curly, "}}");
lit_fn!(m_close_brace, "]");
lit_fn!(m_comma, ",");
lit_fn!(m_equal, "=");
lit_fn!(m_double_amp_and, "&&");
lit_fn!(m_double_amp_star, "**");
lit_fn!(m_lig_before_3, "^^^");
lit_fn!(m_lig_before_2, "^^");

// ---------------------------------------------------------------------------
// Rule tables
// ---------------------------------------------------------------------------

static INITIAL_RULES: &[(TokenType, Matcher)] = &[
    (TokenType::PageEnd, match_page_end),
    (TokenType::LineEnd, match_line_end),
    (TokenType::AbsoluteTab, match_absolute_tab),
    (TokenType::HRuleThin, m_hrule_thin),
    (TokenType::HRuleWide, m_hrule_wide),
    (TokenType::AlphabeticText, match_alphabetic_text),
    (TokenType::Zone, m_zone),
    (TokenType::Tab, m_tab),
    (TokenType::Quadrat, m_quadrat),
    (TokenType::Insert, m_insert),
    (TokenType::Stack, m_stack),
    (TokenType::HKern, m_hkern),
    (TokenType::VKern, m_vkern),
    (TokenType::Haplography, m_haplography),
    (TokenType::Lacuna, m_lacuna),
    (TokenType::RunningHaplography, m_running_haplography),
    (TokenType::RunningLacuna, m_running_lacuna),
    (TokenType::StartHieroglyphs, m_start_hieroglyphs),
    (TokenType::TextSuper, match_text_super),
    (TokenType::WordEndCandidate, |c, p| {
        if c.get(p).copied().is_some_and(is_true_space) {
            Some(1)
        } else {
            None
        }
    }),
    (TokenType::SentenceEndCandidate, match_sentence_end),
    (TokenType::Separator, match_separator),
    (TokenType::Semicolon, match_semicolon),
    (
        TokenType::ShadingToggleLiteral,
        match_shading_toggle_literal,
    ),
    (TokenType::HashDashOrSpaces, match_hash_dash_or_spaces),
    (TokenType::HashAlone, m_hash_alone),
    (TokenType::ShadingOn, m_shading_on),
    (TokenType::ShadingOff, m_shading_off),
    (TokenType::ToggleRed, m_toggle_red),
    (TokenType::ToggleBlack, m_toggle_black),
    (TokenType::ToggleLacuna, m_toggle_lacuna),
    (TokenType::ToggleLineLacuna, m_toggle_line_lacuna),
    (TokenType::ToggleOmit, m_toggle_omit),
    (TokenType::ToggleBlackRed, m_toggle_black_red),
    (TokenType::Shading, match_shading),
    (TokenType::Colon, m_colon),
    (TokenType::Star, m_star),
    (TokenType::OpenBrace, m_open_brace),
    (TokenType::OldCartouchePlain, m_old_cartouche_plain),
    (
        TokenType::OldCartoucheTypedPart,
        match_old_cartouche_typed_part,
    ),
    (TokenType::OldCartoucheTyped, match_old_cartouche_typed),
    (TokenType::OldCartouchePart, match_old_cartouche_part),
    (
        TokenType::CartoucheStartTypedPart,
        match_cartouche_start_typed_part,
    ),
    (TokenType::CartoucheStartTyped, match_cartouche_start_typed),
    (TokenType::CartoucheStartPart, match_cartouche_start_part),
    (TokenType::CartoucheEndDefault, m_cartouche_end_default),
    (
        TokenType::CartoucheEndTypedPart,
        match_cartouche_end_typed_part,
    ),
    (TokenType::CartoucheEndTyped, match_cartouche_end_typed),
    (TokenType::CartoucheEndPart, match_cartouche_end_part),
    (TokenType::PhilErasedSignsBegin, m_phil_erased_begin),
    (
        TokenType::PhilEditorSuperfluousBegin,
        m_phil_editor_superfluous_begin,
    ),
    (
        TokenType::PhilPreviouslyReadableBegin,
        m_phil_previously_readable_begin,
    ),
    (
        TokenType::PhilScribeAdditionBegin,
        m_phil_scribe_addition_begin,
    ),
    (
        TokenType::PhilEditorAdditionBegin,
        m_phil_editor_addition_begin,
    ),
    (TokenType::PhilErasedSignsEnd, m_phil_erased_end),
    (
        TokenType::PhilEditorSuperfluousEnd,
        m_phil_editor_superfluous_end,
    ),
    (
        TokenType::PhilPreviouslyReadableEnd,
        m_phil_previously_readable_end,
    ),
    (TokenType::PhilScribeAdditionEnd, m_phil_scribe_addition_end),
    (TokenType::PhilEditorAdditionEnd, m_phil_editor_addition_end),
    (TokenType::PhilMinorAdditionEnd, m_phil_minor_addition_end),
    (
        TokenType::PhilMinorAdditionBegin,
        m_phil_minor_addition_begin,
    ),
    (TokenType::PhilDubiousEnd, m_phil_dubious_end),
    (TokenType::PhilDubiousBegin, m_phil_dubious_begin),
    (TokenType::LParen, m_lparen),
    (TokenType::RParen, m_rparen),
    (TokenType::OverwriteDoubleHash, m_overwrite_double_hash),
    (TokenType::Amp, m_amp),
    (TokenType::GrammarEquals, m_grammar_equals),
    (TokenType::ModifierQuestion, m_modifier_question),
    (TokenType::ModifierR, m_modifier_r),
    (TokenType::ModifierGeneric, m_modifier_generic),
    (TokenType::SignBacktick, m_sign_backtick),
    (TokenType::SignRedPoint, m_sign_red_point),
    (TokenType::SignBlackPoint, m_sign_black_point),
    (TokenType::SignSmallText, match_sign_small_text),
    (TokenType::SignCode, match_sign_code),
    (TokenType::SignHalfSpace, m_sign_half_space),
    (TokenType::SignFullSpace, m_sign_full_space),
    (TokenType::SignFullShade, m_sign_full_shade),
    (TokenType::SignVerticalShade, m_sign_vertical_shade),
    (TokenType::SignQuarterShade, m_sign_quarter_shade),
    (TokenType::SignHorizontalShade, m_sign_horizontal_shade),
    (TokenType::DoubleAmp, m_double_amp_and),
    (TokenType::DoubleAmp, m_double_amp_star),
    (TokenType::LigAfter, m_lig_after),
    (TokenType::LigBefore, m_lig_before_3),
    (TokenType::LigBefore, m_lig_before_2),
    (TokenType::DoubleLeftCurly, m_double_left_curly),
    (TokenType::Unknown, match_any_character),
    (TokenType::Comma, m_comma),
];

static PROPERTIES_RULES: &[(TokenType, Matcher)] = &[
    (TokenType::DoubleRightCurly, m_double_right_curly),
    (TokenType::CloseBrace, m_close_brace),
    (TokenType::Comma, m_comma),
    (TokenType::Equal, m_equal),
    (TokenType::PropertyInteger, match_property_integer),
    (TokenType::PropertyIdentifier, match_property_identifier),
    (TokenType::Unknown, match_any_character),
];

/// `(?:TRUESPACE TRUESPACE)+`: runs of two or more true spaces, matched by
/// pairs (the trailing odd character is left for the word-end rule).
fn match_sentence_end(chars: &[char], pos: usize) -> Option<usize> {
    let mut i = pos;
    while i + 1 < chars.len() && is_true_space(chars[i]) && is_true_space(chars[i + 1]) {
        i += 2;
    }
    if i > pos {
        Some(i - pos)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// The scanner
// ---------------------------------------------------------------------------

/// A stateful scanner for MdC source text.
///
/// Port of `jsesh.parser.lexer.MdcLexer`: call [`MdcLexer::next_symbol`]
/// repeatedly to obtain the symbol stream.
pub struct MdcLexer {
    chars: Vec<char>,
    pos: usize,
    state: LexState,
    /// Are philological brackets (`[[...]]` and friends) treated as plain signs?
    pub philology_as_signs: bool,
    /// Is a run of whitespace right now significant (word/sentence end)?
    expect_space: bool,
    /// Did the last emitted symbol denote a sign, making a following `#`
    /// an overwrite?
    just_after_sign: bool,
}

impl MdcLexer {
    pub fn new(source: &str) -> Self {
        MdcLexer {
            chars: source.chars().collect(),
            pos: 0,
            state: LexState::Initial,
            philology_as_signs: false,
            expect_space: false,
            just_after_sign: false,
        }
    }

    /// The code-point offset where the next symbol starts.
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Read the next symbol, or `None` at end of input.
    pub fn next_symbol(&mut self) -> Option<MdcSymbol> {
        loop {
            let (token_type, text, start) = self.next_token()?;
            if let Some(mut symbol) = self.interpret(token_type, &text, start) {
                // `interpret` leaves the text empty: the token's own string
                // is moved in, rather than copied.
                symbol.text = text;
                self.fix_expect(&symbol);
                return Some(symbol);
            }
        }
    }

    fn next_token(&mut self) -> Option<(TokenType, String, usize)> {
        if self.state == LexState::Properties {
            while self.pos < self.chars.len()
                && matches!(self.chars[self.pos], ' ' | '\t' | '\n' | '\r')
            {
                self.pos += 1;
            }
        }
        if self.pos >= self.chars.len() {
            return None;
        }
        let rules: &[(TokenType, Matcher)] = match self.state {
            LexState::Initial => INITIAL_RULES,
            LexState::Properties => PROPERTIES_RULES,
        };
        let mut best: Option<(TokenType, usize)> = None;
        for &(token_type, matcher) in rules {
            if let Some(len) = matcher(&self.chars, self.pos) {
                if len > 0 {
                    best = Some(match best {
                        None => (token_type, len),
                        Some((best_type, best_len)) => {
                            if len > best_len
                                || (len == best_len && token_type.rank() < best_type.rank())
                            {
                                (token_type, len)
                            } else {
                                (best_type, best_len)
                            }
                        }
                    });
                }
            }
        }
        let (token_type, len) = best?;
        let start = self.pos;
        self.pos += len;
        match token_type {
            TokenType::OpenBrace | TokenType::DoubleLeftCurly => self.state = LexState::Properties,
            TokenType::DoubleRightCurly | TokenType::CloseBrace => self.state = LexState::Initial,
            _ => {}
        }
        Some((
            token_type,
            self.chars[start..self.pos].iter().collect(),
            start,
        ))
    }

    /// Track whether the following whitespace is significant and whether `#`
    /// means overwrite.
    fn fix_expect(&mut self, symbol: &MdcSymbol) {
        self.expect_space = matches!(
            symbol.code,
            MdcSymbolCode::Hieroglyph | MdcSymbolCode::Modifier | MdcSymbolCode::DoubleRightCurly
        );
        self.just_after_sign = symbol.code == MdcSymbolCode::Hieroglyph;
    }

    fn interpret(&self, token_type: TokenType, text: &str, start: usize) -> Option<MdcSymbol> {
        let symbol = |code: MdcSymbolCode, value: SymbolValue| MdcSymbol {
            code,
            value,
            text: String::new(),
            position: start,
        };
        let sign =
            |subtype: SignSubType| symbol(MdcSymbolCode::Hieroglyph, SymbolValue::Sign(subtype));
        let plain = |subtype: PlainSignSubType| sign(SignSubType::Plain(subtype));
        let toggle = |kind: ToggleType| symbol(MdcSymbolCode::Toggle, SymbolValue::Toggle(kind));
        let character =
            |index: usize, fallback: char| text.chars().nth(index).unwrap_or(fallback);
        let digit = |index: usize| character(index, '0') as u8 - b'0';

        let result = match token_type {
            TokenType::PageEnd => symbol(MdcSymbolCode::PageEnd, SymbolValue::None),
            TokenType::LineEnd => symbol(
                MdcSymbolCode::LineEnd,
                SymbolValue::LineSkip(extract_line_skip(text)),
            ),
            TokenType::AbsoluteTab => symbol(
                MdcSymbolCode::AbsoluteTab,
                SymbolValue::Integer(parse_i32(&text[1..])),
            ),
            TokenType::HRuleThin => symbol(
                MdcSymbolCode::HRule,
                SymbolValue::HRule(parse_hrule('l', text)),
            ),
            TokenType::HRuleWide => symbol(
                MdcSymbolCode::HRule,
                SymbolValue::HRule(parse_hrule('L', text)),
            ),
            TokenType::AlphabeticText => symbol(
                MdcSymbolCode::Text,
                SymbolValue::Alphabetic(parse_alphabetic_text(text)),
            ),
            TokenType::Zone => symbol(MdcSymbolCode::Zone, SymbolValue::None),
            TokenType::Tab => symbol(MdcSymbolCode::Tab, SymbolValue::None),
            TokenType::Quadrat => symbol(MdcSymbolCode::Quadrat, SymbolValue::None),
            TokenType::Insert => symbol(MdcSymbolCode::Insert, SymbolValue::None),
            TokenType::Stack => symbol(MdcSymbolCode::Stack, SymbolValue::None),
            TokenType::HKern => symbol(MdcSymbolCode::HKern, SymbolValue::None),
            TokenType::VKern => symbol(MdcSymbolCode::VKern, SymbolValue::None),
            TokenType::Haplography => symbol(MdcSymbolCode::Haplography, SymbolValue::None),
            TokenType::Lacuna => symbol(MdcSymbolCode::Lacuna, SymbolValue::None),
            TokenType::RunningHaplography => symbol(
                MdcSymbolCode::Haplography,
                SymbolValue::Size(running_line_size(text)),
            ),
            TokenType::RunningLacuna => symbol(
                MdcSymbolCode::Lacuna,
                SymbolValue::Size(running_line_size(text)),
            ),
            TokenType::StartHieroglyphs => {
                symbol(MdcSymbolCode::StartHieroglyphs, SymbolValue::None)
            }
            TokenType::TextSuper => symbol(
                MdcSymbolCode::TextSuper,
                SymbolValue::TextSuper(text.chars().skip(1).collect()),
            ),
            TokenType::WordEndCandidate => {
                if self.expect_space {
                    symbol(MdcSymbolCode::WordEnd, SymbolValue::None)
                } else {
                    return None;
                }
            }
            TokenType::SentenceEndCandidate => {
                if self.expect_space {
                    symbol(MdcSymbolCode::SentenceEnd, SymbolValue::None)
                } else {
                    return None;
                }
            }
            TokenType::Separator => symbol(MdcSymbolCode::Separator, SymbolValue::None),
            TokenType::Semicolon => symbol(MdcSymbolCode::Separator, SymbolValue::None),
            TokenType::ShadingToggleLiteral => toggle(ToggleType::ShadingToggle),
            TokenType::HashDashOrSpaces => {
                if self.just_after_sign {
                    symbol(
                        MdcSymbolCode::Shading,
                        SymbolValue::Shading("#1234".to_string()),
                    )
                } else {
                    toggle(ToggleType::ShadingToggle)
                }
            }
            TokenType::HashAlone => {
                if self.just_after_sign {
                    symbol(MdcSymbolCode::Overwrite, SymbolValue::None)
                } else {
                    toggle(ToggleType::ShadingToggle)
                }
            }
            TokenType::ShadingOn => toggle(ToggleType::ShadingOn),
            TokenType::ShadingOff => toggle(ToggleType::ShadingOff),
            TokenType::ToggleRed => toggle(ToggleType::Red),
            TokenType::ToggleBlack => toggle(ToggleType::Black),
            TokenType::ToggleLacuna => toggle(ToggleType::Lacuna),
            TokenType::ToggleLineLacuna => toggle(ToggleType::LineLacuna),
            TokenType::ToggleOmit => toggle(ToggleType::Omit),
            TokenType::ToggleBlackRed => toggle(ToggleType::BlackRed),
            TokenType::Shading => symbol(
                MdcSymbolCode::Shading,
                SymbolValue::Shading(text.to_string()),
            ),
            TokenType::Colon => symbol(MdcSymbolCode::Colon, SymbolValue::None),
            TokenType::Star => symbol(MdcSymbolCode::Star, SymbolValue::None),
            TokenType::OpenBrace => symbol(MdcSymbolCode::OpenBrace, SymbolValue::None),
            TokenType::OldCartouchePlain => symbol(
                MdcSymbolCode::BeginOldCartouche,
                SymbolValue::OldCartouche(OldCartoucheValue {
                    code: 'c',
                    part: 'a',
                }),
            ),
            TokenType::OldCartoucheTypedPart => symbol(
                MdcSymbolCode::BeginOldCartouche,
                SymbolValue::OldCartouche(OldCartoucheValue {
                    code: character(1, 'c'),
                    part: character(2, 'a'),
                }),
            ),
            TokenType::OldCartoucheTyped => symbol(
                MdcSymbolCode::BeginOldCartouche,
                SymbolValue::OldCartouche(OldCartoucheValue {
                    code: character(1, 'c'),
                    part: 'a',
                }),
            ),
            TokenType::OldCartouchePart => symbol(
                MdcSymbolCode::BeginOldCartouche,
                SymbolValue::OldCartouche(OldCartoucheValue {
                    code: 'c',
                    part: character(1, 'a'),
                }),
            ),
            TokenType::CartoucheStartTypedPart => symbol(
                MdcSymbolCode::BeginCartouche,
                SymbolValue::Cartouche(CartoucheValue {
                    type_code: character(1, 'c'),
                    part: digit(2),
                }),
            ),
            TokenType::CartoucheStartTyped => symbol(
                MdcSymbolCode::BeginCartouche,
                SymbolValue::Cartouche(CartoucheValue {
                    type_code: character(1, 'c'),
                    part: 1,
                }),
            ),
            TokenType::CartoucheStartPart => symbol(
                MdcSymbolCode::BeginCartouche,
                SymbolValue::Cartouche(CartoucheValue {
                    type_code: 'c',
                    part: digit(1),
                }),
            ),
            TokenType::CartoucheEndDefault => symbol(
                MdcSymbolCode::EndCartouche,
                SymbolValue::Cartouche(CartoucheValue {
                    type_code: 'c',
                    part: 2,
                }),
            ),
            TokenType::CartoucheEndTypedPart => symbol(
                MdcSymbolCode::EndCartouche,
                SymbolValue::Cartouche(CartoucheValue {
                    type_code: character(0, 'c'),
                    part: digit(1),
                }),
            ),
            TokenType::CartoucheEndTyped => symbol(
                MdcSymbolCode::EndCartouche,
                SymbolValue::Cartouche(CartoucheValue {
                    type_code: character(0, 'c'),
                    part: 2,
                }),
            ),
            TokenType::CartoucheEndPart => symbol(
                MdcSymbolCode::EndCartouche,
                SymbolValue::Cartouche(CartoucheValue {
                    type_code: 'c',
                    part: digit(0),
                }),
            ),
            TokenType::PhilErasedSignsBegin => {
                self.philology(PhilologyKind::ErasedSigns, true, text, start)
            }
            TokenType::PhilErasedSignsEnd => {
                self.philology(PhilologyKind::ErasedSigns, false, text, start)
            }
            TokenType::PhilEditorSuperfluousBegin => {
                self.philology(PhilologyKind::EditorSuperfluous, true, text, start)
            }
            TokenType::PhilEditorSuperfluousEnd => {
                self.philology(PhilologyKind::EditorSuperfluous, false, text, start)
            }
            TokenType::PhilPreviouslyReadableBegin => {
                self.philology(PhilologyKind::PreviouslyReadable, true, text, start)
            }
            TokenType::PhilPreviouslyReadableEnd => {
                self.philology(PhilologyKind::PreviouslyReadable, false, text, start)
            }
            TokenType::PhilScribeAdditionBegin => {
                self.philology(PhilologyKind::ScribeAddition, true, text, start)
            }
            TokenType::PhilScribeAdditionEnd => {
                self.philology(PhilologyKind::ScribeAddition, false, text, start)
            }
            TokenType::PhilEditorAdditionBegin => {
                self.philology(PhilologyKind::EditorAddition, true, text, start)
            }
            TokenType::PhilEditorAdditionEnd => {
                self.philology(PhilologyKind::EditorAddition, false, text, start)
            }
            TokenType::PhilMinorAdditionBegin => {
                self.philology(PhilologyKind::MinorAddition, true, text, start)
            }
            TokenType::PhilMinorAdditionEnd => {
                self.philology(PhilologyKind::MinorAddition, false, text, start)
            }
            TokenType::PhilDubiousBegin => {
                self.philology(PhilologyKind::Dubious, true, text, start)
            }
            TokenType::PhilDubiousEnd => self.philology(PhilologyKind::Dubious, false, text, start),
            TokenType::LParen => symbol(MdcSymbolCode::LParen, SymbolValue::None),
            TokenType::RParen => symbol(MdcSymbolCode::RParen, SymbolValue::None),
            TokenType::OverwriteDoubleHash => symbol(MdcSymbolCode::Overwrite, SymbolValue::None),
            TokenType::Amp => symbol(MdcSymbolCode::Amp, SymbolValue::None),
            TokenType::GrammarEquals => symbol(MdcSymbolCode::Grammar, SymbolValue::None),
            TokenType::ModifierQuestion | TokenType::ModifierR | TokenType::ModifierGeneric => {
                symbol(
                    MdcSymbolCode::Modifier,
                    SymbolValue::Modifier(parse_modifier(text)),
                )
            }
            TokenType::SignBacktick | TokenType::SignCode => plain(PlainSignSubType::MdcCode),
            TokenType::SignRedPoint => plain(PlainSignSubType::RedPoint),
            TokenType::SignBlackPoint => plain(PlainSignSubType::BlackPoint),
            TokenType::SignSmallText => plain(PlainSignSubType::SmallText),
            TokenType::SignHalfSpace => plain(PlainSignSubType::HalfSpace),
            TokenType::SignFullSpace => plain(PlainSignSubType::FullSpace),
            TokenType::SignFullShade => plain(PlainSignSubType::FullShade),
            TokenType::SignVerticalShade => plain(PlainSignSubType::VerticalShade),
            TokenType::SignQuarterShade => plain(PlainSignSubType::QuarterShade),
            TokenType::SignHorizontalShade => plain(PlainSignSubType::HorizontalShade),
            TokenType::DoubleAmp => symbol(MdcSymbolCode::DoubleAmp, SymbolValue::None),
            TokenType::LigAfter => symbol(MdcSymbolCode::LigAfter, SymbolValue::None),
            TokenType::LigBefore => symbol(MdcSymbolCode::LigBefore, SymbolValue::None),
            TokenType::DoubleLeftCurly => symbol(MdcSymbolCode::DoubleLeftCurly, SymbolValue::None),
            TokenType::DoubleRightCurly => {
                symbol(MdcSymbolCode::DoubleRightCurly, SymbolValue::None)
            }
            TokenType::CloseBrace => symbol(MdcSymbolCode::CloseBrace, SymbolValue::None),
            TokenType::Comma => symbol(MdcSymbolCode::Comma, SymbolValue::None),
            TokenType::Equal => symbol(MdcSymbolCode::Equal, SymbolValue::None),
            TokenType::PropertyInteger => symbol(
                MdcSymbolCode::Integer,
                SymbolValue::Integer(parse_i32(text)),
            ),
            TokenType::PropertyIdentifier => symbol(
                MdcSymbolCode::Identifier,
                SymbolValue::Identifier(text.to_string()),
            ),
            TokenType::Unknown => symbol(
                MdcSymbolCode::Unknown,
                SymbolValue::Unknown(text.to_string()),
            ),
        };
        Some(result)
    }

    fn philology(&self, kind: PhilologyKind, begin: bool, _text: &str, start: usize) -> MdcSymbol {
        if self.philology_as_signs {
            MdcSymbol {
                code: MdcSymbolCode::Hieroglyph,
                value: SymbolValue::Sign(SignSubType::Philology(PhilologySignSubType {
                    node_type: "Philology".to_string(),
                    kind,
                    begin,
                })),
                text: String::new(),
                position: start,
            }
        } else {
            MdcSymbol {
                code: if begin {
                    MdcSymbolCode::BeginPhil
                } else {
                    MdcSymbolCode::EndPhil
                },
                value: SymbolValue::Philology(kind),
                text: String::new(),
                position: start,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Value extraction helpers
// ---------------------------------------------------------------------------

fn parse_i32(text: &str) -> i32 {
    text.trim().parse().unwrap_or(0)
}

/// Percentage of normal line skip (`!=150%`), defaulting to 100.
fn extract_line_skip(text: &str) -> i32 {
    match text.find('=') {
        None => 100,
        Some(eq) => {
            let rest = &text[eq + 1..];
            let end = rest.find('%').unwrap_or(rest.len());
            rest[..end].parse().unwrap_or(100)
        }
    }
}

/// `{l<start>,<end>}` / `{L<start>,<end>}`.
fn parse_hrule(kind: char, text: &str) -> HRuleValue {
    let comma = text.find(',').unwrap_or(2.min(text.len()));
    let start = text.get(2..comma).and_then(|s| s.parse().ok()).unwrap_or(0);
    let end = text
        .get(comma + 1..)
        .and_then(|s| s.strip_suffix('}'))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    HRuleValue {
        line_type: kind,
        start,
        end,
    }
}

/// `name` is the letters (or `?`) right after the leading `\`, `value` the
/// optional trailing integer.
fn parse_modifier(text: &str) -> ModifierValue {
    let chars: Vec<char> = text.chars().collect();
    let mut end = 1;
    while end < chars.len() && (chars[end].is_alphabetic() || chars[end] == '?') {
        end += 1;
    }
    let name: String = chars.get(1..end).unwrap_or(&[]).iter().collect();
    let value = if end < chars.len() {
        chars[end..].iter().collect::<String>().parse().ok()
    } else {
        None
    };
    ModifierValue { name, value }
}

/// Resolve the `\+` and `\\` escapes of an alphabetic text block.
fn parse_alphabetic_text(text: &str) -> AlphabeticTextValue {
    let chars: Vec<char> = text.chars().collect();
    let code = chars.get(1).copied().unwrap_or('+');
    let body: String = if chars.len() > 2 {
        chars[2..].iter().collect()
    } else {
        String::new()
    };
    let body = body.replace("\\+", "+").replace("\\\\", "\\");
    AlphabeticTextValue { code, text: body }
}

/// The size of a legacy running line such as `^-..-..-^`: each dot is half a
/// quadrat, so `n` dots give `n * 50` percents.
fn running_line_size(text: &str) -> i32 {
    text.chars().filter(|c| *c == '.').count() as i32 * 50
}
