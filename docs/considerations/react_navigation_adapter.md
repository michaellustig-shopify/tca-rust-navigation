# React Navigation Adapter — Thin Wrapper Over Rust Core

## The Key Insight

UIBinding, UIBindable, UITransaction — these are **internal** to the Rust core. They never cross the FFI boundary. What crosses the boundary:

1. **State** → serialized to JSON, pushed to React
2. **Actions** → serialized from React, sent into Rust

The Rust side owns a Store (or equivalent) that holds all navigation state. React just renders what the store tells it and dispatches actions back.

```
┌─────────────────────────────────────────────────┐
│                    React App                     │
│                                                  │
│   useRustStore() ──► state (JSON) ──► render     │
│   dispatch(action) ──► action (JSON) ──► Rust    │
│                                                  │
└──────────────┬──────────────────┬────────────────┘
               │ state (JSON)     │ actions (JSON)
               ▼                  ▲
┌──────────────────────────────────────────────────┐
│                  WASM FFI Boundary                │
│           (wasm-bindgen / serde_json)             │
└──────────────┬──────────────────┬────────────────┘
               │                  │
               ▼                  ▼
┌──────────────────────────────────────────────────┐
│                    Rust Core                      │
│                                                   │
│   Store<AppState, AppAction>                      │
│     ├── state: AppState                           │
│     │     ├── alert: Option<AlertState<Action>>   │
│     │     ├── dialog: Option<ConfirmDialog<Act>>  │
│     │     ├── path: NavigationPath                │
│     │     └── ... feature state ...               │
│     │                                             │
│     ├── reduce(state, action) → state             │
│     │     (UIBinding used HERE, internally)        │
│     │     (UITransaction used HERE, internally)    │
│     │                                             │
│     └── subscribe(callback) → token               │
│           (ObserveToken used HERE, internally)     │
│                                                   │
│   NOTHING about UIBinding leaves this box.        │
└───────────────────────────────────────────────────┘
```

---

## What the Rust Side Exposes via WASM

```rust
use wasm_bindgen::prelude::*;

/// The WASM-exposed store. Holds all app state.
#[wasm_bindgen]
pub struct RustStore {
    // Internal: the actual store with navigation state
    state: AppState,
    // Internal: subscriber callbacks
    subscribers: Vec<js_sys::Function>,
}

#[wasm_bindgen]
impl RustStore {
    /// Create the store with initial state.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            state: AppState::default(),
            subscribers: Vec::new(),
        }
    }

    /// Get the current state as JSON.
    /// React calls this to read what to render.
    #[wasm_bindgen(js_name = "getState")]
    pub fn get_state(&self) -> JsValue {
        serde_wasm_bindgen::to_value(&self.state)
            .expect("state should be serializable")
    }

    /// Send an action into the store.
    /// React calls this when the user does something.
    #[wasm_bindgen]
    pub fn dispatch(&mut self, action_json: &str) {
        let action: AppAction = serde_json::from_str(action_json)
            .expect("action should be valid JSON");

        // Reduce — this is where UIBinding, UITransaction etc.
        // are used INTERNALLY. None of that leaks out.
        self.state = reduce(self.state.clone(), action);

        // Notify all subscribers
        self.notify();
    }

    /// Subscribe to state changes. Returns an unsubscribe function ID.
    #[wasm_bindgen]
    pub fn subscribe(&mut self, callback: js_sys::Function) -> usize {
        let id = self.subscribers.len();
        self.subscribers.push(callback);
        id
    }

    /// Unsubscribe by ID.
    #[wasm_bindgen]
    pub fn unsubscribe(&mut self, id: usize) {
        // Replace with no-op to preserve indices
        self.subscribers[id] = js_sys::Function::new_no_args("");
    }

    fn notify(&self) {
        let state_js = self.get_state();
        for cb in &self.subscribers {
            let _ = cb.call1(&JsValue::NULL, &state_js);
        }
    }
}
```

---

## What the State Looks Like (Serialized)

```rust
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct AppState {
    /// Current navigation stack (serializable via CodableRepresentation)
    pub navigation_path: Vec<Route>,

    /// Alert to show (None = no alert)
    pub alert: Option<SerializableAlert>,

    /// Confirmation dialog to show
    pub confirmation_dialog: Option<SerializableDialog>,

    /// Feature-specific state
    pub counter: i32,
    pub items: Vec<Item>,
}

/// Alert flattened for JSON. No generics, no UUID, no TextState tree.
/// Just the data React needs to render.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SerializableAlert {
    pub title: String,
    pub message: Option<String>,
    pub buttons: Vec<SerializableButton>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SerializableButton {
    pub label: String,
    pub role: Option<String>,  // "cancel" | "destructive" | null
    pub action_id: String,     // identifier React sends back as action
}

/// Navigation routes — an enum that serializes cleanly
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Route {
    Home,
    Detail { id: String },
    Settings,
    Profile { user_id: String },
}
```

The JSON that hits React looks like:

```json
{
  "navigation_path": [
    { "type": "Home" },
    { "type": "Detail", "data": { "id": "42" } }
  ],
  "alert": {
    "title": "Delete item?",
    "message": "This cannot be undone.",
    "buttons": [
      { "label": "Delete", "role": "destructive", "action_id": "confirmDelete" },
      { "label": "Cancel", "role": "cancel", "action_id": "cancelDelete" }
    ]
  },
  "counter": 7,
  "items": [...]
}
```

---

## What Actions Look Like

```rust
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum AppAction {
    // Navigation
    Push(Route),
    Pop,
    PopToRoot,
    SetPath(Vec<Route>),

    // Alerts
    AlertButtonTapped(String),   // action_id from the button
    DismissAlert,

    // Confirmation dialogs
    DialogButtonTapped(String),
    DismissDialog,

    // Feature actions
    IncrementCounter,
    DecrementCounter,
    DeleteItem { id: String },
    // ...
}
```

React dispatches:

```json
{ "type": "Push", "payload": { "type": "Detail", "data": { "id": "42" } } }
{ "type": "AlertButtonTapped", "payload": "confirmDelete" }
{ "type": "Pop" }
```

---

## The React Adapter (Thin Hooks)

This is the entire React-side adapter. It's small because all the logic lives in Rust.

### `useRustStore.ts`

```typescript
import { useRef, useSyncExternalStore, useCallback } from 'react';
import init, { RustStore } from '../pkg/rust_navigation';

// Singleton store (initialized once)
let store: RustStore | null = null;
let initPromise: Promise<void> | null = null;

async function ensureInit() {
  if (!initPromise) {
    initPromise = init().then(() => {
      store = new RustStore();
    });
  }
  return initPromise;
}

/**
 * Core hook: subscribe to Rust store state.
 * Returns [state, dispatch].
 *
 * This is the ONLY integration point between React and Rust.
 */
export function useRustStore<T = AppState>(): [T | null, (action: AppAction) => void] {
  const subscribersRef = useRef<Set<() => void>>(new Set());
  const stateRef = useRef<T | null>(null);

  // Subscribe to the Rust store
  const subscribe = useCallback((onStoreChange: () => void) => {
    if (!store) return () => {};

    const id = store.subscribe(() => {
      stateRef.current = store!.getState() as T;
      onStoreChange();
    });

    return () => store?.unsubscribe(id);
  }, []);

  const getSnapshot = useCallback(() => {
    if (!store) return null;
    if (!stateRef.current) {
      stateRef.current = store.getState() as T;
    }
    return stateRef.current;
  }, []);

  const state = useSyncExternalStore(subscribe, getSnapshot);

  const dispatch = useCallback((action: AppAction) => {
    store?.dispatch(JSON.stringify(action));
  }, []);

  return [state, dispatch];
}
```

### `useNavigation.ts`

```typescript
import { useRustStore } from './useRustStore';

/**
 * Navigation-specific hook. Reads the path and provides push/pop.
 */
export function useNavigation() {
  const [state, dispatch] = useRustStore();

  return {
    path: state?.navigation_path ?? [],

    push: (route: Route) =>
      dispatch({ type: 'Push', payload: route }),

    pop: () =>
      dispatch({ type: 'Pop' }),

    popToRoot: () =>
      dispatch({ type: 'PopToRoot' }),

    setPath: (routes: Route[]) =>
      dispatch({ type: 'SetPath', payload: routes }),
  };
}
```

### `useAlert.ts`

```typescript
import { useRustStore } from './useRustStore';

/**
 * Alert hook. Returns the current alert (if any) and a handler.
 */
export function useAlert() {
  const [state, dispatch] = useRustStore();

  return {
    alert: state?.alert ?? null,

    handleButton: (actionId: string) =>
      dispatch({ type: 'AlertButtonTapped', payload: actionId }),

    dismiss: () =>
      dispatch({ type: 'DismissAlert' }),
  };
}
```

### `useConfirmationDialog.ts`

```typescript
import { useRustStore } from './useRustStore';

export function useConfirmationDialog() {
  const [state, dispatch] = useRustStore();

  return {
    dialog: state?.confirmation_dialog ?? null,

    handleButton: (actionId: string) =>
      dispatch({ type: 'DialogButtonTapped', payload: actionId }),

    dismiss: () =>
      dispatch({ type: 'DismissDialog' }),
  };
}
```

---

## React Components Using the Adapter

### `App.tsx` — Router driven by Rust state

```tsx
import { useNavigation } from './hooks/useNavigation';
import { useAlert } from './hooks/useAlert';

function App() {
  const { path } = useNavigation();
  const { alert, handleButton, dismiss } = useAlert();

  // The navigation path drives which screen is shown
  const currentRoute = path[path.length - 1] ?? { type: 'Home' };

  return (
    <>
      {/* Render the current screen based on Rust navigation state */}
      <Router route={currentRoute} />

      {/* Alert overlay — shown when Rust state has an alert */}
      {alert && (
        <AlertDialog
          title={alert.title}
          message={alert.message}
          buttons={alert.buttons}
          onButton={handleButton}
          onDismiss={dismiss}
        />
      )}
    </>
  );
}

function Router({ route }: { route: Route }) {
  switch (route.type) {
    case 'Home': return <HomeScreen />;
    case 'Detail': return <DetailScreen id={route.data.id} />;
    case 'Settings': return <SettingsScreen />;
    case 'Profile': return <ProfileScreen userId={route.data.user_id} />;
  }
}
```

### `HomeScreen.tsx` — dispatching navigation actions

```tsx
import { useNavigation } from './hooks/useNavigation';
import { useRustStore } from './hooks/useRustStore';

function HomeScreen() {
  const { push } = useNavigation();
  const [state, dispatch] = useRustStore();

  return (
    <div>
      <h1>Counter: {state?.counter}</h1>
      <button onClick={() => dispatch({ type: 'IncrementCounter' })}>+</button>
      <button onClick={() => dispatch({ type: 'DecrementCounter' })}>-</button>

      <ul>
        {state?.items.map(item => (
          <li key={item.id} onClick={() => push({ type: 'Detail', data: { id: item.id } })}>
            {item.name}
          </li>
        ))}
      </ul>
    </div>
  );
}
```

### `DetailScreen.tsx` — pop back, trigger alert from Rust

```tsx
import { useNavigation } from './hooks/useNavigation';
import { useRustStore } from './hooks/useRustStore';

function DetailScreen({ id }: { id: string }) {
  const { pop } = useNavigation();
  const [state, dispatch] = useRustStore();

  return (
    <div>
      <button onClick={pop}>← Back</button>
      <h1>Detail: {id}</h1>

      {/* This dispatches to Rust. The reducer decides whether to show
          an alert — React doesn't create the alert, it just renders
          whatever alert state Rust gives back. */}
      <button onClick={() => dispatch({ type: 'DeleteItem', payload: { id } })}>
        Delete
      </button>
    </div>
  );
}
```

---

## Where AlertState/TextState Maps In

Inside the Rust reducer, you use the rich types from swift-navigation internally:

```rust
fn reduce(mut state: AppState, action: AppAction) -> AppState {
    match action {
        AppAction::DeleteItem { id } => {
            // Build the alert using swift-navigation's AlertState
            let alert = AlertState::new(
                TextState::new("Delete item?"),
                vec![
                    ButtonState::send(
                        Some(ButtonRole::Destructive),
                        Some(format!("delete:{}", id)),
                        TextState::new("Delete"),
                    ),
                    ButtonState::send(
                        Some(ButtonRole::Cancel),
                        None,
                        TextState::new("Cancel"),
                    ),
                ],
                Some(TextState::new("This cannot be undone.")),
            );

            // Convert to serializable form for the FFI boundary
            state.alert = Some(alert.to_serializable());
            state
        }

        AppAction::AlertButtonTapped(action_id) => {
            state.alert = None;
            if action_id.starts_with("delete:") {
                let id = &action_id[7..];
                state.items.retain(|item| item.id != id);
            }
            state
        }

        AppAction::DismissAlert => {
            state.alert = None;
            state
        }

        AppAction::Push(route) => {
            state.navigation_path.push(route);
            state
        }

        AppAction::Pop => {
            state.navigation_path.pop();
            state
        }

        // ...
        _ => state,
    }
}
```

The `to_serializable()` method is a thin converter:

```rust
impl<Action: ToString> AlertState<Action> {
    fn to_serializable(&self) -> SerializableAlert {
        SerializableAlert {
            title: self.title.to_string(),  // TextState → String
            message: self.message.as_ref().map(|t| t.to_string()),
            buttons: self.buttons.iter().map(|b| {
                SerializableButton {
                    label: b.label.to_string(),
                    role: b.role.map(|r| match r {
                        ButtonRole::Cancel => "cancel".to_string(),
                        ButtonRole::Destructive => "destructive".to_string(),
                    }),
                    action_id: b.action.action()
                        .map(|a| a.to_string())
                        .unwrap_or_default(),
                }
            }).collect(),
        }
    }
}
```

---

## Summary

| Concern | Where it lives | Crosses FFI? |
|---------|---------------|--------------|
| AlertState, TextState (rich types) | Rust reducer | No |
| UIBinding, UIBindable | Rust internals | No |
| UITransaction | Rust internals | No |
| ObserveToken | Rust subscriber system | No |
| NavigationPath | Rust state (serialized as `Vec<Route>`) | Yes, as JSON |
| Alert/Dialog state | Rust state (flattened to `SerializableAlert`) | Yes, as JSON |
| Actions | React → Rust | Yes, as JSON |
| State snapshot | Rust → React | Yes, as JSON |

**The FFI boundary is pure data: JSON state out, JSON actions in.**
All the swift-navigation types are used *inside* the Rust core to build and manipulate that state. React never sees them.
