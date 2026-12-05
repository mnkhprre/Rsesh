//! Hand-written Manuel de Codage scanner: faithful Rust port of
//! `jsesh.parser.lexer.MdcLexer` / `jsesh-js/packages/core/src/parser/lexer.ts`.
//!
//! Supports INITIAL and PROPERTIES lexer states (`[key=val,...]` and `{{x,y,s}}`),
//! all `%` directives (`%zone`, `%quadrat`, `%insert`, `%stack`, `%hkern`, `%vkern`,
//! `%tab`, `%haplography`, `%lacuna`), legacy running annotations (`^-..-^`, `?-..-?`),
//! horizontal rules (`{l0,100}`, `{L0,100}`), absolute tabs (`?12`), superscripts (`|...-`),
//! old and new cartouches, philological brackets, shading masks, modifiers, and signs.

use crate::mdc::symbols::{
    MdcSymbol, MdcSymbolCode, PhilologyKind, PlainSignSubType, SignSubType, SymbolValue,
    ToggleType,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LexState {
    Initial,
    Properties,
}

pub struct MdcLexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    state: LexState,
    pub philology_as_signs: bool,
}

pub fn lex_mdc(input: &str) -> Vec<MdcSymbol> {
    let mut lexer = MdcLexer::new(input, true);
    let mut out = Vec::new();
    while let Some(sym) = lexer.next_symbol() {
        out.push(sym);
    }
    out.push(MdcSymbol {
        code: MdcSymbolCode::Eof,
        value: SymbolValue::None,
        text: String::new(),
        position: lexer.pos,
    });
    out
}

impl<'a> MdcLexer<'a> {
    pub fn new(src: &'a str, philology_as_signs: bool) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            state: LexState::Initial,
            philology_as_signs,
        }
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    fn starts_with(&self, lit: &str) -> bool {
        self.src[self.pos..].starts_with(lit)
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn skip_espso_len(&self, from: usize) -> usize {
        let mut i = from;
        while i < self.bytes.len() && matches!(self.bytes[i], b' ' | b'\t' | b'\n' | b'\r' | b'_' | b'-') {
            i += 1;
        }
        i - from
    }

    pub fn next_symbol(&mut self) -> Option<MdcSymbol> {
        loop {
            if self.pos >= self.bytes.len() {
                return None;
            }
            match self.state {
                LexState::Properties => {
                    if let Some(sym) = self.next_property_symbol() {
                        return Some(sym);
                    }
                }
                LexState::Initial => {
                    if let Some(sym) = self.next_initial_symbol() {
                        return Some(sym);
                    }
                }
            }
        }
    }

    fn next_property_symbol(&mut self) -> Option<MdcSymbol> {
        // Skip whitespace inside [...] or {{...}}
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
        if self.pos >= self.bytes.len() {
            return None;
        }
        let start = self.pos;
        if self.starts_with("}}") {
            self.pos += 2;
            self.state = LexState::Initial;
            return Some(MdcSymbol {
                code: MdcSymbolCode::DoubleRightCurly,
                value: SymbolValue::None,
                text: "}}".to_string(),
                position: start,
            });
        }
        let b = self.bytes[self.pos];
        match b {
            b']' => {
                self.pos += 1;
                self.state = LexState::Initial;
                Some(MdcSymbol {
                    code: MdcSymbolCode::CloseBrace,
                    value: SymbolValue::None,
                    text: "]".to_string(),
                    position: start,
                })
            }
            b',' => {
                self.pos += 1;
                Some(MdcSymbol {
                    code: MdcSymbolCode::Comma,
                    value: SymbolValue::None,
                    text: ",".to_string(),
                    position: start,
                })
            }
            b'=' => {
                self.pos += 1;
                Some(MdcSymbol {
                    code: MdcSymbolCode::Equal,
                    value: SymbolValue::None,
                    text: "=".to_string(),
                    position: start,
                })
            }
            b'-' | b'+' | b'0'..=b'9' => {
                let mut i = self.pos;
                if matches!(self.bytes[i], b'-' | b'+') {
                    i += 1;
                }
                let digits_start = i;
                while i < self.bytes.len() && self.bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i > digits_start {
                    let text = &self.src[start..i];
                    let val = text.parse::<i32>().unwrap_or(0);
                    self.pos = i;
                    return Some(MdcSymbol {
                        code: MdcSymbolCode::Integer,
                        value: SymbolValue::Int(val),
                        text: text.to_string(),
                        position: start,
                    });
                }
                self.pos += 1;
                Some(MdcSymbol {
                    code: MdcSymbolCode::Unknown,
                    value: SymbolValue::None,
                    text: self.src[start..self.pos].to_string(),
                    position: start,
                })
            }
            _ if b.is_ascii_alphabetic() || b == b'_' => {
                let mut i = self.pos;
                while i < self.bytes.len()
                    && (self.bytes[i].is_ascii_alphanumeric() || matches!(self.bytes[i], b'_' | b'-' | b'.'))
                {
                    i += 1;
                }
                let text = &self.src[start..i];
                self.pos = i;
                Some(MdcSymbol {
                    code: MdcSymbolCode::Identifier,
                    value: SymbolValue::Str(text.to_string()),
                    text: text.to_string(),
                    position: start,
                })
            }
            _ => {
                let ch = self.rest().chars().next().unwrap();
                self.pos += ch.len_utf8();
                Some(MdcSymbol {
                    code: MdcSymbolCode::Unknown,
                    value: SymbolValue::None,
                    text: ch.to_string(),
                    position: start,
                })
            }
        }
    }

    fn next_initial_symbol(&mut self) -> Option<MdcSymbol> {
        let start = self.pos;
        let b = self.bytes[self.pos];

        // Pure whitespace or underscores -> WordEnd / SentenceEnd / ignored leading space
        if matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'_') {
            let mut i = self.pos;
            let mut underscores = 0;
            while i < self.bytes.len() && matches!(self.bytes[i], b' ' | b'\t' | b'\n' | b'\r' | b'_') {
                if self.bytes[i] == b'_' {
                    underscores += 1;
                }
                i += 1;
            }
            let text = &self.src[start..i];
            self.pos = i;
            if underscores >= 2 {
                return Some(MdcSymbol {
                    code: MdcSymbolCode::SentenceEnd,
                    value: SymbolValue::None,
                    text: text.to_string(),
                    position: start,
                });
            }
            if underscores == 1 {
                return Some(MdcSymbol {
                    code: MdcSymbolCode::WordEnd,
                    value: SymbolValue::None,
                    text: text.to_string(),
                    position: start,
                });
            }
            return None;
        }

        // Page end `!!` or Line end `!` / `!=150%`
        if b == b'!' {
            if self.starts_with("!!") {
                let extra = self.skip_espso_len(start + 2);
                self.pos = start + 2 + extra;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::PageEnd,
                    value: SymbolValue::None,
                    text: self.src[start..self.pos].to_string(),
                    position: start,
                });
            }
            let mut i = start + 1;
            let mut skip = 100;
            if i < self.bytes.len() && self.bytes[i] == b'=' {
                i += 1;
                let num_start = i;
                while i < self.bytes.len() && self.bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i > num_start && i < self.bytes.len() && self.bytes[i] == b'%' {
                    skip = self.src[num_start..i].parse::<i32>().unwrap_or(100);
                    i += 1;
                } else {
                    i = start + 1;
                }
            }
            let extra = self.skip_espso_len(i);
            self.pos = i + extra;
            return Some(MdcSymbol {
                code: MdcSymbolCode::LineEnd,
                value: SymbolValue::Int(skip),
                text: self.src[start..self.pos].to_string(),
                position: start,
            });
        }

        // `%` directives
        if b == b'%' {
            let directives: &[(&str, MdcSymbolCode)] = &[
                ("%haplography", MdcSymbolCode::Haplography),
                ("%quadrat", MdcSymbolCode::Quadrat),
                ("%insert", MdcSymbolCode::Insert),
                ("%lacuna", MdcSymbolCode::Lacuna),
                ("%stack", MdcSymbolCode::Stack),
                ("%hkern", MdcSymbolCode::HKern),
                ("%vkern", MdcSymbolCode::VKern),
                ("%zone", MdcSymbolCode::Zone),
                ("%tab", MdcSymbolCode::Tab),
            ];
            for &(kw, code) in directives {
                if self.starts_with(kw) {
                    self.pos = start + kw.len();
                    return Some(MdcSymbol {
                        code,
                        value: SymbolValue::None,
                        text: kw.to_string(),
                        position: start,
                    });
                }
            }
        }

        // Legacy running lines `^-..-^` and `?-..-?`
        if (b == b'^' || b == b'?') && self.starts_with(if b == b'^' { "^-." } else { "?-." }) {
            if let Some((end_pos, size)) = self.match_running_line(b) {
                let text = self.src[start..end_pos].to_string();
                self.pos = end_pos;
                return Some(MdcSymbol {
                    code: if b == b'^' {
                        MdcSymbolCode::Haplography
                    } else {
                        MdcSymbolCode::Lacuna
                    },
                    value: SymbolValue::Int(size),
                    text,
                    position: start,
                });
            }
        }

        // Absolute tab `?123`, `??`, `?`
        if b == b'?' {
            if self.starts_with("?]") {
                self.pos = start + 2;
                return Some(self.philology_symbol(PhilologyKind::Dubious, false, "?]", start));
            }
            if self.pos + 1 < self.bytes.len() && self.bytes[self.pos + 1].is_ascii_digit() {
                let mut i = self.pos + 1;
                while i < self.bytes.len() && self.bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let val = self.src[self.pos + 1..i].parse::<i32>().unwrap_or(0);
                let text = self.src[start..i].to_string();
                self.pos = i;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::AbsoluteTab,
                    value: SymbolValue::Int(val),
                    text,
                    position: start,
                });
            }
            if self.starts_with("??") {
                self.pos = start + 2;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::Toggle,
                    value: SymbolValue::Toggle(ToggleType::LineLacuna),
                    text: "??".to_string(),
                    position: start,
                });
            }
            self.pos = start + 1;
            return Some(MdcSymbol {
                code: MdcSymbolCode::Toggle,
                value: SymbolValue::Toggle(ToggleType::Lacuna),
                text: "?".to_string(),
                position: start,
            });
        }

        // Horizontal rules `{l0,100}`, `{L0,100}` and explicit positions `{{x,y,s}}`
        if b == b'{' {
            if self.starts_with("{{") {
                self.pos = start + 2;
                self.state = LexState::Properties;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::DoubleLeftCurly,
                    value: SymbolValue::None,
                    text: "{{".to_string(),
                    position: start,
                });
            }
            if let Some(sym) = self.try_match_hrule() {
                return Some(sym);
            }
        }

        // `+s` start hieroglyphs or `+x...` alphabetic text / `++...` comments
        if b == b'+' && self.pos + 1 < self.bytes.len() {
            if self.starts_with("+s") {
                self.pos = start + 2;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::StartHieroglyphs,
                    value: SymbolValue::None,
                    text: "+s".to_string(),
                    position: start,
                });
            }
            let code_b = self.bytes[self.pos + 1];
            if (code_b.is_ascii_lowercase() && code_b != b's') || code_b == b'+' {
                let mut i = self.pos + 2;
                while i < self.bytes.len() {
                    if self.bytes[i] == b'\\' && i + 1 < self.bytes.len() && self.bytes[i + 1] == b'+' {
                        i += 2;
                    } else if self.bytes[i] != b'+' {
                        i += 1;
                    } else if i + 1 < self.bytes.len()
                        && !(self.bytes[i + 1].is_ascii_lowercase() || self.bytes[i + 1] == b'+')
                    {
                        i += 2;
                    } else {
                        break;
                    }
                }
                let raw = &self.src[start..i];
                let script_code = (code_b as char).to_string();
                let content = self.src[start + 2..i].replace("\\+", "+").replace("\\\\", "\\");
                self.pos = i;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::Text,
                    value: SymbolValue::AlphabeticText {
                        code: script_code,
                        text: content,
                    },
                    text: raw.to_string(),
                    position: start,
                });
            }
        }

        // Superscript `|...` terminated by `-` (unless escaped with `\-`)
        if b == b'|' {
            let mut i = start + 1;
            while i < self.bytes.len() {
                if self.bytes[i] == b'\\' && i + 1 < self.bytes.len() {
                    i += 2;
                } else if self.bytes[i] == b'-' {
                    break;
                } else {
                    i += 1;
                }
            }
            let text = self.src[start + 1..i].to_string();
            let raw = self.src[start..i].to_string();
            self.pos = i;
            return Some(MdcSymbol {
                code: MdcSymbolCode::TextSuper,
                value: SymbolValue::Str(text),
                text: raw,
                position: start,
            });
        }

        // Toggles `$r`, `$b`, `$`
        if b == b'$' {
            if self.starts_with("$r") {
                self.pos = start + 2;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::Toggle,
                    value: SymbolValue::Toggle(ToggleType::Red),
                    text: "$r".to_string(),
                    position: start,
                });
            }
            if self.starts_with("$b") {
                self.pos = start + 2;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::Toggle,
                    value: SymbolValue::Toggle(ToggleType::Black),
                    text: "$b".to_string(),
                    position: start,
                });
            }
            self.pos = start + 1;
            return Some(MdcSymbol {
                code: MdcSymbolCode::Toggle,
                value: SymbolValue::Toggle(ToggleType::BlackRed),
                text: "$".to_string(),
                position: start,
            });
        }

        // `##`, `#b`, `#e`, `#1234`, `#`
        if b == b'#' {
            if self.starts_with("##") {
                self.pos = start + 2;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::Overwrite,
                    value: SymbolValue::None,
                    text: "##".to_string(),
                    position: start,
                });
            }
            if self.starts_with("#b") {
                self.pos = start + 2;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::Toggle,
                    value: SymbolValue::Toggle(ToggleType::ShadingOn),
                    text: "#b".to_string(),
                    position: start,
                });
            }
            if self.starts_with("#e") {
                self.pos = start + 2;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::Toggle,
                    value: SymbolValue::Toggle(ToggleType::ShadingOff),
                    text: "#e".to_string(),
                    position: start,
                });
            }
            let mut i = start + 1;
            while i < self.bytes.len() && matches!(self.bytes[i], b'1'..=b'4') {
                i += 1;
            }
            if i > start + 1 {
                let digits = self.src[start + 1..i].to_string();
                let raw = self.src[start..i].to_string();
                self.pos = i;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::Shading,
                    value: SymbolValue::Str(digits),
                    text: raw,
                    position: start,
                });
            }
            self.pos = start + 1;
            return Some(MdcSymbol {
                code: MdcSymbolCode::Toggle,
                value: SymbolValue::Toggle(ToggleType::ShadingToggle),
                text: "#".to_string(),
                position: start,
            });
        }

        // Cartouche start `<...`
        if b == b'<' {
            return Some(self.match_cartouche_start());
        }

        // Cartouche end `>`, `[012]>`, `[sfhg][0123]?` + `>`
        if let Some(sym) = self.try_match_cartouche_end() {
            return Some(sym);
        }

        // Philology brackets & `[` option list
        if b == b'[' {
            let phil_begins: &[(&str, PhilologyKind)] = &[
                ("[[", PhilologyKind::ErasedSigns),
                ("[{", PhilologyKind::EditorSuperfluous),
                ("[\"", PhilologyKind::PreviouslyReadable),
                ("['", PhilologyKind::ScribeAddition),
                ("[&", PhilologyKind::EditorAddition),
                ("[(", PhilologyKind::MinorAddition),
                ("[?", PhilologyKind::Dubious),
            ];
            for &(lit, kind) in phil_begins {
                if self.starts_with(lit) {
                    self.pos = start + 2;
                    return Some(self.philology_symbol(kind, true, lit, start));
                }
            }
            self.pos = start + 1;
            self.state = LexState::Properties;
            return Some(MdcSymbol {
                code: MdcSymbolCode::OpenBrace,
                value: SymbolValue::None,
                text: "[".to_string(),
                position: start,
            });
        }

        // Philology close brackets
        let phil_ends: &[(&str, PhilologyKind)] = &[
            ("]]", PhilologyKind::ErasedSigns),
            ("}]", PhilologyKind::EditorSuperfluous),
            ("\"]", PhilologyKind::PreviouslyReadable),
            ("']", PhilologyKind::ScribeAddition),
            ("&]", PhilologyKind::EditorAddition),
            (")]", PhilologyKind::MinorAddition),
        ];
        for &(lit, kind) in phil_ends {
            if self.starts_with(lit) {
                self.pos = start + 2;
                return Some(self.philology_symbol(kind, false, lit, start));
            }
        }

        // Ligatures `&&&`, `&&`, `&`, `^^^`, `^`
        if b == b'&' {
            if self.starts_with("&&&") {
                self.pos = start + 3;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::LigAfter,
                    value: SymbolValue::None,
                    text: "&&&".to_string(),
                    position: start,
                });
            }
            if self.starts_with("&&") {
                self.pos = start + 2;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::DoubleAmp,
                    value: SymbolValue::None,
                    text: "&&".to_string(),
                    position: start,
                });
            }
            self.pos = start + 1;
            return Some(MdcSymbol {
                code: MdcSymbolCode::Amp,
                value: SymbolValue::None,
                text: "&".to_string(),
                position: start,
            });
        }

        if b == b'^' {
            if self.starts_with("^^^") {
                self.pos = start + 3;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::LigBefore,
                    value: SymbolValue::None,
                    text: "^^^".to_string(),
                    position: start,
                });
            }
            self.pos = start + 1;
            return Some(MdcSymbol {
                code: MdcSymbolCode::Toggle,
                value: SymbolValue::Toggle(ToggleType::Omit),
                text: "^".to_string(),
                position: start,
            });
        }

        // Modifiers `\`, `\50`, `\R90`, `\r1`, `\t1`, `\?`
        if b == b'\\' {
            let mut i = start + 1;
            if i < self.bytes.len() && self.bytes[i] == b'?' {
                i += 1;
            } else {
                while i < self.bytes.len() && self.bytes[i].is_ascii_alphanumeric() {
                    i += 1;
                }
            }
            let raw = self.src[start..i].to_string();
            let (name, value) = parse_modifier_parts(&raw);
            self.pos = i;
            return Some(MdcSymbol {
                code: MdcSymbolCode::Modifier,
                value: SymbolValue::Modifier { name, value },
                text: raw,
                position: start,
            });
        }

        // Shading signs `//`, `/`, `h/`, `v/`
        if b == b'/' {
            if self.starts_with("//") {
                self.pos = start + 2;
                return Some(Self::sign_sym(PlainSignSubType::FullShade, "//", start));
            }
            self.pos = start + 1;
            return Some(Self::sign_sym(PlainSignSubType::QuarterShade, "/", start));
        }
        if self.starts_with("h/") {
            self.pos = start + 2;
            return Some(Self::sign_sym(PlainSignSubType::HorizontalShade, "h/", start));
        }
        if self.starts_with("v/") {
            self.pos = start + 2;
            return Some(Self::sign_sym(PlainSignSubType::VerticalShade, "v/", start));
        }

        // Space signs `..`, `.`
        if b == b'.' {
            if self.starts_with("..") {
                self.pos = start + 2;
                return Some(Self::sign_sym(PlainSignSubType::FullSpace, "..", start));
            }
            self.pos = start + 1;
            return Some(Self::sign_sym(PlainSignSubType::HalfSpace, ".", start));
        }

        // Separator `-`, `-#b`, `-#e`, `-#-`
        if b == b'-' {
            if self.starts_with("-#b") {
                self.pos = start + 3;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::Toggle,
                    value: SymbolValue::Toggle(ToggleType::ShadingOn),
                    text: "-#b".to_string(),
                    position: start,
                });
            }
            if self.starts_with("-#e") {
                self.pos = start + 3;
                return Some(MdcSymbol {
                    code: MdcSymbolCode::Toggle,
                    value: SymbolValue::Toggle(ToggleType::ShadingOff),
                    text: "-#e".to_string(),
                    position: start,
                });
            }
            let extra = self.skip_espso_len(start + 1);
            self.pos = start + 1 + extra;
            return Some(MdcSymbol {
                code: MdcSymbolCode::Separator,
                value: SymbolValue::None,
                text: self.src[start..self.pos].to_string(),
                position: start,
            });
        }

        // Punctuation `:`, `*`, `(`, `)`, `,`, `=`
        let punct = match b {
            b':' => Some(MdcSymbolCode::Colon),
            b'*' => Some(MdcSymbolCode::Star),
            b'(' => Some(MdcSymbolCode::LParen),
            b')' => Some(MdcSymbolCode::RParen),
            b',' => Some(MdcSymbolCode::Comma),
            b'=' => Some(MdcSymbolCode::Grammar),
            _ => None,
        };
        if let Some(code) = punct {
            self.pos = start + 1;
            return Some(MdcSymbol {
                code,
                value: SymbolValue::None,
                text: self.src[start..self.pos].to_string(),
                position: start,
            });
        }

        // Red/black points (`o`, `O`) when standalone sign
        if (b == b'o' || b == b'O')
            && (self.pos + 1 >= self.bytes.len() || !self.bytes[self.pos + 1].is_ascii_alphanumeric())
        {
            self.pos = start + 1;
            let subtype = if b == b'o' {
                PlainSignSubType::RedPoint
            } else {
                PlainSignSubType::BlackPoint
            };
            return Some(Self::sign_sym(subtype, &self.src[start..self.pos], start));
        }

        // Small text `"..."`
        if b == b'"' {
            let mut i = start + 1;
            while i < self.bytes.len() && self.bytes[i] != b'"' {
                i += 1;
            }
            if i < self.bytes.len() {
                i += 1;
            }
            let text = self.src[start..i].to_string();
            self.pos = i;
            return Some(Self::sign_sym(PlainSignSubType::SmallText, &text, start));
        }

        // Gardiner or phonetic sign code
        if b.is_ascii_alphanumeric() {
            let mut i = start;
            while i < self.bytes.len() && self.bytes[i].is_ascii_alphanumeric() {
                i += 1;
            }
            let code = &self.src[start..i];
            self.pos = i;
            return Some(Self::sign_sym(PlainSignSubType::MdcCode, code, start));
        }

        // Fallback unknown UTF-8 character
        let ch = self.rest().chars().next().unwrap();
        self.pos += ch.len_utf8();
        Some(MdcSymbol {
            code: MdcSymbolCode::Unknown,
            value: SymbolValue::None,
            text: ch.to_string(),
            position: start,
        })
    }

    fn sign_sym(subtype: PlainSignSubType, text: &str, position: usize) -> MdcSymbol {
        MdcSymbol {
            code: MdcSymbolCode::Hieroglyph,
            value: SymbolValue::Sign {
                subtype: SignSubType::Plain(subtype),
                text: text.to_string(),
            },
            text: text.to_string(),
            position,
        }
    }

    fn philology_symbol(
        &self,
        kind: PhilologyKind,
        begin: bool,
        text: &str,
        position: usize,
    ) -> MdcSymbol {
        if self.philology_as_signs {
            MdcSymbol {
                code: MdcSymbolCode::Hieroglyph,
                value: SymbolValue::Sign {
                    subtype: SignSubType::philology(kind, begin),
                    text: text.to_string(),
                },
                text: text.to_string(),
                position,
            }
        } else {
            MdcSymbol {
                code: if begin {
                    MdcSymbolCode::BeginPhil
                } else {
                    MdcSymbolCode::EndPhil
                },
                value: SymbolValue::Philology(kind),
                text: text.to_string(),
                position,
            }
        }
    }

    fn match_running_line(&self, mark: u8) -> Option<(usize, i32)> {
        let mut i = self.pos + 1;
        let mut units = 0i32;
        while i < self.bytes.len() {
            if self.bytes[i] != b'-' {
                return None;
            }
            i += 1;
            if i < self.bytes.len() && self.bytes[i] == mark {
                return if units > 0 { Some((i + 1, units)) } else { None };
            }
            let dots_start = i;
            while i < self.bytes.len() && self.bytes[i] == b'.' && i - dots_start < 2 {
                i += 1;
            }
            let dot_count = i - dots_start;
            if dot_count == 0 {
                return None;
            }
            units += if dot_count == 2 { 100 } else { 50 };
        }
        None
    }

    fn try_match_hrule(&mut self) -> Option<MdcSymbol> {
        let start = self.pos;
        if self.pos + 5 >= self.bytes.len() {
            return None;
        }
        let kind_b = self.bytes[self.pos + 1];
        if kind_b != b'l' && kind_b != b'L' {
            return None;
        }
        let mut i = self.pos + 2;
        let s_start = i;
        while i < self.bytes.len() && self.bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == s_start || i >= self.bytes.len() || self.bytes[i] != b',' {
            return None;
        }
        let start_pos = self.src[s_start..i].parse::<i32>().ok()?;
        i += 1;
        let e_start = i;
        while i < self.bytes.len() && self.bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == e_start || i >= self.bytes.len() || self.bytes[i] != b'}' {
            return None;
        }
        let end_pos = self.src[e_start..i].parse::<i32>().ok()?;
        i += 1;
        let raw = self.src[start..i].to_string();
        self.pos = i;
        Some(MdcSymbol {
            code: MdcSymbolCode::HRule,
            value: SymbolValue::HRule {
                line_type: (kind_b as char).to_string(),
                start: start_pos,
                end: end_pos,
            },
            text: raw,
            position: start,
        })
    }

    fn match_cartouche_start(&mut self) -> MdcSymbol {
        let start = self.pos;
        let rest = self.rest();
        let bytes = rest.as_bytes();
        // New syntax: `<[sfhg][0123]`, `<[sfhg]`, `<[012]`
        if bytes.len() >= 3 && matches!(bytes[1], b's' | b'f' | b'h' | b'g') && matches!(bytes[2], b'0'..=b'3') {
            self.pos += 3;
            return MdcSymbol {
                code: MdcSymbolCode::BeginCartouche,
                value: SymbolValue::Cartouche {
                    code: (bytes[1] as char).to_string(),
                    part: (bytes[2] - b'0') as i32,
                },
                text: self.src[start..self.pos].to_string(),
                position: start,
            };
        }
        if bytes.len() >= 2 && matches!(bytes[1], b's' | b'f' | b'h' | b'g') {
            self.pos += 2;
            return MdcSymbol {
                code: MdcSymbolCode::BeginCartouche,
                value: SymbolValue::Cartouche {
                    code: (bytes[1] as char).to_string(),
                    part: 1,
                },
                text: self.src[start..self.pos].to_string(),
                position: start,
            };
        }
        if bytes.len() >= 2 && matches!(bytes[1], b'0'..=b'2') {
            self.pos += 2;
            return MdcSymbol {
                code: MdcSymbolCode::BeginCartouche,
                value: SymbolValue::Cartouche {
                    code: "c".to_string(),
                    part: (bytes[1] - b'0') as i32,
                },
                text: self.src[start..self.pos].to_string(),
                position: start,
            };
        }
        // Old syntax: `<[SFH][bme]`, `<[SFHG]`, `<[bme]`, `<`
        if bytes.len() >= 3 && matches!(bytes[1], b'S' | b'F' | b'H') && matches!(bytes[2], b'b' | b'm' | b'e') {
            self.pos += 3;
            return MdcSymbol {
                code: MdcSymbolCode::BeginOldCartouche,
                value: SymbolValue::OldCartoucheStart {
                    code: (bytes[1] as char).to_string(),
                    part: (bytes[2] as char).to_string(),
                },
                text: self.src[start..self.pos].to_string(),
                position: start,
            };
        }
        if bytes.len() >= 2 && matches!(bytes[1], b'S' | b'F' | b'H' | b'G') {
            self.pos += 2;
            return MdcSymbol {
                code: MdcSymbolCode::BeginOldCartouche,
                value: SymbolValue::OldCartoucheStart {
                    code: (bytes[1] as char).to_string(),
                    part: String::new(),
                },
                text: self.src[start..self.pos].to_string(),
                position: start,
            };
        }
        if bytes.len() >= 2 && matches!(bytes[1], b'b' | b'm' | b'e') {
            self.pos += 2;
            return MdcSymbol {
                code: MdcSymbolCode::BeginOldCartouche,
                value: SymbolValue::OldCartoucheStart {
                    code: "c".to_string(),
                    part: (bytes[1] as char).to_string(),
                },
                text: self.src[start..self.pos].to_string(),
                position: start,
            };
        }
        self.pos += 1;
        MdcSymbol {
            code: MdcSymbolCode::BeginOldCartouche,
            value: SymbolValue::OldCartoucheStart {
                code: "c".to_string(),
                part: String::new(),
            },
            text: "<".to_string(),
            position: start,
        }
    }

    fn try_match_cartouche_end(&mut self) -> Option<MdcSymbol> {
        let start = self.pos;
        let bytes = self.rest().as_bytes();
        if bytes[0] == b'>' {
            self.pos += 1;
            return Some(MdcSymbol {
                code: MdcSymbolCode::EndCartouche,
                value: SymbolValue::Cartouche {
                    code: "c".to_string(),
                    part: 2,
                },
                text: ">".to_string(),
                position: start,
            });
        }
        if bytes.len() >= 3
            && matches!(bytes[0], b's' | b'f' | b'h' | b'g')
            && matches!(bytes[1], b'0'..=b'3')
            && bytes[2] == b'>'
        {
            self.pos += 3;
            return Some(MdcSymbol {
                code: MdcSymbolCode::EndCartouche,
                value: SymbolValue::Cartouche {
                    code: (bytes[0] as char).to_string(),
                    part: (bytes[1] - b'0') as i32,
                },
                text: self.src[start..self.pos].to_string(),
                position: start,
            });
        }
        if bytes.len() >= 2 && matches!(bytes[0], b's' | b'f' | b'h' | b'g') && bytes[1] == b'>' {
            self.pos += 2;
            return Some(MdcSymbol {
                code: MdcSymbolCode::EndCartouche,
                value: SymbolValue::Cartouche {
                    code: (bytes[0] as char).to_string(),
                    part: 2,
                },
                text: self.src[start..self.pos].to_string(),
                position: start,
            });
        }
        if bytes.len() >= 2 && matches!(bytes[0], b'0'..=b'2') && bytes[1] == b'>' {
            self.pos += 2;
            return Some(MdcSymbol {
                code: MdcSymbolCode::EndCartouche,
                value: SymbolValue::Cartouche {
                    code: "c".to_string(),
                    part: (bytes[0] - b'0') as i32,
                },
                text: self.src[start..self.pos].to_string(),
                position: start,
            });
        }
        None
    }
}

fn parse_modifier_parts(raw: &str) -> (String, Option<i32>) {
    let trimmed = raw.trim_start_matches('\\');
    if trimmed.is_empty() {
        return (String::new(), None);
    }
    if let Ok(num) = trimmed.parse::<i32>() {
        return (String::new(), Some(num));
    }
    let split = trimmed
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or(trimmed.len());
    let name = trimmed[..split].to_string();
    let value = trimmed[split..].parse::<i32>().ok();
    (name, value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexes_directives_zones_and_insert() {
        let syms = lex_mdc("%zone[dir=rtl](%insert[dir=be](G17,X1)-%hkern-%tab[n=2]-!)");
        let codes: Vec<_> = syms.iter().map(|s| s.code).collect();
        assert!(codes.contains(&MdcSymbolCode::Zone));
        assert!(codes.contains(&MdcSymbolCode::Insert));
        assert!(codes.contains(&MdcSymbolCode::HKern));
        assert!(codes.contains(&MdcSymbolCode::Tab));
        assert!(codes.contains(&MdcSymbolCode::LineEnd));
    }
}
