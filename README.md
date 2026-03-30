# rust-navigation

Rust port of [Point-Free's swift-navigation](https://github.com/pointfreeco/swift-navigation) v2.7.0 -- state-driven navigation tools for Rust applications.

## What This Is

Framework-agnostic navigation primitives ported from Swift:

- **`AlertState`** -- Declarative alert dialog descriptions
- **`ConfirmationDialogState`** -- Confirmation dialog descriptions
- **`ButtonState`** -- Button descriptions with roles and actions
- **`TextState`** -- Rich text with modifiers (bold, italic, colors, fonts)
- **`UINavigationPath`** -- Type-erased navigation stack with serde support
- **`UIBinding`** -- Two-way value bindings with field and enum case projection
- **`UITransaction`** -- Thread-local transaction context
- **`observe()`** -- Observation function with cancellation tokens

## Quick Start

```bash
# Run all tests (56 tests)
cargo test

# Just the library
cargo test -p swift-navigation

# Lint
cargo clippy
```

## Usage with TCA

This crate is a sibling dependency of the [TCA Rust Port](https://github.com/michaellustig-shopify/tca-rust-port), providing navigation state management for all platform shells (SwiftUI, Jetpack Compose, Ratatui, Iced, WASM).

## Credits

- [Point-Free](https://www.pointfree.co/) -- original swift-navigation

## License

MIT
