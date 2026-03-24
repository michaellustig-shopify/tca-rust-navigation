//! ┌──────────────────────────────────────────────────┐
//! │  UI BINDABLE                                      │
//! │  Property wrapper producing bindings from models  │
//! ├──────────────────────────────────────────────────┤
//! │                                                   │
//! │   UIBindable<Model>                               │
//! │   ┌──────────────────┐                           │
//! │   │ model: Rc<RefCell>│                           │
//! │   └────────┬─────────┘                           │
//! │            │ .binding(get, set)                    │
//! │            ▼                                      │
//! │   UIBinding<Field>  ◄──► model.field              │
//! │                                                   │
//! │   UIBindingIdentifier                             │
//! │     model_ptr + field TypeId ──► Eq + Hash        │
//! │                                                   │
//! ├──────────────────────────────────────────────────┤
//! │  WHY: Swift's @UIBindable uses dynamicMemberLookup│
//! │  to produce $model.field bindings. Rust version   │
//! │  uses explicit getter/setter closures instead.    │
//! │  ALTERNATIVES: Derive macro (complex), manual     │
//! │  binding per field (boilerplate).                 │
//! │  TESTED BY: #[cfg(test)] mod tests (inline)       │
//! │  EDGE CASES: Clone shares Rc (same model);        │
//! │  different instances have different identifiers.   │
//! │                                                   │
//! │  CHANGELOG:                                       │
//! │  • v0.1.0 — Initial port from Swift @UIBindable   │
//! │                                                   │
//! │  HISTORY: git log --oneline -- src/ui_bindable.rs │
//! └──────────────────────────────────────────────────┘

/// A wrapper that provides bindable access to an observable model's properties.
///
/// Maps to Swift's `@UIBindable` property wrapper. In Swift, `@UIBindable` uses
/// `@dynamicMemberLookup` to produce `UIBinding` values via `$model.property`.
/// In Rust, we provide explicit methods since dynamic member lookup isn't available.
use std::any::TypeId;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::cell::RefCell;

use crate::ui_binding::UIBinding;

/// A wrapper providing bindable access to an observable model.
///
/// Use `binding()` with a getter/setter pair to create bindings to model properties.
/// This is the Rust equivalent of Swift's `@UIBindable`.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::UIBindable;
///
/// #[derive(Clone)]
/// struct Settings {
///     volume: f32,
///     muted: bool,
/// }
///
/// let bindable = UIBindable::new(Settings { volume: 0.5, muted: false });
///
/// // Create a two-way binding to the volume field.
/// let volume = bindable.binding(
///     |s| s.volume,
///     |s, v| s.volume = v,
/// );
///
/// // Read through the binding.
/// assert_eq!(volume.get(), 0.5);
///
/// // Write through the binding -- updates the model.
/// volume.set(0.8);
/// assert_eq!(bindable.get().volume, 0.8);
///
/// // Write through the model -- reflected in the binding.
/// bindable.get_mut().volume = 1.0;
/// assert_eq!(volume.get(), 1.0);
/// ```
pub struct UIBindable<Model: 'static> {
    model: Rc<RefCell<Model>>,
}

impl<Model: 'static> UIBindable<Model> {
    /// Create a new bindable wrapper around a model.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBindable;
    ///
    /// let bindable = UIBindable::new(42_i32);
    /// assert_eq!(*bindable.get(), 42);
    /// ```
    pub fn new(model: Model) -> Self {
        Self {
            model: Rc::new(RefCell::new(model)),
        }
    }

    /// Create a bindable wrapper from a shared reference.
    ///
    /// This is useful when multiple parts of your code need to share the
    /// same underlying `Rc<RefCell<Model>>`.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBindable;
    /// use std::rc::Rc;
    /// use std::cell::RefCell;
    ///
    /// let shared = Rc::new(RefCell::new(String::from("hello")));
    /// let bindable = UIBindable::from_shared(shared.clone());
    ///
    /// // Mutations through the original Rc are visible through the bindable.
    /// *shared.borrow_mut() = String::from("world");
    /// assert_eq!(&*bindable.get(), "world");
    /// ```
    pub fn from_shared(model: Rc<RefCell<Model>>) -> Self {
        Self { model }
    }

    /// Get a reference to the underlying model.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBindable;
    ///
    /// let bindable = UIBindable::new(vec![1, 2, 3]);
    /// assert_eq!(bindable.get().len(), 3);
    /// ```
    pub fn get(&self) -> std::cell::Ref<'_, Model> {
        self.model.borrow()
    }

    /// Get a mutable reference to the underlying model.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBindable;
    ///
    /// let bindable = UIBindable::new(String::from("hello"));
    /// bindable.get_mut().push_str(" world");
    /// assert_eq!(&*bindable.get(), "hello world");
    /// ```
    pub fn get_mut(&self) -> std::cell::RefMut<'_, Model> {
        self.model.borrow_mut()
    }

    /// Create a binding to a property of the model.
    ///
    /// This is the Rust equivalent of `$model.property` in Swift.
    /// Provide a getter and setter closure to project into a specific field.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBindable;
    ///
    /// #[derive(Clone)]
    /// struct User {
    ///     name: String,
    ///     age: u32,
    /// }
    ///
    /// let bindable = UIBindable::new(User {
    ///     name: "Alice".into(),
    ///     age: 30,
    /// });
    ///
    /// let name_binding = bindable.binding(
    ///     |u| u.name.clone(),
    ///     |u, v| u.name = v,
    /// );
    ///
    /// assert_eq!(name_binding.get(), "Alice");
    /// name_binding.set("Bob".into());
    /// assert_eq!(bindable.get().name, "Bob");
    /// ```
    pub fn binding<Value: Clone + 'static>(
        &self,
        getter: impl Fn(&Model) -> Value + 'static,
        setter: impl Fn(&mut Model, Value) + 'static,
    ) -> UIBinding<Value> {
        let model = self.model.clone();
        let model2 = self.model.clone();
        // We create a UIBinding backed by the model's storage
        UIBinding::from_location(BindableFieldLocation {
            model,
            getter: Box::new(getter),
            setter: Box::new(setter),
            _model2: model2,
        })
    }

    /// Create a `UIBindingIdentifier` for a property of this model.
    ///
    /// Used for equality/hashing of binding identity. Two identifiers are
    /// equal when they refer to the same model instance and the same field.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBindable;
    /// use std::any::TypeId;
    /// use std::marker::PhantomData;
    ///
    /// struct NameField;
    ///
    /// let bindable = UIBindable::new("hello".to_string());
    /// let id = bindable.identifier(
    ///     PhantomData::<NameField>,
    ///     TypeId::of::<NameField>(),
    /// );
    ///
    /// // Cloned bindable shares the same model, so identifiers are equal.
    /// let cloned = bindable.clone();
    /// let id2 = cloned.identifier(
    ///     PhantomData::<NameField>,
    ///     TypeId::of::<NameField>(),
    /// );
    /// assert_eq!(id, id2);
    /// ```
    pub fn identifier<Value: 'static>(
        &self,
        _field_marker: std::marker::PhantomData<Value>,
        field_type_id: TypeId,
    ) -> UIBindingIdentifier {
        UIBindingIdentifier {
            model_ptr: Rc::as_ptr(&self.model) as usize,
            field_type_id,
        }
    }
}

impl<Model: 'static> Clone for UIBindable<Model> {
    fn clone(&self) -> Self {
        Self {
            model: self.model.clone(),
        }
    }
}

/// Identifies a specific binding by model instance + field.
///
/// Two `UIBindingIdentifier`s are equal if they point to the same model instance
/// and the same field. Different model instances or different fields produce
/// different identifiers.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::UIBindable;
/// use std::any::TypeId;
/// use std::marker::PhantomData;
/// use std::collections::HashSet;
///
/// struct FieldA;
/// struct FieldB;
///
/// let b1 = UIBindable::new(0_i32);
/// let b2 = UIBindable::new(0_i32); // different instance
///
/// let id_a1 = b1.identifier(PhantomData::<FieldA>, TypeId::of::<FieldA>());
/// let id_a2 = b1.clone().identifier(PhantomData::<FieldA>, TypeId::of::<FieldA>());
/// let id_b1 = b1.identifier(PhantomData::<FieldB>, TypeId::of::<FieldB>());
/// let id_a3 = b2.identifier(PhantomData::<FieldA>, TypeId::of::<FieldA>());
///
/// // Same model + same field = equal.
/// assert_eq!(id_a1, id_a2);
///
/// // Same model + different field = not equal.
/// assert_ne!(id_a1, id_b1);
///
/// // Different model + same field = not equal.
/// assert_ne!(id_a1, id_a3);
///
/// // Usable as hash map/set keys.
/// let mut set = HashSet::new();
/// set.insert(id_a1);
/// ```
#[derive(Debug)]
pub struct UIBindingIdentifier {
    model_ptr: usize,
    field_type_id: TypeId,
}

impl PartialEq for UIBindingIdentifier {
    fn eq(&self, other: &Self) -> bool {
        self.model_ptr == other.model_ptr && self.field_type_id == other.field_type_id
    }
}

impl Eq for UIBindingIdentifier {}

impl Hash for UIBindingIdentifier {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.model_ptr.hash(state);
        self.field_type_id.hash(state);
    }
}

/// Binding location backed by a shared model.
/// Type alias for a model getter closure in bindable field locations.
type ModelGetterFn<Model, Value> = Box<dyn Fn(&Model) -> Value>;

/// Type alias for a model setter closure in bindable field locations.
type ModelSetterFn<Model, Value> = Box<dyn Fn(&mut Model, Value)>;

pub(crate) struct BindableFieldLocation<Model, Value> {
    model: Rc<RefCell<Model>>,
    getter: ModelGetterFn<Model, Value>,
    setter: ModelSetterFn<Model, Value>,
    _model2: Rc<RefCell<Model>>,
}

// We need UIBinding to accept external BindingLocation implementations.
// This requires making the BindingLocation trait accessible.
// For now, we'll use a different approach: UIBindable creates UIBinding
// via a closure-based constructor.

impl<Model: 'static, Value: Clone + 'static> BindableFieldLocation<Model, Value> {
    fn get(&self) -> Value {
        let model = self.model.borrow();
        (self.getter)(&model)
    }

    fn set(&self, value: Value) {
        let mut model = self.model.borrow_mut();
        (self.setter)(&mut model, value);
    }
}

// Extend UIBinding with a way to create from a model-backed location
impl<Value: Clone + 'static> UIBinding<Value> {
    /// Create a binding from an internal BindableFieldLocation.
    /// This is used by UIBindable to create bindings.
    pub(crate) fn from_location<Model: 'static>(
        location: BindableFieldLocation<Model, Value>,
    ) -> Self {
        let loc = Rc::new(location);
        let getter_loc = loc.clone();
        let setter_loc = loc.clone();

        // Create through get/set closures
        UIBinding::from_closures(
            move || getter_loc.get(),
            move |v| setter_loc.set(v),
        )
    }

    /// Create a binding from get/set closures.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBinding;
    /// use std::rc::Rc;
    /// use std::cell::RefCell;
    ///
    /// let state = Rc::new(RefCell::new(10));
    /// let s1 = state.clone();
    /// let s2 = state.clone();
    ///
    /// let binding = UIBinding::from_closures(
    ///     move || *s1.borrow(),
    ///     move |v| *s2.borrow_mut() = v,
    /// );
    ///
    /// assert_eq!(binding.get(), 10);
    /// binding.set(20);
    /// assert_eq!(binding.get(), 20);
    /// ```
    pub fn from_closures(
        getter: impl Fn() -> Value + 'static,
        setter: impl Fn(Value) + 'static,
    ) -> Self {
        Self::new_with_closures(getter, setter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // === Tests ported from Swift: UIBindableTests.swift ===

    #[derive(Clone, Debug)]
    struct Model {
        text: String,
        #[allow(dead_code)]
        title: String,
    }

    impl Model {
        fn new() -> Self {
            Self {
                text: String::new(),
                title: String::new(),
            }
        }
    }

    /// Port of `testDynamicMemberLookupBindable`
    #[test]
    fn test_bindable_property_binding() {
        let bindable = UIBindable::new(Model::new());

        let text_binding = bindable.binding(
            |m| m.text.clone(),
            |m, v| m.text = v,
        );

        // Mutate through model
        bindable.get_mut().text = "Blob".to_string();
        assert_eq!(bindable.get().text, "Blob");
        assert_eq!(text_binding.get(), "Blob");

        // Mutate through binding
        text_binding.set("Blob, Jr.".to_string());
        assert_eq!(bindable.get().text, "Blob, Jr.");
        assert_eq!(text_binding.get(), "Blob, Jr.");
    }

    /// Port of `testEquatableHashable`
    #[test]
    fn test_binding_identifier_equality() {
        let model = Model::new();
        let bindable1 = UIBindable::new(model.clone());
        let bindable2 = bindable1.clone(); // same Rc
        let bindable3 = UIBindable::new(Model::new()); // different instance

        // Marker types for field identification
        struct TextField;
        struct TitleField;

        let id1_text = bindable1.identifier(
            std::marker::PhantomData::<TextField>,
            TypeId::of::<TextField>(),
        );
        let id2_text = bindable2.identifier(
            std::marker::PhantomData::<TextField>,
            TypeId::of::<TextField>(),
        );
        let id2_title = bindable2.identifier(
            std::marker::PhantomData::<TitleField>,
            TypeId::of::<TitleField>(),
        );
        let id3_text = bindable3.identifier(
            std::marker::PhantomData::<TextField>,
            TypeId::of::<TextField>(),
        );

        // Same model, same field → equal
        assert_eq!(id1_text, id2_text);

        // Same model, different field → not equal
        assert_ne!(id1_text, id2_title);

        // Different model, same field → not equal
        assert_ne!(id1_text, id3_text);

        // Hash consistency
        use std::collections::hash_map::DefaultHasher;
        let hash = |id: &UIBindingIdentifier| {
            let mut hasher = DefaultHasher::new();
            id.hash(&mut hasher);
            hasher.finish()
        };

        assert_eq!(hash(&id1_text), hash(&id2_text));
        assert_ne!(hash(&id1_text), hash(&id2_title));
        assert_ne!(hash(&id1_text), hash(&id3_text));
    }
}
