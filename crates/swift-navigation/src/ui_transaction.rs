//! ┌──────────────────────────────────────────────────┐
//! │  UI TRANSACTION                                   │
//! │  Thread-local key-value context for state changes │
//! ├──────────────────────────────────────────────────┤
//! │                                                   │
//! │   thread_local CURRENT_TRANSACTION                │
//! │   ┌───────────────────────────┐                  │
//! │   │ HashMap<TypeId, Erased>   │                  │
//! │   └─────────┬─────────────────┘                  │
//! │             │                                     │
//! │   with_ui_transaction(tx, || { ... })             │
//! │       │                                           │
//! │       ├─ merge tx into current                    │
//! │       ├─ run body                                 │
//! │       └─ restore previous                         │
//! │                                                   │
//! ├──────────────────────────────────────────────────┤
//! │  WHY: Transactions propagate metadata (animation  │
//! │  style, flags) through nested observe() calls.    │
//! │  Thread-local replaces Swift's @TaskLocal.        │
//! │  ALTERNATIVES: Explicit parameter passing (noisy),│
//! │  global mutable state (not scoped).               │
//! │  TESTED BY: #[cfg(test)] mod tests (inline)       │
//! │  EDGE CASES: Nested scopes merge and restore;     │
//! │  inner scope can override outer key values.        │
//! │                                                   │
//! │  CHANGELOG:                                       │
//! │  • v0.1.0 — Initial port from Swift UITransaction │
//! │                                                   │
//! │  HISTORY: git log --oneline -- src/ui_transaction.rs│
//! └──────────────────────────────────────────────────┘

/// Thread-local transaction context for state changes.
///
/// Maps to Swift's `UITransaction`. Uses thread-local storage instead of Swift's `@TaskLocal`.
/// Transactions propagate custom key-value pairs through `observe` re-evaluations.
use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;

/// A trait for defining custom transaction keys.
///
/// Each key type defines a `Value` type and a `default_value()`.
/// Keys are identified by their `TypeId`.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::UITransactionKey;
///
/// /// A key that indicates whether animations are enabled.
/// enum AnimationKey {}
/// impl UITransactionKey for AnimationKey {
///     type Value = bool;
///     fn default_value() -> bool { false }
/// }
///
/// /// A key storing a custom duration in milliseconds.
/// enum DurationKey {}
/// impl UITransactionKey for DurationKey {
///     type Value = u64;
///     fn default_value() -> u64 { 300 }
/// }
/// ```
pub trait UITransactionKey: 'static {
    /// The type of value stored for this key.
    type Value: Clone + 'static;
    /// The default value when the key is not set.
    fn default_value() -> Self::Value;
}

/// An erased value stored in a transaction.
///
/// IMPORTANT: `CloneableAny` has a blanket impl for all `T: Clone + 'static`,
/// which means `Box<dyn CloneableAny>` itself satisfies the bound. Method calls
/// on `Box<dyn CloneableAny>` resolve to the blanket impl rather than vtable
/// dispatch. All access to the inner trait methods MUST go through explicit deref
/// (`*box_value`) to force vtable dispatch to the concrete type.
struct ErasedValue(Box<dyn CloneableAny>);

impl ErasedValue {
    /// Get the inner value as `&dyn Any` (dispatches through vtable).
    fn as_any_inner(&self) -> &dyn Any {
        (*self.0).as_any()
    }
}

impl Clone for ErasedValue {
    fn clone(&self) -> Self {
        ErasedValue((*self.0).clone_box())
    }
}

trait CloneableAny: Any {
    fn clone_box(&self) -> Box<dyn CloneableAny>;
    fn as_any(&self) -> &dyn Any;
}

impl<T: Clone + 'static> CloneableAny for T {
    fn clone_box(&self) -> Box<dyn CloneableAny> {
        Box::new(self.clone())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A transaction that carries key-value pairs through state changes.
///
/// Transactions are stored in thread-local storage and propagated through
/// `with_ui_transaction` scopes and `observe` re-evaluations.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::{UITransaction, UITransactionKey};
///
/// enum SpeedKey {}
/// impl UITransactionKey for SpeedKey {
///     type Value = f64;
///     fn default_value() -> f64 { 1.0 }
/// }
///
/// let mut tx = UITransaction::new();
///
/// // Before setting, the key returns its default.
/// assert_eq!(tx.get::<SpeedKey>(), 1.0);
///
/// // Set a value.
/// tx.set::<SpeedKey>(2.5);
/// assert_eq!(tx.get::<SpeedKey>(), 2.5);
/// ```
#[derive(Clone, Default)]
pub struct UITransaction {
    values: HashMap<TypeId, ErasedValue>,
}

impl UITransaction {
    /// Create an empty transaction.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UITransaction;
    ///
    /// let tx = UITransaction::new();
    /// assert!(tx.is_empty());
    /// ```
    pub fn new() -> Self {
        Self::default()
    }

    /// Get the value for a transaction key, or its default.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::{UITransaction, UITransactionKey};
    ///
    /// enum ThemeKey {}
    /// impl UITransactionKey for ThemeKey {
    ///     type Value = String;
    ///     fn default_value() -> String { "light".to_string() }
    /// }
    ///
    /// let tx = UITransaction::new();
    /// assert_eq!(tx.get::<ThemeKey>(), "light");
    /// ```
    pub fn get<K: UITransactionKey>(&self) -> K::Value {
        self.values
            .get(&TypeId::of::<K>())
            .and_then(|v| v.as_any_inner().downcast_ref::<K::Value>())
            .cloned()
            .unwrap_or_else(K::default_value)
    }

    /// Set the value for a transaction key.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::{UITransaction, UITransactionKey};
    ///
    /// enum EnabledKey {}
    /// impl UITransactionKey for EnabledKey {
    ///     type Value = bool;
    ///     fn default_value() -> bool { false }
    /// }
    ///
    /// let mut tx = UITransaction::new();
    /// tx.set::<EnabledKey>(true);
    /// assert!(tx.get::<EnabledKey>());
    /// ```
    pub fn set<K: UITransactionKey>(&mut self, value: K::Value) {
        self.values
            .insert(TypeId::of::<K>(), ErasedValue(Box::new(value)));
    }

    /// Check if the transaction has no values.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::{UITransaction, UITransactionKey};
    ///
    /// enum FooKey {}
    /// impl UITransactionKey for FooKey {
    ///     type Value = i32;
    ///     fn default_value() -> i32 { 0 }
    /// }
    ///
    /// let mut tx = UITransaction::new();
    /// assert!(tx.is_empty());
    ///
    /// tx.set::<FooKey>(42);
    /// assert!(!tx.is_empty());
    /// ```
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Merge another transaction into this one, with `other`'s values taking precedence.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::{UITransaction, UITransactionKey};
    ///
    /// enum AKey {}
    /// impl UITransactionKey for AKey {
    ///     type Value = i32;
    ///     fn default_value() -> i32 { 0 }
    /// }
    ///
    /// enum BKey {}
    /// impl UITransactionKey for BKey {
    ///     type Value = i32;
    ///     fn default_value() -> i32 { 0 }
    /// }
    ///
    /// let mut t1 = UITransaction::new();
    /// t1.set::<AKey>(1);
    ///
    /// let mut t2 = UITransaction::new();
    /// t2.set::<BKey>(2);
    ///
    /// let merged = t1.merging(&t2);
    /// assert_eq!(merged.get::<AKey>(), 1);
    /// assert_eq!(merged.get::<BKey>(), 2);
    /// ```
    pub fn merging(&self, other: &UITransaction) -> UITransaction {
        let mut result = self.clone();
        for (k, v) in &other.values {
            result.values.insert(*k, v.clone());
        }
        result
    }

    /// Get the current thread-local transaction.
    ///
    /// Returns whatever transaction is active in the current
    /// [`with_ui_transaction`] or [`with_ui_transaction_value`] scope,
    /// or an empty transaction if called outside any scope.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::{UITransaction, UITransactionKey, with_ui_transaction_value};
    ///
    /// enum ActiveKey {}
    /// impl UITransactionKey for ActiveKey {
    ///     type Value = bool;
    ///     fn default_value() -> bool { false }
    /// }
    ///
    /// // Outside any scope -- returns default.
    /// assert!(!UITransaction::current().get::<ActiveKey>());
    ///
    /// with_ui_transaction_value::<ActiveKey, _>(true, || {
    ///     // Inside a scope -- returns the scoped value.
    ///     assert!(UITransaction::current().get::<ActiveKey>());
    /// });
    /// ```
    pub fn current() -> UITransaction {
        CURRENT_TRANSACTION.with(|t| t.borrow().clone())
    }
}

impl std::fmt::Debug for UITransaction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UITransaction")
            .field("keys", &self.values.len())
            .finish()
    }
}

// Subscript-style access (matching Swift's `transaction[KeyType.self]`)
impl UITransaction {
    /// Get a value by key type (subscript-style).
    ///
    /// Equivalent to [`UITransaction::get`]. Provided for parity with Swift's
    /// subscript syntax `transaction[KeyType.self]`.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::{UITransaction, UITransactionKey};
    ///
    /// enum FlagKey {}
    /// impl UITransactionKey for FlagKey {
    ///     type Value = bool;
    ///     fn default_value() -> bool { false }
    /// }
    ///
    /// let tx = UITransaction::new();
    /// assert!(!tx.subscript_get::<FlagKey>());
    /// ```
    pub fn subscript_get<K: UITransactionKey>(&self) -> K::Value {
        self.get::<K>()
    }

    /// Set a value by key type (subscript-style).
    ///
    /// Equivalent to [`UITransaction::set`]. Provided for parity with Swift's
    /// subscript syntax `transaction[KeyType.self] = value`.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::{UITransaction, UITransactionKey};
    ///
    /// enum CountKey {}
    /// impl UITransactionKey for CountKey {
    ///     type Value = u32;
    ///     fn default_value() -> u32 { 0 }
    /// }
    ///
    /// let mut tx = UITransaction::new();
    /// tx.subscript_set::<CountKey>(5);
    /// assert_eq!(tx.subscript_get::<CountKey>(), 5);
    /// ```
    pub fn subscript_set<K: UITransactionKey>(&mut self, value: K::Value) {
        self.set::<K>(value);
    }
}

thread_local! {
    static CURRENT_TRANSACTION: RefCell<UITransaction> = RefCell::new(UITransaction::new());
}

/// Execute a closure with the given transaction merged into the current thread-local transaction.
///
/// The transaction values are merged (with the provided transaction taking precedence
/// over existing keys), the body runs, and then the previous transaction is restored.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::{UITransaction, UITransactionKey, with_ui_transaction};
///
/// enum ModeKey {}
/// impl UITransactionKey for ModeKey {
///     type Value = String;
///     fn default_value() -> String { "normal".into() }
/// }
///
/// let mut tx = UITransaction::new();
/// tx.set::<ModeKey>("turbo".into());
///
/// with_ui_transaction(tx, || {
///     assert_eq!(UITransaction::current().get::<ModeKey>(), "turbo");
/// });
///
/// // Restored after the scope exits.
/// assert_eq!(UITransaction::current().get::<ModeKey>(), "normal");
/// ```
pub fn with_ui_transaction<R>(transaction: UITransaction, body: impl FnOnce() -> R) -> R {
    CURRENT_TRANSACTION.with(|current| {
        let old = current.borrow().clone();
        let merged = old.merging(&transaction);
        *current.borrow_mut() = merged;
        let result = body();
        *current.borrow_mut() = old;
        result
    })
}

/// Execute a closure with a single transaction key value set.
///
/// Convenience wrapper around [`with_ui_transaction`] for setting a single key.
/// Nested calls merge correctly -- the inner scope overrides the outer value
/// for the same key, and the outer value is restored when the inner scope exits.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::{UITransaction, UITransactionKey, with_ui_transaction_value};
///
/// enum VerboseKey {}
/// impl UITransactionKey for VerboseKey {
///     type Value = bool;
///     fn default_value() -> bool { false }
/// }
///
/// assert!(!UITransaction::current().get::<VerboseKey>());
///
/// with_ui_transaction_value::<VerboseKey, _>(true, || {
///     assert!(UITransaction::current().get::<VerboseKey>());
///
///     // Nested scope can override.
///     with_ui_transaction_value::<VerboseKey, _>(false, || {
///         assert!(!UITransaction::current().get::<VerboseKey>());
///     });
///
///     // Outer value restored.
///     assert!(UITransaction::current().get::<VerboseKey>());
/// });
///
/// // Default restored.
/// assert!(!UITransaction::current().get::<VerboseKey>());
/// ```
pub fn with_ui_transaction_value<K: UITransactionKey, R>(
    value: K::Value,
    body: impl FnOnce() -> R,
) -> R {
    let mut transaction = UITransaction::new();
    transaction.set::<K>(value);
    with_ui_transaction(transaction, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    // === Test infrastructure matching Swift's IsSetKey / IsAlsoSetKey ===

    enum IsSetKey {}
    impl UITransactionKey for IsSetKey {
        type Value = bool;
        fn default_value() -> bool { false }
    }

    enum IsAlsoSetKey {}
    impl UITransactionKey for IsAlsoSetKey {
        type Value = bool;
        fn default_value() -> bool { false }
    }

    // Helper trait for ergonomic access in tests
    trait IsSetExt {
        fn is_set(&self) -> bool;
        fn set_is_set(&mut self, value: bool);
        fn is_also_set(&self) -> bool;
        fn set_is_also_set(&mut self, value: bool);
    }

    impl IsSetExt for UITransaction {
        fn is_set(&self) -> bool { self.get::<IsSetKey>() }
        fn set_is_set(&mut self, value: bool) { self.set::<IsSetKey>(value); }
        fn is_also_set(&self) -> bool { self.get::<IsAlsoSetKey>() }
        fn set_is_also_set(&mut self, value: bool) { self.set::<IsAlsoSetKey>(value); }
    }

    // === Tests ported from Swift: UITransactionTests.swift ===

    #[test]
    fn test_transaction_key_propagates() {
        assert!(!UITransaction::current().is_set());

        with_ui_transaction_value::<IsSetKey, _>(true, || {
            assert!(UITransaction::current().is_set());
        });

        assert!(!UITransaction::current().is_set());
    }

    #[test]
    fn test_transaction_merging() {
        // Outside any scope: both false
        assert!(!UITransaction::current().is_set());
        assert!(!UITransaction::current().is_also_set());

        with_ui_transaction_value::<IsSetKey, _>(true, || {
            // After setting isSet: isSet=true, isAlsoSet=false
            assert!(UITransaction::current().is_set());
            assert!(!UITransaction::current().is_also_set());

            with_ui_transaction_value::<IsAlsoSetKey, _>(true, || {
                // Inside nested scope: both true
                assert!(UITransaction::current().is_set());
                assert!(UITransaction::current().is_also_set());
            });

            // After leaving inner scope: isSet=true, isAlsoSet=false
            assert!(UITransaction::current().is_set());
            assert!(!UITransaction::current().is_also_set());
        });

        // After leaving all scopes: both false
        assert!(!UITransaction::current().is_set());
        assert!(!UITransaction::current().is_also_set());
    }

    #[test]
    fn test_synchronous_transaction_key() {
        assert!(!UITransaction::current().is_set());

        with_ui_transaction_value::<IsSetKey, _>(true, || {
            assert!(UITransaction::current().is_set());
        });

        assert!(!UITransaction::current().is_set());
    }

    #[test]
    fn test_override_transaction_key() {
        assert!(!UITransaction::current().is_set());

        with_ui_transaction_value::<IsSetKey, _>(true, || {
            assert!(UITransaction::current().is_set());

            with_ui_transaction_value::<IsSetKey, _>(false, || {
                assert!(!UITransaction::current().is_set());
            });

            assert!(UITransaction::current().is_set());
        });

        assert!(!UITransaction::current().is_set());
    }

    #[test]
    fn test_transaction_merge_method() {
        let mut t1 = UITransaction::new();
        t1.set_is_set(true);

        let mut t2 = UITransaction::new();
        t2.set_is_also_set(true);

        let merged = t1.merging(&t2);
        assert!(merged.is_set());
        assert!(merged.is_also_set());

        // t2 values override t1 when same key
        let mut t3 = UITransaction::new();
        t3.set_is_set(false);
        let overridden = t1.merging(&t3);
        assert!(!overridden.is_set());
    }
}
