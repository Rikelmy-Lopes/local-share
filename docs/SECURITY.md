# SECURITY.md

## Scope

Local Share is made for trusted local networks. Anyone on the same network who knows the address can download the shared files.

## Rules

- The server listens only on the device local IP, not on the internet.
- Only files added by the user can be downloaded.
- A path from a request is only a lookup key in the shared list. The server never builds or opens a filesystem path from the request.
- Files are read only. The server does not write to disk.
- The server runs only while the user keeps it started.
- The language code is never used to build a file path. Translations are embedded in the program at compile time.

## Recommendations

- Use on private networks only.
- Stop the server when done.
- Do not share sensitive files on public Wi-Fi.

## Report a vulnerability

Open a private security advisory in the repository. Do not publish details in a public issue.
