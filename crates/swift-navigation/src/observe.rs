//! ┌──────────────────────────────────────────────────┐
//! │  OBSERVE                                          │
//! │  Core reactive observation entry point            │
//! ├──────────────────────────────────────────────────┤
//! │                                                   │
//! │   observe(closure)                                │
//! │       │                                           │
//! │       ├─► run closure synchronously               │
//! │       │                                           │
//! │       └─► return ObserveToken                     │
//! │              │                                    │
//! │              └─ drop ──► cancel observation        │
//! │                                                   │
//! │   Observable trait                                 │
//! │       on_change(cb) ──► ObserveToken              │
//! │                                                   │
//! ├──────────────────────────────────────────────────┤
//! │  WHY: Central API matching Swift's observe().     │
//! │  Runs closure once synchronously, returns token   │
//! │  for lifetime management.                         │
//! │  ALTERNATIVES: Channels (async-only), signals     │
//! │  (no transaction support).                        │
//! │  TESTED BY: #[cfg(test)] mod tests (inline)       │
//! │  EDGE CASES: Closure runs exactly once on create; │
//! │  transaction context captured at call site.        │
//! │                                                   │
//! │  CHANGELOG:                                       │
//! │  • v0.1.0 — Initial port from Swift observe()     │
//! │                                                   │
//! │  HISTORY: git log --oneline -- src/observe.rs     │
//! └──────────────────────────────────────────────────┘

/// The core `observe` function for reactive state observation.
///
/// In Swift, `observe` uses `withPerceptionTracking` to automatically detect which
/// `@Observable`/`@Perceptible` properties are accessed and re-runs the closure when
/// they change. Rust doesn't have this runtime property access tracking.
///
/// Our Rust implementation provides a callback-based observation system:
/// - `observe` takes a closure and runs it immediately (synchronously)
/// - Returns an `ObserveToken` that cancels the observation when dropped
/// - The closure receives the current `UITransaction`
///
/// For reactive re-evaluation, use `Observable` trait implementations that notify
/// when state changes.
use crate::observe_token::ObserveToken;
use crate::ui_transaction::UITransaction;

/// Execute a closure immediately and return an `ObserveToken`.
///
/// The closure runs synchronously on the first call. The token controls the
/// observation lifetime -- dropping it cancels any ongoing observation.
///
/// This matches Swift's behavior where `observe` calls the closure synchronously
/// on creation.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::observe;
///
/// let mut ran = false;
/// // observe() runs the closure immediately and returns a token.
/// let token = observe(move || {
///     // This runs synchronously right away.
/// });
///
/// // The token is alive -- observation is active.
/// assert!(!token.is_cancelled());
///
/// // Dropping the token cancels the observation.
/// drop(token);
/// ```
///
/// Store tokens in a `Vec` to extend their lifetime:
///
/// ```rust
/// use swift_navigation::observe;
///
/// let mut tokens = Vec::new();
///
/// observe(|| { /* first observer */ }).store_in(&mut tokens);
/// observe(|| { /* second observer */ }).store_in(&mut tokens);
///
/// // Both observations remain active until `tokens` is dropped.
/// assert_eq!(tokens.len(), 2);
/// ```
pub fn observe(mut apply: impl FnMut() + Send + 'static) -> ObserveToken {
    // Run synchronously on first call (matching Swift behavior)
    apply();
    ObserveToken::new(move || {
        // Cancellation — no more re-evaluations
        drop(apply);
    })
}

/// Execute a closure with the current transaction and return an `ObserveToken`.
///
/// Same as [`observe`] but the closure receives the current [`UITransaction`].
/// This is useful when you need to inspect transaction metadata (animation flags,
/// custom keys) at observation time.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::{observe_with_transaction, UITransaction, UITransactionKey};
///
/// // Define a custom transaction key.
/// enum AnimateKey {}
/// impl UITransactionKey for AnimateKey {
///     type Value = bool;
///     fn default_value() -> bool { false }
/// }
///
/// // Outside any transaction scope, the key has its default value.
/// let token = observe_with_transaction(|transaction| {
///     assert!(!transaction.get::<AnimateKey>());
/// });
/// drop(token);
/// ```
///
/// Inside a transaction scope, the key value propagates:
///
/// ```rust
/// use swift_navigation::{
///     observe_with_transaction, with_ui_transaction_value, UITransactionKey,
/// };
///
/// enum FlagKey {}
/// impl UITransactionKey for FlagKey {
///     type Value = bool;
///     fn default_value() -> bool { false }
/// }
///
/// with_ui_transaction_value::<FlagKey, _>(true, || {
///     let _token = observe_with_transaction(|tx| {
///         assert!(tx.get::<FlagKey>());
///     });
/// });
/// ```
pub fn observe_with_transaction(
    mut apply: impl FnMut(UITransaction) + Send + 'static,
) -> ObserveToken {
    // Run synchronously with current transaction
    let current = UITransaction::current();
    apply(current);
    ObserveToken::new(move || {
        drop(apply);
    })
}

/// Trait for types that can be observed for changes.
///
/// This is the Rust equivalent of Swift's `@Observable` / `@Perceptible`.
/// Implementors provide a way to subscribe to changes.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::observe::Observable;
/// use swift_navigation::ObserveToken;
/// use std::sync::{Arc, Mutex};
///
/// /// A simple observable counter.
/// struct Counter {
///     value: i32,
///     listeners: Arc<Mutex<Vec<Box<dyn Fn() + Send>>>>,
/// }
///
/// impl Counter {
///     fn new(value: i32) -> Self {
///         Self { value, listeners: Arc::new(Mutex::new(Vec::new())) }
///     }
/// }
///
/// impl Observable for Counter {
///     fn on_change(&self, callback: Box<dyn Fn() + Send>) -> ObserveToken {
///         self.listeners.lock().unwrap().push(callback);
///         ObserveToken::empty()
///     }
/// }
///
/// let counter = Counter::new(0);
/// let token = counter.on_change(Box::new(|| {
///     // Called when counter changes.
/// }));
/// assert!(!token.is_cancelled());
/// ```
pub trait Observable {
    /// Subscribe to changes. The callback is called whenever the observable's
    /// state changes. Returns an `ObserveToken` to control the subscription lifetime.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::observe::Observable;
    /// use swift_navigation::ObserveToken;
    ///
    /// struct MyState;
    ///
    /// impl Observable for MyState {
    ///     fn on_change(&self, callback: Box<dyn Fn() + Send>) -> ObserveToken {
    ///         // In a real implementation, store the callback and call it on changes.
    ///         ObserveToken::empty()
    ///     }
    /// }
    ///
    /// let state = MyState;
    /// let token = state.on_change(Box::new(|| println!("changed")));
    /// assert!(!token.is_cancelled());
    /// ```
    fn on_change(&self, callback: Box<dyn Fn() + Send>) -> ObserveToken;
}

#[cfg(test)]
mod tests {
    use super::*;

    // === Tests ported from Swift: ObserveTests.swift ===

    /// Port of `testIsolation` — observe runs synchronously on first call
    #[test]
    fn test_observe_runs_synchronously() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};

        let ran = Arc::new(AtomicBool::new(false));
        let ran_clone = ran.clone();
        let _token = observe(move || {
            ran_clone.store(true, Ordering::SeqCst);
        });
        assert!(ran.load(Ordering::SeqCst));
    }

    /// Port of `testIsolation` — with shared state
    #[test]
    fn test_observe_synchronous_shared_state() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicI32, Ordering};

        let count = Arc::new(AtomicI32::new(0));
        let count_clone = count.clone();
        let _token = observe(move || {
            count_clone.store(1, Ordering::SeqCst);
        });
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    /// Port of `testTokenStorage` — tokens can be stored in a Vec
    #[test]
    fn test_observe_token_storage() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicI32, Ordering};

        let count = Arc::new(AtomicI32::new(0));
        let mut tokens = Vec::new();

        let c1 = count.clone();
        observe(move || {
            c1.fetch_add(1, Ordering::SeqCst);
        })
        .store_in(&mut tokens);

        let c2 = count.clone();
        observe(move || {
            c2.fetch_add(1, Ordering::SeqCst);
        })
        .store_in(&mut tokens);

        // Both closures ran synchronously
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }

    /// Port of `testObserveToken` (LifetimeTests.swift) — dropping token cancels observation
    #[test]
    fn test_observe_token_lifetime() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};

        let observed = Arc::new(AtomicBool::new(false));
        let obs_clone = observed.clone();

        let token = observe(move || {
            obs_clone.store(true, Ordering::SeqCst);
        });

        assert!(observed.load(Ordering::SeqCst));

        // Token is alive — observation is active
        assert!(!token.is_cancelled());

        // Drop token — observation cancelled
        drop(token);
    }

    /// Minimal test: just UITransaction::current() inside with_ui_transaction_value (no observe)
    #[test]
    fn test_transaction_current_inside_scope() {
        use crate::ui_transaction::{UITransactionKey, UITransaction, with_ui_transaction_value};

        enum TestKey {}
        impl UITransactionKey for TestKey {
            type Value = bool;
            fn default_value() -> bool { false }
        }

        with_ui_transaction_value::<TestKey, _>(true, || {
            let current = UITransaction::current();
            assert!(current.get::<TestKey>());
        });
    }

    /// Test: create ObserveToken inside with_ui_transaction_value scope
    #[test]
    fn test_observe_token_inside_scope() {
        use crate::ui_transaction::{UITransactionKey, UITransaction, with_ui_transaction_value};

        enum TestKey {}
        impl UITransactionKey for TestKey {
            type Value = bool;
            fn default_value() -> bool { false }
        }

        with_ui_transaction_value::<TestKey, _>(true, || {
            let current = UITransaction::current();
            assert!(current.get::<TestKey>());
            let _token = ObserveToken::empty();
        });
    }

    /// Test: observe_with_transaction inside with_ui_transaction_value
    #[test]
    fn test_observe_with_transaction_minimal() {
        use crate::ui_transaction::{UITransactionKey, with_ui_transaction_value};

        enum TestKey {}
        impl UITransactionKey for TestKey {
            type Value = bool;
            fn default_value() -> bool { false }
        }

        with_ui_transaction_value::<TestKey, _>(true, || {
            let _t = observe_with_transaction(|_| {});
        });
    }

    /// Port of `testTransactionMerging` — observe with transaction
    #[test]
    fn test_observe_with_transaction() {
        use crate::ui_transaction::{UITransactionKey, with_ui_transaction_value};

        enum IsSetKey {}
        impl UITransactionKey for IsSetKey {
            type Value = bool;
            fn default_value() -> bool { false }
        }

        // Outside any scope — isSet is false
        let token1 = observe_with_transaction(|transaction| {
            assert!(!transaction.get::<IsSetKey>());
        });

        // Inside a transaction scope
        with_ui_transaction_value::<IsSetKey, _>(true, || {
            let _token2 = observe_with_transaction(|transaction| {
                assert!(transaction.get::<IsSetKey>());
            });
        });

        // Back outside — isSet is false again
        let _token3 = observe_with_transaction(|transaction| {
            assert!(!transaction.get::<IsSetKey>());
        });

        drop(token1);
    }
}
