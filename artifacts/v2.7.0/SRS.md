# Software Requirement Specification — swift-navigation (Rust Port)

**Upstream**: [pointfreeco/swift-navigation](https://github.com/pointfreeco/swift-navigation) v2.7.0
**Port Version**: 0.1.0
**Date**: 2026-03-22

---

## 1. Overview

This crate is a Rust port of Point-Free's swift-navigation library. It provides state-driven navigation tools that are framework-agnostic — usable with any Rust UI framework (Ratatui, Iced, Dioxus, egui) or non-UI contexts.

**What was ported:** The core `SwiftNavigation` module — all platform-agnostic types and functions.

**What was NOT ported (intentionally):**
- `SwiftUINavigation` — SwiftUI-specific view modifiers and bindings
- `UIKitNavigation` — UIKit control bindings and NavigationStackController
- `AppKitNavigation` — AppKit-specific extensions
- `@Observable`/`@Perceptible` runtime property tracking — Rust lacks runtime access interception
- `@CasePathable` macro — replaced with explicit `case_project(extract, embed)` closures
- `@dynamicMemberLookup` — replaced with explicit `field(getter, setter)` closures
- `ButtonState` animation support — not applicable in Rust
- `LocalizedStringResource` — Apple-specific localization

---

## 2. Functional Requirements

### 2.1 TextState

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| TS-01 | Plain text creation via `TextState::new(s)` | `test_text_state_display` |
| TS-02 | Concatenation via `+` operator | `test_text_state_concatenation_display` |
| TS-03 | Structural equality (different variants never equal) | `test_text_state_verbatim_vs_concatenated` |
| TS-04 | Bold modifier with `**text**` dump | `test_text_state_bold_italic_dump` |
| TS-05 | Italic modifier with `_text_` dump | `test_text_state_bold_italic_dump` |
| TS-06 | All modifiers: baseline_offset, font, font_weight, foreground_color, kerning, strikethrough, tracking, underline | `test_text_state_all_modifiers_dump` |
| TS-07 | Custom dump format matching Swift's customDump output | `test_text_state_plain_dump`, `test_text_state_all_modifiers_dump` |

### 2.2 ButtonState

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| BS-01 | Creation with role, action, and label | `test_button_state_basics` |
| BS-02 | `with_action` callback-style access | `test_button_state_basics`, `test_button_state_no_action` |
| BS-03 | `map` transforms action type | `test_button_state_map` |
| BS-04 | Equality ignores UUID `id` field | `test_button_state_equality_ignores_id` |
| BS-05 | `ButtonStateAction::map` | `test_button_state_action_map` |

### 2.3 AlertState

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| AS-01 | Creation with title, buttons, optional message | `test_alert_state_equality_ignores_id` |
| AS-02 | `map` transforms action type across all buttons | `test_alert_state_map` |
| AS-03 | Equality ignores UUID `id` field | `test_alert_state_equality_ignores_id` |
| AS-04 | Different titles are not equal | `test_alert_state_inequality_different_title` |

### 2.4 ConfirmationDialogState

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| CD-01 | Creation with TitleVisibility | `test_confirmation_dialog_state_map` |
| CD-02 | `with_title` convenience (Automatic visibility) | `test_confirmation_dialog_state_equality_ignores_id` |
| CD-03 | `map` transforms action type, preserves visibility | `test_confirmation_dialog_state_map` |
| CD-04 | Equality ignores UUID `id` and `title_visibility` | `test_confirmation_dialog_state_equality_ignores_id` |

### 2.5 UINavigationPath

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| NP-01 | Type-erased element storage via `append`/`get` | `test_navigation_path_basic_operations` |
| NP-02 | `count()` and `is_empty()` | `test_navigation_path_basic_operations` |
| NP-03 | `remove_last(k)` with panic on overflow | `test_navigation_path_remove_too_many` |
| NP-04 | Downcast via `get::<T>(index)` | `test_navigation_path_basic_operations` |
| NP-05 | CodableRepresentation encode/decode round-trip | `test_navigation_path_codable_round_trip` |
| NP-06 | `codable()` returns None when opaque elements present | `test_navigation_path_non_codable_element` |
| NP-07 | Custom types via `NavigationPathElement` trait | `test_navigation_path_custom_types` |

### 2.6 ObserveToken

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| OT-01 | Drop triggers cancel closure | `test_observe_token_drop_cancels` |
| OT-02 | Explicit `cancel()` with `is_cancelled()` state | `test_observe_token_explicit_cancel` |
| OT-03 | Cancel is idempotent (closure fires at most once) | `test_observe_token_cancel_idempotent` |
| OT-04 | `store_in` for Vec-based lifetime management | `test_observe_token_storage` |
| OT-05 | `empty()` token (no-op cancel) | `test_observe_token_empty` |

### 2.7 UIBinding

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| UB-01 | Source-of-truth binding via `new(value)` | `test_binding_basic_get_set` |
| UB-02 | Constant binding (writes ignored) | `test_binding_constant` |
| UB-03 | Field projection via `field(getter, setter)` | `test_binding_field_projection` |
| UB-04 | Optional unwrap via `unwrap()` | `test_binding_from_optional` |
| UB-05 | Stale unwrapped binding caches last value | `test_binding_from_optional` |
| UB-06 | Writes through stale unwrapped update cache locally | `test_binding_from_optional` |
| UB-07 | `to_optional()` wrapping | `test_binding_to_optional` |
| UB-08 | Writing None to optional binding is no-op | `test_binding_to_optional` |
| UB-09 | Enum case projection via `case_project(extract, embed)` | `test_binding_case_lookup` |
| UB-10 | Stale case binding writes are no-ops | `test_binding_case_cannot_replace_other_case` |
| UB-11 | Chained optional + case projection | `test_binding_optional_enum_case` |
| UB-12 | Transaction attachment via `with_transaction` | `test_binding_with_transaction` |

### 2.8 UIBindable

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| BA-01 | Property binding via `binding(getter, setter)` | `test_bindable_property_binding` |
| BA-02 | Two-way sync between model and binding | `test_bindable_property_binding` |
| BA-03 | UIBindingIdentifier equality (same model + same field) | `test_binding_identifier_equality` |
| BA-04 | UIBindingIdentifier inequality (different model or field) | `test_binding_identifier_equality` |

### 2.9 UITransaction

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| UT-01 | Thread-local current transaction | `test_transaction_key_propagates` |
| UT-02 | Custom key types via `UITransactionKey` trait | `test_transaction_key_propagates` |
| UT-03 | `with_ui_transaction_value` scoped propagation | `test_transaction_key_propagates` |
| UT-04 | Nested scopes merge (inner sees both keys) | `test_transaction_merging` |
| UT-05 | Scope restoration after exit | `test_transaction_merging` |
| UT-06 | Inner scope can override outer values | `test_override_transaction_key` |
| UT-07 | `merging` method (other takes precedence) | `test_transaction_merge_method` |

### 2.10 Observe

| ID | Requirement | Test Coverage |
|----|-------------|---------------|
| OB-01 | `observe` runs closure synchronously on first call | `test_observe_runs_synchronously` |
| OB-02 | Returns `ObserveToken` for lifetime management | `test_observe_token_lifetime` |
| OB-03 | Token storage in Vec | `test_observe_token_storage` |
| OB-04 | `observe_with_transaction` passes current transaction | `test_observe_with_transaction` |
| OB-05 | Transaction propagation through scoped observe | `test_observe_with_transaction` |

---

## 3. Architecture

### 3.1 Type Mapping (Swift → Rust)

| Swift | Rust | Notes |
|-------|------|-------|
| `@Observable class` | Manual `Rc<RefCell<T>>` | No runtime property tracking |
| `@UIBindable` | `UIBindable<Model>` struct | Explicit `binding(getter, setter)` |
| `UIBinding<Value>` | `UIBinding<Value>` | `Rc<dyn BindingLocation<Value>>` |
| `@dynamicMemberLookup` | `field(getter, setter)` / `case_project(extract, embed)` | Explicit closures |
| `@TaskLocal` | `thread_local!` + `RefCell` | Thread-local not task-local |
| `UINavigationPath.CodableRepresentation` | `CodableRepresentation` with serde | `NavigationPathElement` trait for custom types |
| `Set<ObserveToken>` | `Vec<ObserveToken>` | Rust doesn't need Set since we use identity equality |
| `withPerceptionTracking` | Not ported | Would require property access interception |

### 3.2 Crate Dependencies

- `uuid` v1 (v4 generation) — for AlertState/ButtonState/ConfirmationDialogState IDs
- `serde` v1 + `serde_json` v1 — for NavigationPath CodableRepresentation

### 3.3 Thread Safety

`UIBinding` uses `Rc<RefCell<T>>` — **not Send/Sync**. This is intentional: bindings are designed for single-threaded UI contexts, matching Swift's `@MainActor` isolation.

`ObserveToken` uses `AtomicBool` + `Mutex` — **Send + Sync**. Tokens can be created on one thread and cancelled from another.

`UITransaction` uses `thread_local!` — values are per-thread, not shared.

---

## 4. Verification Matrix

| Requirement | Test Count | Status |
|-------------|-----------|--------|
| TextState | 10 | PASS |
| ButtonState | 6 | PASS |
| AlertState | 3 | PASS |
| ConfirmationDialogState | 2 | PASS |
| NavigationPath | 5 | PASS |
| ObserveToken | 5 | PASS |
| UIBinding | 9 | PASS |
| UIBindable | 2 | PASS |
| UITransaction | 5 | PASS |
| Observe | 8 | PASS |
| **Total** | **56** | **ALL PASS** |
