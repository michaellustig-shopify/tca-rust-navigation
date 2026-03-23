# Lesson 1: TextState -- Swift vs Rust

## What TextState Does

In swift-navigation, `TextState` is a data description of rich text. It does
not render anything itself. Instead, it captures what the text *is* -- its
content, its styling modifiers, and how segments concatenate -- so that a
snapshot test or custom dump can compare two pieces of text without touching
a UI framework.

Swift's version wraps `SwiftUI.Text` and piggybacks on its modifier API.
Rust has no SwiftUI, so the port takes a different approach.

## Swift: Wrapping SwiftUI.Text

```swift
// Swift -- swift-navigation's TextState
let text = TextState("Hello, ") + TextState("world").bold().italic() + TextState("!")
// customDump → "Hello, _**world**_!"
```

Under the hood, Swift's `TextState` stores a closure that builds a
`SwiftUI.Text`. The modifiers (`.bold()`, `.italic()`) are method calls on
`Text` that return a new `Text`. `TextState` intercepts them and records
what happened.

## Rust: An Enum Tree

Rust has no SwiftUI.Text to wrap, so the port models text as a three-variant
enum:

```rust
// From crates/swift-navigation/src/text_state.rs
pub enum TextState {
    Verbatim(String),
    Modified(Box<TextState>, Vec<TextModifier>),
    Concatenated(Box<TextState>, Box<TextState>),
}
```

Each modifier is an explicit enum variant rather than a method on a
framework type:

```rust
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
```

**Why the enum approach?** Swift can intercept method calls on `Text`
because it controls the framework type. Rust does not have a `Text` type to
wrap, so it encodes each modifier as data. This is actually more portable --
any rendering backend (Ratatui, Iced, Dioxus, or a plain terminal) can
interpret `TextModifier::Bold` however it wants.

## Builder-Style API

Despite the different internal representation, the call-site looks almost
identical:

```rust
// Rust -- from test_text_state_bold_italic_dump
let text = TextState::new("Hello, ")
    + TextState::new("world").bold().italic()
    + TextState::new("!");
```

Each modifier method consumes `self` and returns a new `TextState::Modified`:

```rust
pub fn bold(self) -> Self {
    TextState::Modified(Box::new(self), vec![TextModifier::Bold])
}
```

Concatenation uses Rust's `Add` trait:

```rust
impl std::ops::Add for TextState {
    type Output = TextState;
    fn add(self, rhs: TextState) -> TextState {
        TextState::Concatenated(Box::new(self), Box::new(rhs))
    }
}
```

## The custom_dump() Format

Swift's `customDump` produces a specific text format for snapshot testing.
The Rust port matches it exactly:

| Modifier | Format |
|---|---|
| Bold | `**text**` |
| Italic | `_text_` |
| Underline | `<u>text</u>` |
| Foreground color | `<foreground-color=red>text</foreground-color>` |
| Strikethrough | `~~text~~` |
| Baseline offset | `<baseline-offset=10.5>text</baseline-offset>` |

From the actual test:

```rust
// test_text_state_all_modifiers_dump
let text = TextState::new("Offset by 10.5").baseline_offset(10.5)
    + TextState::new("\n")
    + TextState::new("Red").foreground_color(Some(Color::Red))
    + TextState::new("\n")
    + TextState::new("Italic").italic();

assert_eq!(
    text.custom_dump(),
    "<baseline-offset=10.5>Offset by 10.5</baseline-offset>\n\
     <foreground-color=red>Red</foreground-color>\n\
     _Italic_"
);
```

## Equality: Structural, Not Visual

An important subtlety: two `TextState` values are equal only if their *tree
structure* matches, not just their visual output.

```rust
// From test_text_state_verbatim_vs_concatenated
let a = TextState::new("Hello, world!");
let b = TextState::new("Hello, ") + TextState::new("world!");
assert_ne!(a, b); // Different variants -- Verbatim vs Concatenated
```

This is intentional. Snapshot tests need to detect when the *construction*
of text changes, even if the output looks the same.

## Key Differences Summary

| Aspect | Swift | Rust |
|---|---|---|
| Internal model | Wraps `SwiftUI.Text` | Enum tree: `Verbatim`, `Modified`, `Concatenated` |
| Modifiers | Method calls on `Text` | `TextModifier` enum variants |
| Concatenation | `Text + Text` (SwiftUI) | `TextState + TextState` (via `Add` trait) |
| Construction | `TextState("Hello")` | `TextState::new("Hello")` |
| Display | `.body` returns `Text` | `.raw_text()` returns `String` |
| Dump format | `customDump(text)` | `text.custom_dump()` |
| Rendering | SwiftUI renders it | Consumer interprets the tree |

## Try It

1. Open `crates/swift-navigation/src/text_state.rs` and add a new modifier
   variant -- say `TextModifier::Superscript`. Add a `.superscript()` method
   on `TextState` and a dump format like `<sup>text</sup>`. Run the tests.

2. Modify `test_text_state_bold_italic_dump` to chain three modifiers:
   `.bold().italic().underline()`. Predict what `custom_dump()` will
   produce before running it. (Hint: modifiers nest from inside out.)

3. Write a test that uses `raw_text()` on a heavily modified `TextState`
   and verify that styling is completely stripped.
