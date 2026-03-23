# Lesson 4: NavigationPath -- Type Erasure + Serde

## What UINavigationPath Does

A navigation path is a stack of heterogeneous values. Each value represents
a screen destination. You push a `User { id: 42 }` onto the path and the
UI presents a user detail screen. You pop it and the screen dismisses.

The challenge: the path must hold values of *different* types in the same
container, and it must support serialization for state restoration.

## Swift: Codable + Runtime Type Metadata

Swift's `NavigationPath` (and swift-navigation's `UINavigationPath`) leans
on two runtime features:

1. **Existential containers** -- `any Hashable` holds any type that
   conforms to `Hashable`, with full type identity at runtime.
2. **Codable** -- Swift's serialization protocol carries type information
   through `CodingKey`s and the runtime can reconstruct types automatically.

```swift
// Swift
var path = UINavigationPath()
path.append("hello")
path.append(42)
path.append(User(id: 42))

let codable = path.codable!
let json = try JSONEncoder().encode(codable)
let decoded = try JSONDecoder().decode(UINavigationPath.CodableRepresentation.self, from: json)
let restored = UINavigationPath(decoded)
```

Swift's `Codable` knows at decode time which concrete type to reconstruct
because the type information is embedded in the encoding.

## Rust: dyn Any + Registry Pattern

Rust has `dyn Any` for type erasure, but `dyn Any` does not carry
serialization capability. The port solves this with two mechanisms:

### 1. The NavigationPathElement Trait

```rust
// From navigate_path.rs
pub trait NavigationPathElement: Any + Send + Sync + 'static {
    fn type_name() -> &'static str;
    fn to_json(&self) -> String;
    fn from_json(json: &str) -> Option<Self> where Self: Sized;
}
```

Each serializable type must implement this trait, providing:
- A stable string name for dispatch during deserialization
- JSON serialization and deserialization methods

Standard types come pre-implemented via a macro:

```rust
macro_rules! impl_nav_path_element {
    ($t:ty, $name:expr) => {
        impl NavigationPathElement for $t {
            fn type_name() -> &'static str { $name }
            fn to_json(&self) -> String {
                serde_json::to_string(self).unwrap_or_default()
            }
            fn from_json(json: &str) -> Option<Self> {
                serde_json::from_str(json).ok()
            }
        }
    };
}

impl_nav_path_element!(String, "String");
impl_nav_path_element!(i32, "Int");
impl_nav_path_element!(bool, "Bool");
// ... etc
```

### 2. The Type Registry

**Why Rust needs a registry and Swift does not:** When Swift decodes JSON,
the runtime knows which type to create because `Codable` preserves type
identity. Rust's `serde` deserializes into a *specific* type you name at
the call site -- it cannot figure out "this JSON blob should become a
`User`" on its own.

The registry maps type name strings to deserialization functions:

```rust
// From navigate_path.rs
pub struct NavigationPathRegistry {
    decoders: HashMap<
        String,
        Box<dyn Fn(&str) -> Option<Box<dyn Any + Send + Sync>> + Send + Sync>,
    >,
}

impl NavigationPathRegistry {
    pub fn register<T: NavigationPathElement>(&mut self) {
        self.decoders.insert(
            T::type_name().to_string(),
            Box::new(|json: &str| -> Option<Box<dyn Any + Send + Sync>> {
                T::from_json(json).map(|v| Box::new(v) as Box<dyn Any + Send + Sync>)
            }),
        );
    }
}
```

At decode time, the registry looks up the type name string, finds the
correct deserialization function, and produces a `Box<dyn Any>`.

## The Two Storage Modes

Path elements are stored as either serializable or opaque:

```rust
enum PathElement {
    Codable {
        type_name: String,
        value: Box<dyn Any + Send + Sync>,
        to_json: Box<dyn Fn(&dyn Any) -> Option<String> + Send + Sync>,
    },
    Opaque(Box<dyn Any + Send + Sync>),
}
```

If you push a type that implements `NavigationPathElement`, it is stored
as `Codable` and the path can be serialized. If you push a type that does
not (via `append_opaque`), the path can still function but `codable()`
returns `None`:

```rust
// From test_navigation_path_non_codable_element
let mut path = UINavigationPath::new();
path.append("hello".to_string());
assert!(path.codable().is_some());    // all elements serializable

path.append_opaque(NotCodable);
assert!(path.codable().is_none());    // one opaque element ruins it

path.remove_last(1);
assert!(path.codable().is_some());    // back to all serializable
```

## Serde Round-Trip Example

Here is the full encode/decode cycle from the tests:

```rust
// From test_navigation_path_codable_round_trip

// 1. Build a path with mixed types
let mut path = UINavigationPath::new();
path.append("hello".to_string());
path.append(42_i32);
path.append(true);
path.append(User { id: 42 });

// 2. Get the codable representation
let codable = path.codable().expect("all elements are codable");

// 3. Encode to JSON
let json = serde_json::to_string(&codable).expect("encode");

// 4. Decode from JSON
let decoded: CodableRepresentation =
    serde_json::from_str(&json).expect("decode");

// 5. Reconstruct with a registry that knows about User
let mut registry = NavigationPathRegistry::new();
registry.register::<User>();
let reconstructed = UINavigationPath::from_codable(decoded, &registry);

// 6. Verify round-trip
assert_eq!(path, reconstructed);
```

The `CodableRepresentation` is a list of `(type_name, json_data)` pairs:

```rust
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CodableRepresentation {
    elements: Vec<(String, String)>,
}
```

The serialized JSON looks something like:
```json
{"elements":[["String","\"hello\""],["Int","42"],["Bool","true"],["User","{\"id\":42}"]]}
```

## Custom Type Implementation

To add your own type to the navigation path:

```rust
// From the test module
#[derive(Debug, Clone, PartialEq)]
struct User { id: i32 }

impl NavigationPathElement for User {
    fn type_name() -> &'static str { "User" }

    fn to_json(&self) -> String {
        format!("{{\"id\":{}}}", self.id)
    }

    fn from_json(json: &str) -> Option<Self> {
        let json = json.trim();
        if let Some(rest) = json.strip_prefix("{\"id\":") {
            if let Some(num_str) = rest.strip_suffix('}') {
                if let Ok(id) = num_str.trim().parse::<i32>() {
                    return Some(User { id });
                }
            }
        }
        None
    }
}
```

In practice you would derive `serde::Serialize` and `serde::Deserialize`
and delegate to serde instead of hand-parsing.

## Typed Access

Despite being type-erased internally, you get typed access via downcast:

```rust
// From test_navigation_path_basic_operations
path.append("hello".to_string());
path.append(42_i32);

assert_eq!(path.get::<String>(0), Some(&"hello".to_string()));
assert_eq!(path.get::<i32>(1), Some(&42));
assert_eq!(path.get::<i32>(0), None);  // wrong type
```

## Key Differences Summary

| Aspect | Swift | Rust |
|---|---|---|
| Type erasure | `any Hashable` | `Box<dyn Any + Send + Sync>` |
| Serialization | `Codable` (built-in type info) | `NavigationPathElement` trait + registry |
| Type dispatch | Runtime type metadata | String-based type name lookup |
| Registration | Automatic | Explicit `registry.register::<MyType>()` |
| Mixed types | All `Codable` or none | Codable + Opaque coexist |
| Equality | `Equatable` on path | Via `CodableRepresentation` comparison |

## Try It

1. Create a new type `Product { name: String, price: f64 }` that implements
   `NavigationPathElement`. Use `serde_json` instead of hand-parsing. Push
   several products onto a path and round-trip through JSON.

2. Write a test that creates a path, serializes it, then deserializes it
   with a registry that is *missing* the `User` registration. Observe what
   happens (the element becomes opaque).

3. Test the panic behavior: create a path with 2 elements and call
   `remove_last(3)`. Verify the panic message matches `"Can't remove"`.
