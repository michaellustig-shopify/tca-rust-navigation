//! ┌──────────────────────────────────────────────────────┐
//! │  SWIFT-NAVIGATION                                    │
//! │  State-driven navigation tools for Rust              │
//! ├──────────────────────────────────────────────────────┤
//! │                                                      │
//! │   ┌──────────┐   ┌──────────┐   ┌──────────────┐    │
//! │   │TextState  │   │AlertState│   │NavigationPath│    │
//! │   │  +mods    │   │ +buttons │   │  +serde      │    │
//! │   └────┬─────┘   └────┬─────┘   └──────┬───────┘    │
//! │        │              │                 │            │
//! │        └──────┬───────┘                 │            │
//! │               ▼                         ▼            │
//! │   ┌───────────────────┐   ┌─────────────────────┐   │
//! │   │    UIBinding      │   │   UITransaction     │   │
//! │   │ field / case proj │   │  thread-local keys  │   │
//! │   └────────┬──────────┘   └──────────┬──────────┘   │
//! │            │                         │              │
//! │            └────────┬────────────────┘              │
//! │                     ▼                               │
//! │            ┌─────────────────┐                      │
//! │            │  observe()      │                      │
//! │            │  ObserveToken   │                      │
//! │            └─────────────────┘                      │
//! │                                                      │
//! ├──────────────────────────────────────────────────────┤
//! │  WHY: Port of Point-Free's swift-navigation v2.7.0   │
//! │  to Rust. Framework-agnostic — works with any UI     │
//! │  framework (Ratatui, Iced, Dioxus) or non-UI.        │
//! │                                                      │
//! │  ALTERNATIVES: Hand-rolling navigation state per     │
//! │  app. This crate provides tested, composable         │
//! │  primitives matching a proven Swift design.           │
//! │                                                      │
//! │  TESTED BY: Inline #[cfg(test)] in each module       │
//! │  EDGE CASES: See per-module headers                   │
//! │                                                      │
//! │  CHANGELOG:                                          │
//! │  • v0.1.0 — Initial port from swift-navigation 2.7.0│
//! │                                                      │
//! │  HISTORY: git log --oneline --follow -- src/lib.rs   │
//! └──────────────────────────────────────────────────────┘

pub mod alert_state;
pub mod button_state;
pub mod confirmation_dialog_state;
pub mod navigate_path;
pub mod observe;
pub mod observe_token;
pub mod text_state;
pub mod ui_bindable;
pub mod ui_binding;
pub mod ui_transaction;

pub use alert_state::AlertState;
pub use button_state::{ButtonRole, ButtonState, ButtonStateAction};
pub use confirmation_dialog_state::{ConfirmationDialogState, TitleVisibility};
pub use navigate_path::UINavigationPath;
pub use observe::{observe, observe_with_transaction};
pub use observe_token::ObserveToken;
pub use text_state::TextState;
pub use ui_bindable::{UIBindable, UIBindingIdentifier};
pub use ui_binding::UIBinding;
pub use ui_transaction::{UITransaction, UITransactionKey, with_ui_transaction, with_ui_transaction_value};
