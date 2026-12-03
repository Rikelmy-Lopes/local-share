# ARCHITECTURE.md

## Style

- SOLID
- Clean Architecture
- Command pattern for all UI actions

## Crates

The program has 3 crates inside `crates/`.

| Crate | Responsibility | Depends on |
|---|---|---|
| `local-share-core` | Business rules: entities, commands, handlers, command bus, ports (traits), app state | Nothing in the workspace |
| `local-share-web` | Website and HTTP server. Implements the server and network ports | `local-share-core` |
| `local-share-gui` | eframe/egui UI and composition root | `local-share-core`, `local-share-web` |

```
local-share-gui ─┬─► local-share-web ─► local-share-core
                 └──────────────────────► local-share-core
```

Rules:

- Dependencies point inward only. `local-share-core` never depends on the other crates.
- `local-share-core` has no UI, no HTTP and no I/O dependencies (no `egui`, `eframe`, `axum`, `tokio`).
- `local-share-web` and `local-share-gui` never depend on each other's internals. The GUI only uses the public API of the web crate.
- The GUI crate is the composition root. It creates the implementations and connects everything.

## Folder structure

```
local-share/
├── Cargo.toml        (workspace)
├── AGENTS.md
├── README.md
├── docs/
└── crates/
    ├── local-share-core/
    ├── local-share-web/
    └── local-share-gui/
```

## Core crate

### Domain

- `SharedFile`: id, name, path, size.
- `ServerStatus`: `Stopped`, `Starting`, `Running { address }`, `Error(message)`.
- `ServerConfig`: port.
- `ShareError`: typed errors (file not found, port in use, no network, I/O).

### Command pattern

```rust
pub trait Command {}

pub trait CommandHandler<C: Command> {
    fn handle(&self, command: C) -> Result<(), ShareError>;
}
```

- A Command is a plain data struct.
- Each handler has one responsibility.
- `CommandBus` routes a Command to its handler.
- The UI only knows `CommandBus` and the commands.

### Commands

| Command | Action |
|---|---|
| `StartServer` | Gets the local IP and starts the server |
| `StopServer` | Stops the server |
| `AddFiles` | Adds files to the share list |
| `RemoveFile` | Removes one file from the list |
| `ClearFiles` | Removes all files from the list |
| `ChangePort` | Changes the port (server must be stopped) |

### Ports

| Port | Purpose | Implemented in |
|---|---|---|
| `ServerPort` | Start and stop the HTTP server | `local-share-web` |
| `NetworkInfoPort` | Get the local IP address | `local-share-web` |
| `FileRepository` | Store and read shared files | `local-share-gui` (in-memory) |

### AppState

Shared state (`Arc<RwLock<...>>`) with the file list, server status, address and last error. Handlers write to it. The UI reads from it.

## Web crate

- HTTP server with `axum` on a `tokio` runtime (own thread).
- Website: HTML and CSS embedded in the binary.
- Local IP detection with `local-ip-address`.
- Reads shared files only through the `FileRepository` port.

### HTTP routes

| Method | Route | Response |
|---|---|---|
| GET | `/` | HTML page with the file list |
| GET | `/api/files` | JSON file list |
| GET | `/files/{id}` | File download (streamed) |

Files are found by `id`, never by a path from the request.

## GUI crate

- `eframe::App` implementation.
- Each frame: read `AppState`, draw widgets, send Commands for user actions.
- Native file dialog with `rfd`.
- No business logic.

## Data flow

```
User action ─► GUI ─► CommandBus ─► Handler ─► Port ─► Web crate
                                       │
                                       ▼
                                   AppState ─► GUI (next frame)
```

## Tests

| Crate | Test type | Rules |
|---|---|---|
| `local-share-core` | Unit | Pure logic. Handlers with fake ports. No I/O |
| `local-share-web` | Integration | Random free port, temporary files |
| `local-share-gui` | None | Keep it thin. Logic goes to `local-share-core` |

- Every new feature and bug fix has unit tests.
- Tests never depend on the UI.
- Business rules must be testable using only `local-share-core`.

## SOLID

| Principle | Use |
|---|---|
| Single Responsibility | One crate per concern. One handler per command |
| Open/Closed | New feature = new command and handler |
| Liskov | Any port implementation can be swapped (fakes in tests) |
| Interface Segregation | Small ports with one purpose |
| Dependency Inversion | `local-share-core` depends on traits, not on axum or egui |

## Main dependencies

| Crate | Dependency | Use |
|---|---|---|
| `local-share-core` | `thiserror` | Typed errors |
| `local-share-web` | `axum`, `tokio`, `tower-http` | HTTP server and file streaming |
| `local-share-web` | `local-ip-address` | Find device IP |
| `local-share-gui` | `eframe` / `egui` | UI |
| `local-share-gui` | `rfd` | File dialog |
| all | `tracing` | Logs |
