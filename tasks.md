# Tasks

## Current Phase: Phase 0 (Audit complete) → Phase 3 (Doc Tests) next

## Blocked
- [ ] Trinity build — blocked on Phase 3 + Phase 5 judgment
- [ ] Neo4j ingestion — blocked on all prior phases

## Up Next (Priority Order)
- [ ] **Phase 0 Judgment Panel** — submit existing work for 5-model review before any changes
- [ ] Add doc tests to all public items in text_state.rs (16+ public items)
- [ ] Add doc tests to all public items in ui_binding.rs (12+ public items)
- [ ] Add doc tests to all public items in navigate_path.rs (10 public items)
- [ ] Add doc tests to all public items in button_state.rs (6 public items)
- [ ] Add doc tests to all public items in alert_state.rs (3 public items)
- [ ] Add doc tests to all public items in confirmation_dialog_state.rs (4 public items)
- [ ] Add doc tests to all public items in observe.rs (4 public items)
- [ ] Add doc tests to all public items in observe_token.rs (6 public items)
- [ ] Add doc tests to all public items in ui_bindable.rs (5 public items)
- [ ] Add doc tests to all public items in ui_transaction.rs (7 public items)
- [ ] Add doc tests to lib.rs re-exports (8 items)
- [ ] Fix 6 clippy warnings (type aliases for complex Box<dyn Fn> types in ui_binding.rs)
- [ ] Build Trinity binary (replace stub with real pre-commit checker)
- [ ] Run Trinity init
- [ ] Resolve 5 open FFI questions in docs/considerations/cross_platform_ffi.md
- [ ] REMINDER: Integrate into tca-rust-port (replace tca-navigation crate) — ONLY after judgment
- [ ] Build platform-specific FFI wrappers (WASM first, then iOS, then Android)

## Done
- [x] Phase 1: Clone and analyze upstream swift-navigation
- [x] Phase 2: Initialize Rust workspace
- [x] Phase 3 (partial): Port ALL upstream tests (56 tests, all passing)
- [x] Phase 4: Generate versioned SRS (artifacts/v2.7.0/SRS.md)
- [x] Phase 5: ASCII art file headers on all files
- [x] Phase 6 (partial): CLAUDE.md
- [x] Phase 7 (partial): Teaching curriculum (5 lessons)
- [x] Cross-platform FFI considerations doc
- [x] React navigation adapter sketch
- [x] Phase 0 Audit — oxidize.md created 2026-03-24

## Discovered During Audit
- [ ] 0 doc tests — every public item needs runnable `///` examples
- [ ] Clippy type_complexity warnings need type aliases
- [ ] Trinity stub needs full implementation
- [ ] No judgment panel has ever reviewed this work
- [ ] Internal tca-navigation should be deprecated in favor of this sibling
