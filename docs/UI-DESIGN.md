# UI-DESIGN.md

## Goals

- Simple: share files in few clicks.
- Clear: always show the address to open.
- Light: low memory and fast start.

## App UI (egui)

### Elements

1. Status: server status, address, port field, Start/Stop button.
2. Entry list: name, type or size, remove button per entry.
3. Actions: Add files, Add folder, Clear, Copy address, Open in browser.
4. Message bar: last error or info.

### Behavior

| Situation | Behavior |
|---|---|
| Server stopped | Port field enabled. Button shows **Start**. |
| Server running | Port field disabled. Button shows **Stop**. |
| No entries | List shows "No files or folders added". |
| Error | The error key is translated and shown in red in the message bar. |
| Add files | Native file dialog. Multiple selection. |
| Add folder | Native folder dialog. One folder per selection. |
| Folder entry | Shows name and remove button. No size. |
| Command running | Command buttons and the port field are disabled until the command finishes. |
| Drag and drop | Dropped files and folders are added to the list. |
| Copy | Copies the address to the clipboard. |
| Open in browser | Opens `http://<address>` in the default browser. Enabled only while the server runs. |

### Status colors

| Status | Color |
|---|---|
| Stopped | Gray |
| Starting | Yellow |
| Running | Green |
| Error | Red |

### Theme

Follows the system light or dark theme.

- Rounded corners: 12 px on cards and 8 px on widgets.
- Sections use cards: server status and control, entry rows, actions, password settings.
- Accent color: blue. Start is green, Stop is red.
- Floating scroll bars and 7 px spacing between widgets.
- Default window size: 480 × 540. Minimum: 400 × 420.
- Colors and sizes live in `crates/local-share-gui/src/theme.rs` as constants.

### Rules

This document owns UI behavior. Architecture boundaries live in [ARCHITECTURE.md#command-pattern](ARCHITECTURE.md#command-pattern) and [ARCHITECTURE.md#gui-crate](ARCHITECTURE.md#gui-crate).

## Web page

Served at `/`. Static HTML, CSS and JavaScript embedded in the binary. The browser renders pages from the JSON endpoints. Text still comes from translation keys.

- Responsive (phone and desktop).
- Root page lists shared entries.
- Each row shows a type icon: folder, archive, video, image, audio, document or generic file.
- Sort control: name (A-Z), size (largest first) or type. Folders stay first. The browser remembers the choice.
- File row: name, size, download link. Text, image and video files also have a Preview link that opens in a new tab.
- Folder row: name, link to browse its contents.
- Folder page: breadcrumb, parent link, subfolders and files.
- Empty root shows "No files or folders available".
- Empty folder shows "This folder is empty".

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
| Entry missing or not shared | `error.entry_not_found` | "This file or folder is not shared, or it no longer exists." |
| Access denied | `error.access_denied` | "You do not have permission to access this file or folder." |
