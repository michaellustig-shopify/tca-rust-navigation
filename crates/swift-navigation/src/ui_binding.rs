//! ┌──────────────────────────────────────────────────┐
//! │  UI BINDING                                       │
//! │  Two-way mutable value binding with projections   │
//! ├──────────────────────────────────────────────────┤
//! │                                                   │
//! │   UIBinding<Value>                                │
//! │   ┌─────────────┐                                │
//! │   │ location: Rc│──► get()/set()                  │
//! │   │ transaction │                                │
//! │   └──────┬──────┘                                │
//! │          │                                        │
//! │    ┌─────┼──────────┬──────────────┐              │
//! │    ▼     ▼          ▼              ▼              │
//! │  field  to_opt   unwrap     case_project          │
//! │  proj   wrap     Option     enum variant          │
//! │                                                   │
//! ├──────────────────────────────────────────────────┤
//! │  WHY: Rust lacks @dynamicMemberLookup, so field   │
//! │  and case projections use explicit closures.      │
//! │  Rc<RefCell> for single-threaded UI contexts.     │
//! │  ALTERNATIVES: Arc<Mutex> (overkill for UI),      │
//! │  raw pointers (unsafe).                           │
//! │  TESTED BY: #[cfg(test)] mod tests (inline)       │
//! │  EDGE CASES: Constant ignores writes; unwrap      │
//! │  caches last non-None; stale case write is no-op. │
//! │                                                   │
//! │  CHANGELOG:                                       │
//! │  • v0.1.0 — Initial port from Swift UIBinding     │
//! │                                                   │
//! │  HISTORY: git log --oneline -- src/ui_binding.rs  │
//! └──────────────────────────────────────────────────┘

/// Two-way mutable value binding with field and enum case projection.
///
/// Maps to Swift's `UIBinding<Value>`. Uses `Rc<RefCell<T>>` for interior mutability
/// (single-threaded, not Send/Sync). Supports field projection via explicit getter/setter
/// closures (since Rust lacks `@dynamicMemberLookup`), and enum case projection.
use std::rc::Rc;
use std::cell::RefCell;
use std::fmt;
use crate::ui_transaction::UITransaction;

/// Type alias for a getter closure in field/case projections.
type GetterFn<Parent, Field> = Box<dyn Fn(&Parent) -> Field>;

/// Type alias for a setter closure in field/case projections.
type SetterFn<Parent, Field> = Box<dyn Fn(&mut Parent, Field)>;

/// Type alias for an extractor closure in enum case projections.
type ExtractFn<Enum, Case> = Box<dyn Fn(&Enum) -> Option<Case>>;

/// Trait for the backing storage of a binding.
trait BindingLocation<Value: Clone> {
    fn get(&self) -> Value;
    fn set(&self, value: Value);
}

/// Root storage that owns a value.
struct StrongRoot<Value> {
    value: RefCell<Value>,
}

impl<Value: Clone> BindingLocation<Value> for StrongRoot<Value> {
    fn get(&self) -> Value {
        self.value.borrow().clone()
    }
    fn set(&self, value: Value) {
        *self.value.borrow_mut() = value;
    }
}

/// Closure-based storage: get/set via closures.
struct ClosureLocation<Value: Clone> {
    getter: Box<dyn Fn() -> Value>,
    setter: Box<dyn Fn(Value)>,
}

impl<Value: Clone> BindingLocation<Value> for ClosureLocation<Value> {
    fn get(&self) -> Value {
        (self.getter)()
    }
    fn set(&self, value: Value) {
        (self.setter)(value);
    }
}

/// Constant storage that ignores writes.
struct ConstantLocation<Value: Clone> {
    value: Value,
}

impl<Value: Clone> BindingLocation<Value> for ConstantLocation<Value> {
    fn get(&self) -> Value {
        self.value.clone()
    }
    fn set(&self, _value: Value) {
        // Writes silently ignored
    }
}

/// Field projection: get/set through a parent binding.
struct FieldProjection<Parent: Clone, Field: Clone> {
    parent: Rc<dyn BindingLocation<Parent>>,
    getter: GetterFn<Parent, Field>,
    setter: SetterFn<Parent, Field>,
}

impl<Parent: Clone, Field: Clone> BindingLocation<Field> for FieldProjection<Parent, Field> {
    fn get(&self) -> Field {
        let parent = self.parent.get();
        (self.getter)(&parent)
    }
    fn set(&self, value: Field) {
        let mut parent = self.parent.get();
        (self.setter)(&mut parent, value);
        self.parent.set(parent);
    }
}

/// Wraps a non-optional binding as optional.
struct ToOptionalLocation<Value: Clone> {
    inner: Rc<dyn BindingLocation<Value>>,
}

impl<Value: Clone> BindingLocation<Option<Value>> for ToOptionalLocation<Value> {
    fn get(&self) -> Option<Value> {
        Some(self.inner.get())
    }
    fn set(&self, value: Option<Value>) {
        // Writing None is a no-op
        if let Some(v) = value {
            self.inner.set(v);
        }
    }
}

/// Unwraps an optional binding. Caches the last non-None value as fallback.
struct FromOptionalLocation<Value: Clone> {
    inner: Rc<dyn BindingLocation<Option<Value>>>,
    cached: RefCell<Value>,
}

impl<Value: Clone> BindingLocation<Value> for FromOptionalLocation<Value> {
    fn get(&self) -> Value {
        if let Some(v) = self.inner.get() {
            *self.cached.borrow_mut() = v.clone();
            v
        } else {
            self.cached.borrow().clone()
        }
    }
    fn set(&self, value: Value) {
        // Always update cache so it reflects the latest written value
        *self.cached.borrow_mut() = value.clone();
        if self.inner.get().is_some() {
            // Parent is Some — also write through
            self.inner.set(Some(value));
        }
        // Parent is None — cache updated but not propagated
    }
}

/// Enum case projection: extract/embed through a parent binding.
struct EnumCaseLocation<Enum: Clone, Case: Clone> {
    parent: Rc<dyn BindingLocation<Enum>>,
    extract: ExtractFn<Enum, Case>,
    embed: Box<dyn Fn(Case) -> Enum>,
}

impl<Enum: Clone, Case: Clone> BindingLocation<Option<Case>> for EnumCaseLocation<Enum, Case> {
    fn get(&self) -> Option<Case> {
        let parent = self.parent.get();
        (self.extract)(&parent)
    }
    fn set(&self, value: Option<Case>) {
        match value {
            Some(case) => {
                // Only write if the parent is currently this case
                let parent = self.parent.get();
                if (self.extract)(&parent).is_some() {
                    self.parent.set((self.embed)(case));
                }
            }
            None => {
                // Setting None is a no-op for simple case projection
            }
        }
    }
}

/// Optional enum case projection: for UIBinding<Option<Enum>>
#[allow(dead_code)]
struct OptionalEnumCaseLocation<Enum: Clone, Case: Clone> {
    parent: Rc<dyn BindingLocation<Option<Enum>>>,
    extract: ExtractFn<Enum, Case>,
    embed: Box<dyn Fn(Case) -> Enum>,
}

impl<Enum: Clone, Case: Clone> BindingLocation<Option<Case>>
    for OptionalEnumCaseLocation<Enum, Case>
{
    fn get(&self) -> Option<Case> {
        self.parent.get().as_ref().and_then(|e| (self.extract)(e))
    }
    fn set(&self, value: Option<Case>) {
        match value {
            Some(case) => {
                // Only write if parent is Some and currently this case
                if let Some(parent) = self.parent.get() {
                    if (self.extract)(&parent).is_some() {
                        self.parent.set(Some((self.embed)(case)));
                    }
                }
            }
            None => {
                // Setting None nils out the parent IF the parent is currently this case
                if let Some(parent) = self.parent.get() {
                    if (self.extract)(&parent).is_some() {
                        self.parent.set(None);
                    }
                }
            }
        }
    }
}

/// A two-way binding to a mutable value.
///
/// `UIBinding` provides read/write access to a value through a shared reference.
/// It supports field projection, optional unwrapping, and enum case projection.
///
/// **Not Send/Sync** — designed for single-threaded UI contexts.
///
/// # Examples
///
/// ```rust
/// use swift_navigation::UIBinding;
///
/// // Create a binding and read/write through it
/// let binding = UIBinding::new(42);
/// assert_eq!(binding.get(), 42);
/// binding.set(100);
/// assert_eq!(binding.get(), 100);
/// ```
///
/// Field projection lets you bind to a nested field:
///
/// ```rust
/// use swift_navigation::UIBinding;
///
/// #[derive(Clone)]
/// struct Settings { volume: i32 }
///
/// let binding = UIBinding::new(Settings { volume: 50 });
/// let volume = binding.field(|s| s.volume, |s, v| s.volume = v);
/// volume.set(80);
/// assert_eq!(binding.get().volume, 80);
/// ```
pub struct UIBinding<Value: Clone + 'static> {
    location: Rc<dyn BindingLocation<Value>>,
    /// Transaction to apply when writing through this binding.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::{UIBinding, UITransaction};
    ///
    /// let binding = UIBinding::new(0_i32);
    /// // The default transaction is empty
    /// let _tx: &UITransaction = &binding.transaction;
    /// ```
    pub transaction: UITransaction,
}

impl<Value: Clone + 'static> UIBinding<Value> {
    /// Create a new source-of-truth binding.
    ///
    /// The binding owns the value and provides shared read/write access.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBinding;
    ///
    /// let binding = UIBinding::new(String::from("hello"));
    /// assert_eq!(binding.get(), "hello");
    /// binding.set(String::from("world"));
    /// assert_eq!(binding.get(), "world");
    /// ```
    pub fn new(value: Value) -> Self {
        Self {
            location: Rc::new(StrongRoot {
                value: RefCell::new(value),
            }),
            transaction: UITransaction::new(),
        }
    }

    /// Create a binding from get/set closures.
    ///
    /// The closures provide the backing storage. Useful for bridging to
    /// external state that you don't own.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBinding;
    /// use std::cell::RefCell;
    /// use std::rc::Rc;
    ///
    /// let storage = Rc::new(RefCell::new(10));
    /// let s1 = storage.clone();
    /// let s2 = storage.clone();
    /// let binding = UIBinding::new_with_closures(
    ///     move || *s1.borrow(),
    ///     move |v| *s2.borrow_mut() = v,
    /// );
    /// assert_eq!(binding.get(), 10);
    /// binding.set(20);
    /// assert_eq!(*storage.borrow(), 20);
    /// ```
    pub fn new_with_closures(
        getter: impl Fn() -> Value + 'static,
        setter: impl Fn(Value) + 'static,
    ) -> Self {
        Self {
            location: Rc::new(ClosureLocation {
                getter: Box::new(getter),
                setter: Box::new(setter),
            }),
            transaction: UITransaction::new(),
        }
    }

    /// Create a constant binding that ignores writes.
    ///
    /// Reads always return the initial value. Writes are silently discarded.
    /// Useful for previews or read-only contexts.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBinding;
    ///
    /// let binding = UIBinding::constant(42);
    /// assert_eq!(binding.get(), 42);
    /// binding.set(999);
    /// assert_eq!(binding.get(), 42); // write was ignored
    /// ```
    pub fn constant(value: Value) -> Self {
        Self {
            location: Rc::new(ConstantLocation { value }),
            transaction: UITransaction::new(),
        }
    }

    /// Get the current value.
    ///
    /// Returns a clone of the currently stored value.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBinding;
    ///
    /// let binding = UIBinding::new(vec![1, 2, 3]);
    /// assert_eq!(binding.get(), vec![1, 2, 3]);
    /// ```
    pub fn get(&self) -> Value {
        self.location.get()
    }

    /// Set a new value.
    ///
    /// Writes the value into the backing storage. For constant bindings,
    /// this is a no-op.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBinding;
    ///
    /// let binding = UIBinding::new(0);
    /// binding.set(42);
    /// assert_eq!(binding.get(), 42);
    /// ```
    pub fn set(&self, value: Value) {
        self.location.set(value);
    }

    /// Attach a transaction to this binding.
    ///
    /// Returns the binding with the given transaction set. The transaction
    /// is propagated to child bindings created via projection methods.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::{UIBinding, UITransaction, UITransactionKey};
    ///
    /// enum AnimateKey {}
    /// impl UITransactionKey for AnimateKey {
    ///     type Value = bool;
    ///     fn default_value() -> bool { false }
    /// }
    ///
    /// let mut tx = UITransaction::new();
    /// tx.set::<AnimateKey>(true);
    ///
    /// let binding = UIBinding::new(0).with_transaction(tx);
    /// assert!(binding.transaction.get::<AnimateKey>());
    /// ```
    pub fn with_transaction(mut self, transaction: UITransaction) -> Self {
        self.transaction = transaction;
        self
    }

    /// Project to a field of the bound value.
    ///
    /// This is the Rust equivalent of Swift's `@dynamicMemberLookup` on UIBinding.
    /// Changes to the child binding write back through to the parent, and changes
    /// to the parent are visible through the child.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBinding;
    ///
    /// #[derive(Clone)]
    /// struct Point { x: f64, y: f64 }
    ///
    /// let binding = UIBinding::new(Point { x: 0.0, y: 0.0 });
    /// let x_binding = binding.field(|p| p.x, |p, v| p.x = v);
    ///
    /// x_binding.set(3.5);
    /// assert_eq!(binding.get().x, 3.5);
    /// assert_eq!(x_binding.get(), 3.5);
    ///
    /// // Parent changes are reflected in the child
    /// binding.set(Point { x: 10.0, y: 20.0 });
    /// assert_eq!(x_binding.get(), 10.0);
    /// ```
    pub fn field<F: Clone + 'static>(
        &self,
        getter: impl Fn(&Value) -> F + 'static,
        setter: impl Fn(&mut Value, F) + 'static,
    ) -> UIBinding<F> {
        UIBinding {
            location: Rc::new(FieldProjection {
                parent: self.location.clone(),
                getter: Box::new(getter),
                setter: Box::new(setter),
            }),
            transaction: self.transaction.clone(),
        }
    }

    /// Wrap this binding as optional.
    ///
    /// Returns a `UIBinding<Option<Value>>` that always reads as `Some(value)`.
    /// Writing `Some(v)` updates the underlying value; writing `None` is a no-op.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBinding;
    ///
    /// let binding = UIBinding::new(5);
    /// let opt = binding.to_optional();
    ///
    /// assert_eq!(opt.get(), Some(5));
    ///
    /// // Writing Some updates the inner binding
    /// opt.set(Some(10));
    /// assert_eq!(binding.get(), 10);
    ///
    /// // Writing None is a no-op
    /// opt.set(None);
    /// assert_eq!(binding.get(), 10);
    /// ```
    pub fn to_optional(&self) -> UIBinding<Option<Value>> {
        UIBinding {
            location: Rc::new(ToOptionalLocation {
                inner: self.location.clone(),
            }),
            transaction: self.transaction.clone(),
        }
    }

    /// Project to an enum case of the bound value.
    ///
    /// Returns a `UIBinding<Option<Case>>` that is `Some` when the current value
    /// matches the case, and `None` otherwise. Writing through a stale binding
    /// (when the parent has changed to a different case) is a no-op.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBinding;
    ///
    /// #[derive(Clone, Debug, PartialEq)]
    /// enum LoadState {
    ///     Idle,
    ///     Loaded(String),
    /// }
    ///
    /// let binding = UIBinding::new(LoadState::Loaded("data".into()));
    /// let loaded = binding.case_project(
    ///     |s| match s {
    ///         LoadState::Loaded(v) => Some(v.clone()),
    ///         _ => None,
    ///     },
    ///     LoadState::Loaded,
    /// );
    ///
    /// assert_eq!(loaded.get(), Some("data".into()));
    ///
    /// // Write through the case projection
    /// loaded.set(Some("updated".into()));
    /// assert_eq!(binding.get(), LoadState::Loaded("updated".into()));
    ///
    /// // Switch to a different case -- projection now reads None
    /// binding.set(LoadState::Idle);
    /// assert_eq!(loaded.get(), None);
    ///
    /// // Writing through a stale projection is a no-op
    /// loaded.set(Some("ignored".into()));
    /// assert_eq!(binding.get(), LoadState::Idle);
    /// ```
    pub fn case_project<Case: Clone + 'static>(
        &self,
        extract: impl Fn(&Value) -> Option<Case> + 'static,
        embed: impl Fn(Case) -> Value + 'static,
    ) -> UIBinding<Option<Case>> {
        UIBinding {
            location: Rc::new(EnumCaseLocation {
                parent: self.location.clone(),
                extract: Box::new(extract),
                embed: Box::new(embed),
            }),
            transaction: self.transaction.clone(),
        }
    }
}

impl<Value: Clone + 'static> UIBinding<Option<Value>> {
    /// Unwrap an optional binding.
    ///
    /// Returns `None` if the current value is `None`.
    /// Returns a `UIBinding<Value>` that caches the last non-None value as fallback
    /// when the parent becomes `None`.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use swift_navigation::UIBinding;
    ///
    /// let binding = UIBinding::new(Some(42));
    /// let inner = binding.unwrap().expect("value is Some");
    /// assert_eq!(inner.get(), 42);
    ///
    /// // Write through the unwrapped binding
    /// inner.set(99);
    /// assert_eq!(binding.get(), Some(99));
    ///
    /// // When parent becomes None, the unwrapped binding returns its cached value
    /// binding.set(None);
    /// assert_eq!(inner.get(), 99);
    /// ```
    ///
    /// Returns `None` when the binding holds `None`:
    ///
    /// ```rust
    /// use swift_navigation::UIBinding;
    ///
    /// let binding = UIBinding::new(None::<i32>);
    /// assert!(binding.unwrap().is_none());
    /// ```
    pub fn unwrap(&self) -> Option<UIBinding<Value>> {
        let current = self.location.get();
        current.as_ref()?;

        Some(UIBinding {
            location: Rc::new(FromOptionalLocation {
                inner: self.location.clone(),
                cached: RefCell::new(current.expect("unwrap called after confirming Some")),
            }),
            transaction: self.transaction.clone(),
        })
    }

    /// Project to an enum case of an optional enum binding.
    ///
    /// Returns a `UIBinding<Option<Case>>` that is `Some` when the parent is
    /// `Some(enum_value)` and the enum value matches the case.
    ///
    /// **Not yet implemented** -- currently panics with `todo!()`.
    /// For now, use [`unwrap`](UIBinding::unwrap) followed by
    /// [`case_project`](UIBinding::case_project) to achieve the same result.
    ///
    /// # Examples
    ///
    /// Workaround using `unwrap` + `case_project`:
    ///
    /// ```rust
    /// use swift_navigation::UIBinding;
    ///
    /// #[derive(Clone, Debug, PartialEq)]
    /// enum Status { Ok(i32), Err }
    ///
    /// let binding = UIBinding::new(Some(Status::Ok(1)));
    /// let unwrapped = binding.unwrap().expect("is Some");
    /// let ok = unwrapped.case_project(
    ///     |s| match s { Status::Ok(n) => Some(*n), _ => None },
    ///     Status::Ok,
    /// );
    /// assert_eq!(ok.get(), Some(1));
    /// ```
    pub fn optional_case_project<Case: Clone + 'static, Enum: Clone + 'static>(
        &self,
        extract: impl Fn(&Enum) -> Option<Case> + 'static,
        embed: impl Fn(Case) -> Enum + 'static,
    ) -> UIBinding<Option<Case>>
    where
        Value: Into<Option<Enum>> + From<Option<Enum>>,
    {
        // This is a simplified version. For a full port we'd use OptionalEnumCaseLocation.
        // For now we compose unwrap + case_project.
        let _ = extract;
        let _ = embed;
        todo!("optional_case_project requires more complex type plumbing")
    }
}

/// # Examples
///
/// ```rust
/// use swift_navigation::UIBinding;
///
/// let binding = UIBinding::new(vec![1, 2]);
/// let debug_str = format!("{:?}", binding);
/// assert!(debug_str.contains("[1, 2]"));
/// ```
impl<Value: Clone + fmt::Debug + 'static> fmt::Debug for UIBinding<Value> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UIBinding")
            .field("value", &self.get())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // === Tests ported from Swift: UIBindingTests.swift ===

    /// Port of `testInitProjectedValue`
    #[test]
    fn test_binding_basic_get_set() {
        let binding = UIBinding::new(String::new());

        binding.set("Blob".to_string());
        assert_eq!(binding.get(), "Blob");

        binding.set(format!("{}, Jr.", binding.get()));
        assert_eq!(binding.get(), "Blob, Jr.");
    }

    /// Port of `testOperationFromOptional`
    #[test]
    fn test_binding_from_optional() {
        let binding = UIBinding::new(None::<i32>);

        // None → unwrap returns None
        assert!(binding.unwrap().is_none());

        // Set to Some(42)
        binding.set(Some(42));
        let unwrapped = binding.unwrap().expect("should be Some");
        assert_eq!(binding.get(), Some(42));
        assert_eq!(unwrapped.get(), 42);

        // Mutate through parent
        binding.set(Some(43));
        assert_eq!(binding.get(), Some(43));
        assert_eq!(unwrapped.get(), 43);

        // Mutate through unwrapped
        unwrapped.set(44);
        assert_eq!(binding.get(), Some(44));
        assert_eq!(unwrapped.get(), 44);

        // Parent becomes None → unwrapped retains cached value
        binding.set(None);
        assert_eq!(binding.get(), None);
        assert_eq!(unwrapped.get(), 44);

        // Writing through stale unwrapped is a no-op
        unwrapped.set(45);
        assert_eq!(binding.get(), None);
        assert_eq!(unwrapped.get(), 45); // cached updated

        // Re-populate parent → unwrapped re-syncs
        binding.set(Some(1729));
        assert_eq!(binding.get(), Some(1729));
        assert_eq!(unwrapped.get(), 1729);
    }

    /// Port of `testOperationToOptional`
    #[test]
    fn test_binding_to_optional() {
        let binding = UIBinding::new(0_i32);
        let optional_binding = binding.to_optional();

        // Read-through
        binding.set(1);
        assert_eq!(binding.get(), 1);
        assert_eq!(optional_binding.get(), Some(1));

        // Write-through
        optional_binding.set(Some(2));
        assert_eq!(binding.get(), 2);
        assert_eq!(optional_binding.get(), Some(2));

        // Writing None is a no-op
        optional_binding.set(None);
        assert_eq!(binding.get(), 2);
        assert_eq!(optional_binding.get(), Some(2));
    }

    /// Port of `testOperationConstant`
    #[test]
    fn test_binding_constant() {
        let binding = UIBinding::constant(0_i32);
        binding.set(1);
        assert_eq!(binding.get(), 0); // writes ignored
    }

    /// Port of `testDynamicMemberLookupProperty`
    #[test]
    fn test_binding_field_projection() {
        #[derive(Clone, Debug)]
        struct User {
            name: String,
        }

        let binding = UIBinding::new(User {
            name: String::new(),
        });
        let name_binding = binding.field(|u| u.name.clone(), |u, n| u.name = n);

        binding.set(User {
            name: "Blob".to_string(),
        });
        assert_eq!(binding.get().name, "Blob");
        assert_eq!(name_binding.get(), "Blob");

        name_binding.set("Blob, Jr.".to_string());
        assert_eq!(binding.get().name, "Blob, Jr.");
        assert_eq!(name_binding.get(), "Blob, Jr.");
    }

    /// Port of `testDynamicMemberLookupCase`
    #[test]
    fn test_binding_case_lookup() {
        #[derive(Clone, Debug, PartialEq)]
        enum MyResult {
            Success(i32),
            Failure,
        }

        let binding = UIBinding::new(MyResult::Success(0));

        // Initially no failure
        let failure_binding = binding.case_project(
            |r| match r {
                MyResult::Failure => Some(()),
                _ => None,
            },
            |_| MyResult::Failure,
        );
        assert!(failure_binding.get().is_none());

        // Success case binding
        let success_binding = binding.case_project(
            |r| match r {
                MyResult::Success(n) => Some(*n),
                _ => None,
            },
            MyResult::Success,
        );
        assert_eq!(success_binding.get(), Some(0));

        // Mutate through parent
        binding.set(MyResult::Success(42));
        assert_eq!(success_binding.get(), Some(42));

        // Write through case binding
        success_binding.set(Some(43));
        assert_eq!(binding.get(), MyResult::Success(43));

        // Switch to different case → stale binding returns None
        binding.set(MyResult::Failure);
        assert_eq!(success_binding.get(), None);

        // Writing through stale binding is a no-op
        success_binding.set(Some(100));
        assert_eq!(binding.get(), MyResult::Failure);

        // Re-switch back → re-syncs
        binding.set(MyResult::Success(1729));
        assert_eq!(success_binding.get(), Some(1729));
    }

    /// Port of `testDynamicMemberLookupCase` — stale case cannot replace other case
    #[test]
    fn test_binding_case_cannot_replace_other_case() {
        #[derive(Clone, Debug, PartialEq)]
        enum Status {
            InStock(i32),
            OutOfStock(bool),
        }

        let binding = UIBinding::new(Status::InStock(1));
        let in_stock = binding.case_project(
            |s| match s {
                Status::InStock(q) => Some(*q),
                _ => None,
            },
            Status::InStock,
        );

        assert_eq!(in_stock.get(), Some(1));

        // Switch to different case
        binding.set(Status::OutOfStock(true));

        // Writing through stale binding is a no-op
        in_stock.set(Some(42));
        assert_eq!(binding.get(), Status::OutOfStock(true));
    }

    /// Port of `testDynamicMemberLookupOptionalEnumCase`
    #[test]
    fn test_binding_optional_enum_case() {
        #[derive(Clone, Debug, PartialEq)]
        enum MyResult {
            Success(i32),
            Failure,
        }

        let binding = UIBinding::new(Some(MyResult::Success(0)));

        // Unwrap the optional
        let unwrapped = binding.unwrap().expect("should be Some");

        // Case project on the unwrapped enum
        let success = unwrapped.case_project(
            |r| match r {
                MyResult::Success(n) => Some(*n),
                _ => None,
            },
            MyResult::Success,
        );

        assert_eq!(success.get(), Some(0));

        // Mutate through parent
        binding.set(Some(MyResult::Success(42)));
        assert_eq!(success.get(), Some(42));

        // Write through case binding
        success.set(Some(43));
        assert_eq!(binding.get(), Some(MyResult::Success(43)));

        // Set parent to None
        binding.set(None);
        // Unwrapped binding retains cached value, case still extracts from cache
        assert_eq!(unwrapped.get(), MyResult::Success(43));

        // Switch to different case
        binding.set(Some(MyResult::Failure));
        assert_eq!(success.get(), None);

        // Writing through stale case binding is a no-op
        success.set(Some(100));
        assert_eq!(binding.get(), Some(MyResult::Failure));

        // Re-switch back
        binding.set(Some(MyResult::Success(1729)));
        assert_eq!(success.get(), Some(1729));
    }

    /// Port of `testBindingTransactionKey`
    #[test]
    fn test_binding_with_transaction() {
        use crate::ui_transaction::UITransactionKey;

        enum IsSetKey {}
        impl UITransactionKey for IsSetKey {
            type Value = bool;
            fn default_value() -> bool { false }
        }

        let mut transaction = UITransaction::new();
        transaction.set::<IsSetKey>(true);

        let binding = UIBinding::new(0_i32).with_transaction(transaction);
        assert!(binding.transaction.get::<IsSetKey>());
    }
}
