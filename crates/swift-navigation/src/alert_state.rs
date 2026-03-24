//! ┌──────────────────────────────────────────────────┐
//! │  ALERT STATE                                      │
//! │  Data-driven alert presentation state             │
//! ├──────────────────────────────────────────────────┤
//! │                                                   │
//! │   AlertState<Action>                              │
//! │   ┌────────────────────────────────┐             │
//! │   │ title:   TextState             │             │
//! │   │ message: Option<TextState>     │             │
//! │   │ buttons: Vec<ButtonState<Act>> │             │
//! │   └────────────────┬───────────────┘             │
//! │                    │ .map(f)                      │
//! │                    ▼                              │
//! │   AlertState<ParentAction>                        │
//! │                                                   │
//! ├──────────────────────────────────────────────────┤
//! │  WHY: Separates alert description from            │
//! │  presentation. State is testable without UI.      │
//! │  ALTERNATIVES: Callback-based alerts (untestable),│
//! │  raw strings (no action mapping).                 │
//! │  TESTED BY: #[cfg(test)] mod tests (inline)       │
//! │  EDGE CASES: id ignored in Eq/Hash; empty buttons │
//! │  vec is valid; map transforms all button actions.  │
//! │                                                   │
//! │  CHANGELOG:                                       │
//! │  • v0.1.0 — Initial port from Swift AlertState    │
//! │                                                   │
//! │  HISTORY: git log --oneline -- src/alert_state.rs │
//! └──────────────────────────────────────────────────┘

/// Alert state for describing alerts to show to the user.
///
/// Maps to Swift's `AlertState<Action>`. Equality ignores `id`.
use std::hash::{Hash, Hasher};
use uuid::Uuid;
use crate::button_state::ButtonState;
use crate::text_state::TextState;

/// A data type describing the state of an alert.
///
/// The `Action` generic is the type of actions that can be sent from tapping a button.
///
/// # Examples
///
/// ```
/// use swift_navigation::{AlertState, ButtonState, ButtonRole, TextState};
///
/// // Create an alert with a title, message, and two buttons
/// let alert = AlertState::new(
///     TextState::new("Delete Item?"),
///     vec![
///         ButtonState::send(
///             Some(ButtonRole::Destructive),
///             Some(true),
///             TextState::new("Delete"),
///         ),
///         ButtonState::send(
///             Some(ButtonRole::Cancel),
///             None,
///             TextState::new("Cancel"),
///         ),
///     ],
///     Some(TextState::new("This action cannot be undone.")),
/// );
///
/// assert_eq!(alert.title, TextState::new("Delete Item?"));
/// assert_eq!(alert.buttons.len(), 2);
/// assert!(alert.message.is_some());
/// ```
#[derive(Debug, Clone)]
pub struct AlertState<Action> {
    /// Unique identifier (ignored in equality/hash).
    pub id: Uuid,
    /// The alert title.
    pub title: TextState,
    /// Optional message body.
    pub message: Option<TextState>,
    /// Buttons displayed in the alert.
    pub buttons: Vec<ButtonState<Action>>,
}

impl<Action> AlertState<Action> {
    /// Create a new alert state.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::{AlertState, ButtonState, ButtonRole, TextState};
    ///
    /// // Simple alert with no message and one OK button
    /// let alert = AlertState::new(
    ///     TextState::new("Success"),
    ///     vec![ButtonState::send(None, None::<()>, TextState::new("OK"))],
    ///     None,
    /// );
    ///
    /// assert_eq!(alert.title, TextState::new("Success"));
    /// assert!(alert.message.is_none());
    /// assert_eq!(alert.buttons.len(), 1);
    /// ```
    pub fn new(
        title: TextState,
        buttons: Vec<ButtonState<Action>>,
        message: Option<TextState>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            title,
            message,
            buttons,
        }
    }

    /// Transform the action type across all buttons.
    ///
    /// Maps every button's action from type `Action` to type `B`.
    /// The title, message, and id are preserved.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::{AlertState, ButtonState, ButtonRole, TextState};
    ///
    /// // An alert whose buttons send i32 actions
    /// let alert = AlertState::new(
    ///     TextState::new("Confirm?"),
    ///     vec![
    ///         ButtonState::send(Some(ButtonRole::Destructive), Some(1_i32), TextState::new("Yes")),
    ///         ButtonState::send(Some(ButtonRole::Cancel), Some(0_i32), TextState::new("No")),
    ///     ],
    ///     None,
    /// );
    ///
    /// // Map to String actions
    /// let mapped = alert.map(|n| format!("action_{n}"));
    ///
    /// mapped.buttons[0].with_action(|action| {
    ///     assert_eq!(action, Some(&"action_1".to_string()));
    /// });
    /// mapped.buttons[1].with_action(|action| {
    ///     assert_eq!(action, Some(&"action_0".to_string()));
    /// });
    /// ```
    pub fn map<B>(self, f: impl Fn(Action) -> B) -> AlertState<B> {
        AlertState {
            id: self.id,
            title: self.title,
            message: self.message,
            buttons: self.buttons.into_iter().map(|b| b.map(&f)).collect(),
        }
    }
}

/// Equality ignores `id`, matching Swift upstream.
impl<Action: PartialEq> PartialEq for AlertState<Action> {
    fn eq(&self, other: &Self) -> bool {
        self.title == other.title
            && self.message == other.message
            && self.buttons == other.buttons
    }
}

impl<Action: Eq> Eq for AlertState<Action> {}

/// Hash ignores `id`, matching Swift upstream.
impl<Action: Hash> Hash for AlertState<Action> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.title.hash(state);
        self.message.hash(state);
        self.buttons.hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::button_state::{ButtonRole, ButtonStateAction};

    // === Tests ported from Swift: AlertTests.swift ===

    #[test]
    fn test_alert_state_equality_ignores_id() {
        let a = AlertState::new(
            TextState::new("Alert!"),
            vec![
                ButtonState::new(
                    Some(ButtonRole::Destructive),
                    ButtonStateAction::Send(Some(true)),
                    TextState::new("Destroy"),
                ),
                ButtonState::new(
                    Some(ButtonRole::Cancel),
                    ButtonStateAction::Send(None),
                    TextState::new("Cancel"),
                ),
            ],
            Some(TextState::new("Something went wrong...")),
        );
        let b = AlertState::new(
            TextState::new("Alert!"),
            vec![
                ButtonState::new(
                    Some(ButtonRole::Destructive),
                    ButtonStateAction::Send(Some(true)),
                    TextState::new("Destroy"),
                ),
                ButtonState::new(
                    Some(ButtonRole::Cancel),
                    ButtonStateAction::Send(None),
                    TextState::new("Cancel"),
                ),
            ],
            Some(TextState::new("Something went wrong...")),
        );
        assert_eq!(a, b);
    }

    #[test]
    fn test_alert_state_inequality_different_title() {
        let a = AlertState::<bool>::new(TextState::new("Title A"), vec![], None);
        let b = AlertState::<bool>::new(TextState::new("Title B"), vec![], None);
        assert_ne!(a, b);
    }

    #[test]
    fn test_alert_state_map() {
        let alert = AlertState::new(
            TextState::new("Delete?"),
            vec![ButtonState::send(
                Some(ButtonRole::Destructive),
                Some(42_i32),
                TextState::new("Delete"),
            )],
            None,
        );
        let mapped = alert.map(|n| n.to_string());
        assert_eq!(mapped.title, TextState::new("Delete?"));
        mapped.buttons[0].with_action(|action| {
            assert_eq!(action, Some(&"42".to_string()));
        });
    }
}
