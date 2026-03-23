# Lesson 2: UIBinding -- The Heart of Navigation

## What UIBinding Does

`UIBinding` is a two-way mutable reference. It lets a parent own state while
a child reads and writes that state without owning it. In navigation, this
is how a presented sheet modifies its parent's state, or how a text field
syncs with a model property.

## Swift: Property Wrappers and Dollar Signs

In Swift, bindings ride on the `@UIBinding` property wrapper and the `$`
prefix:

```swift
// Swift
@UIBindable var user = User(name: "")
let nameBinding: UIBinding<String> = $user.name

// Reading and writing
nameBinding.wrappedValue = "Blob"
print(user.name) // "Blob"
```

The `$` prefix triggers `@dynamicMemberLookup`, which intercepts the
`.name` key path at compile time and returns a `UIBinding<String>`
focused on that field.

## Rust: Explicit get/set

Rust has no property wrappers or dynamic member lookup. The port uses
explicit method calls:

```rust
// From test_binding_basic_get_set
let binding = UIBinding::new(String::new());

binding.set("Blob".to_string());
assert_eq!(binding.get(), "Blob");

binding.set(format!("{}, Jr.", binding.get()));
assert_eq!(binding.get(), "Blob, Jr.");
```

**Why `.get()` and `.set()` instead of direct access?** UIBinding wraps
its value in `Rc<RefCell<T>>` for interior mutability. Rust's borrow
checker does not allow transparent read/write through a shared reference
without runtime borrowing. The `.get()` call clones the value out; `.set()`
replaces it.

## Interior Architecture

The port uses a trait-object pattern for storage:

```rust
// From ui_binding.rs
trait BindingLocation<Value: Clone> {
    fn get(&self) -> Value;
    fn set(&self, value: Value);
}

pub struct UIBinding<Value: Clone + 'static> {
    location: Rc<dyn BindingLocation<Value>>,
    pub transaction: UITransaction,
}
```

There are five location types:
- **StrongRoot** -- owns the value (source of truth)
- **ClosureLocation** -- get/set via closures
- **ConstantLocation** -- ignores writes
- **FieldProjection** -- drills into a field of a parent binding
- **EnumCaseLocation** -- drills into an enum variant

This is the same architecture Swift uses internally, just made explicit.

## Field Projection

Swift uses key paths with `$`:

```swift
// Swift
$user.name  // UIBinding<String> focused on the name field
```

Rust uses explicit getter/setter closures:

```rust
// From test_binding_field_projection
#[derive(Clone, Debug)]
struct User { name: String }

let binding = UIBinding::new(User { name: String::new() });
let name_binding = binding.field(
    |u| u.name.clone(),   // getter
    |u, n| u.name = n,    // setter
);

binding.set(User { name: "Blob".to_string() });
assert_eq!(name_binding.get(), "Blob");

name_binding.set("Blob, Jr.".to_string());
assert_eq!(binding.get().name, "Blob, Jr.");
```

**Why Rust cannot have `@dynamicMemberLookup`:** Rust resolves all field
access at compile time. There is no mechanism to intercept `.name` on a
generic type and return a different type. Swift has this because
`@dynamicMemberLookup` is a special compiler feature that generates a
subscript call for any member access. Rust's closest analog would be a
proc macro, but it cannot produce the same ergonomics because it cannot
intercept dot-syntax on an arbitrary struct.

## Case Projection

For enums, Swift uses case key paths:

```swift
// Swift
$result.success  // UIBinding<Int?> focused on the .success case
```

Rust uses `case_project` with extract/embed closures:

```rust
// From test_binding_case_lookup
#[derive(Clone, Debug, PartialEq)]
enum MyResult {
    Success(i32),
    Failure,
}

let binding = UIBinding::new(MyResult::Success(0));

let success_binding = binding.case_project(
    |r| match r {                          // extract
        MyResult::Success(n) => Some(*n),
        _ => None,
    },
    MyResult::Success,                     // embed
);

assert_eq!(success_binding.get(), Some(0));

// Write through the case binding
success_binding.set(Some(43));
assert_eq!(binding.get(), MyResult::Success(43));

// Switch to a different case -- stale binding returns None
binding.set(MyResult::Failure);
assert_eq!(success_binding.get(), None);

// Writing through a stale binding is a no-op
success_binding.set(Some(100));
assert_eq!(binding.get(), MyResult::Failure);
```

The stale-write safety is critical for navigation: when a sheet is
dismissed (the parent enum switches to a different case), the old
binding silently stops writing. No panics, no stale data.

## Optional Bindings

Two operations bridge between `T` and `Option<T>`:

```rust
// to_optional: T -> Option<T> (from test_binding_to_optional)
let binding = UIBinding::new(0_i32);
let optional_binding = binding.to_optional();
assert_eq!(optional_binding.get(), Some(0));

// Writing None is a no-op
optional_binding.set(None);
assert_eq!(binding.get(), 0);

// unwrap: Option<T> -> T (from test_binding_from_optional)
let binding = UIBinding::new(Some(42_i32));
let unwrapped = binding.unwrap().expect("should be Some");
assert_eq!(unwrapped.get(), 42);

// Parent becomes None -- unwrapped retains cached value
binding.set(None);
assert_eq!(unwrapped.get(), 42);
```

The cache behavior in `FromOptionalLocation` is important: when the
parent becomes `None`, the unwrapped binding keeps the last known value
so the UI does not flash blank during a dismissal animation.

## Constant Bindings

For previews and tests, constant bindings ignore all writes:

```rust
// From test_binding_constant
let binding = UIBinding::constant(0_i32);
binding.set(1);
assert_eq!(binding.get(), 0); // writes ignored
```

## Key Differences Summary

| Aspect | Swift | Rust |
|---|---|---|
| Creation | `@UIBinding var x = 0` | `UIBinding::new(0)` |
| Read | `binding.wrappedValue` | `binding.get()` |
| Write | `binding.wrappedValue = v` | `binding.set(v)` |
| Field project | `$user.name` | `binding.field(\|u\| u.name.clone(), \|u, n\| u.name = n)` |
| Case project | `$result.success` | `binding.case_project(extract, embed)` |
| Optional wrap | Implicit | `binding.to_optional()` |
| Optional unwrap | `Binding($opt)` | `binding.unwrap()` |
| Thread safety | `@MainActor` | `Rc<RefCell<T>>` (not Send) |

## Try It

1. In `test_binding_field_projection`, add a second field (e.g., `age: u32`)
   to `User`. Create a binding to it and verify two-way sync.

2. In `test_binding_case_lookup`, add a third enum variant
   `MyResult::Pending(String)` and create a case projection for it. Test
   that switching between all three cases works correctly.

3. Chain field and case projection: create a `UIBinding<Option<User>>`,
   unwrap it, then field-project to `.name`. Write through the name binding
   and verify the optional parent updates. Then set the parent to `None`
   and confirm the cached behavior.
