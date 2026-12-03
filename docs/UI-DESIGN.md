# UI-DESIGN.md

## Goals

- Simple: share files in few clicks.
- Clear: always show the address to open.
- Light: low memory and fast start.

## App UI (egui)

### Elements

1. Status: server status, address, port field, Start/Stop button.
2. File list: name, size, remove button per file.
3. Actions: Add files, Clear, Copy address.
4. Message bar: last error or info.

### Behavior

| Situation | Behavior |
|---|---|
| Server stopped | Port field enabled. Button shows **Start**. |
| Server running | Port field disabled. Button shows **Stop**. |
| No files | List shows "No files added". |
| Error | Message shown in red in the message bar. |
| Add files | Native file dialog. Multiple selection. |
| Drag and drop | Dropped files are added to the list. |
| Copy | Copies the address to the clipboard. |

### Status colors

| Status | Color |
|---|---|
| Stopped | Gray |
| Starting | Yellow |
| Running | Green |
| Error | Red |

### Theme

Follows the system light or dark theme.

### Rules

- The UI only sends Commands and reads `AppState`.
- No business logic in the UI code.
- Never block the UI thread.

## Web page

Served at `/`. Plain HTML and CSS embedded in the binary. No JavaScript required.

- Responsive (phone and desktop).
- One row per file: name, size, download link.
- Empty list shows "No files available".

## Error messages

| Error | Message |
|---|---|
| Port in use | "Port already in use. Choose another port." |
| No network | "No local network found." |
| File missing | "File not found. It may have been moved or deleted." |
