//! ┌──────────────────────────────────────────────────┐
//! │  BUTTON STATE                                     │
//! │  Data type for alert/dialog action buttons        │
//! ├──────────────────────────────────────────────────┤
//! │                                                   │
//! │   ButtonState<Action>                             │
//! │   ┌─────────────────────────────┐                │
//! │   │ id: Uuid  (ignored in ==)   │                │
//! │   │ action: Send(Option<Act>)   │                │
//! │   │ label:  TextState           │                │
//! │   │ role:   Cancel|Destructive  │                │
//! │   └─────────────┬───────────────┘                │
//! │                 │ .map(f)                         │
//! │                 ▼                                 │
//! │   ButtonState<MappedAction>                       │
//! │                                                   │
//! ├──────────────────────────────────────────────────┤
//! │  WHY: Buttons carry actions generically so alerts │
//! │  and dialogs can map actions through reducers.    │
//! │  ALTERNATIVES: Closures (not Eq/Hash), enums     │
//! │  (less generic).                                  │
//! │  TESTED BY: #[cfg(test)] mod tests (inline)       │
//! │  EDGE CASES: id is UUID but ignored in Eq/Hash;  │
//! │  map transforms action type, preserves label.     │
//! │                                                   │
//! │  CHANGELOG:                                       │
//! │  • v0.1.0 — Initial port from Swift ButtonState   │
//! │                                                   │
//! │  HISTORY: git log --oneline -- src/button_state.rs│
//! └──────────────────────────────────────────────────┘

/// Button state for alerts and confirmation dialogs.
///
/// Maps to Swift's `ButtonState<Action>`. The `id` field is ignored in equality/hash
/// comparisons, matching upstream behavior.
use std::hash::{Hash, Hasher};
use uuid::Uuid;
use crate::text_state::TextState;

/// The role of a button in an alert or confirmation dialog.
///
/// # Examples
///
/// ```
/// use swift_navigation::ButtonRole;
///
/// let cancel = ButtonRole::Cancel;
/// let destructive = ButtonRole::Destructive;
///
/// assert_ne!(cancel, destructive);
/// assert_eq!(cancel, ButtonRole::Cancel);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ButtonRole {
    /// A cancel button that dismisses the alert.
    Cancel,
    /// A destructive button that performs an irreversible action.
    Destructive,
}

/// An action that can be sent from a button.
///
/// Wraps an `Option<Action>` so buttons can optionally fire an action when tapped.
/// `None` means the button dismisses without sending an action.
///
/// # Examples
///
/// ```
/// use swift_navigation::ButtonStateAction;
///
/// // An action that sends a value
/// let action = ButtonStateAction::Send(Some(42));
/// assert_eq!(action.action(), Some(&42));
///
/// // An action that sends nothing (e.g., a cancel button)
/// let dismiss: ButtonStateAction<i32> = ButtonStateAction::Send(None);
/// assert_eq!(dismiss.action(), None);
/// ```
#[derive(Debug, Clone)]
pub enum ButtonStateAction<Action> {
    /// Send an optional action, with no animation info (Rust doesn't need animation).
    Send(Option<Action>),
}

impl<Action> ButtonStateAction<Action> {
    /// Extract a reference to the inner action, if present.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::ButtonStateAction;
    ///
    /// let action = ButtonStateAction::Send(Some("hello"));
    /// assert_eq!(action.action(), Some(&"hello"));
    ///
    /// let none_action: ButtonStateAction<&str> = ButtonStateAction::Send(None);
    /// assert_eq!(none_action.action(), None);
    /// ```
    pub fn action(&self) -> Option<&Action> {
        match self {
            ButtonStateAction::Send(action) => action.as_ref(),
        }
    }

    /// Transform the action type.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::ButtonStateAction;
    ///
    /// let action = ButtonStateAction::Send(Some(10_i32));
    /// let mapped = action.map(|n| n.to_string());
    /// assert_eq!(mapped.action(), Some(&"10".to_string()));
    /// ```
    pub fn map<B>(self, f: impl FnOnce(Action) -> B) -> ButtonStateAction<B> {
        match self {
            ButtonStateAction::Send(action) => ButtonStateAction::Send(action.map(f)),
        }
    }
}

impl<Action: PartialEq> PartialEq for ButtonStateAction<Action> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (ButtonStateAction::Send(a), ButtonStateAction::Send(b)) => a == b,
        }
    }
}

impl<Action: Eq> Eq for ButtonStateAction<Action> {}

impl<Action: Hash> Hash for ButtonStateAction<Action> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            ButtonStateAction::Send(action) => action.hash(state),
        }
    }
}

/// A data type describing a button in an alert or confirmation dialog.
///
/// The `id` is a unique identifier for the button instance, but is **ignored**
/// in equality and hash comparisons (matching Swift upstream behavior).
///
/// # Examples
///
/// ```
/// use swift_navigation::{ButtonState, ButtonRole, TextState};
///
/// // Create a destructive "Delete" button that sends `true`
/// let button = ButtonState::send(
///     Some(ButtonRole::Destructive),
///     Some(true),
///     TextState::new("Delete"),
/// );
///
/// assert_eq!(button.role, Some(ButtonRole::Destructive));
/// assert_eq!(button.label, TextState::new("Delete"));
///
/// // Two buttons with the same content are equal (id is ignored)
/// let button2 = ButtonState::send(
///     Some(ButtonRole::Destructive),
///     Some(true),
///     TextState::new("Delete"),
/// );
/// assert_eq!(button, button2);
/// ```
#[derive(Debug, Clone)]
pub struct ButtonState<Action> {
    /// Unique identifier (ignored in equality/hash).
    pub id: Uuid,
    /// The action to send when tapped.
    pub action: ButtonStateAction<Action>,
    /// The button label.
    pub label: TextState,
    /// The button role (cancel, destructive, or none).
    pub role: Option<ButtonRole>,
}

impl<Action> ButtonState<Action> {
    /// Create a new button state.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::{ButtonState, ButtonStateAction, ButtonRole, TextState};
    ///
    /// let button = ButtonState::new(
    ///     Some(ButtonRole::Cancel),
    ///     ButtonStateAction::Send(None::<()>),
    ///     TextState::new("Cancel"),
    /// );
    /// assert_eq!(button.role, Some(ButtonRole::Cancel));
    /// assert_eq!(button.label, TextState::new("Cancel"));
    /// ```
    pub fn new(
        role: Option<ButtonRole>,
        action: ButtonStateAction<Action>,
        label: TextState,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            action,
            label,
            role,
        }
    }

    /// Convenience: create a button that sends an action.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::{ButtonState, ButtonRole, TextState};
    ///
    /// // A button that sends an action value
    /// let ok = ButtonState::send(None, Some("confirmed"), TextState::new("OK"));
    /// ok.with_action(|action| {
    ///     assert_eq!(action, Some(&"confirmed"));
    /// });
    ///
    /// // A cancel button that sends no action
    /// let cancel: ButtonState<&str> = ButtonState::send(
    ///     Some(ButtonRole::Cancel),
    ///     None,
    ///     TextState::new("Cancel"),
    /// );
    /// cancel.with_action(|action| {
    ///     assert!(action.is_none());
    /// });
    /// ```
    pub fn send(role: Option<ButtonRole>, action: Option<Action>, label: TextState) -> Self {
        Self::new(role, ButtonStateAction::Send(action), label)
    }

    /// Access the action via a callback.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::{ButtonState, TextState};
    ///
    /// let button = ButtonState::send(None, Some(99), TextState::new("Go"));
    /// button.with_action(|action| {
    ///     assert_eq!(action, Some(&99));
    /// });
    /// ```
    pub fn with_action(&self, perform: impl FnOnce(Option<&Action>)) {
        perform(self.action.action());
    }

    /// Transform the action type.
    ///
    /// Preserves the button's label, role, and id while mapping
    /// the action to a new type.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::{ButtonState, TextState};
    ///
    /// let button = ButtonState::send(None, Some(42_i32), TextState::new("Go"));
    /// let mapped = button.map(|n| format!("value:{n}"));
    ///
    /// mapped.with_action(|action| {
    ///     assert_eq!(action, Some(&"value:42".to_string()));
    /// });
    /// assert_eq!(mapped.label, TextState::new("Go"));
    /// ```
    pub fn map<B>(self, f: impl FnOnce(Action) -> B) -> ButtonState<B> {
        ButtonState {
            id: self.id,
            action: self.action.map(f),
            label: self.label,
            role: self.role,
        }
    }
}

/// Equality ignores `id`, matching Swift upstream.
impl<Action: PartialEq> PartialEq for ButtonState<Action> {
    fn eq(&self, other: &Self) -> bool {
        self.action == other.action && self.label == other.label && self.role == other.role
    }
}

impl<Action: Eq> Eq for ButtonState<Action> {}

/// Hash ignores `id`, matching Swift upstream.
impl<Action: Hash> Hash for ButtonState<Action> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.action.hash(state);
        self.label.hash(state);
        self.role.hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // === Tests ported from Swift: ButtonStateTests.swift ===
    // Note: testAsyncAnimationWarning is Swift-specific (async + animation).
    // We don't port it directly but test the sync withAction path.

    #[test]
    fn test_button_state_basics() {
        let button = ButtonState::send(
            Some(ButtonRole::Destructive),
            Some(42),
            TextState::new("Delete"),
        );
        assert_eq!(button.role, Some(ButtonRole::Destructive));
        assert_eq!(button.label, TextState::new("Delete"));
        button.with_action(|action| {
            assert_eq!(action, Some(&42));
        });
    }

    #[test]
    fn test_button_state_no_action() {
        let button: ButtonState<i32> = ButtonState::send(
            Some(ButtonRole::Cancel),
            None,
            TextState::new("Cancel"),
        );
        button.with_action(|action| {
            assert!(action.is_none());
        });
    }

    #[test]
    fn test_button_state_equality_ignores_id() {
        let a = ButtonState::send(None, Some(1), TextState::new("OK"));
        let b = ButtonState::send(None, Some(1), TextState::new("OK"));
        // Different UUIDs, but equal because id is ignored
        assert_ne!(a.id, b.id);
        assert_eq!(a, b);
    }

    #[test]
    fn test_button_state_map() {
        let button = ButtonState::send(None, Some(42_i32), TextState::new("Go"));
        let mapped = button.map(|n| n.to_string());
        mapped.with_action(|action| {
            assert_eq!(action, Some(&"42".to_string()));
        });
    }

    #[test]
    fn test_button_state_action_map() {
        let action = ButtonStateAction::Send(Some(10_i32));
        let mapped = action.map(|n| n * 2);
        assert_eq!(mapped.action(), Some(&20));
    }

    #[test]
    fn test_button_state_action_none_map() {
        let action: ButtonStateAction<i32> = ButtonStateAction::Send(None);
        let mapped = action.map(|n| n * 2);
        assert!(mapped.action().is_none());
    }
}
