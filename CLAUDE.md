# rust-navigation

Rust port of [Point-Free's swift-navigation](https://github.com/pointfreeco/swift-navigation) v2.7.0.

## What This Is

State-driven navigation tools for Rust applications, ported from Swift. Framework-agnostic — works with any UI framework or non-UI contexts.

## Module Structure

```
crates/
├── swift-navigation/     # Core library (all navigation types)
│   └── src/
│       ├── lib.rs                        # Public API re-exports
│       ├── text_state.rs                 # Rich text with modifiers
│       ├── button_state.rs               # Button descriptions for alerts
│       ├── alert_state.rs                # Alert dialog state
│       ├── confirmation_dialog_state.rs  # Confirmation dialog state
│       ├── navigate_path.rs              # Type-erased navigation stack
│       ├── observe_token.rs              # Observation cancellation token
│       ├── observe.rs                    # observe() function
│       ├── ui_binding.rs                 # Two-way value bindings
│       ├── ui_bindable.rs                # Model binding wrapper
│       └── ui_transaction.rs             # Thread-local transaction context
└── trinity/              # Pre-commit sync tool (stub)
```

## Build & Test

```bash
cargo test                          # Run all 56 tests
cargo test -p swift-navigation      # Just the library tests
cargo clippy                        # Lint check
```

## Key Design Decisions

### No `@dynamicMemberLookup`
Swift uses `@dynamicMemberLookup` for `$model.property` syntax. In Rust, we use explicit closures:
- `binding.field(|m| m.name.clone(), |m, v| m.name = v)` — field projection
- `binding.case_project(|r| extract(r), |v| embed(v))` — enum case projection

### No `@Observable` Runtime Tracking
Swift's `observe` uses `withPerceptionTracking` to intercept property accesses. Rust's `observe` runs the closure synchronously once and returns a cancellation token. Reactive re-evaluation must be driven by the UI framework.

### CloneableAny Vtable Dispatch
`UITransaction` stores type-erased values as `Box<dyn CloneableAny>`. Due to a blanket impl `impl<T: Clone + 'static> CloneableAny for T`, method calls on `Box<dyn CloneableAny>` resolve to the blanket impl rather than the vtable. All internal access goes through explicit deref `(*box_value).method()` to force correct dispatch.

### UIBinding is !Send + !Sync
Uses `Rc<RefCell<T>>` — designed for single-threaded UI contexts.

## Upstream Mapping

| Upstream Module | Ported? | Notes |
|----------------|---------|-------|
| SwiftNavigation | Yes | Full core types |
| SwiftUINavigation | No | SwiftUI-specific |
| UIKitNavigation | No | UIKit-specific |
| AppKitNavigation | No | AppKit-specific |

## Versioning

Follows upstream versioning. Current: v2.7.0. SRS in `artifacts/v2.7.0/SRS.md`.
