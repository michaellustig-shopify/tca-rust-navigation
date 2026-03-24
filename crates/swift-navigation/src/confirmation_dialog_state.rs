//! ┌──────────────────────────────────────────────────────┐
//! │  CONFIRMATION DIALOG STATE                          │
//! │  Data-driven action sheet / confirmation dialog      │
//! ├──────────────────────────────────────────────────────┤
//! │                                                      │
//! │   ConfirmationDialogState<Action>                    │
//! │   ┌───────────────────────────────────┐              │
//! │   │ title:      TextState             │              │
//! │   │ visibility: Auto|Hidden|Visible   │              │
//! │   │ message:    Option<TextState>     │              │
//! │   │ buttons:    Vec<ButtonState<Act>> │              │
//! │   └────────────────┬──────────────────┘              │
//! │                    │ .map(f)                          │
//! │                    ▼                                  │
//! │   ConfirmationDialogState<ParentAction>               │
//! │                                                      │
//! ├──────────────────────────────────────────────────────┤
//! │  WHY: Like AlertState but for bottom-sheet-style     │
//! │  confirmation dialogs with title visibility control.  │
//! │  ALTERNATIVES: Reusing AlertState (loses visibility   │
//! │  control and semantic distinction).                   │
//! │  TESTED BY: #[cfg(test)] mod tests (inline)           │
//! │  EDGE CASES: title_visibility ignored in Eq/Hash;    │
//! │  id ignored in Eq/Hash; with_title defaults to Auto. │
//! │                                                      │
//! │  CHANGELOG:                                          │
//! │  • v0.1.0 — Initial port from Swift                  │
//! │                                                      │
//! │  HISTORY: git log --oneline --                        │
//! │           src/confirmation_dialog_state.rs            │
//! └──────────────────────────────────────────────────────┘

/// Confirmation dialog state for describing confirmation dialogs.
///
/// Maps to Swift's `ConfirmationDialogState<Action>`. Equality ignores `id`.
use std::hash::{Hash, Hasher};
use uuid::Uuid;
use crate::button_state::ButtonState;
use crate::text_state::TextState;

/// Controls the visibility of a confirmation dialog's title.
///
/// # Examples
///
/// ```
/// use swift_navigation::TitleVisibility;
///
/// // Default is Automatic
/// let vis = TitleVisibility::default();
/// assert_eq!(vis, TitleVisibility::Automatic);
///
/// // All three variants
/// let hidden = TitleVisibility::Hidden;
/// let visible = TitleVisibility::Visible;
/// assert_ne!(hidden, visible);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TitleVisibility {
    /// The system decides whether to show the title.
    #[default]
    Automatic,
    /// The title is hidden.
    Hidden,
    /// The title is always visible.
    Visible,
}

/// A data type describing the state of a confirmation dialog.
///
/// Similar to [`AlertState`](crate::AlertState) but includes title visibility
/// control for bottom-sheet-style confirmation dialogs.
///
/// # Examples
///
/// ```
/// use swift_navigation::{
///     ConfirmationDialogState, TitleVisibility, ButtonState, ButtonRole, TextState,
/// };
///
/// // Create a confirmation dialog with visible title and two buttons
/// let dialog = ConfirmationDialogState::new(
///     TitleVisibility::Visible,
///     TextState::new("Delete All?"),
///     vec![
///         ButtonState::send(Some(ButtonRole::Destructive), Some(true), TextState::new("Delete")),
///         ButtonState::send(Some(ButtonRole::Cancel), None, TextState::new("Cancel")),
///     ],
///     Some(TextState::new("This will remove all items.")),
/// );
///
/// assert_eq!(dialog.title, TextState::new("Delete All?"));
/// assert_eq!(dialog.title_visibility, TitleVisibility::Visible);
/// assert_eq!(dialog.buttons.len(), 2);
/// ```
#[derive(Debug, Clone)]
pub struct ConfirmationDialogState<Action> {
    /// Unique identifier (ignored in equality/hash).
    pub id: Uuid,
    /// The dialog title.
    pub title: TextState,
    /// How the title should be displayed.
    pub title_visibility: TitleVisibility,
    /// Optional message body.
    pub message: Option<TextState>,
    /// Buttons displayed in the dialog.
    pub buttons: Vec<ButtonState<Action>>,
}

impl<Action> ConfirmationDialogState<Action> {
    /// Create a new confirmation dialog state with explicit title visibility.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::{
    ///     ConfirmationDialogState, TitleVisibility, ButtonState, ButtonRole, TextState,
    /// };
    ///
    /// let dialog = ConfirmationDialogState::new(
    ///     TitleVisibility::Hidden,
    ///     TextState::new("Logout?"),
    ///     vec![ButtonState::send(None, Some("logout"), TextState::new("Log Out"))],
    ///     None,
    /// );
    ///
    /// assert_eq!(dialog.title_visibility, TitleVisibility::Hidden);
    /// assert!(dialog.message.is_none());
    /// ```
    pub fn new(
        title_visibility: TitleVisibility,
        title: TextState,
        buttons: Vec<ButtonState<Action>>,
        message: Option<TextState>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            title,
            title_visibility,
            message,
            buttons,
        }
    }

    /// Convenience: create with automatic title visibility.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::{
    ///     ConfirmationDialogState, TitleVisibility, ButtonState, TextState,
    /// };
    ///
    /// let dialog = ConfirmationDialogState::with_title(
    ///     TextState::new("Save Changes?"),
    ///     vec![
    ///         ButtonState::send(None, Some("save"), TextState::new("Save")),
    ///         ButtonState::send(None, Some("discard"), TextState::new("Discard")),
    ///     ],
    ///     Some(TextState::new("You have unsaved changes.")),
    /// );
    ///
    /// // Defaults to Automatic visibility
    /// assert_eq!(dialog.title_visibility, TitleVisibility::Automatic);
    /// assert_eq!(dialog.title, TextState::new("Save Changes?"));
    /// ```
    pub fn with_title(
        title: TextState,
        buttons: Vec<ButtonState<Action>>,
        message: Option<TextState>,
    ) -> Self {
        Self::new(TitleVisibility::Automatic, title, buttons, message)
    }

    /// Transform the action type across all buttons.
    ///
    /// Maps every button's action from type `Action` to type `B`.
    /// Title, message, title visibility, and id are preserved.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::{
    ///     ConfirmationDialogState, TitleVisibility, ButtonState, ButtonRole, TextState,
    /// };
    ///
    /// let dialog = ConfirmationDialogState::new(
    ///     TitleVisibility::Visible,
    ///     TextState::new("Remove?"),
    ///     vec![ButtonState::send(
    ///         Some(ButtonRole::Destructive),
    ///         Some(42_i32),
    ///         TextState::new("Remove"),
    ///     )],
    ///     None,
    /// );
    ///
    /// let mapped = dialog.map(|n| n.to_string());
    ///
    /// assert_eq!(mapped.title_visibility, TitleVisibility::Visible);
    /// mapped.buttons[0].with_action(|action| {
    ///     assert_eq!(action, Some(&"42".to_string()));
    /// });
    /// ```
    pub fn map<B>(self, f: impl Fn(Action) -> B) -> ConfirmationDialogState<B> {
        ConfirmationDialogState {
            id: self.id,
            title: self.title,
            title_visibility: self.title_visibility,
            message: self.message,
            buttons: self.buttons.into_iter().map(|b| b.map(&f)).collect(),
        }
    }
}

/// Equality ignores `id` and `title_visibility`, matching Swift upstream.
impl<Action: PartialEq> PartialEq for ConfirmationDialogState<Action> {
    fn eq(&self, other: &Self) -> bool {
        self.title == other.title
            && self.message == other.message
            && self.buttons == other.buttons
    }
}

impl<Action: Eq> Eq for ConfirmationDialogState<Action> {}

/// Hash ignores `id` and `title_visibility`, matching Swift upstream.
impl<Action: Hash> Hash for ConfirmationDialogState<Action> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.title.hash(state);
        self.message.hash(state);
        self.buttons.hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::button_state::ButtonRole;

    #[test]
    fn test_confirmation_dialog_state_equality_ignores_id() {
        let a = ConfirmationDialogState::with_title(
            TextState::new("Confirm?"),
            vec![ButtonState::send(
                Some(ButtonRole::Destructive),
                Some(true),
                TextState::new("Yes"),
            )],
            Some(TextState::new("Are you sure?")),
        );
        let b = ConfirmationDialogState::with_title(
            TextState::new("Confirm?"),
            vec![ButtonState::send(
                Some(ButtonRole::Destructive),
                Some(true),
                TextState::new("Yes"),
            )],
            Some(TextState::new("Are you sure?")),
        );
        assert_eq!(a, b);
    }

    #[test]
    fn test_confirmation_dialog_state_map() {
        let dialog = ConfirmationDialogState::new(
            TitleVisibility::Visible,
            TextState::new("Delete?"),
            vec![ButtonState::send(
                Some(ButtonRole::Destructive),
                Some(42_i32),
                TextState::new("Delete"),
            )],
            None,
        );
        let mapped = dialog.map(|n| n.to_string());
        assert_eq!(mapped.title, TextState::new("Delete?"));
        assert_eq!(mapped.title_visibility, TitleVisibility::Visible);
        mapped.buttons[0].with_action(|action| {
            assert_eq!(action, Some(&"42".to_string()));
        });
    }
}
