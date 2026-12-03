# AGENTS.md

Rules for AI agents working on this project.

## Project

Local Share: Rust desktop app (eframe/egui) that runs a local HTTP server to share files on the local network.

## Commands

```bash
cargo build
cargo run -p local-share-gui
cargo test
cargo fmt --all
cargo clippy --all-targets -- -D warnings
```

Before finishing any task, `fmt`, `clippy` and `test` must pass.

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): read before changing code.
- [docs/UI-DESIGN.md](docs/UI-DESIGN.md): read before changing the UI.
- [docs/SECURITY.md](docs/SECURITY.md): read before changing the server or file access.

## Tests (mandatory)

- Every new feature must have unit tests.
- Every bug fix must have a unit test that fails before the fix and passes after it.
- Only unit tests are allowed. Integration tests are not allowed.
- No test may depend on the UI. Do not import `egui` or `eframe` in tests.
- No test may use the real network, the real disk or a real server. Use fake ports.
- Test the business rules and the command handlers in `local-share-core` with fake ports.
- `local-share-web` and `local-share-gui` keep their logic small. Any logic that can be tested without the UI, the network or the disk goes to `local-share-core`.
- A task without tests is not finished.

## Localization (i18n)

- All user-visible text uses translation keys (`TextKey`). No hard-coded text in the UI, the website or errors.
- Translations are `.json` files in `locales/` (example: `locales/en.json`).
- Fallback language: `en`. Supported language for now: `en` only.
- Every new key must be added to `locales/en.json`.
- Domain errors carry keys, not text.
- Changes to i18n logic need unit tests in `local-share-core`.
- Details: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Project structure

- The program lives in `crates/` and has 3 crates:
  - `local-share-core`: business rules (entities, commands, handlers, ports).
  - `local-share-web`: website and HTTP server.
  - `local-share-gui`: UI and composition root.
- The root `Cargo.toml` is a workspace.
- Do not add program code outside `crates/`.

## Architecture rules

- Dependencies: `local-share-gui` → `local-share-web` → `local-share-core`. `local-share-gui` also uses `local-share-core`.
- `local-share-core` depends on no other crate of the workspace.
- `local-share-core` must not use `egui`, `eframe`, `axum`, `tokio` or any I/O.
- `local-share-core` defines traits (ports). `local-share-web` and `local-share-gui` implement them.
- `local-share-gui` never calls `local-share-web` internals. It only sends Commands.
- Every user action is a Command with its own handler.
- No business logic inside the UI or the website code.
- No `unwrap()` or `expect()` in non-test code. Use typed errors.

## Adding a feature

1. Add or change entities in `local-share-core`.
2. Create the Command and its handler in `local-share-core`.
3. Register the handler in the `CommandBus` (composition root in `local-share-gui`).
4. If it needs I/O, add a port in `local-share-core` and implement it in `local-share-web` or `local-share-gui`.
5. Send the Command from the UI.
6. Write unit tests for the handler in `local-share-core` using fake ports.

## Code style

- Follow SOLID and Clean Code.
- Small functions with one purpose.
- Clear names. No abbreviations.
- Prefer traits and composition over concrete types.
- Comments explain why, not what.
- Public items have doc comments.

## Do not

- Do not add dependencies without a reason.
- Do not use global mutable state.
- Do not write user-visible text directly in code.
- Do not block the UI thread.
- Do not expose paths outside the shared files list.
- Do not add dependencies to `local-share-core` that need I/O or a UI.
- Do not change the crate structure without updating docs/ARCHITECTURE.md.
