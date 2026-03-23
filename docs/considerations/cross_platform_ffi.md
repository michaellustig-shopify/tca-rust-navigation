# Cross-Platform FFI Considerations

This crate is designed to be shared across multiple targets via FFI:

- **Native iOS** (Swift via `swift-bridge` or `uniffi`)
- **Native Android** (Kotlin via JNI / `uniffi`)
- **React Native** (JS bridge via `napi-rs` or C FFI)
- **React Web** (WASM via `wasm-bindgen`)
- **Expose framework** (if applicable)

This document captures design considerations for making ergonomic wrappers in each target's native idioms.

---

## 1. Architecture: Shared Core + Thin Platform Wrappers

```
┌──────────────────────────────────────────────────────┐
│                  Rust Core (this crate)               │
│  TextState, AlertState, UIBinding, UITransaction...   │
└───────────┬──────────┬──────────┬──────────┬─────────┘
            │          │          │          │
     ┌──────▼──┐ ┌────▼────┐ ┌──▼─────┐ ┌──▼──────┐
     │ Swift   │ │ Kotlin  │ │ JS/TS  │ │  WASM   │
     │ wrapper │ │ wrapper │ │ bridge │ │ bindgen │
     └────┬────┘ └────┬────┘ └───┬────┘ └────┬────┘
          │           │          │            │
     ┌────▼────┐ ┌────▼────┐ ┌──▼─────┐ ┌───▼─────┐
     │ SwiftUI │ │ Compose │ │ React  │ │ React   │
     │  / UIKit│ │ / Views │ │ Native │ │  Web    │
     └─────────┘ └─────────┘ └────────┘ └─────────┘
```

**Principle**: The Rust core owns all navigation state logic. Platform wrappers are thin adapters that:
1. Convert Rust types to/from platform-native types
2. Bridge the observation/binding pattern to the platform's reactive system
3. Provide idiomatic API surface (e.g., `@Observable` in Swift, `StateFlow` in Kotlin)

---

## 2. FFI Tool Options

### 2.1 UniFFI (Mozilla)
- **Best for**: iOS (Swift) and Android (Kotlin) simultaneously
- **Pros**: Single UDL definition generates both Swift and Kotlin bindings
- **Cons**: Limited support for generics, callbacks, and complex trait objects
- **Fit for this crate**: Good for data types (AlertState, TextState, NavigationPath). Challenging for UIBinding (Rc<RefCell>, closures).

### 2.2 swift-bridge
- **Best for**: iOS-only with deep Swift interop
- **Pros**: Supports generics, shared ownership, async
- **Cons**: Swift-only
- **Fit**: Excellent — can expose UIBinding as a Swift class with property wrappers

### 2.3 wasm-bindgen
- **Best for**: React Web
- **Pros**: First-class WASM support, JS interop
- **Cons**: No threading (single-threaded — actually a good match for UIBinding's Rc<RefCell>)
- **Fit**: Excellent — UIBinding's !Send/!Sync is natural in single-threaded WASM

### 2.4 napi-rs
- **Best for**: React Native via Node.js native modules
- **Pros**: High-performance JS bridge, good DX
- **Cons**: Node.js runtime required
- **Fit**: Good for React Native's bridge architecture

---

## 3. Type Mapping by Platform

### 3.1 TextState

| Rust | Swift | Kotlin | TypeScript | Notes |
|------|-------|--------|------------|-------|
| `TextState::Verbatim(s)` | `Text(s)` | `AnnotatedString` | `string` | Plain text |
| `TextState::Modified(inner, [Bold])` | `Text(s).bold()` | `SpanStyle(fontWeight=Bold)` | `{text, bold: true}` | Modifier chain |
| `TextState + TextState` | `Text(a) + Text(b)` | `buildAnnotatedString {}` | `[...spans]` | Concatenation |

**Recommendation**: Expose `TextState` as an opaque handle with platform-specific render methods:
- Swift: `func toSwiftUIText() -> SwiftUI.Text`
- Kotlin: `fun toAnnotatedString(): AnnotatedString`
- JS: `toJSON(): { type, text, modifiers }[]`

### 3.2 UIBinding

This is the hardest type to bridge idiomatically.

| Rust | Swift | Kotlin | TypeScript |
|------|-------|--------|------------|
| `UIBinding::new(v)` | `@State var v` | `MutableStateFlow(v)` | `signal(v)` or `useState(v)` |
| `binding.get()` | `binding.wrappedValue` | `flow.value` | `signal.value` |
| `binding.set(v)` | `binding.wrappedValue = v` | `flow.value = v` | `signal.value = v` |
| `binding.field(get, set)` | `$model.field` | `flow.map { it.field }` | `derived(() => ...)` |

**Swift wrapper sketch**:
```swift
@Observable
class RustBinding<Value> {
    private let handle: RustUIBindingHandle
    var value: Value {
        get { handle.get() }
        set { handle.set(newValue) }
    }
}
```

**React wrapper sketch**:
```typescript
function useRustBinding<T>(handle: RustUIBindingHandle): [T, (v: T) => void] {
    const [value, setValue] = useState<T>(handle.get());
    // Subscribe to Rust-side changes
    useEffect(() => {
        const token = handle.observe(() => setValue(handle.get()));
        return () => token.cancel();
    }, [handle]);
    return [value, (v) => handle.set(v)];
}
```

**Kotlin wrapper sketch**:
```kotlin
class RustBinding<T>(private val handle: RustUIBindingHandle) {
    val flow: StateFlow<T> = MutableStateFlow(handle.get()).also { flow ->
        handle.observe { flow.value = handle.get() }
    }
}
```

### 3.3 AlertState / ConfirmationDialogState

These are pure data — straightforward to serialize across FFI.

**Recommendation**: Serialize to JSON at the boundary. Each platform deserializes to native alert types:
- Swift: `Alert(state)` (already in swift-navigation)
- Kotlin: `AlertDialog.Builder` params
- React: `{ title, message, buttons: [{ label, role, action }] }`

### 3.4 UINavigationPath

**Recommendation**: Expose `CodableRepresentation` (JSON) across the FFI boundary. Each platform maintains a local stack that syncs with the Rust-side path via JSON.

- Swift: `NavigationStack(path: rustPath.toSwiftUIPath())`
- React: `useNavigationStack(rustPath)` → React Router or React Navigation integration
- Kotlin: `NavController` integration via path observation

### 3.5 UITransaction

**Challenge**: Thread-local storage doesn't cross FFI boundaries.

**Recommendation**: Transactions should be scoped to the Rust side. Platform wrappers convert Rust transactions to platform-native animation/transition contexts:
- Swift: `withAnimation { rustTransaction.run() }`
- React: `startTransition(() => rustTransaction.run())`
- Kotlin: `animate { rustTransaction.run() }`

---

## 4. Build Targets

### 4.1 Cargo Configuration

```toml
# Cargo.toml additions for cross-platform builds
[lib]
crate-type = ["cdylib", "staticlib", "lib"]

[target.'cfg(target_arch = "wasm32")'.dependencies]
wasm-bindgen = "0.2"

[target.'cfg(target_os = "android")'.dependencies]
jni = "0.21"
```

### 4.2 Build Matrix

| Target | Architecture | Toolchain | Output |
|--------|-------------|-----------|--------|
| iOS Device | aarch64-apple-ios | Xcode toolchain | .a (static lib) |
| iOS Simulator | aarch64-apple-ios-sim | Xcode toolchain | .a |
| Android ARM | aarch64-linux-android | NDK | .so |
| Android x86 | x86_64-linux-android | NDK | .so |
| React Web | wasm32-unknown-unknown | wasm-pack | .wasm + .js |
| React Native iOS | aarch64-apple-ios | Xcode | .a via bridge |
| React Native Android | aarch64-linux-android | NDK | .so via bridge |

### 4.3 CI Pipeline

```
cargo test                          # Host tests
cargo build --target wasm32-unknown-unknown  # WASM check
cross build --target aarch64-linux-android   # Android check
cargo build --target aarch64-apple-ios       # iOS check (macOS only)
```

---

## 5. Key Design Constraints for FFI

### 5.1 UIBinding is !Send + !Sync
- WASM: Perfect — single-threaded
- iOS/Android: Must ensure binding access stays on the UI thread
- React Native: JS bridge is single-threaded, works naturally

### 5.2 Closures Don't Cross FFI
- Field/case projections use closures internally
- **Solution**: Platform wrappers pre-define common projections, or use string-based key paths that the Rust side resolves

### 5.3 Generic Types
- UniFFI doesn't support Rust generics directly
- **Solution**: Monomorphize at the wrapper layer. E.g., `AlertState<String>` becomes `StringAlertState` in the FFI.
- Alternative: Use `serde_json::Value` as the action type across FFI, with platform-side deserialization

### 5.4 Observation / Reactivity
- Each platform has its own reactive system (Combine, Flow, signals, hooks)
- **Solution**: Expose a simple callback-based API from Rust:
  ```rust
  fn observe_binding(binding: &UIBinding<T>, callback: extern "C" fn(*const T)) -> ObserveToken
  ```
  Each platform wraps this in its native reactive primitive.

---

## 6. Recommended Implementation Order

1. **WASM (React Web)** — Lowest friction. Single-threaded matches UIBinding. `wasm-bindgen` is mature.
2. **iOS (Swift)** — `swift-bridge` or `uniffi`. Can re-use swift-navigation's existing SwiftUI integration patterns.
3. **Android (Kotlin)** — `uniffi` generates both Swift and Kotlin. Share the UDL with iOS.
4. **React Native** — Build on top of iOS/Android native modules + JS bridge.

---

## 7. Open Questions

- [ ] Should the FFI layer expose the full `UIBinding` projection API, or just get/set with platform-side projections?
- [ ] How should `NavigationPath` type registration work across FFI? (Registry on Rust side vs platform side)
- [ ] Should `TextState` modifiers be preserved across FFI or flattened to an intermediate representation?
- [ ] What serialization format at the boundary? JSON (human-readable, slow) vs MessagePack (compact, fast) vs protobuf (schema-driven)?
- [ ] How does the `observe` function integrate with each platform's reactive system for re-evaluation?
