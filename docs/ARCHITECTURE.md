# ARCHITECTURE.md

## Style

- SOLID and Clean Architecture: business rules at the center, UI and I/O at the boundary.
- Command pattern for all UI actions.
- Clear names. No abbreviations.
- Rust naming: `snake_case` for functions, variables and modules; `UpperCamelCase` for types and traits; `SCREAMING_SNAKE_CASE` for constants.
- `cargo fmt` formatting.
- Prefer traits and composition over concrete types.
- Comments explain why, not what.
- Public items have doc comments.
- No `unwrap()` or `expect()` in non-test code. Use typed errors.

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
- `local-share-web` and `local-share-gui` never depend on each other's internals. The GUI crate only uses the public API of the web crate.
- The GUI crate is the composition root. Its composition-root code creates the implementations and connects everything. The UI layer is separate: it only knows the command queue, the commands and `AppState`, never `local-share-web`.
- No global mutable state. Shared state lives in `AppState`.
- Program code lives only inside `crates/`.

## Folder structure

```
local-share/
├── Cargo.toml        (workspace)
├── AGENTS.md
├── README.md
├── docs/
├── locales/
│   └── en.json
└── crates/
    ├── local-share-core/
    ├── local-share-web/
    └── local-share-gui/
```

## Core crate

### Domain

- `SharedEntry`: name, absolute path, kind, size. The path is the identity. Size applies to files only.
- `SharedEntryKind`: `File` or `Folder`.
- `ServerStatus`: `Stopped`, `Starting`, `Running { address }`, `Error(ShareError)`.
- `ServerConfig`: port.
- `Settings`: persisted user settings. Currently only the server port.
- `VisitorRegistry`: unique website visitors seen in the last 30 seconds, keyed by a random browser visitor id. In memory only.
- `ShareError`: typed errors (entry not found, access denied, port in use, invalid port, server running, no network, I/O, internal command errors).
- `Locale`: language code (`en`).
- `TextKey`: all translation keys used by the program.

### Command pattern

```rust
pub trait Command: Send + 'static {}

pub trait CommandHandler<C: Command>: Send + Sync {
    fn handle(&self, command: C) -> Result<(), ShareError>;
}
```

The `CommandBus` dispatches by command type. It stores one type-erased handler per command type and looks it up with `TypeId`. The UI sends a command by value; the queue passes it to the bus and the bus routes it to the registered handler.

```rust
type HandlerFn = Box<dyn Fn(Box<dyn Any + Send>) -> Result<(), ShareError> + Send + Sync>;

pub struct CommandBus {
    handlers: HashMap<TypeId, HandlerFn>,
}

impl CommandBus {
    pub fn new() -> Self;

    /// Register the handler for command type `C`.
    /// Fails if a handler for `C` is already registered.
    pub fn register<C: Command, H: CommandHandler<C> + 'static>(
        &mut self,
        handler: H,
    ) -> Result<(), ShareError>;

    /// Send a command to its handler.
    /// Fails with `UnhandledCommand` if no handler is registered for `C`.
    pub fn send<C: Command>(&self, command: C) -> Result<(), ShareError>;
}
```

- A Command is a plain data struct.
- Each command type has exactly one handler.
- `register` stores a closure that downcasts the boxed command to `C`, then calls `handle`. A duplicate registration returns `CommandAlreadyRegistered`; the composition root treats that as a startup error.
- `send` returns `UnhandledCommand` when the command type was never registered. Both `CommandAlreadyRegistered` and `UnhandledCommand` are internal errors: log them, do not show them to the user.
- The bus is `Send + Sync` and lives on the command worker thread. It holds `Box<dyn Fn + Send + Sync>` handlers.
- The GUI enqueues commands in a queue. The worker runs them one at a time, so handlers never run on the UI thread.
- Only the composition root wires the web crate and calls `register`.

### Commands

| Command | Action |
|---|---|
| `StartServer` | Gets the local IP and starts the server |
| `StopServer` | Stops the server |
| `AddEntries` | Adds files and folders to the share list |
| `RemoveEntry` | Removes one file or folder from the list |
| `ClearEntries` | Removes all entries from the list |
| `ChangePort` | Validates and stores the new port. Rejected while the server is running |

### Error handling

- Handle every `Result`. Do not discard a failure without a log entry.
- Return `ShareError` at command and port boundaries. Map I/O, HTTP and framework errors into typed variants.
- Log the diagnostic detail. Show the user a translated key with an actionable message.
- Do not expose internal command errors to the user.
- Treat a missing entry, an access denied path, a busy port, an invalid port, a running server and no network as separate errors.
- Validate external input at the boundary: user input, settings files and HTTP requests.
- Never report partial data as success.

### Server port

- Valid range: `1024` to `65535`, inclusive. Ports below `1024` are not allowed.
- Default: `1024`.
- The last accepted port is saved in `Settings` and restored on the next launch.
- Persistence uses the `SettingsRepository` port. `local-share-gui` writes `settings.json` in the OS local app data directory. `local-share-core` never touches the file.
- Windows: `%LOCALAPPDATA%\local-share\settings.json`. Linux: `$XDG_STATE_HOME/local-share/settings.json`, falling back to `~/.local/state/local-share/settings.json`.
- The file is JSON with the persisted `Settings`. It is written atomically: write a temporary file, then rename it over the old one.
- On startup, a missing or unreadable settings file falls back to `1024` and logs a warning. It does not block app start.
- `ChangePort` validates the value first. An out-of-range or unparsable value returns `ShareError::InvalidPort`.
- If the server is running, `ChangePort` returns `ShareError::ServerRunning`. The command check is the authoritative rule.
- Only an accepted port is persisted. A rejected value never replaces the saved port.

### Authentication

- `AuthConfig` (in `local-share-core::domain`) holds the Argon2 password hash and a random session secret. It is part of `Settings`, so it persists with the same atomic JSON write.
- `ChangePassword` changes or removes the password. It does not require the current password from the local user; it stores the new hash directly. Changing or removing the password rotates the session secret.
- Session tokens are signed with the session secret and carry a fingerprint of that secret. Rotating the secret invalidates every existing token, so all sessions must sign in again.
- `local-share-web` enforces auth in `auth_middleware`. Public paths are `/login`, `/api/login`, `/logout`, the assets and `/api/texts`. The rest redirect HTML requests to `/login` and return `401` for API requests when no valid session cookie is present.

### Ports

| Port | Purpose | Implemented in |
|---|---|---|
| `ServerPort` | Start and stop the HTTP server | `local-share-web` |
| `NetworkInfoPort` | Get the local IP address | `local-share-web` |
| `SharedEntryRepository` | Store and read shared entries (files and folders) | `local-share-gui` (in-memory) |
| `SettingsRepository` | Load and save persistent settings (port) | `local-share-gui` (`settings.json` in the OS local app data directory) |
| `AuthPort` | Read and update the authentication config (password hash and session secret) | `local-share-gui` (in-memory, persisted through `SettingsRepository`) |
| `LocalePort` | Get the system language | `local-share-gui` |

Ports follow the application needs. Do not copy a framework API into a port.

`SharedEntryRepository` has one in-memory instance. The composition root creates it and injects the same instance into the `local-share-core` handlers and into the `local-share-web` server. The website therefore reads the live entry list.

### Entry identity

- `SharedEntry` has no generated id. The absolute path is the identity.
- `SharedEntryRepository` normalizes paths and stores one entry per path. Duplicate detection follows the OS path rules. On Windows, path comparison is case-insensitive and verbatim prefixes (`\\?\C:`) compare equal to plain paths (`C:`).
- Adding a path that is already in the list is a no-op. The existing entry stays and the list has no duplicate.
- A folder entry covers its whole subtree. Subfolders are not added as separate entries.
- The entry list is in memory only. It is not saved across restarts; a new launch starts with an empty list.

### AppState

Shared state (`Arc<RwLock<...>>`) with the entry list, server status, port and last error. The server address is stored inside `ServerStatus::Running { address }`. Handlers write to it. The UI reads from it.

`AppState` also owns the visitor registry. The website records each request through `record_visitor`; `snapshot` reports the count of visitors active in the last 30 seconds as `connected_users`. Starting and stopping the server clears the registry.

## Localization (i18n)

- Translations are `.json` files in `locales/` at the workspace root. One file per language, named by language code (`en.json`).
- Supported languages: `en` (English) only, for now.
- Fallback language: `en`.
- `local-share-core` has `Locale`, `TextKey` and `Translator` (pure logic, no file access).
- `local-share-gui` embeds the JSON files at compile time (`include_str!`) and builds the `Translator`. The same `Translator` is shared with `local-share-web`.
- The language comes from `LocalePort` (system language). If it is not supported, `en` is used.

### File format

Flat JSON. Keys use dots. Placeholders use `{name}`.

```json
{
  "server.status.stopped": "Stopped",
  "server.status.running": "Running",
  "server.address": "Open {address} on another device",
  "entries.empty": "No files or folders added",
  "error.port_in_use": "Port already in use. Choose another port."
}
```

### Lookup order

1. Key in the current language.
2. Key in `en`.
3. The key itself, and a warning in the log.

### Rules

- No user-visible text in code. Use `TextKey` only.
- Every `TextKey` must exist in `locales/en.json`.
- Domain errors carry keys, not text.
- `ServerStatus` and `AppState` never store translated text. They store `ShareError` (which has a `TextKey`). The UI and the website translate the key when they draw it.
- Format numbers, file sizes, dates and plural forms with the active locale.
- To add a language: create `locales/<code>.json` with the same keys as `en.json`, add the code to the supported list in `local-share-core`, and add tests.

## Web crate

- HTTP server with `axum` on a `tokio` runtime (own thread).
- Website: static HTML, CSS and JavaScript in `crates/local-share-web/static/`, embedded in the binary. The browser renders pages from the JSON endpoints.
- Static assets are served with `no-cache`, so a rebuild is always used.
- Local IP detection with `local-ip-address`.
- Reads shared entries only through the `SharedEntryRepository` port.
- Route handlers are plain functions that receive data and return data (status, headers, body). `axum` only connects them to HTTP. This lets unit tests call them without a server.
- A visitor middleware records every browser with a random `local_share_visitor` cookie and passes the id to `AppState`. The GUI shows the resulting count; the count is not served by an HTTP route.

### HTTP routes

| Method | Route | Response |
|---|---|---|
| GET | `/` | App shell |
| GET | `/browse/{*path}` | App shell, rendered for the folder in the URL |
| GET | `/assets/app.css` | Stylesheet |
| GET | `/assets/app.js` | Page script |
| GET | `/api/texts` | JSON translated text catalogue |
| GET | `/api/entries` | JSON shared entry list |
| GET | `/api/browse/{*path}` | JSON folder contents, breadcrumb and parent |
| GET | `/files/{*path}` | File download (streamed) |
| GET | `/preview/{*path}` | Inline preview of a text, image or video file |

`{*path}` captures the full URL-encoded absolute path.

API errors return JSON with the HTTP status and the translated message: a missing path returns `404`, an access denied path returns `403`, other failures return `500`. A failed download or preview returns the translated message as plain text.

A preview response carries the type from the file extension, `X-Content-Type-Options: nosniff` and `Content-Security-Policy: sandbox`. Files outside the text, image and video types are rejected. Single byte ranges (`Range: bytes=`) return `206`, so video can load and seek. An invalid range returns `416`.

Security rules for file access: [SECURITY.md](SECURITY.md).

## GUI crate

- `eframe::App` implementation.
- Each frame: read `AppState`, draw widgets, enqueue Commands for user actions. While the server is active, the window repaints once per second so the connected user count stays current.
- A command worker thread owns the `CommandBus` and runs the handlers. The UI only enqueues commands and reads state.
- Native file dialog with `rfd`.
- Embeds `locales/*.json` and builds the `Translator`.

## Performance

- Keep the UI responsive while the server starts, entries are added and downloads stream.
- Avoid unnecessary allocations and copies.
- Do not read a file more than once to serve one download.
- Cache only data with clear validity and invalidation rules.
- Measure before adding concurrency or optimization.

## Cross-platform

- Build for Windows and Linux.
- Isolate OS-specific behavior behind ports or small helpers.
- Use platform-aware APIs for application data and configuration paths.
- Do not assume Windows drive letters or path separators.
- Do not assume a Linux distribution, shell or package manager.
- Handle differences in path rules, locale detection and network interfaces explicitly.

## Logging and configuration

- Uses `tracing` with a `tracing-subscriber` writer.
- Logs go to the OS local app data directory:
  - Windows: `%LOCALAPPDATA%\local-share\logs\local-share.log`.
  - Linux: `$XDG_STATE_HOME/local-share/logs/local-share.log`, falling back to `~/.local/state/local-share/logs/local-share.log`.
- The log file is appended to. A new file is started when the previous one exceeds 5 MB; keep the last 3 files.
- In debug builds, logs also go to stderr.
- Log at `warn` or `error` for recoverable failures, and `info` for lifecycle events (server start, stop, settings load). Never log file contents.
- Default log level: `debug`. `trace` events are not written.
- Only events from this workspace's crates (`local_share_gui`, `local_share_core`, `local_share_web`) are written. Events from dependencies, such as `eframe` or `wgpu_hal`, are dropped at any level.
- Never write generated files into the installation directory.
- Do not log full shared entry paths unless needed for diagnosis.
- Missing, invalid or outdated settings use safe defaults and log a warning.

## Data flow

```
User action ─► GUI ─► Command queue ─► CommandBus ─► Handler ─► Port ─► Web crate
                                                         │
                                                         ▼
                                                     AppState ─► GUI (next frame)
```

## Concurrency and responsiveness

- Do not perform disk, network or other blocking work on the UI thread. The native file dialog is the only modal exception.
- Command handlers run on the dedicated command worker thread. The UI only enqueues commands and reads `AppState`.
- Command handlers do short orchestration. Move long work to another worker or the server thread.
- Start and stop the server on its own thread. A stop must join the thread before a new start.
- Stream downloads. Do not load a whole file into memory.
- Prefer completion signals over polling loops.
- Report progress for operations with meaningful stages.

## Tests

| Crate | Test type | Rules |
|---|---|---|
| `local-share-core` | Unit | Pure logic. Handlers with fake ports. No I/O |
| `local-share-web` | Unit | Route handlers and JSON builders tested as plain functions with fake ports. No server, no network, no disk |
| `local-share-gui` | Unit | Only code that does not use `egui` or `eframe`. Drawing code has no tests, so it must hold no logic |

- Integration tests are not allowed.
- Every new feature and bug fix must have a unit test. A bug fix test must fail before the fix and pass after it.
- Tests never depend on the UI. Do not import `egui` or `eframe` in tests.
- Tests never use the real network, the real disk or a real server. Use fake ports.
- Every UI change that has logic must move that logic to `local-share-core` and test it there. The GUI crate only draws widgets and sends Commands.
- Business rules must be testable using only `local-share-core`.
- Include empty, malformed, missing and unexpected input cases.
- Keep tests deterministic.
- Put tests next to the code in the conventional Rust test module.
- i18n unit tests (in `local-share-core`): lookup, fallback to `en`, missing key, placeholders, and a check that every `TextKey` exists in `locales/en.json`.

## Single Responsibility

- A responsibility is one reason to change.
- A crate or folder covers one cohesive area.
- A file covers one concept and its closely related helpers.
- A function has one purpose.
- Keep closely related types together when they change together.
- Split a file when it gains a second responsibility. Do not split to reduce the file count.
- Do not add an abstraction without a concrete need.

## SOLID

Single Responsibility is detailed in [Single Responsibility](#single-responsibility). The table covers the other principles.

| Principle | Use |
|---|---|
| Open/Closed | New feature = new command and handler |
| Liskov | Any port implementation can be swapped (fakes in tests) |
| Interface Segregation | Small ports with one purpose |
| Dependency Inversion | `local-share-core` depends on traits, not on axum or egui |

## Main dependencies

| Crate | Dependency | Use |
|---|---|---|
| `local-share-core` | `thiserror` | Typed errors |
| `local-share-core` | `serde_json` | Parse embedded translation JSON strings |
| `local-share-web` | `axum`, `tokio`, `tower-http` | HTTP server and file streaming |
| `local-share-web` | `local-ip-address` | Find device IP |
| `local-share-gui` | `eframe` / `egui` | UI |
| `local-share-gui` | `rfd` | File dialog |
| `local-share-gui` | `sys-locale` | System language |
| all | `tracing` | Logs |

Do not add a dependency without a reason.
