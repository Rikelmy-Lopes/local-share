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

Read the matching doc before changing code. Each one is the single source of truth for its topic.

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): crates, dependencies, architecture rules, code style, i18n and tests. Read before changing code.
- [docs/UI-DESIGN.md](docs/UI-DESIGN.md): UI behavior and rules. Read before changing the UI.
- [docs/SECURITY.md](docs/SECURITY.md): security rules. Read before changing the server or file access.

## Adding a feature

1. Add or change entities in `local-share-core`.
2. Create the Command and its handler in `local-share-core`.
3. Register the handler in the `CommandBus` (composition root in `local-share-gui`). Treat a registration error as a startup failure.
4. If it needs I/O, add a port in `local-share-core` and implement it in `local-share-web` or `local-share-gui`.
5. Send the Command from the UI.
6. Write unit tests for the handler in `local-share-core` using fake ports.

## Do not

- Do not finish a task without unit tests. Rules: [docs/ARCHITECTURE.md#tests](docs/ARCHITECTURE.md#tests).
- Do not change the crate structure without updating [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
