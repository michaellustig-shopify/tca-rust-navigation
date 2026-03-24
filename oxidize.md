# Oxidize: swift-navigation → Rust

**Upstream:** https://github.com/pointfreeco/swift-navigation @ v2.7.0 + TCA26 episode transcripts
**Port Version:** 2.7.0-oxidize.0 (audit — first oxidize-managed revision)
**Started:** 2026-03-22 (inferred from first commit)
**Audited:** 2026-03-24
**Last Updated:** 2026-03-24
**Current Phase:** Phase 0 (Audit) → entering Phase 3 next (close test gaps)
**Ralph Loop Iteration:** 0

## Context

This port tracks swift-navigation v2.7.0 but also incorporates TCA26 patterns from Point-Free episodes 354-358 (transcribed). The "upstream" is a hybrid: the tagged v2.7.0 release plus episode-sourced API evolution that hasn't shipped as a tagged release. Expect some misalignment with a strict oxidize recon phase — the spec is partially derived from transcripts, not just code.

This crate is a **sibling** to the TCA Rust port at `../tca-rust-port/`. It's declared as a workspace dependency there (`swift-navigation.workspace = true`). The TCA port also has an **internal** navigation crate (`crates/navigation/`) which is a simpler subset — this sibling is the canonical, more complete implementation.

## Phase Checklist

### Phase 0: Audit (retroactive)
- [x] Workspace structure analyzed: 2 crates (swift-navigation, trinity stub)
- [x] Test inventory: 56 tests, 56 passing, 0 failing, 0 ignored
- [x] Doc test inventory: **0 doc tests** — major gap
- [x] Documentation audit: ~88% doc coverage, 5 curriculum lessons, SRS complete
- [x] Upstream comparison: Core SwiftNavigation module fully ported; SwiftUINavigation/UIKitNavigation/AppKitNavigation excluded (platform-specific, out of scope)
- [x] Comparison with internal tca-navigation: Sibling is 3x larger, 51% more tests, strictly more complete
- [x] Platform bindings: None yet (WASM/iOS/Android planned)
- [x] Examples: None (library only, used by tca-rust-port examples)
- [x] SRS/Artifacts: artifacts/v2.7.0/SRS.md with full verification matrix
- [x] Trinity: STUB ONLY — not implemented
- [x] Git history: 7 commits on main branch
- [x] Clippy: 6 warnings (type_complexity in ui_binding.rs)
- [ ] **JUDGMENT PANEL** — not yet run

### Phase 1: Reconnaissance
- [x] Found upstream repository (swift-navigation v2.7.0)
- [x] Analyzed structure (core SwiftNavigation module mapped to 10 Rust modules)
- [x] Identified 56 upstream test cases (all ported)
- [x] Produced structured summary (via audit)
- [ ] **JUDGMENT PANEL** — not yet run under oxidize

### Phase 2: Initialize Rust Workspace
- [x] Workspace Cargo.toml with member crates
- [x] Standard deps configured (uuid, serde, serde_json)
- [x] .gitignore
- [x] CLAUDE.md
- [x] Trinity binary crate — STUB ONLY
- [x] progress.md
- [x] tasks.md
- [ ] **JUDGMENT PANEL** — not yet run under oxidize

### Phase 3: Port Tests First
- [x] 56/56 upstream test cases ported and passing
- [ ] **0 doc tests** — every public item needs `///` examples that compile as doc tests
- [ ] Upstream test parity verification (need formal comparison after judgment)
- [ ] **JUDGMENT PANEL** — not yet run

### Phase 4: Generate Versioned SRS
- [x] artifacts/v2.7.0/SRS.md with full verification matrix (56 tests mapped)
- [x] Type mapping (Swift → Rust) documented
- [ ] Formal verification matrix with doc test mapping — NOT PRESENT
- [ ] **JUDGMENT PANEL** — not yet run

### Phase 5: File Headers
- [x] ASCII art headers on all 11 source files + 1 trinity stub
- [x] Each includes: diagram, WHY, ALTERNATIVES, TESTED BY, EDGE CASES, CHANGELOG, HISTORY
- [ ] **JUDGMENT PANEL** — not yet run

### Phase 6: CLAUDE.md & Trinity Build
- [x] CLAUDE.md exists and is comprehensive
- [ ] Trinity crate — STUB, NOT BUILT (38-line placeholder)
- [ ] Trinity init — NOT RUN
- [ ] Pre-commit hook — NOT INSTALLED
- [ ] **JUDGMENT PANEL** — not yet run

### Phase 7: Teaching Curriculum
- [x] 5 lessons in docs/curriculum/ (TextState, Bindings, Transactions, NavigationPath, Ownership)
- [x] Cross-platform FFI considerations doc
- [x] React navigation adapter sketch
- [ ] Runnable exercises — NOT VERIFIED (no cargo examples in this workspace)
- [ ] **JUDGMENT PANEL** — not yet run

### Phase 8: Neo4j Knowledge Ingestion
- [ ] Not started

## Gaps Identified by Audit

1. **No doc tests** — 0 doc tests across 91 public items. Every `///` doc comment needs at least one runnable code example. This is the biggest gap.
2. **Trinity is a stub** — No pre-commit sync enforcement. The binary prints "not yet implemented" and exits.
3. **6 clippy warnings** — type_complexity in ui_binding.rs (complex Box<dyn Fn> types need type aliases)
4. **No formal judgment has ever reviewed this work** — All 56 tests and 11 modules were written in a single session without review.
5. **No oxidize versioning** — Now established as 2.7.0-oxidize.0.
6. **5 open questions in FFI doc** — UIBinding projection across FFI, NavigationPath type registration, TextState modifier preservation, serialization format, observe() integration.

## Recommended Entry Point

**Enter Ralph loop at Phase 3** — close the doc test gap first. The existing 56 unit tests are solid, but the complete absence of doc tests means documentation examples are untested and could drift. After doc tests, fix clippy warnings, then build Trinity.

Trigger Judgment Panel on existing work (Phase 0 Judgment) before proceeding.

## Metrics
- Tests ported: 56/56
- Tests passing: 56/56
- Doc tests: 0 (GAP)
- Modules ported: 10/10 (core SwiftNavigation)
- Doc coverage: ~88%
- Clippy warnings: 6
- Judgment rounds completed: 0 (pre-oxidize work)
- Oxidize version: 2.7.0-oxidize.0
