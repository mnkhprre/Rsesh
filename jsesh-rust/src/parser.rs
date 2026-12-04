/// MDC (Manuel de Codage) Parser for JSesh Rust Port
///
/// Hand-written recursive descent parser that builds the model hierarchy
/// from MDC (Manuel de Codage) encoded strings.
///
/// This mirrors the functionality of `jsesh.parser.MDCParser` from the Java port.
use std::str::FromStr;

// ============================================================
// MdcToken - MDC Token Types
// ============================================================

/// Token types extracted from MDC syntax, as defined by the hand-written lexer.
///
/// Replaces the retired JFlex-generated MDCLexAux. The lexer switches on
/// MdcSymbolCode enum values, driving the parser directly.
#[derive(Debug, Clone, PartialEq)]
pub enum MdcToken {
    /// A sign code (e.g., "A1", "G17")
    SignCode(String),
    /// Zone start: %zone
    ZoneStart,
    /// Zone name follows
    ZoneName(String),
    /// Zone content start: (
    ZoneContentStart,
    /// Zone end: )
    ZoneEnd,
    /// Absolute tab stop: ?N
    AbsoluteTab(u32),
    /// Dynamic tab: %tab
    DynamicTab,
    /// Horizontal rule
    HRule,
    /// Line break
    LineBreak,
    /// Running annotation start: %haplography or %lacuna
    RunningAnnotationStart(String),
    /// Ligature start: (
    LigatureStart,
    /// Ligature end: )
    LigatureEnd,
    /// Cartouche start: %cartouche or similar
    CartoucheStart,
    /// Cartouche end
    CartoucheEnd,
    /// End of input
    Eof,
    /// Regular character (for text content within annotations)
    Char(char),
    /// Comment (ignored, starts with %)
    Comment(String),
}

// ============================================================
// MdcParser - Recursive Descent Parser
// ============================================================

/// MDC Parser - recursive descent parser building HieroglyphicText from token stream.
///
/// Mirrors the structure of jsesh.parser.MDCParser which drives MdcLexer directly.
#[derive(Debug)]
pub struct MdcParser {
    /// The MDC source string
    source: String,
    /// Current position in the source
    pos: usize,
    /// Character iterator over remaining source
    chars: std::vec::IntoIter<char>,
    /// Current token lookahead
    current_token: Option<MdcToken>,
    /// Line number for error reporting
    line: usize,
    /// Column number for error reporting
    column: usize,
    /// Tracking parentheses depth for nested zones/ligatures
    paren_depth: usize,
}

impl MdcParser {
    /// Create a new parser from an MDC string
    ///
    /// # Arguments
    /// * `mdc` - The MDC string to parse
    ///
    /// # Returns
    /// * `Self` - New parser instance
    pub fn new(mdc: &str) -> Self {
        let source = mdc.to_string();
        let chars: Vec<char> = source.chars().collect();
        let mut parser = MdcParser {
            source,
            pos: 0,
            chars: chars.into_iter(),
            current_token: None,
            line: 1,
            column: 1,
            paren_depth: 0,
        };
        parser.advance();
        parser
    }

    /// Get the current position (line, column)
    pub fn position(&self) -> (usize, usize) {
        (self.line, self.column)
    }

    /// Peek at the current token without consuming it
    pub fn peek(&self) -> Option<&MdcToken> {
        self.current_token.as_ref()
    }

    /// Consume the current token and advance to the next
    fn advance(&mut self) {
        // Skip whitespace (spaces, tabs, newlines)
        while self.pos < self.source.len() {
            let ch = self.source.chars().nth(self.pos).unwrap_or('\0');
            match ch {
                ' ' | '\t' => {
                    self.pos += 1;
                    self.column += 1;
                }
                '\n' => {
                    self.pos += 1;
                    self.line += 1;
                    self.column = 1;
                }
                '\r' => {
                    if self.source.chars().nth(self.pos + 1).unwrap_or('\0') == '\n' {
                        self.pos += 2;
                        self.column = 1;
                        self.line += 1;
                    } else {
                        self.pos += 1;
                        self.column += 1;
                    }
                }
                _ => break,
            }
        }

        if self.pos >= self.source.len() {
            self.current_token = Some(MdcToken::Eof);
            return;
        }

        let ch = self.source.chars().nth(self.pos).unwrap();
        self.column += 1;

        // Handle % comments - read until end of line
        if ch == '%' {
            let mut comment = String::new();
            self.pos += 1;
            self.column += 1;
            while self.pos < self.source.len() {
                let next_ch = self.source.chars().nth(self.pos).unwrap();
                comment.push(next_ch);
                if next_ch == '\n' || next_ch == '\r' {
                    break;
                }
                self.pos += 1;
                self.column += 1;
            }
            // Trim trailing whitespace/newlines from comment
            let comment = comment.trim_end().to_string();
            self.current_token = Some(MdcToken::Comment(comment));
            return;
        }

        // Handle %zone
        if ch == '%' {
            // Check if next chars spell "%zone"
            if self.pos + 5 <= self.source.len() {
                let potential = &self.source[self.pos..self.pos + 5];
                if potential == "%zone" {
                    self.pos += 5;
                    self.column += 5;
                    // Read zone name (alphanumeric sequence)
                    let mut name = String::new();
                    while self.pos < self.source.len() {
                        let c = self.source.chars().nth(self.pos).unwrap();
                        if c.is_alphanumeric() || c == '\'' {
                            name.push(c);
                            self.pos += 1;
                            self.column += 1;
                        } else if c == '(' {
                            // Found zone name and '(' - ZoneStart token carries name separately
                            break;
                        } else {
                            // Stop at whitespace or other delimiter
                            break;
                        }
                    }
                    // Emit ZoneStart token; zone name handled on demand
                    self.current_token = Some(MdcToken::ZoneStart);
                    return;
                }
            }
        }

        // Handle ?N (absolute tab stop, e.g., ?3)
        if ch == '?' && self.pos + 1 < self.source.len() {
            let next_ch = self.source.chars().nth(self.pos + 1).unwrap();
            if next_ch.is_ascii_digit() {
                let num_str: String = next_ch.to_string();
                self.pos += 2;
                self.column += 2;
                if let Ok(num) = num_str.parse::<u32>() {
                    self.current_token = Some(MdcToken::AbsoluteTab(num));
                    return;
                }
            }
        }

        // Handle ? alone (might be line break or start of something else)
        if ch == '?' {
            self.pos += 1;
            self.column += 1;
            // Check if followed by digit
            if self.pos < self.source.len() {
                let next = self.source.chars().nth(self.pos).unwrap_or('\0');
                if next.is_ascii_digit() {
                    // Already consumed the ? and one digit above
                }
            }
            // Treat ? as line break for now
            self.current_token = Some(MdcToken::LineBreak);
            return;
        }

        // Handle signs (alphanumeric codes like A1, G17, F35)
        if ch.is_alphanumeric() || ch == '\'' {
            let mut code = String::new();
            code.push(ch);
            self.pos += 1;
            self.column += 1;

            // Read the rest of the sign code
            while self.pos < self.source.len() {
                let c = self.source.chars().nth(self.pos).unwrap();
                if c.is_alphanumeric() || c == '\'' {
                    code.push(c);
                    self.pos += 1;
                    self.column += 1;
                } else {
                    break;
                }
            }
            self.current_token = Some(MdcToken::SignCode(code));
            return;
        }

        // Handle parentheses for ligatures/complexes
        if ch == '(' {
            self.pos += 1;
            self.column += 1;
            self.paren_depth += 1;
            self.current_token = Some(MdcToken::LigatureStart);
            return;
        }

        if ch == ')' {
            self.pos += 1;
            self.column += 1;
            if self.paren_depth > 0 {
                self.paren_depth -= 1;
            }
            self.current_token = Some(MdcToken::LigatureEnd);
            return;
        }

        // Handle horizontal rule patterns: "--" or "->"
        if ch == '-' {
            if self.pos + 1 < self.source.len() {
                let next = self.source.chars().nth(self.pos + 1).unwrap_or('\0');
                if next == '-' {
                    // Double dash: horizontal rule
                    self.pos += 2;
                    self.column += 2;
                    self.current_token = Some(MdcToken::HRule);
                    return;
                }
                if next == '>' {
                    // Right arrow
                    self.pos += 2;
                    self.column += 2;
                    self.current_token = Some(MdcToken::HRule);
                    return;
                }
            }
        }

        // Handle line break (newline already handled in whitespace skip,
        // but just in case we encounter it another way)
        if ch == '\n' || ch == '\r' {
            // Already handled in whitespace skip, but for completeness
            if ch == '\n' {
                self.pos += 1;
                self.line += 1;
                self.column = 1;
            }
            self.current_token = Some(MdcToken::LineBreak);
            return;
        }

        // Handle known single characters: braces, brackets for grouping
        if ch == '{' || ch == '}' || ch == '[' || ch == ']' {
            self.pos += 1;
            self.column += 1;
            self.current_token = Some(MdcToken::Char(ch));
            return;
        }

        // Any other character - consume and move on
        self.pos += 1;
        self.column += 1;
        self.current_token = Some(MdcToken::Char(ch));
    }

    /// Check if current token matches expected type
    fn expect(&self, expected: MdcToken) -> bool {
        match (&self.current_token, &expected) {
            (Some(t), MdcToken::Eof) => t == &MdcToken::Eof,
            (Some(t), expected_t) => t == expected_t,
            (None, _) => false,
        }
    }

    /// Consume current token and advance, returning it
    fn consume(&mut self) -> MdcToken {
        let token = self.current_token.take().unwrap_or(MdcToken::Eof);
        self.advance();
        token
    }

    /// Verify we're at expected token, consume if so, else error
    fn expect_consume(&mut self, expected: MdcToken) -> crate::model::ModelResult<MdcToken> {
        if self.peek().ne(&Some(&expected)) {
            return Err(crate::model::ModelError::ParserError(
                format!("Expected {:?}, got {:?}", expected, self.peek())
            ));
        }
        Ok(self.consume())
    }

    /// Parse the complete MDC string into a HieroglyphicText model
    ///
    /// # Returns
    /// * `ModelResult<HieroglyphicText>` - The parsed document model
    pub fn parse_mdc(&mut self) -> crate::model::ModelResult<crate::model::HieroglyphicText> {
        let mut text = crate::model::HieroglyphicText {
            top_items: Vec::new(),
            metadata: crate::model::ModelMetadata {
                title: None,
                author: None,
                creation_date: None,
                commentary: None,
            },
        };

        // Parse top-level items until EOF
        loop {
            // If we're at a zone start, handle specially
            if matches!(self.peek(), Some(MdcToken::ZoneStart)) {
                let item = self.parse_zone_top_item()?;
                text.top_items.push(item);
            } else {
                let item = self.parse_top_item()?;
                text.top_items.push(item);
            }
            // Simple termination: read just top-level items for now
            break;
        }

        Ok(text)
    }

    /// Parse a top-level item from the MDC input
    fn parse_top_item(&mut self) -> crate::model::ModelResult<crate::model::TopItem> {
        let token = self.peek().cloned().unwrap_or(MdcToken::Eof);

        match token {
            MdcToken::SignCode(code) => {
                let sign_code = crate::model::ManuelDeCodage::parse(&code)?;
                let hieroglyph = crate::model::Hieroglyph {
                    id: uuid::Uuid::new_v4(),
                    sign_code: sign_code,
                    sub_type: crate::model::HieroglyphSubType::Regular,
                    orientation: crate::model::TextOrientation::Horizontal,
                    size: 1.0,
                    in_ligature: false,
                    position: crate::model::HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
                };
                let top_item = crate::model::TopItem::Hieroglyph(hieroglyph);
                self.consume(); // consume the sign code token
                Ok(top_item)
            }

            MdcToken::AbsoluteTab(num) => {
                let tab = crate::model::AbsoluteTab {
                    position: num,
                    alignment: crate::model::TabAlignment::Left,
                };
                let top_item = crate::model::TopItem::AbsoluteTab(tab);
                self.consume();
                Ok(top_item)
            }

            MdcToken::DynamicTab => {
                // %tab - dynamic tab stop
                let top_item = crate::model::TopItem::Tab(None);
                self.consume();
                Ok(top_item)
            }

            MdcToken::HRule => {
                self.consume();
                let top_item = crate::model::TopItem::HRule;
                Ok(top_item)
            }

            MdcToken::LineBreak => {
                self.consume();
                let top_item = crate::model::TopItem::LineBreak;
                Ok(top_item)
            }

            MdcToken::RunningAnnotationStart(kind) => {
                self.consume();
                // Parse the annotation text until we hit a delimiter
                let text_content = self.parse_running_annotation_text()?;
                let annotation = crate::model::RunningAnnotation {
                    id: uuid::Uuid::new_v4(),
                    text: text_content,
                    annotation_kind: crate::model::RunningAnnotationKind::from_kind(&kind),
                    position: crate::model::AnnotationPosition::Full,
                };
                let top_item = crate::model::TopItem::RunningAnnotation(annotation);
                Ok(top_item)
            }

            MdcToken::LigatureStart => {
                // Start of a ligature - collect signs until LigatureEnd
                self.consume(); // consume (
                let mut signs: Vec<crate::model::Hieroglyph> = Vec::new();

                while !matches!(self.peek(), Some(MdcToken::LigatureEnd)) && !self.peek().ne(&Some(&MdcToken::Eof)) {
                    let sign_token = self.peek().cloned().unwrap_or(MdcToken::Eof);
                    match sign_token {
                        MdcToken::SignCode(code) => {
                            let sign_code = crate::model::ManuelDeCodage::parse(&code)?;
                            let hieroglyph = crate::model::Hieroglyph {
                                id: uuid::Uuid::new_v4(),
                                sign_code: sign_code,
                                sub_type: crate::model::HieroglyphSubType::Regular,
                                orientation: crate::model::TextOrientation::Horizontal,
                                size: 1.0,
                                in_ligature: true,
                                position: crate::model::HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
                            };
                            signs.push(hieroglyph);
                            self.consume(); // consume sign code
                        }
                        MdcToken::ZoneStart => {
                            // Nested zone inside ligature - complex, for now just consume
                            self.consume();
                        }
                        _ => {
                            self.consume(); // consume whatever token and continue
                        }
                    }
                }

                // Consume the closing )
                if !matches!(self.peek(), Some(MdcToken::LigatureEnd)) {
                    return Err(crate::model::ModelError::ParserError(
                        "Expected ')' to close ligature".to_string()
                    ));
                }
                self.consume(); // consume )

                if signs.is_empty() {
                    return Err(crate::model::ModelError::ParserError("Empty ligature".to_string()));
                }

                // Create a complex ligature from the signs
                let result_code = if signs.len() == 1 {
                    signs[0].sign_code.clone()
                } else {
                    // For multiple signs, create a composite code representation
                    let composite = format!("({})", signs.iter().map(|s| s.sign_code.as_str()).collect::<Vec<_>>().join(" "));
                    crate::model::ManuelDeCodage::parse(&composite)?
                };

                let ligature = crate::model::ComplexLigature {
                    id: uuid::Uuid::new_v4(),
                    signs: signs.iter().map(|s| s.sign_code.clone()).collect(),
                    result_code,
                    properties: crate::model::ComplexLigatureProperties {
                        orientation: crate::model::TextOrientation::Horizontal,
                        spacing: 1.0,
                        is_composite: true,
                    },
                };

                // Add as a top-level item
                let top_item = crate::model::TopItem::ComplexLigature(ligature);
                Ok(top_item)
            }

            MdcToken::Comment(_) => {
                self.consume();
                self.parse_top_item() // skip comment and try next
            }

            MdcToken::Eof => {
                // End of document
                return Ok(crate::model::HieroglyphicText {
                    top_items: Vec::new(),
                    metadata: crate::model::ModelMetadata::default(),
                });
            }

            other => {
                // Unknown token - skip and continue
                self.consume();
                self.parse_top_item()
            }
        }
    }

    /// Parse zone content (what goes inside %zone[name](...))
    fn parse_zone_content(&mut self) -> crate::model::ModelResult<Vec<crate::model::TopItem>> {
        let mut content = Vec::new();

        loop {
            match self.peek() {
                Some(MdcToken::Eof) => {
                    break;
                }
                Some(MdcToken::ZoneStart) => {
                    // Nested zone - parse it recursively
                    let nested = self.parse_zone_top_item()?;
                    content.push(nested);
                }
                Some(MdcToken::LigatureStart) => {
                    // Ligature inside zone
                    let ligature_item = self.parse_ligature_inside_zone()?;
                    content.push(ligature_item);
                }
                Some(MdcToken::SignCode(_)) | Some(MdcToken::AbsoluteTab(_)) | Some(MdcToken::DynamicTab) => {
                    // Sign or tab inside zone
                    let top_item = self.parse_top_item()?;
                    content.push(top_item);
                }
                Some(MdcToken::HRule) => {
                    content.push(self.parse_hrule_inside_zone()?);
                }
                Some(MdcToken::LineBreak) => {
                    content.push(self.parse_linebreak_inside_zone()?);
                }
                Some(MdcToken::RunningAnnotationStart(_)) => {
                    let annotation_item = self.parse_running_annotation_inside_zone()?;
                    content.push(annotation_item);
                }
                Some(MdcToken::CartoucheStart) => {
                    let cartouche_item = self.parse_cartouche_inside_zone()?;
                    content.push(cartouche_item);
                }
                // Check for zone end - but we need to know when the zone ends
                // For simplified version, check if next token would close the zone
                _ => {
                    // Consume and continue
                    self.consume();
                }
            }

            // Simple break condition: we've read enough for now
            // In full implementation, track parenthesis depth
            break; // For now, read just one token
        }

        Ok(content)
    }

    /// Parse a ligature inside a zone (simplified)
    fn parse_ligature_inside_zone(&mut self) -> crate::model::ModelResult<crate::model::TopItem> {
        // Consume the '(
        if matches!(self.peek(), Some(MdcToken::LigatureStart)) {
            self.consume();
            self.paren_depth += 1;
        }

        let mut signs: Vec<crate::model::Hieroglyph> = Vec::new();

        while !matches!(self.peek(), Some(MdcToken::LigatureEnd)) && !self.peek().ne(&Some(&MdcToken::Eof)) {
            let sign_token = self.peek().cloned().unwrap_or(MdcToken::Eof);
            if let MdcToken::SignCode(code) = sign_token {
                let sign_code = crate::model::ManuelDeCodage::parse(&code)?;
                let hieroglyph = crate::model::Hieroglyph {
                    id: uuid::Uuid::new_v4(),
                    sign_code: sign_code,
                    sub_type: crate::model::HieroglyphSubType::Regular,
                    orientation: crate::model::TextOrientation::Horizontal,
                    size: 1.0,
                    in_ligature: true,
                    position: crate::model::HieroglyphPosition::Absolute { x: 0.0, y: 0.0 },
                };
                signs.push(hieroglyph);
            }
            self.consume();
        }

        // Consume ')'
        if !matches!(self.peek(), Some(MdcToken::LigatureEnd)) {
            return Err(crate::model::ModelError::ParserError(
                "Expected ')' to close ligature".to_string()
            ));
        }
        self.consume();
        self.paren_depth = self.paren_depth.max(0);

        if signs.is_empty() {
            return Err(crate::model::ModelError::ParserError("Empty ligature".to_string()));
        }

        let result_code = if signs.len() == 1 {
            signs[0].sign_code.clone()
        } else {
            let composite = format!("({})", signs.iter().map(|s| s.sign_code.as_str()).collect::<Vec<_>>().join(" "));
            crate::model::ManuelDeCodage::parse(&composite)?
        };

        let ligature = crate::model::ComplexLigature {
            id: uuid::Uuid::new_v4(),
            signs: signs.iter().map(|s| s.sign_code.clone()).collect(),
            result_code,
            properties: crate::model::ComplexLigatureProperties {
                orientation: crate::model::TextOrientation::Horizontal,
                spacing: 1.0,
                is_composite: true,
            },
        };

        Ok(crate::model::TopItem::ComplexLigature(ligature))
    }

    /// Parse HRule inside zone
    fn parse_hrule_inside_zone(&mut self) -> crate::model::ModelResult<crate::model::TopItem> {
        if matches!(self.peek(), Some(MdcToken::HRule)) {
            self.consume();
        }
        Ok(crate::model::TopItem::HRule)
    }

    /// Parse line break inside zone
    fn parse_linebreak_inside_zone(&mut self) -> crate::model::ModelResult<crate::model::TopItem> {
        if matches!(self.peek(), Some(MdcToken::LineBreak)) {
            self.consume();
        }
        Ok(crate::model::TopItem::LineBreak)
    }

    /// Parse running annotation inside zone
    fn parse_running_annotation_inside_zone(&mut self) -> crate::model::ModelResult<crate::model::TopItem> {
        let text = if let Some(MdcToken::RunningAnnotationStart(kind)) = self.peek() {
            let kind_str = kind.clone();
            self.consume(); // consume the %haplography or %lacuna

            let mut annotation_text = String::new();

            while !self.peek().ne(&Some(&MdcToken::Eof))
                  && !matches!(self.peek(), Some(MdcToken::LineBreak))
                  && !matches!(self.peek(), Some(MdcToken::HRule))
                  && !matches!(self.peek(), Some(MdcToken::ZoneEnd)) {
                match self.peek() {
                    Some(MdcToken::Char(c)) => {
                        annotation_text.push(*c);
                        self.consume();
                    }
                    Some(MdcToken::SignCode(_)) => {
                        // Sign in annotation - consume and continue
                        self.consume();
                    }
                    Some(MdcToken::RunningAnnotationStart(_)) => {
                        break;
                    }
                    _ => {
                        self.consume();
                    }
                }
            }

            annotation_text
        } else {
            String::new()
        };

        let annotation = crate::model::RunningAnnotation {
            id: uuid::Uuid::new_v4(),
            text,
            annotation_kind: crate::model::RunningAnnotationKind::Haplography,
            position: crate::model::AnnotationPosition::Full,
        };

        Ok(crate::model::TopItem::RunningAnnotation(annotation))
    }

    /// Parse cartouche inside zone
    fn parse_cartouche_inside_zone(&mut self) -> crate::model::ModelResult<crate::model::TopItem> {
        if matches!(self.peek(), Some(MdcToken::CartoucheStart)) {
            self.consume();
        }

        let content = self.parse_zone_content()?;

        let cartouche = crate::model::Cartouche {
            id: uuid::Uuid::new_v4(),
            text: crate::model::HieroglyphicText {
                top_items: content,
                metadata: crate::model::ModelMetadata::default(),
            },
            orientation: crate::model::TextOrientation::Horizontal,
            decoration: None,
        };

        Ok(crate::model::TopItem::Cartouche(cartouche))
    }

    /// Parse a zone top-level item (handles %zone[name](...) syntax)
    fn parse_zone_top_item(&mut self) -> crate::model::ModelResult<crate::model::TopItem> {
        // We're at ZoneStart token
        self.consume(); // consume %zone

        // Parse zone name - could be alphanumeric
        let mut zone_name = String::new();
        while let Some(MdcToken::Char(c)) | Some(MdcToken::SignCode(s)) = self.peek() {
            if let Some(MdcToken::SignCode(s)) = self.peek() {
                let code = s.clone();
                if code.len() <= 4 && code.chars().all(|c| c.is_alphanumeric()) {
                    // Likely a zone name (short alphanumeric)
                    zone_name.push_str(&code);
                    self.consume();
                } else {
                    break;
                }
            } else if let Some(MdcToken::Char(c)) = self.peek() {
                zone_name.push(*c);
                self.consume();
            } else {
                break;
            }
        }

        // Now expect zone content starting with '(
        // Check for the content start - our token types have LigatureStart for (
        if matches!(self.peek(), Some(MdcToken::LigatureStart)) {
            // This is our ( marker
            self.consume();
            self.paren_depth = 1;
        }

        // Parse the zone content until matching )
        let content = self.parse_zone_content()?;

        let zone = crate::model::Zone {
            id: uuid::Uuid::new_v4(),
            name: zone_name,
            orientation: crate::model::TextOrientation::Horizontal,
            content: crate::model::ZoneContent { items: content },
            properties: crate::model::ZoneProperties {
                tab_stops: Vec::new(),
                line_break: None,
            },
        };

        Ok(crate::model::TopItem::Zone(zone))
    }
}

// ============================================================
// Convenience Functions
// ============================================================

/// Parse an MDC string into a HieroglyphicText model.
///
/// # Arguments
/// * `mdc` - The MDC string to parse
///
/// # Returns
/// * `ModelResult<HieroglyphicText>` - The parsed document model
pub fn parse_mdc(mdc: &str) -> crate::model::ModelResult<crate::model::HieroglyphicText> {
    let mut parser = MdcParser::new(mdc);
    parser.parse_mdc()
}

// Helper for RunningAnnotationKind
enum RunningAnnotationKind {
    Haplography,
    Lacuna,
    Other,
}

impl RunningAnnotationKind {
    fn from_kind(kind: &str) -> Self {
        match kind.to_lowercase().as_str() {
            "haplography" | "haplography" => RunningAnnotationKind::Haplography,
            "lacuna" => RunningAnnotationKind::Lacuna,
            _ => RunningAnnotationKind::Other,
        }
    }
}