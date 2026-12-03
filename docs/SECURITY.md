# SECURITY.md

## Scope

Local Share is made for trusted local networks. Anyone on the same network who knows the address can browse and download the shared entries.

## Rules

- The server listens only on the device local IP, not on the internet.
- Only shared entries and descendants of shared folders can be browsed or downloaded.
- A path from a request is normalized and checked against the shared entries before any disk access. The server never opens an unvalidated path.
- For a shared folder, the resolved path must stay inside the folder after symlink resolution.
- `/browse` serves directory listings only. `/files` serves regular files only. Folder download is not allowed.
- Shared content is read only. The server does not write to disk.
- The server runs only while the user keeps it started.
- The language code is never used to build a file path. Translations are embedded in the program at compile time.

## Recommendations

- Do not share sensitive files on public Wi-Fi.

## Report a vulnerability

Open a private security advisory in the repository. Do not publish details in a public issue.
