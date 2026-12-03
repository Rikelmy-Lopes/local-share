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
| Error | The error key is translated and shown in red in the message bar. |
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

This document owns UI behavior. Architecture boundaries live in [ARCHITECTURE.md#command-pattern](ARCHITECTURE.md#command-pattern) and [ARCHITECTURE.md#gui-crate](ARCHITECTURE.md#gui-crate).

## Web page

Served at `/`. Plain HTML and CSS embedded in the binary. No JavaScript required.

- Responsive (phone and desktop).
- One row per file: name, size, download link.
- Empty list shows "No files available".

## Localization

- All texts in the app and on the web page come from translation keys. Rules: [ARCHITECTURE.md#localization-i18n](ARCHITECTURE.md#localization-i18n).
- The texts shown in this document are the English values.
- Layouts must not depend on text length.

## Error messages

| Error | Key | English text |
|---|---|---|
| Port in use | `error.port_in_use` | "Port already in use. Choose another port." |
| Invalid port | `error.invalid_port` | "Enter a port between 1024 and 65535." |
| Change port while running | `error.server_running_change_port` | "Stop the server before changing the port." |
| No network | `error.no_network` | "No local network found." |
| File missing | `error.file_not_found` | "File not found. It may have been moved or deleted." |
