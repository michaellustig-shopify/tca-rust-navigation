# Lesson 3: UITransaction -- Thread-Local State

## What UITransaction Does

`UITransaction` is a bag of key-value pairs that travels alongside state
changes. In SwiftUI, transactions carry animation information -- "this
change should animate with a spring" or "this change should not animate."
In swift-navigation, they generalize this: any observer can check "what
kind of change was this?" by reading transaction keys.

## Swift: @TaskLocal and Structured Concurrency

Swift stores the current transaction using `@TaskLocal`, which is part of
Swift's structured concurrency. Task-local values propagate into child
tasks automatically:

```swift
// Swift
enum IsSetKey: UITransactionKey {
    static let defaultValue = false
}

UITransaction.current.isSet // false

withUITransaction(\.isSet, true) {
    UITransaction.current.isSet // true
}

UITransaction.current.isSet // false
```

## Rust: thread_local! and Scoped Access

Rust does not have `@TaskLocal`. The port uses `thread_local!` storage,
which is simpler but has different semantics -- values are per-thread,
not per-task:

```rust
// From ui_transaction.rs
thread_local! {
    static CURRENT_TRANSACTION: RefCell<UITransaction> =
        RefCell::new(UITransaction::new());
}
```

Scoped access works through save/merge/restore:

```rust
// From test_transaction_key_propagates
assert!(!UITransaction::current().is_set());

with_ui_transaction_value::<IsSetKey, _>(true, || {
    assert!(UITransaction::current().is_set());
});

assert!(!UITransaction::current().is_set());
```

**Why thread_local instead of something fancier?** UI code runs on one
thread. Thread-local storage is zero-cost at read time (no atomic, no
mutex) and automatically scoped to the UI thread. If you later need
async support, the `with_ui_transaction` function can be wrapped in a
tokio task-local, but the synchronous foundation stays the same.

## Defining Transaction Keys

Both languages use empty types as keys. The pattern is nearly identical:

```swift
// Swift
enum IsSetKey: UITransactionKey {
    static let defaultValue = false
}
```

```rust
// Rust -- from ui_transaction.rs tests
enum IsSetKey {}
impl UITransactionKey for IsSetKey {
    type Value = bool;
    fn default_value() -> bool { false }
}
```

Rust uses a trait with an associated type instead of a protocol with a
`defaultValue` static property. The `enum IsSetKey {}` is an empty enum --
it cannot be instantiated. It exists solely as a type-level tag for the
key, which is identified by its `TypeId` at runtime.

## The CloneableAny Vtable Bug

This is the most subtle bug in the entire port, and it is worth
understanding deeply.

`UITransaction` stores values as type-erased `Box<dyn CloneableAny>`:

```rust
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
```

The blanket impl says: "any type that is `Clone + 'static` implements
`CloneableAny`." This includes `Box<dyn CloneableAny>` itself, because
`Box<dyn CloneableAny>` is `Clone + 'static`.

The trap: if you call `.as_any()` on a `Box<dyn CloneableAny>` directly,
Rust resolves the call through the blanket impl for `Box<dyn CloneableAny>`
(the outer box), not through the vtable to the concrete inner type. The
`downcast_ref` then fails because the `TypeId` is wrong.

The fix is explicit deref through the `ErasedValue` wrapper:

```rust
struct ErasedValue(Box<dyn CloneableAny>);

impl ErasedValue {
    fn as_any_inner(&self) -> &dyn Any {
        (*self.0).as_any()  // Deref forces vtable dispatch
    }
}
```

The `(*self.0)` dereferences the `Box`, yielding `dyn CloneableAny`.
Method resolution then goes through the vtable to the concrete type's
`as_any`, which returns the correct `TypeId`.

**This is a Rust-specific pitfall with no Swift equivalent.** Swift's
runtime type metadata means `as Any` always points to the concrete type.

## Merging Behavior

Transactions merge with "later wins" semantics. This is how nested
`withUITransaction` calls compose:

```rust
// From test_transaction_merging
with_ui_transaction_value::<IsSetKey, _>(true, || {
    assert!(UITransaction::current().is_set());
    assert!(!UITransaction::current().is_also_set());

    with_ui_transaction_value::<IsAlsoSetKey, _>(true, || {
        // Inner scope: both keys set
        assert!(UITransaction::current().is_set());
        assert!(UITransaction::current().is_also_set());
    });

    // Back to outer scope: only IsSetKey
    assert!(UITransaction::current().is_set());
    assert!(!UITransaction::current().is_also_set());
});
```

The merge happens inside `with_ui_transaction`:

```rust
pub fn with_ui_transaction<R>(
    transaction: UITransaction,
    body: impl FnOnce() -> R,
) -> R {
    CURRENT_TRANSACTION.with(|current| {
        let old = current.borrow().clone();
        let merged = old.merging(&transaction);  // new values win
        *current.borrow_mut() = merged;
        let result = body();
        *current.borrow_mut() = old;             // restore
        result
    })
}
```

An inner scope can also override an outer scope's key:

```rust
// From test_override_transaction_key
with_ui_transaction_value::<IsSetKey, _>(true, || {
    assert!(UITransaction::current().is_set());

    with_ui_transaction_value::<IsSetKey, _>(false, || {
        assert!(!UITransaction::current().is_set()); // overridden
    });

    assert!(UITransaction::current().is_set()); // restored
});
```

## Binding + Transaction Integration

Bindings carry a transaction that is applied when writing through them.
This is how "animate this change" propagates from a binding to an
observer:

```rust
// From test_binding_with_transaction
let mut transaction = UITransaction::new();
transaction.set::<IsSetKey>(true);

let binding = UIBinding::new(0_i32).with_transaction(transaction);
assert!(binding.transaction.get::<IsSetKey>());
```

## Key Differences Summary

| Aspect | Swift | Rust |
|---|---|---|
| Storage | `@TaskLocal` | `thread_local!` |
| Scope | Per-task (structured concurrency) | Per-thread |
| Key definition | Protocol conformance | Trait impl on empty enum |
| Type erasure | `Any` with runtime metadata | `dyn CloneableAny` with explicit deref |
| Merging | `withUITransaction` | `with_ui_transaction` |
| Async support | Built in | Requires wrapping in task-local |

## Try It

1. Define a new transaction key `AnimationDurationKey` with `Value = f64`
   and `default_value() -> 0.3`. Set it in a `with_ui_transaction_value`
   scope and read it back with `UITransaction::current().get::<AnimationDurationKey>()`.

2. Write a test that nests three `with_ui_transaction_value` scopes, each
   setting a different key. Verify all three keys are visible in the
   innermost scope and that each one disappears as you leave its scope.

3. Try calling `.as_any()` directly on a `Box<dyn CloneableAny>` (not
   through `ErasedValue`) and observe the downcast failure. This
   demonstrates the vtable bug described above.
