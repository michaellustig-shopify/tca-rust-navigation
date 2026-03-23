//! ┌──────────────────────────────────────────────────┐
//! │  TRINITY                                          │
//! │  Pre-commit sync: docs + tests + source           │
//! ├──────────────────────────────────────────────────┤
//! │                                                   │
//! │   ┌──────┐   ┌───────┐   ┌────────┐             │
//! │   │ Docs │◄──┤Trinity├──►│ Tests  │             │
//! │   └──┬───┘   └───┬───┘   └───┬────┘             │
//! │      │           │           │                    │
//! │      └───────────┼───────────┘                    │
//! │                  ▼                                │
//! │            ┌──────────┐                           │
//! │            │  Source  │                           │
//! │            └──────────┘                           │
//! │                                                   │
//! ├──────────────────────────────────────────────────┤
//! │  WHY: Ensures documentation, tests, and source    │
//! │  stay in sync on every commit. Part of the        │
//! │  oxidize porting workflow.                         │
//! │  ALTERNATIVES: Manual review (drift-prone),       │
//! │  CI-only checks (too late in the loop).           │
//! │  TESTED BY: (placeholder — not yet implemented)   │
//! │  EDGE CASES: Stub binary — exits with error if    │
//! │  invoked before `trinity init`.                   │
//! │                                                   │
//! │  CHANGELOG:                                       │
//! │  • v0.1.0 — Stub binary with init guidance        │
//! │                                                   │
//! │  HISTORY: git log --oneline -- src/main.rs        │
//! └──────────────────────────────────────────────────┘

fn main() {
    eprintln!("ERROR: Trinity is not initialized. Run `trinity init` first.");
    eprintln!("Trinity ensures your documentation, tests, and source code stay in sync.");
    eprintln!("This will scan your codebase and may use API tokens. See `trinity init --help`.");
    std::process::exit(1);
}
