# Lesson 5: Ownership Patterns in This Port

## Why This Lesson Exists

Swift developers rarely think about ownership. ARC handles it. `struct`
values copy implicitly. `class` instances are reference-counted
automatically. The compiler does not force you to choose between "who
owns this" and "who borrows this."

Rust forces that choice at every level. This lesson explains the specific
ownership patterns used in the swift-navigation port and *why* each one
was chosen.

## Pattern 1: Rc<RefCell<T>> for UIBinding

UIBinding stores its value behind `Rc<RefCell<T>>`:

```rust
// From ui_binding.rs
pub struct UIBinding<Value: Clone + 'static> {
    location: Rc<dyn BindingLocation<Value>>,
    pub transaction: UITransaction,
}
```

And the root storage:

```rust
struct StrongRoot<Value> {
    value: RefCell<Value>,
}
```

**Why Rc?** A binding can be cloned and shared. The parent holds a binding,
projects a child binding from it, and both point to the same underlying
storage. `Rc` (reference-counted pointer) allows multiple owners of the
same allocation, like Swift's ARC but single-threaded.

**Why RefCell?** Rust's borrow checker enforces "one mutable reference OR
many immutable references" at compile time. But a binding needs to be
readable *and* writable through a shared reference -- the parent reads
while the child writes. `RefCell` defers borrow checking to runtime: it
panics if you try to borrow mutably while an immutable borrow is active.
In practice this never happens because `.get()` clones the value out
immediately.

**Why not Arc<Mutex<T>>?** That would be the thread-safe version. But UI
bindings are inherently single-threaded -- they live on the main thread in
Swift, and the same holds in Rust UI frameworks. `Rc<RefCell<T>>` is
faster (no atomic operations) and makes this constraint visible in the
type system: `UIBinding` is not `Send` or `Sync`, so the compiler
prevents you from accidentally sharing it across threads.

The field projection chain shows why shared ownership matters:

```rust
// From test_binding_field_projection
let binding = UIBinding::new(User { name: String::new() });
let name_binding = binding.field(
    |u| u.name.clone(),
    |u, n| u.name = n,
);

// Both binding and name_binding share the same underlying storage
name_binding.set("Blob".to_string());
assert_eq!(binding.get().name, "Blob");  // parent sees the change
```

`FieldProjection` holds an `Rc<dyn BindingLocation<Parent>>` that points
to the same allocation as the parent binding. Multiple projections from
the same parent all share one `Rc`.

## Pattern 2: AtomicBool + Mutex for ObserveToken

ObserveToken uses different primitives because it crosses thread boundaries:

```rust
// From observe_token.rs
pub struct ObserveToken {
    cancelled: AtomicBool,
    on_cancel: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}
```

**Why AtomicBool for `cancelled`?** The `is_cancelled()` check might happen
on any thread. `AtomicBool` provides lock-free reads with `Ordering::SeqCst`
(the strongest ordering guarantee). This is the cheapest way to communicate
a single boolean across threads.

**Why Mutex for the cancel closure?** The closure must be called at most
once. `Mutex` protects the `Option<Box<dyn FnOnce()>>`: `take()` removes
the closure from the `Option` so a second call finds `None`. The `Mutex`
ensures that two threads calling `cancel()` simultaneously do not both
execute the closure.

**Why not Rc<RefCell<T>> here?** ObserveToken needs to be `Send` (the
`observe` function requires `FnMut() + Send + 'static`). `Rc` is not
`Send`, so it cannot cross thread boundaries. Observation callbacks might
be triggered from background threads (e.g., network response handlers),
even though the observation itself was set up on the UI thread.

The cancel-once guarantee:

```rust
// From test_observe_token_cancel_idempotent
let count = Arc::new(AtomicUsize::new(0));
let count_clone = count.clone();
let token = ObserveToken::new(move || {
    count_clone.fetch_add(1, Ordering::SeqCst);
});
token.cancel();
token.cancel();
token.cancel();
assert_eq!(count.load(Ordering::SeqCst), 1); // only fired once
```

The implementation uses `swap` to atomically check-and-set:

```rust
pub fn cancel(&self) {
    if self.cancelled.swap(true, Ordering::SeqCst) {
        return; // Already cancelled -- swap returned the old value (true)
    }
    if let Ok(mut guard) = self.on_cancel.lock() {
        if let Some(f) = guard.take() {
            f();
        }
    }
}
```

## Pattern 3: The CloneableAny Blanket Impl Trap

This is a trap that is unique to Rust and worth studying as a general
pattern.

```rust
// From ui_transaction.rs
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

The blanket impl says "every `T: Clone + 'static` is `CloneableAny`."
This includes `Box<dyn CloneableAny>` itself. So when you have a
`Box<dyn CloneableAny>` and call `.as_any()` on it:

```rust
let erased: Box<dyn CloneableAny> = Box::new(42_i32);
// WRONG: erased.as_any() resolves to the blanket impl for Box<dyn CloneableAny>
// The TypeId is Box<dyn CloneableAny>, not i32
erased.as_any().downcast_ref::<i32>(); // None!
```

The fix:

```rust
// RIGHT: Deref through the Box to get the vtable
(*erased).as_any().downcast_ref::<i32>(); // Some(&42)
```

The port wraps this in `ErasedValue` so the bug cannot resurface:

```rust
struct ErasedValue(Box<dyn CloneableAny>);

impl ErasedValue {
    fn as_any_inner(&self) -> &dyn Any {
        (*self.0).as_any()  // Always dispatches through vtable
    }
}
```

**The lesson:** When you have a blanket `impl<T> Trait for T` and the
trait is object-safe, `Box<dyn Trait>` satisfies the `T` bound. Method
calls on `Box<dyn Trait>` will use the blanket impl (treating the Box
as the concrete type) rather than vtable dispatch (reaching the inner
type). Always deref to force vtable resolution.

## Pattern 4: Clone vs Rc for Navigation State

When should you `Clone` and when should you use `Rc`?

**Clone when:**
- The type is small (enums, small structs)
- You need value semantics (changes to one copy do not affect others)
- The type is used in a `HashMap` key or `BTreeSet`
- You are passing into an `FnOnce` closure

In the port, `UITransaction` is `Clone`:

```rust
#[derive(Clone, Default)]
pub struct UITransaction {
    values: HashMap<TypeId, ErasedValue>,
}
```

Transactions are copied when merging or passing into closures. Each
scope gets its own copy. This matches Swift's value semantics for
`UITransaction`.

**Rc when:**
- Multiple bindings must share one piece of mutable state
- The data is large or expensive to clone
- You need identity (two references to the *same* object)

In the port, `UIBinding.location` is `Rc<dyn BindingLocation<Value>>`:
multiple bindings share one underlying storage.

## Pattern 5: Drop as Destructor

Rust's `Drop` trait is used for RAII cleanup, matching Swift's `deinit`.
`ObserveToken` uses it to cancel observations:

```rust
impl Drop for ObserveToken {
    fn drop(&mut self) {
        self.cancel();
    }
}
```

And the `store_in` pattern extends lifetime by moving into a collection:

```rust
// From test_observe_token_storage
let mut tokens = Vec::new();

ObserveToken::new(move || { /* ... */ }).store_in(&mut tokens);

// Tokens live until `tokens` is dropped
drop(tokens); // All cancel closures fire
```

This maps to Swift's pattern of storing `ObserveToken` in a `Set` or
array property.

## Quick Reference: When to Use What

| Situation | Pattern | Why |
|---|---|---|
| Shared mutable state, single thread | `Rc<RefCell<T>>` | Cheapest shared mutability |
| Cross-thread flag | `AtomicBool` | Lock-free, minimal overhead |
| Cross-thread one-shot closure | `Mutex<Option<Box<dyn FnOnce()>>>` | Take-once semantics |
| Value that gets copied into closures | `Clone` | Ownership transfer |
| Type-erased cloneable value | `Box<dyn CloneableAny>` | Need clone + downcast |
| Cleanup on scope exit | `Drop` impl | RAII |
| Extending lifetime | `.store_in(&mut vec)` | Move into collection |

## Try It

1. Try making `UIBinding` `Send` by changing `Rc<RefCell<T>>` to
   `Arc<Mutex<T>>`. What breaks? (Hint: `dyn BindingLocation` needs
   `Send + Sync` bounds, and all location types must be thread-safe.)

2. In `observe_token.rs`, remove the `AtomicBool` and use only the
   `Mutex<Option<...>>` for cancellation state. Compare the ergonomics
   of `is_cancelled()` with vs without the atomic.

3. Write a test that demonstrates the CloneableAny blanket impl trap:
   create a `Box<dyn CloneableAny>` containing an `i32`, call `.as_any()`
   directly (not through deref), and show that `downcast_ref::<i32>()`
   returns `None`. Then show it working with `(*box_val).as_any()`.
