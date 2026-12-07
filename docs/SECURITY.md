# SECURITY.md

## Scope

Local Share is made for local networks. By default anyone on the same network who knows the address can browse and download the shared entries. The user can set an access password; when it is set, every visitor must sign in first.

## Authentication

- The password is optional. When no password is set, the website behaves as an open local share.
- A set password is stored only as an Argon2 hash in the settings file. The plain password is never stored or logged.
- When a password is set, the server redirects unauthenticated browser requests to `/login` and answers unauthenticated API requests with `401 Unauthorized`.
- A successful login issues an `HttpOnly`, `SameSite=Lax` session cookie. Session tokens are signed with a random per-install secret and carry an expiry.
- Changing or removing the password rotates the session secret. Every existing session token becomes invalid, so all active sessions are forced to sign in again.
- The login endpoint and the session cookie are served only over the local network, consistent with the server scope.

## Rules

- The server listens only on the device local IP, not on the internet.
- Only shared entries and descendants of shared folders can be browsed or downloaded.
- A path from a request is normalized and checked against the shared entries before it is opened. The lexical check needs no disk access. If it finds no entry, the server compares canonical paths and accepts the request only when the canonical path is inside a shared entry.
- For a shared folder, the resolved path must stay inside the folder after symlink resolution.
- `/browse` shows directory listings only. `/files` serves regular files only. Folder download is not allowed. `/files` accepts HTTP byte-range requests (`Accept-Ranges: bytes`, `206 Partial Content`, `416 Range Not Satisfiable`) so download managers and browsers can resume interrupted transfers. It stays read-only.
- `/preview` serves regular files only. It allows text, image and video types only. It sends `nosniff` and a sandboxing Content Security Policy (`sandbox allow-same-origin`, which blocks scripts; same-origin is kept so the browser can stream video), so an SVG or a renamed file cannot run scripts.
- The page script renders names and paths as text nodes. It never injects request data as HTML. The page loads only embedded CSS and JavaScript, with no external resources.
- Shared content is read only. The server does not write to disk.
- The server runs only while the user keeps it started.
- The language code is never used to build a file path. Translations are embedded in the program at compile time.

## Recommendations

- Do not share sensitive files on public Wi-Fi.

## Report a vulnerability

Open a private security advisory in the repository. Do not publish details in a public issue.
