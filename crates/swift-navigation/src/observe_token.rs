//! ┌──────────────────────────────────────────────────┐
//! │  OBSERVE TOKEN                                    │
//! │  RAII cancellation token for observations         │
//! ├──────────────────────────────────────────────────┤
//! │                                                   │
//! │   ObserveToken                                    │
//! │   ┌──────────────────────────────┐               │
//! │   │ cancelled: AtomicBool        │               │
//! │   │ on_cancel: Mutex<Option<Fn>> │               │
//! │   └──────────┬───────────────────┘               │
//! │              │                                    │
//! │   .cancel()  │  Drop                              │
//! │       │      │    │                               │
//! │       └──────┴────┘                               │
//! │              ▼                                    │
//! │   on_cancel fires ONCE (at-most-once guarantee)   │
//! │                                                   │
//! ├──────────────────────────────────────────────────┤
//! │  WHY: Observations need deterministic cleanup.    │
//! │  Drop-based cancellation matches Swift's deinit.  │
//! │  ALTERNATIVES: Manual unsubscribe (error-prone),  │
//! │  Arc<AtomicBool> flag (no cleanup action).        │
//! │  TESTED BY: #[cfg(test)] mod tests (inline)       │
//! │  EDGE CASES: cancel() is idempotent; empty token  │
//! │  has no closure; store_in extends lifetime.        │
//! │                                                   │
//! │  CHANGELOG:                                       │
//! │  • v0.1.0 — Initial port from Swift ObserveToken  │
//! │                                                   │
//! │  HISTORY: git log --oneline -- src/observe_token.rs│
//! └──────────────────────────────────────────────────┘

/// A cancellation token for observations.
///
/// When dropped, the token cancels the observation. The cancel closure fires at most once.
/// This is the Rust equivalent of Swift's `ObserveToken`.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::fmt;

/// A token that controls the lifetime of an observation.
///
/// Dropping the token cancels the observation. Calling `cancel()` explicitly also works.
/// The cancel closure is guaranteed to fire at most once.
///
/// # Examples
///
/// ```
/// use swift_navigation::ObserveToken;
/// use std::sync::Arc;
/// use std::sync::atomic::{AtomicBool, Ordering};
///
/// let was_cancelled = Arc::new(AtomicBool::new(false));
/// let flag = was_cancelled.clone();
///
/// // The closure fires when the token is dropped
/// {
///     let _token = ObserveToken::new(move || {
///         flag.store(true, Ordering::SeqCst);
///     });
///     assert!(!was_cancelled.load(Ordering::SeqCst));
/// } // _token dropped here
///
/// assert!(was_cancelled.load(Ordering::SeqCst));
/// ```
pub struct ObserveToken {
    cancelled: AtomicBool,
    on_cancel: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl ObserveToken {
    /// Create a new token with a cancel closure.
    ///
    /// The closure fires exactly once, either when `cancel()` is called or
    /// when the token is dropped -- whichever comes first.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::ObserveToken;
    /// use std::sync::Arc;
    /// use std::sync::atomic::{AtomicUsize, Ordering};
    ///
    /// let count = Arc::new(AtomicUsize::new(0));
    /// let c = count.clone();
    ///
    /// let token = ObserveToken::new(move || {
    ///     c.fetch_add(1, Ordering::SeqCst);
    /// });
    ///
    /// // Cancel explicitly -- closure fires once
    /// token.cancel();
    /// assert_eq!(count.load(Ordering::SeqCst), 1);
    ///
    /// // Dropping after cancel does not fire the closure again
    /// drop(token);
    /// assert_eq!(count.load(Ordering::SeqCst), 1);
    /// ```
    pub fn new(on_cancel: impl FnOnce() + Send + 'static) -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            on_cancel: Mutex::new(Some(Box::new(on_cancel))),
        }
    }

    /// Create an empty token with no cancel action.
    ///
    /// Useful as a placeholder when no cleanup is needed.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::ObserveToken;
    ///
    /// let token = ObserveToken::empty();
    /// assert!(!token.is_cancelled());
    ///
    /// // Cancelling an empty token is safe -- no closure to run
    /// token.cancel();
    /// assert!(token.is_cancelled());
    /// ```
    pub fn empty() -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            on_cancel: Mutex::new(None),
        }
    }

    /// Check if this token has been cancelled.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::ObserveToken;
    ///
    /// let token = ObserveToken::new(|| {});
    /// assert!(!token.is_cancelled());
    ///
    /// token.cancel();
    /// assert!(token.is_cancelled());
    /// ```
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Cancel the observation. Fires the cancel closure at most once.
    ///
    /// Calling `cancel()` multiple times is safe -- the closure runs only
    /// on the first call.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::ObserveToken;
    /// use std::sync::Arc;
    /// use std::sync::atomic::{AtomicUsize, Ordering};
    ///
    /// let count = Arc::new(AtomicUsize::new(0));
    /// let c = count.clone();
    ///
    /// let token = ObserveToken::new(move || {
    ///     c.fetch_add(1, Ordering::SeqCst);
    /// });
    ///
    /// token.cancel();
    /// token.cancel();
    /// token.cancel();
    ///
    /// // Closure fired exactly once despite three cancel() calls
    /// assert_eq!(count.load(Ordering::SeqCst), 1);
    /// ```
    pub fn cancel(&self) {
        if self.cancelled.swap(true, Ordering::SeqCst) {
            return; // Already cancelled
        }
        if let Ok(mut guard) = self.on_cancel.lock() {
            if let Some(f) = guard.take() {
                f();
            }
        }
    }

    /// Store this token in a Vec, extending its lifetime.
    ///
    /// Tokens are cancelled when dropped, so storing them in a collection
    /// keeps the observation alive until the collection is dropped or cleared.
    ///
    /// # Examples
    ///
    /// ```
    /// use swift_navigation::ObserveToken;
    /// use std::sync::Arc;
    /// use std::sync::atomic::{AtomicUsize, Ordering};
    ///
    /// let count = Arc::new(AtomicUsize::new(0));
    /// let mut tokens = Vec::new();
    ///
    /// for _ in 0..3 {
    ///     let c = count.clone();
    ///     ObserveToken::new(move || {
    ///         c.fetch_add(1, Ordering::SeqCst);
    ///     })
    ///     .store_in(&mut tokens);
    /// }
    ///
    /// // No cancellations yet -- tokens are alive in the Vec
    /// assert_eq!(count.load(Ordering::SeqCst), 0);
    ///
    /// // Drop all tokens at once
    /// drop(tokens);
    /// assert_eq!(count.load(Ordering::SeqCst), 3);
    /// ```
    pub fn store_in(self, tokens: &mut Vec<ObserveToken>) {
        tokens.push(self);
    }
}

impl Drop for ObserveToken {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl fmt::Debug for ObserveToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ObserveToken")
            .field("cancelled", &self.is_cancelled())
            .finish()
    }
}

// ObserveToken can be stored in a HashSet (matching Swift's Set<ObserveToken>)
impl PartialEq for ObserveToken {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for ObserveToken {}

impl std::hash::Hash for ObserveToken {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (self as *const Self).hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    // === Tests ported from Swift: LifetimeTests.swift + ObserveTests.swift ===

    #[test]
    fn test_observe_token_drop_cancels() {
        let called = Arc::new(AtomicBool::new(false));
        let called_clone = called.clone();
        {
            let _token = ObserveToken::new(move || {
                called_clone.store(true, Ordering::SeqCst);
            });
        } // token dropped here
        assert!(called.load(Ordering::SeqCst));
    }

    #[test]
    fn test_observe_token_explicit_cancel() {
        let called = Arc::new(AtomicBool::new(false));
        let called_clone = called.clone();
        let token = ObserveToken::new(move || {
            called_clone.store(true, Ordering::SeqCst);
        });
        assert!(!token.is_cancelled());
        token.cancel();
        assert!(token.is_cancelled());
        assert!(called.load(Ordering::SeqCst));
    }

    #[test]
    fn test_observe_token_cancel_idempotent() {
        let count = Arc::new(AtomicUsize::new(0));
        let count_clone = count.clone();
        let token = ObserveToken::new(move || {
            count_clone.fetch_add(1, Ordering::SeqCst);
        });
        token.cancel();
        token.cancel();
        token.cancel();
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_observe_token_storage() {
        let count = Arc::new(AtomicUsize::new(0));
        let mut tokens = Vec::new();

        for _ in 0..3 {
            let c = count.clone();
            ObserveToken::new(move || {
                c.fetch_add(1, Ordering::SeqCst);
            })
            .store_in(&mut tokens);
        }

        assert_eq!(count.load(Ordering::SeqCst), 0);
        drop(tokens);
        assert_eq!(count.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn test_observe_token_empty() {
        let token = ObserveToken::empty();
        assert!(!token.is_cancelled());
        token.cancel();
        assert!(token.is_cancelled());
        // No panic — empty token has no closure
    }
}
