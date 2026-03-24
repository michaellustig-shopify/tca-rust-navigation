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
///
/// # Examples
///
/// ```rust
/// use swift_navigation::text_state::Color;
///
/// let red = Color::Red;
/// assert_eq!(red.to_string(), "red");
///
/// let custom = Color::Custom("orange".to_string());
/// assert_eq!(custom.to_string(), "orange");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum Color {
    Red,
    Green,
    Blue,
    Pink,
    Purple,
    Custom(String),
}

/// Displays the color as a lowercase name string.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::text_state::Color;
///
/// assert_eq!(format!("{}", Color::Green), "green");
/// assert_eq!(format!("{}", Color::Custom("coral".into())), "coral");
/// ```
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
///
/// # Examples
///
/// ```rust
/// use swift_navigation::text_state::FontWeight;
///
/// let bold = FontWeight::Bold;
/// assert_eq!(bold.to_string(), "bold");
///
/// let light = FontWeight::UltraLight;
/// assert_eq!(light.to_string(), "ultraLight");
/// ```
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

/// Displays the font weight as a camelCase string matching Swift conventions.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::text_state::FontWeight;
///
/// assert_eq!(format!("{}", FontWeight::Semibold), "semibold");
/// assert_eq!(format!("{}", FontWeight::UltraLight), "ultraLight");
/// ```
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
///
/// # Examples
///
/// ```rust
/// use swift_navigation::text_state::Font;
///
/// let font = Font::Headline;
/// assert_eq!(format!("{:?}", font), "Headline");
///
/// let body = Font::Body;
/// assert_eq!(body, Font::Body);
/// ```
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
///
/// # Examples
///
/// ```rust
/// use swift_navigation::text_state::{TextModifier, Color, FontWeight};
///
/// let bold = TextModifier::Bold;
/// let italic = TextModifier::Italic;
/// assert_ne!(bold, italic);
///
/// let red = TextModifier::ForegroundColor(Some(Color::Red));
/// let weight = TextModifier::FontWeight(Some(FontWeight::Heavy));
/// assert_ne!(red, weight);
/// ```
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
///
/// # Examples
///
/// ```rust
/// use swift_navigation::text_state::TextState;
///
/// // Plain text
/// let plain = TextState::new("Hello");
/// assert_eq!(plain.to_string(), "Hello");
///
/// // Styled text with chained modifiers
/// let styled = TextState::new("world").bold().italic();
/// assert_eq!(styled.custom_dump(), "_**world**_");
///
/// // Concatenation via the + operator
/// let greeting = TextState::new("Hello, ") + TextState::new("world!");
/// assert_eq!(greeting.to_string(), "Hello, world!");
/// ```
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
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::TextState;
    ///
    /// let text = TextState::new("Hello, world!");
    /// assert_eq!(text.to_string(), "Hello, world!");
    ///
    /// // Also accepts String
    /// let text = TextState::new(String::from("owned"));
    /// assert_eq!(text.to_string(), "owned");
    /// ```
    pub fn new(s: impl Into<String>) -> Self {
        TextState::Verbatim(s.into())
    }

    /// Apply bold styling.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::TextState;
    ///
    /// let text = TextState::new("important").bold();
    /// assert_eq!(text.custom_dump(), "**important**");
    /// ```
    pub fn bold(self) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Bold])
    }

    /// Apply italic styling.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::TextState;
    ///
    /// let text = TextState::new("emphasis").italic();
    /// assert_eq!(text.custom_dump(), "_emphasis_");
    /// ```
    pub fn italic(self) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Italic])
    }

    /// Apply a baseline offset.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::TextState;
    ///
    /// let text = TextState::new("superscript").baseline_offset(5.0);
    /// assert_eq!(text.custom_dump(), "<baseline-offset=5>superscript</baseline-offset>");
    /// ```
    pub fn baseline_offset(self, offset: f64) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::BaselineOffset(offset)])
    }

    /// Apply a font.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::{TextState, Font};
    ///
    /// let text = TextState::new("Title").font(Some(Font::Headline));
    /// // Font is stripped in custom_dump (matching Swift behavior)
    /// assert_eq!(text.custom_dump(), "Title");
    /// assert_eq!(text.raw_text(), "Title");
    /// ```
    pub fn font(self, font: Option<Font>) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Font(font)])
    }

    /// Apply a font weight.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::{TextState, FontWeight};
    ///
    /// let text = TextState::new("heavy").font_weight(Some(FontWeight::Heavy));
    /// assert_eq!(text.custom_dump(), "<font-weight=heavy>heavy</font-weight>");
    /// ```
    pub fn font_weight(self, weight: Option<FontWeight>) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::FontWeight(weight)])
    }

    /// Apply a foreground color.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::{TextState, Color};
    ///
    /// let text = TextState::new("error").foreground_color(Some(Color::Red));
    /// assert_eq!(text.custom_dump(), "<foreground-color=red>error</foreground-color>");
    ///
    /// // Passing None clears the color (no-op in dump)
    /// let text = TextState::new("plain").foreground_color(None);
    /// assert_eq!(text.custom_dump(), "plain");
    /// ```
    pub fn foreground_color(self, color: Option<Color>) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::ForegroundColor(color)])
    }

    /// Apply kerning.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::TextState;
    ///
    /// let text = TextState::new("spaced").kerning(2.5);
    /// assert_eq!(text.custom_dump(), "<kerning=2.5>spaced</kerning>");
    /// ```
    pub fn kerning(self, kerning: f64) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Kerning(kerning)])
    }

    /// Apply strikethrough styling.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::TextState;
    ///
    /// let text = TextState::new("deleted").strikethrough();
    /// assert_eq!(text.custom_dump(), "~~deleted~~");
    /// ```
    pub fn strikethrough(self) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Strikethrough(true, None)])
    }

    /// Apply strikethrough styling with options.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::{TextState, Color};
    ///
    /// let text = TextState::new("removed").strikethrough_with(true, Some(Color::Red));
    /// assert_eq!(text.custom_dump(), "<s color=red>removed</s>");
    ///
    /// // Inactive strikethrough is a no-op
    /// let text = TextState::new("kept").strikethrough_with(false, None);
    /// assert_eq!(text.custom_dump(), "kept");
    /// ```
    pub fn strikethrough_with(self, active: bool, color: Option<Color>) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Strikethrough(active, color)])
    }

    /// Apply tracking.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::TextState;
    ///
    /// let text = TextState::new("wide").tracking(3.0);
    /// assert_eq!(text.custom_dump(), "<tracking=3>wide</tracking>");
    /// ```
    pub fn tracking(self, tracking: f64) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Tracking(tracking)])
    }

    /// Apply underline styling.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::TextState;
    ///
    /// let text = TextState::new("linked").underline();
    /// assert_eq!(text.custom_dump(), "<u>linked</u>");
    /// ```
    pub fn underline(self) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Underline(true, None)])
    }

    /// Apply underline styling with options.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::{TextState, Color};
    ///
    /// let text = TextState::new("link").underline_with(true, Some(Color::Blue));
    /// assert_eq!(text.custom_dump(), "<u color=blue>link</u>");
    ///
    /// // Inactive underline is a no-op
    /// let text = TextState::new("plain").underline_with(false, Some(Color::Blue));
    /// assert_eq!(text.custom_dump(), "plain");
    /// ```
    pub fn underline_with(self, active: bool, color: Option<Color>) -> Self {
        TextState::Modified(Box::new(self), vec![TextModifier::Underline(active, color)])
    }

    /// Extract the raw string content (flattened, no styling).
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::TextState;
    ///
    /// let text = TextState::new("Hello").bold().italic();
    /// assert_eq!(text.raw_text(), "Hello");
    ///
    /// let concat = TextState::new("A") + TextState::new("B").bold();
    /// assert_eq!(concat.raw_text(), "AB");
    /// ```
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
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::text_state::TextState;
    ///
    /// let text = TextState::new("Hello, ")
    ///     + TextState::new("world").bold().italic()
    ///     + TextState::new("!");
    /// assert_eq!(text.custom_dump(), "Hello, _**world**_!");
    /// ```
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

/// Displays the raw text content, stripping all styling.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::text_state::TextState;
///
/// let text = TextState::new("styled").bold().italic();
/// assert_eq!(format!("{}", text), "styled");
///
/// let concat = TextState::new("A") + TextState::new("B");
/// assert_eq!(format!("{}", concat), "AB");
/// ```
impl fmt::Display for TextState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.raw_text())
    }
}

/// Concatenates two `TextState` values into a `Concatenated` variant.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::text_state::TextState;
///
/// let greeting = TextState::new("Hello, ") + TextState::new("world!");
/// assert_eq!(greeting.to_string(), "Hello, world!");
///
/// // Chaining multiple segments
/// let full = TextState::new("A") + TextState::new("B") + TextState::new("C");
/// assert_eq!(full.to_string(), "ABC");
/// ```
impl std::ops::Add for TextState {
    type Output = TextState;

    fn add(self, rhs: TextState) -> TextState {
        TextState::Concatenated(Box::new(self), Box::new(rhs))
    }
}

/// Creates a `TextState::Verbatim` from a string slice.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::text_state::TextState;
///
/// let text: TextState = "hello".into();
/// assert_eq!(text.to_string(), "hello");
/// ```
impl From<&str> for TextState {
    fn from(s: &str) -> Self {
        TextState::Verbatim(s.to_string())
    }
}

/// Creates a `TextState::Verbatim` from an owned `String`.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::text_state::TextState;
///
/// let text: TextState = String::from("owned").into();
/// assert_eq!(text.to_string(), "owned");
/// ```
impl From<String> for TextState {
    fn from(s: String) -> Self {
        TextState::Verbatim(s)
    }
}

/// Structural equality: two `TextState` values are equal only if they have
/// the same variant structure and identical content. A `Verbatim("AB")` is
/// not equal to a `Concatenated("A", "B")` even though their raw text matches.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::text_state::TextState;
///
/// let a = TextState::new("hello");
/// let b = TextState::new("hello");
/// assert_eq!(a, b);
///
/// // Different variants are never equal, even with the same raw text
/// let verbatim = TextState::new("AB");
/// let concat = TextState::new("A") + TextState::new("B");
/// assert_ne!(verbatim, concat);
/// ```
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

/// Hashes based on the discriminant and inner content. Modified variants hash
/// by their inner text (ignoring modifiers), matching the structural approach.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::text_state::TextState;
/// use std::collections::HashSet;
///
/// let mut set = HashSet::new();
/// set.insert(TextState::new("hello"));
/// set.insert(TextState::new("hello"));
/// assert_eq!(set.len(), 1);
/// ```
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
