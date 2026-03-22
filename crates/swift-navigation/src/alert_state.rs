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
