# AGENTS.md

Rules for AI agents working on this project.

## Project

Local Share: Rust desktop app (eframe/egui) that runs a local HTTP server to share files and folders on the local network.

Rules here cover workflow and agent process. Architecture, UI and security rules live in their docs and are not repeated.

## Language and documentation

- Code, comments, documentation and commit messages in English.
- Keep documentation in sync with behavior.
- User-visible text follows the i18n rules.

## Commands

```bash
cargo build
cargo run -p local-share-gui
cargo test
cargo fmt --all
cargo check --all-targets
cargo clippy --all-targets --all-features -- -D warnings
```

Before finishing any task, these must pass:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

Verify both supported platforms when a change affects platform behavior.

## Documentation

Read the matching doc before changing code. Each one is the single source of truth for its topic. Do not duplicate rules or instructions across docs; put each rule in the doc that owns the topic and link from other docs.

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): crates, dependencies, architecture rules, code style, i18n and tests. Read before changing code.
- [docs/UI-DESIGN.md](docs/UI-DESIGN.md): UI behavior and rules. Read before changing the UI.
- [docs/SECURITY.md](docs/SECURITY.md): security rules. Read before changing the server or file access.

## Adding a feature

1. Read the matching doc in [Documentation](#documentation).
2. Identify the layer. Check whether an existing command, port or handler should be extended first.
3. Add or change entities in `local-share-core`.
4. Create the Command and its handler in `local-share-core`.
5. Register the handler in the `CommandBus` (composition root in `local-share-gui`). Treat a registration error as a startup failure.
6. If it needs I/O, add a port in `local-share-core` and implement it in `local-share-web` or `local-share-gui`.
7. Send the Command from the UI.
8. Add or update unit tests for the handler in `local-share-core` using fake ports.
9. Add translation keys for every new user-facing text.
10. Update docs when behavior, architecture or rules change.
11. Ask when a requirement is unclear or the change sets a new convention. Do not guess.

## Do not

- Do not skip the test rules in [docs/ARCHITECTURE.md#tests](docs/ARCHITECTURE.md#tests).
- Do not change the crate structure without updating [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
