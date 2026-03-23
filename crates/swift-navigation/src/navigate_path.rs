//! ┌──────────────────────────────────────────────────┐
//! │  NAVIGATE PATH                                    │
//! │  Type-erased navigation stack with serde          │
//! ├──────────────────────────────────────────────────┤
//! │                                                   │
//! │   UINavigationPath                                │
//! │   ┌──────────────────────────────┐               │
//! │   │ elements: Vec<PathElement>   │               │
//! │   │  ├─ Codable { type, json }   │               │
//! │   │  └─ Opaque(Box<dyn Any>)     │               │
//! │   └──────────┬───────────────────┘               │
//! │              │ .codable()                         │
//! │              ▼                                    │
//! │   CodableRepresentation ──► JSON ──► restore     │
//! │              │                         │          │
//! │              └──── Registry.decode() ──┘          │
//! │                                                   │
//! ├──────────────────────────────────────────────────┤
//! │  WHY: Navigation stacks need heterogeneous,       │
//! │  serializable paths for state restoration.        │
//! │  ALTERNATIVES: Vec<enum> (not extensible),        │
//! │  erased-serde (heavyweight dependency).           │
//! │  TESTED BY: #[cfg(test)] mod tests (inline)       │
//! │  EDGE CASES: Opaque elements block codable();     │
//! │  remove_last panics if k > count; custom types    │
//! │  require registry registration before decode.     │
//! │                                                   │
//! │  CHANGELOG:                                       │
//! │  • v0.1.0 — Initial port from UINavigationPath    │
//! │                                                   │
//! │  HISTORY: git log --oneline -- src/navigate_path.rs│
//! └──────────────────────────────────────────────────┘

/// Type-erased navigation stack path with serde support.
///
/// Maps to Swift's `UINavigationPath`. Supports both type-erased `dyn Any` elements
/// and a `CodableRepresentation` for serialization (when all elements are serde-compatible).
use std::any::Any;
use std::fmt;

/// A type-erased navigation path that supports both dynamic typing and serialization.
///
/// Elements are stored as `Box<dyn Any + Send + Sync>`. When all elements are
/// serializable (implementing the `NavigationPathElement` trait), the path can be
/// encoded/decoded via `codable()` / `CodableRepresentation`.
pub struct UINavigationPath {
    elements: Vec<PathElement>,
}

/// Internal storage for a path element — either type-erased or serializable.
enum PathElement {
    /// A serializable element with type name and JSON data.
    Codable {
        type_name: String,
        value: Box<dyn Any + Send + Sync>,
        to_json: Box<dyn Fn(&dyn Any) -> Option<String> + Send + Sync>,
    },
    /// A non-serializable, type-erased element.
    Opaque(Box<dyn Any + Send + Sync>),
}

/// Trait for elements that can be stored in a NavigationPath and serialized.
pub trait NavigationPathElement: Any + Send + Sync + 'static {
    /// The type name used for serialization dispatch.
    fn type_name() -> &'static str;
    /// Serialize to JSON string.
    fn to_json(&self) -> String;
    /// Deserialize from JSON string.
    fn from_json(json: &str) -> Option<Self>
    where
        Self: Sized;
}

// Implement for common types
macro_rules! impl_nav_path_element {
    ($t:ty, $name:expr) => {
        impl NavigationPathElement for $t {
            fn type_name() -> &'static str {
                $name
            }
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
impl_nav_path_element!(i64, "Int64");
impl_nav_path_element!(u32, "UInt");
impl_nav_path_element!(u64, "UInt64");
impl_nav_path_element!(bool, "Bool");
impl_nav_path_element!(f64, "Double");
impl_nav_path_element!(f32, "Float");

/// Registry for deserializing NavigationPathElements by type name.
/// Users must register their custom types before decoding.
pub struct NavigationPathRegistry {
    decoders: std::collections::HashMap<
        String,
        Box<dyn Fn(&str) -> Option<Box<dyn Any + Send + Sync>> + Send + Sync>,
    >,
}

impl NavigationPathRegistry {
    /// Create a new registry with standard types pre-registered.
    pub fn new() -> Self {
        let mut reg = Self {
            decoders: std::collections::HashMap::new(),
        };
        // Register standard types
        reg.register::<String>();
        reg.register::<i32>();
        reg.register::<i64>();
        reg.register::<u32>();
        reg.register::<u64>();
        reg.register::<bool>();
        reg.register::<f64>();
        reg.register::<f32>();
        reg
    }

    /// Register a custom type for deserialization.
    pub fn register<T: NavigationPathElement>(&mut self) {
        self.decoders.insert(
            T::type_name().to_string(),
            Box::new(|json: &str| -> Option<Box<dyn Any + Send + Sync>> {
                T::from_json(json).map(|v| Box::new(v) as Box<dyn Any + Send + Sync>)
            }),
        );
    }

    /// Decode a value by type name and JSON data.
    fn decode(&self, type_name: &str, json: &str) -> Option<Box<dyn Any + Send + Sync>> {
        self.decoders.get(type_name).and_then(|f| f(json))
    }
}

impl Default for NavigationPathRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// A serializable representation of a `UINavigationPath`.
///
/// Maps to Swift's `UINavigationPath.CodableRepresentation`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CodableRepresentation {
    /// Pairs of (type_name, json_data) for each element.
    elements: Vec<(String, String)>,
}

impl UINavigationPath {
    /// Create an empty navigation path.
    pub fn new() -> Self {
        Self {
            elements: Vec::new(),
        }
    }

    /// Create a path from a codable representation.
    pub fn from_codable(repr: CodableRepresentation, registry: &NavigationPathRegistry) -> Self {
        let elements = repr
            .elements
            .into_iter()
            .map(|(type_name, json)| {
                if let Some(value) = registry.decode(&type_name, &json) {
                    let tn = type_name.clone();
                    PathElement::Codable {
                        type_name: tn,
                        value,
                        to_json: Box::new(move |_| Some(json.clone())),
                    }
                } else {
                    // Unrecognized type — store as opaque with the JSON data
                    PathElement::Opaque(Box::new((type_name, json)))
                }
            })
            .collect();
        Self { elements }
    }

    /// The number of elements in the path.
    pub fn count(&self) -> usize {
        self.elements.len()
    }

    /// Whether the path is empty.
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    /// Append a serializable element.
    pub fn append<V: NavigationPathElement>(&mut self, value: V) {
        let json = value.to_json();
        let type_name = V::type_name().to_string();
        self.elements.push(PathElement::Codable {
            type_name,
            value: Box::new(value),
            to_json: Box::new(move |_| {
                // We store the json at creation time for simplicity
                Some(json.clone())
            }),
        });
    }

    /// Append a non-serializable element (makes `codable()` return None).
    pub fn append_opaque<V: Any + Send + Sync>(&mut self, value: V) {
        self.elements.push(PathElement::Opaque(Box::new(value)));
    }

    /// Remove the last `k` elements.
    ///
    /// # Panics
    ///
    /// Panics if `k > count()`.
    pub fn remove_last(&mut self, k: usize) {
        assert!(
            k <= self.count(),
            "Can't remove {} elements from path with {} elements",
            k,
            self.count()
        );
        self.elements.truncate(self.elements.len() - k);
    }

    /// Get a reference to an element by index, downcasting to the expected type.
    pub fn get<V: Any>(&self, index: usize) -> Option<&V> {
        self.elements.get(index).and_then(|elem| match elem {
            PathElement::Codable { value, .. } => value.downcast_ref::<V>(),
            PathElement::Opaque(value) => value.downcast_ref::<V>(),
        })
    }

    /// Get the codable representation, if ALL elements are serializable.
    ///
    /// Returns `None` if any element is opaque (non-serializable).
    pub fn codable(&self) -> Option<CodableRepresentation> {
        let mut elements = Vec::new();
        for elem in &self.elements {
            match elem {
                PathElement::Codable {
                    type_name,
                    value,
                    to_json,
                } => {
                    if let Some(json) = to_json(value.as_ref()) {
                        elements.push((type_name.clone(), json));
                    } else {
                        return None;
                    }
                }
                PathElement::Opaque(_) => return None,
            }
        }
        Some(CodableRepresentation { elements })
    }
}

impl Default for UINavigationPath {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for UINavigationPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UINavigationPath")
            .field("count", &self.count())
            .finish()
    }
}

impl PartialEq for UINavigationPath {
    fn eq(&self, other: &Self) -> bool {
        // Compare via codable representation if available
        match (self.codable(), other.codable()) {
            (Some(a), Some(b)) => a == b,
            _ => false, // Opaque elements can't be compared
        }
    }
}

impl Eq for UINavigationPath {}

#[cfg(test)]
mod tests {
    use super::*;

    // === Tests ported from Swift: UINavigationPathTests.swift ===

    #[derive(Debug, Clone, PartialEq)]
    struct User {
        id: i32,
    }

    impl NavigationPathElement for User {
        fn type_name() -> &'static str {
            "User"
        }
        fn to_json(&self) -> String {
            format!("{{\"id\":{}}}", self.id)
        }
        fn from_json(json: &str) -> Option<Self> {
            // Simple parser for {"id":N}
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

    /// Port of `testCodable` — encode/decode round-trip
    #[test]
    fn test_navigation_path_codable_round_trip() {
        let mut path = UINavigationPath::new();
        path.append("hello".to_string());
        path.append(42_i32);
        path.append(true);
        path.append(User { id: 42 });

        // Get codable representation
        let codable = path.codable().expect("all elements are codable");

        // Encode to JSON
        let json = serde_json::to_string(&codable).expect("encode");

        // Decode from JSON
        let decoded: CodableRepresentation = serde_json::from_str(&json).expect("decode");

        // Reconstruct path
        let mut registry = NavigationPathRegistry::new();
        registry.register::<User>();
        let reconstructed = UINavigationPath::from_codable(decoded, &registry);

        assert_eq!(path, reconstructed);
    }

    /// Port of `testCodable` — non-codable element makes codable() return None
    #[test]
    fn test_navigation_path_non_codable_element() {
        #[derive(Debug)]
        struct NotCodable;

        let mut path = UINavigationPath::new();
        path.append("hello".to_string());
        path.append(42_i32);

        // All codable so far
        assert!(path.codable().is_some());

        // Add non-codable element
        path.append_opaque(NotCodable);
        assert!(path.codable().is_none());

        // Remove the non-codable element
        path.remove_last(1);
        assert!(path.codable().is_some());
    }

    /// Test basic operations: append, count, is_empty, get, remove_last
    #[test]
    fn test_navigation_path_basic_operations() {
        let mut path = UINavigationPath::new();
        assert!(path.is_empty());
        assert_eq!(path.count(), 0);

        path.append("hello".to_string());
        path.append(42_i32);
        assert_eq!(path.count(), 2);
        assert!(!path.is_empty());

        // Get with correct type
        assert_eq!(path.get::<String>(0), Some(&"hello".to_string()));
        assert_eq!(path.get::<i32>(1), Some(&42));

        // Get with wrong type returns None
        assert_eq!(path.get::<i32>(0), None);

        // Remove last
        path.remove_last(1);
        assert_eq!(path.count(), 1);
    }

    /// Test remove_last panics when k > count
    #[test]
    #[should_panic(expected = "Can't remove")]
    fn test_navigation_path_remove_too_many() {
        let mut path = UINavigationPath::new();
        path.append(1_i32);
        path.remove_last(2);
    }

    /// Test with custom types
    #[test]
    fn test_navigation_path_custom_types() {
        let mut path = UINavigationPath::new();
        path.append(User { id: 1 });
        path.append(User { id: 2 });

        assert_eq!(path.get::<User>(0), Some(&User { id: 1 }));
        assert_eq!(path.get::<User>(1), Some(&User { id: 2 }));
    }
}
