//! ┌──────────────────────────────────────────────────┐
//! │  TEXT STATE                                       │
//! │  Rich text with styling modifiers                 │
//! ├──────────────────────────────────────────────────┤
//! │                                                   │
//! │   TextState::Verbatim("Hello, ")                  │
//! │       +                                           │
//! │   TextState::Modified(                            │
//! │       Verbatim("world"),                          │
//! │       [Bold, Italic]                              │
//! │   )  ──►  "Hello, _**world**_!"                   │
//! │                                                   │
//! │   Verbatim ──► Modified ──► Concatenated          │
//! │     "raw"      [mods]       lhs + rhs             │
//! │                                                   │
//! ├──────────────────────────────────────────────────┤
//! │  WHY: Decouples styled text from any UI framework │
//! │  so alerts/dialogs carry formatting portably.     │
//! │  ALTERNATIVES: Plain String (loses formatting),   │
//! │  attributed strings (platform-specific).          │
//! │  TESTED BY: #[cfg(test)] mod tests (inline)       │
//! │  EDGE CASES: Verbatim != Concatenated for same    │
//! │  text; nested modifiers stack outward.             │
//! │                                                   │
//! │  CHANGELOG:                                       │
//! │  • v0.1.0 — Initial port from Swift TextState     │
//! │                                                   │
//! │  HISTORY: git log --oneline -- src/text_state.rs  │
//! └──────────────────────────────────────────────────┘

/// Rich text type that supports styling modifiers, matching Swift's `TextState`.
///
/// `TextState` can represent plain text, styled text with modifiers like bold/italic/underline,
/// and concatenation of multiple text segments. It produces a formatted string representation
/// that uses XML-like tags for styled segments.
use std::fmt;
use std::hash::{Hash, Hasher};

/// A color value for text styling.
#[derive(Debug, Clone, PartialEq)]
pub enum Color {
    Red,
    Green,
    Blue,
    Pink,
    Purple,
    Custom(String),
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Color::Red => write!(f, "red"),
            Color::Green => write!(f, "green"),
            Color::Blue => write!(f, "blue"),
            Color::Pink => write!(f, "pink"),
            Color::Purple => write!(f, "purple"),
            Color::Custom(s) => write!(f, "{}", s),
        }
    }
}

/// Font weight for text styling.
#[derive(Debug, Clone, PartialEq)]
pub enum FontWeight {
    UltraLight,
    Thin,
    Light,
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
    Black,
}

impl fmt::Display for FontWeight {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FontWeight::UltraLight => write!(f, "ultraLight"),
            FontWeight::Thin => write!(f, "thin"),
            FontWeight::Light => write!(f, "light"),
            FontWeight::Regular => write!(f, "regular"),
            FontWeight::Medium => write!(f, "medium"),
            FontWeight::Semibold => write!(f, "semibold"),
            FontWeight::Bold => write!(f, "bold"),
            FontWeight::Heavy => write!(f, "heavy"),
            FontWeight::Black => write!(f, "black"),
        }
    }
}

/// Font specification for text styling.
#[derive(Debug, Clone, PartialEq)]
pub enum Font {
    LargeTitle,
    Title,
    Title2,
    Title3,
    Headline,
    Subheadline,
    Body,
    Callout,
    Footnote,
    Caption,
    Caption2,
}

/// A text modifier applied to a TextState segment.
#[derive(Debug, Clone, PartialEq)]
pub enum TextModifier {
    BaselineOffset(f64),
    Bold,
    Font(Option<Font>),
    FontWeight(Option<FontWeight>),
    ForegroundColor(Option<Color>),
    Italic,
    Kerning(f64),
    Strikethrough(bool, Option<Color>),
    Tracking(f64),
    Underline(bool, Option<Color>),
}

/// A data type for describing rich text content.
///
/// Supports plain text, styled text with modifiers, and concatenation.
/// Produces a formatted dump representation matching Swift's `customDump` output.
#[derive(Debug, Clone)]
pub enum TextState {
    /// Plain text with no styling.
    Verbatim(String),
    /// Text with modifiers applied.
    Modified(Box<TextState>, Vec<TextModifier>),
    /// Two text states concatenated.
    Concatenated(Box<TextState>, Box<TextState>),
}

impl TextState {
    /// Create a plain text state.
    pub fn new(s: impl Into<String>) -> Self {
        TextState::Verbatim(s.into())
    }

    /// Apply bold styling.
    pub fn bold(self) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Bold])
    }

    /// Apply italic styling.
    pub fn italic(self) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Italic])
    }

    /// Apply a baseline offset.
    pub fn baseline_offset(self, offset: f64) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::BaselineOffset(offset)])
    }

    /// Apply a font.
    pub fn font(self, font: Option<Font>) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Font(font)])
    }

    /// Apply a font weight.
    pub fn font_weight(self, weight: Option<FontWeight>) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::FontWeight(weight)])
    }

    /// Apply a foreground color.
    pub fn foreground_color(self, color: Option<Color>) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::ForegroundColor(color)])
    }

    /// Apply kerning.
    pub fn kerning(self, kerning: f64) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Kerning(kerning)])
    }

    /// Apply strikethrough styling.
    pub fn strikethrough(self) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Strikethrough(true, None)])
    }

    /// Apply strikethrough styling with options.
    pub fn strikethrough_with(self, active: bool, color: Option<Color>) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Strikethrough(active, color)])
    }

    /// Apply tracking.
    pub fn tracking(self, tracking: f64) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Tracking(tracking)])
    }

    /// Apply underline styling.
    pub fn underline(self) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Underline(true, None)])
    }

    /// Apply underline styling with options.
    pub fn underline_with(self, active: bool, color: Option<Color>) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Underline(active, color)])
    }

    /// Extract the raw string content (flattened, no styling).
    pub fn raw_text(&self) -> String {
        match self {
            TextState::Verbatim(s) => s.clone(),
            TextState::Modified(inner, _) => inner.raw_text(),
            TextState::Concatenated(lhs, rhs) => {
                format!("{}{}", lhs.raw_text(), rhs.raw_text())
            }
        }
    }

    /// Produce a custom dump representation matching Swift's `customDump` format.
    ///
    /// Plain text → `"Hello, world!"`
    /// Bold → `**text**`
    /// Italic → `_text_`
    /// Modifiers → XML-like tags
    pub fn custom_dump(&self) -> String {
        match self {
            TextState::Verbatim(s) => s.clone(),
            TextState::Modified(inner, modifiers) => {
                let text = inner.custom_dump();
                let mut result = text;
                for modifier in modifiers {
                    result = apply_modifier_dump(&result, modifier);
                }
                result
            }
            TextState::Concatenated(lhs, rhs) => {
                format!("{}{}", lhs.custom_dump(), rhs.custom_dump())
            }
        }
    }
}

/// Apply a modifier to a dump string, producing the formatted representation.
fn apply_modifier_dump(text: &str, modifier: &TextModifier) -> String {
    match modifier {
        TextModifier::Bold => format!("**{}**", text),
        TextModifier::Italic => format!("_{}_", text),
        TextModifier::BaselineOffset(offset) => {
            format!("<baseline-offset={offset}>{text}</baseline-offset>")
        }
        TextModifier::Font(Some(_font)) => {
            // Swift strips the font tag in customDump, just shows the text
            text.to_string()
        }
        TextModifier::Font(None) => text.to_string(),
        TextModifier::FontWeight(Some(weight)) => {
            format!("<font-weight={weight}>{text}</font-weight>")
        }
        TextModifier::FontWeight(None) => text.to_string(),
        TextModifier::ForegroundColor(Some(color)) => {
            format!("<foreground-color={color}>{text}</foreground-color>")
        }
        TextModifier::ForegroundColor(None) => text.to_string(),
        TextModifier::Kerning(k) => {
            format!("<kerning={k}>{text}</kerning>")
        }
        TextModifier::Strikethrough(true, None) => format!("~~{text}~~"),
        TextModifier::Strikethrough(true, Some(color)) => {
            format!("<s color={color}>{text}</s>")
        }
        TextModifier::Strikethrough(false, _) => text.to_string(),
        TextModifier::Tracking(t) => {
            format!("<tracking={t}>{text}</tracking>")
        }
        TextModifier::Underline(true, None) => format!("<u>{text}</u>"),
        TextModifier::Underline(true, Some(color)) => {
            format!("<u color={color}>{text}</u>")
        }
        TextModifier::Underline(false, _) => text.to_string(),
    }
}

impl fmt::Display for TextState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.raw_text())
    }
}

impl std::ops::Add for TextState {
    type Output = TextState;

    fn add(self, rhs: TextState) -> TextState {
        TextState::Concatenated(Box::new(self), Box::new(rhs))
    }
}

impl From<&str> for TextState {
    fn from(s: &str) -> Self {
        TextState::Verbatim(s.to_string())
    }
}

impl From<String> for TextState {
    fn from(s: String) -> Self {
        TextState::Verbatim(s)
    }
}

impl PartialEq for TextState {
    fn eq(&self, other: &Self) -> bool {
        // Structural equality — different variants are never equal
        match (self, other) {
            (TextState::Verbatim(a), TextState::Verbatim(b)) => a == b,
            (TextState::Modified(a_inner, a_mods), TextState::Modified(b_inner, b_mods)) => {
                a_inner == b_inner && a_mods == b_mods
            }
            (TextState::Concatenated(a1, a2), TextState::Concatenated(b1, b2)) => {
                a1 == b1 && a2 == b2
            }
            _ => false,
        }
    }
}

impl Eq for TextState {}

impl Hash for TextState {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            TextState::Verbatim(s) => s.hash(state),
            TextState::Modified(inner, _) => inner.hash(state),
            TextState::Concatenated(lhs, rhs) => {
                lhs.hash(state);
                rhs.hash(state);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // === Tests ported from Swift: TextStateTests.swift ===

    /// Port of `testTextState` — plain text custom dump
    #[test]
    fn test_text_state_plain_dump() {
        let text = TextState::new("Hello, world!");
        assert_eq!(
            format!("\"{}\"", text.custom_dump()),
            "\"Hello, world!\""
        );
    }

    /// Port of `testTextState` — bold + italic concatenation dump
    #[test]
    fn test_text_state_bold_italic_dump() {
        let text = TextState::new("Hello, ")
            + TextState::new("world").bold().italic()
            + TextState::new("!");

        let dump = text.custom_dump();
        assert_eq!(dump, "Hello, _**world**_!");
    }

    /// Port of `testTextState` — all modifiers dump
    #[test]
    fn test_text_state_all_modifiers_dump() {
        let text = TextState::new("Offset by 10.5").baseline_offset(10.5)
            + TextState::new("\n") + TextState::new("Headline").font(Some(Font::Headline))
            + TextState::new("\n") + TextState::new("No font").font(None)
            + TextState::new("\n") + TextState::new("Light font weight").font_weight(Some(FontWeight::Light))
            + TextState::new("\n") + TextState::new("No font weight").font_weight(None)
            + TextState::new("\n") + TextState::new("Red").foreground_color(Some(Color::Red))
            + TextState::new("\n") + TextState::new("No color").foreground_color(None)
            + TextState::new("\n") + TextState::new("Italic").italic()
            + TextState::new("\n") + TextState::new("Kerning of 2.5").kerning(2.5)
            + TextState::new("\n") + TextState::new("Stricken").strikethrough()
            + TextState::new("\n") + TextState::new("Stricken green").strikethrough_with(true, Some(Color::Green))
            + TextState::new("\n") + TextState::new("Not stricken blue").strikethrough_with(false, Some(Color::Blue))
            + TextState::new("\n") + TextState::new("Tracking of 5.5").tracking(5.5)
            + TextState::new("\n") + TextState::new("Underlined").underline()
            + TextState::new("\n") + TextState::new("Underlined pink").underline_with(true, Some(Color::Pink))
            + TextState::new("\n") + TextState::new("Not underlined purple").underline_with(false, Some(Color::Pink));

        let dump = text.custom_dump();
        let expected = "\
<baseline-offset=10.5>Offset by 10.5</baseline-offset>
Headline
No font
<font-weight=light>Light font weight</font-weight>
No font weight
<foreground-color=red>Red</foreground-color>
No color
_Italic_
<kerning=2.5>Kerning of 2.5</kerning>
~~Stricken~~
<s color=green>Stricken green</s>
Not stricken blue
<tracking=5.5>Tracking of 5.5</tracking>
<u>Underlined</u>
<u color=pink>Underlined pink</u>
Not underlined purple";

        assert_eq!(dump, expected);
    }

    // === Tests from existing tca-navigation port ===

    #[test]
    fn test_text_state_display() {
        let text = TextState::new("Hello, world!");
        assert_eq!(text.to_string(), "Hello, world!");
    }

    #[test]
    fn test_text_state_concatenation_display() {
        let text = TextState::new("Hello, ") + TextState::new("world") + TextState::new("!");
        assert_eq!(text.to_string(), "Hello, world!");
    }

    #[test]
    fn test_text_state_verbatim_equality() {
        let a = TextState::new("Hello");
        let b = TextState::new("Hello");
        assert_eq!(a, b);
    }

    #[test]
    fn test_text_state_verbatim_inequality() {
        let a = TextState::new("Hello");
        let b = TextState::new("World");
        assert_ne!(a, b);
    }

    #[test]
    fn test_text_state_concatenated_equality() {
        let a = TextState::new("Hello, ") + TextState::new("world!");
        let b = TextState::new("Hello, ") + TextState::new("world!");
        assert_eq!(a, b);
    }

    #[test]
    fn test_text_state_verbatim_vs_concatenated() {
        let a = TextState::new("Hello, world!");
        let b = TextState::new("Hello, ") + TextState::new("world!");
        // Different variants are never structurally equal
        assert_ne!(a, b);
    }

    #[test]
    fn test_text_state_modified_equality() {
        let a = TextState::new("Bold").bold();
        let b = TextState::new("Bold").bold();
        assert_eq!(a, b);
    }

    #[test]
    fn test_text_state_different_modifiers_inequality() {
        let a = TextState::new("text").bold();
        let b = TextState::new("text").italic();
        assert_ne!(a, b);
    }
}
