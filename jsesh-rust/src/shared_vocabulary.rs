//! Vocabulary values shared by the literal parser AST and document model.

use serde::{Deserialize, Serialize};

/// How a sign ends a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WordEnding {
    #[default]
    None,
    WordEnd,
    SentenceEnd,
}

/// The kind of cartouche, serekh, hwt-sign, castle, or circular enclosure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CartoucheType {
    #[default]
    #[serde(alias = "Cartouche")]
    Cartouche,
    #[serde(alias = "Serekh")]
    Serekh,
    #[serde(alias = "Hwt")]
    Hwt,
    #[serde(alias = "Castle")]
    Castle,
    #[serde(alias = "CircularEnclosure")]
    CircularEnclosure,
}

impl CartoucheType {
    /// The Manuel de Codage letter for this cartouche type.
    pub const fn code(self) -> char {
        match self {
            Self::Cartouche => 'c',
            Self::Serekh => 's',
            Self::Hwt => 'h',
            Self::Castle => 'f',
            Self::CircularEnclosure => 'g',
        }
    }

    /// Find a type by its Manuel de Codage letter, accepting either case.
    pub fn from_code(code: char) -> Option<Self> {
        match code.to_ascii_lowercase() {
            'c' => Some(Self::Cartouche),
            's' => Some(Self::Serekh),
            'h' => Some(Self::Hwt),
            'f' => Some(Self::Castle),
            'g' => Some(Self::CircularEnclosure),
            _ => None,
        }
    }
}

/// How one extremity of a cartouche should be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CartouchePart {
    #[default]
    #[serde(alias = "None")]
    None,
    #[serde(alias = "First")]
    First,
    #[serde(alias = "Second")]
    Second,
    #[serde(alias = "Third")]
    Third,
}

impl CartouchePart {
    /// The Manuel de Codage digit for this part.
    pub const fn digit(self) -> u8 {
        match self {
            Self::None => 0,
            Self::First => 1,
            Self::Second => 2,
            Self::Third => 3,
        }
    }

    /// Whether this extremity has a part to draw.
    pub const fn is_present(self) -> bool {
        !matches!(self, Self::None)
    }

    /// Find a part by its Manuel de Codage digit.
    pub fn from_digit(digit: u8) -> Option<Self> {
        match digit {
            0 => Some(Self::None),
            1 => Some(Self::First),
            2 => Some(Self::Second),
            3 => Some(Self::Third),
            _ => None,
        }
    }
}

/// How a line or column is placed in the space available to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LineAlignment {
    #[default]
    #[serde(alias = "Start")]
    Start,
    #[serde(alias = "End")]
    End,
    #[serde(alias = "Center")]
    Center,
    #[serde(alias = "Justify")]
    Justify,
}

impl LineAlignment {
    /// The value of the `align` Manuel de Codage option.
    pub const fn mdc_name(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::End => "end",
            Self::Center => "center",
            Self::Justify => "justify",
        }
    }

    /// Resolve an `align` option; unknown values default to `Start`.
    pub fn from_mdc(name: &str) -> Self {
        match name {
            "end" => Self::End,
            "center" => Self::Center,
            "justify" => Self::Justify,
            _ => Self::Start,
        }
    }
}

/// A running variant (haplography) or lacuna drawn along the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RunningAnnotationKind {
    #[serde(alias = "Haplography")]
    Haplography,
    #[serde(alias = "Lacuna")]
    Lacuna,
}

impl RunningAnnotationKind {
    /// The construct name in MdC, without the leading `%`.
    pub const fn mdc_name(self) -> &'static str {
        match self {
            Self::Haplography => "haplography",
            Self::Lacuna => "lacuna",
        }
    }
}

/// The axis of a `%hkern` or `%vkern` operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum KerningAxis {
    #[serde(alias = "Horizontal")]
    Horizontal,
    #[serde(alias = "Vertical")]
    Vertical,
}

impl KerningAxis {
    /// The operator name in MdC, without the leading `%`.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Horizontal => "hkern",
            Self::Vertical => "vkern",
        }
    }
}

/// Where an inserted element is placed relative to the main element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InsertionDirection {
    #[serde(alias = "Start")]
    Start,
    #[serde(alias = "End")]
    End,
    #[serde(alias = "Top")]
    Top,
    #[serde(alias = "Bottom")]
    Bottom,
    #[serde(alias = "TopStart")]
    TopStart,
    #[serde(alias = "BottomStart")]
    BottomStart,
    #[serde(alias = "TopEnd")]
    TopEnd,
    #[serde(alias = "BottomEnd")]
    BottomEnd,
    #[serde(alias = "Center")]
    Center,
}

impl InsertionDirection {
    /// The short `dir` option code.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Start => "s",
            Self::End => "e",
            Self::Top => "t",
            Self::Bottom => "b",
            Self::TopStart => "ts",
            Self::BottomStart => "bs",
            Self::TopEnd => "te",
            Self::BottomEnd => "be",
            Self::Center => "c",
        }
    }

    /// Whether this direction comes from a corner.
    pub const fn is_oblique(self) -> bool {
        matches!(
            self,
            Self::TopStart | Self::BottomStart | Self::TopEnd | Self::BottomEnd
        )
    }

    /// Whether the direction has a start/end component.
    pub const fn is_horizontal(self) -> bool {
        !matches!(self, Self::Top | Self::Bottom | Self::Center)
    }

    /// Whether the direction has a top/bottom component.
    pub const fn is_vertical(self) -> bool {
        !matches!(self, Self::Start | Self::End | Self::Center)
    }

    /// Whether the inserted element is on the start side.
    pub const fn is_start(self) -> bool {
        matches!(self, Self::Start | Self::TopStart | Self::BottomStart)
    }

    /// Whether the inserted element is on the top side.
    pub const fn is_top(self) -> bool {
        matches!(self, Self::Top | Self::TopStart | Self::TopEnd)
    }

    /// Whether the horizontal frame enlargement affects this direction.
    pub const fn uses_dw(self) -> bool {
        self.is_horizontal() || matches!(self, Self::Center)
    }

    /// Whether the vertical frame enlargement affects this direction.
    pub const fn uses_dh(self) -> bool {
        self.is_vertical() || matches!(self, Self::Center)
    }

    /// Resolve a short `dir` option code.
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "s" => Some(Self::Start),
            "e" => Some(Self::End),
            "t" => Some(Self::Top),
            "b" => Some(Self::Bottom),
            "ts" => Some(Self::TopStart),
            "bs" => Some(Self::BottomStart),
            "te" => Some(Self::TopEnd),
            "be" => Some(Self::BottomEnd),
            "c" => Some(Self::Center),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cartouche_codes_and_parts_match_mdc() {
        assert_eq!(
            CartoucheType::from_code('G'),
            Some(CartoucheType::CircularEnclosure)
        );
        assert_eq!(CartoucheType::Castle.code(), 'f');
        assert_eq!(CartouchePart::from_digit(3), Some(CartouchePart::Third));
        assert!(!CartouchePart::None.is_present());
        assert!(CartouchePart::Third.is_present());
        assert_eq!(CartouchePart::from_digit(4), None);
    }

    #[test]
    fn shared_vocabulary_codecs_match_mdc() {
        assert_eq!(LineAlignment::from_mdc("justify"), LineAlignment::Justify);
        assert_eq!(LineAlignment::from_mdc("unknown"), LineAlignment::Start);
        assert_eq!(RunningAnnotationKind::Lacuna.mdc_name(), "lacuna");
        assert_eq!(KerningAxis::Vertical.code(), "vkern");
        assert_eq!(
            InsertionDirection::from_code("ts"),
            Some(InsertionDirection::TopStart)
        );
        assert!(InsertionDirection::TopStart.is_oblique());
        assert!(InsertionDirection::Center.uses_dw());
        assert!(InsertionDirection::Center.uses_dh());
        assert_eq!(InsertionDirection::from_code("?"), None);
    }
}
