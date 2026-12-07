"use strict";

const SORT_KEY = "local-share.sort";
const SORT_MODES = ["name", "size", "type"];
const TYPE_RANK = { folder: 0, image: 1, video: 2, audio: 3, document: 4, archive: 5, file: 6 };

const state = { texts: {}, locale: "en", sort: loadSort(), view: null, data: null };
const heading = document.getElementById("heading");
const content = document.getElementById("content");
const controls = document.getElementById("controls");

class HttpError extends Error {
    constructor(status, message) {
        super(message);
        this.status = status;
    }
}

function text(key) {
    return state.texts[key] || key;
}

function element(tag, className, value) {
    const node = document.createElement(tag);
    if (className) {
        node.className = className;
    }
    if (value !== undefined) {
        node.textContent = value;
    }
    return node;
}

function encodePath(path) {
    const input = new TextEncoder().encode(path.replaceAll("\\", "/"));
    let output = "";
    for (const byte of input) {
        const character = String.fromCharCode(byte);
        const allowed = /[A-Za-z0-9\-._~:]/.test(character);
        output += allowed
            ? character
            : "%" + byte.toString(16).toUpperCase().padStart(2, "0");
    }
    return output;
}

function formatSize(bytes) {
    const units = ["B", "KB", "MB", "GB", "TB"];
    if (bytes < 1024) {
        return bytes + " " + units[0];
    }
    let value = bytes;
    let unit = 0;
    while (value >= 1024 && unit < units.length - 1) {
        value /= 1024;
        unit += 1;
    }
    return value.toFixed(1) + " " + units[unit];
}

async function getJson(url) {
    const response = await fetch(url, { headers: { Accept: "application/json" } });
    if (response.status === 401) {
        const redirect = encodeURIComponent(location.pathname + location.search);
        location.href = "/login?redirect=" + redirect;
        return new Promise(() => {});
    }
    let body;
    try {
        body = await response.json();
    } catch (_error) {
        body = {};
    }
    if (!response.ok) {
        throw new HttpError(response.status, body.message);
    }
    return body;
}

const ARCHIVE_EXTENSIONS = new Set([
    "7z", "bz2", "gz", "iso", "rar", "tar", "tgz", "xz", "zip", "zst",
]);
const VIDEO_EXTENSIONS = new Set([
    "3gp", "avi", "flv", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "ogv", "webm", "wmv",
]);
const IMAGE_EXTENSIONS = new Set([
    "avif", "bmp", "gif", "heic", "ico", "jpeg", "jpg", "png", "svg", "tif", "tiff", "webp",
]);
const AUDIO_EXTENSIONS = new Set([
    "aac", "flac", "m4a", "mp3", "ogg", "opus", "wav", "wma",
]);
const DOCUMENT_EXTENSIONS = new Set([
    "csv", "doc", "docx", "epub", "md", "odt", "pdf", "ppt", "pptx", "rtf", "txt", "xls", "xlsx",
]);
const TEXT_PREVIEW_EXTENSIONS = new Set([
    "txt", "md", "csv", "log", "json", "xml", "yaml", "yml", "toml", "ini", "cfg", "conf",
    "html", "htm", "css", "js", "ts", "rs", "py", "c", "h", "cpp", "java", "sh", "bat",
]);

function isPreviewable(name) {
    const dot = name.lastIndexOf(".");
    if (dot <= 0) {
        return false;
    }
    const extension = name.slice(dot + 1).toLowerCase();
    return (
        IMAGE_EXTENSIONS.has(extension) ||
        VIDEO_EXTENSIONS.has(extension) ||
        TEXT_PREVIEW_EXTENSIONS.has(extension)
    );
}

function iconKind(name, kind) {
    if (kind === "folder") {
        return "folder";
    }
    const dot = name.lastIndexOf(".");
    const extension = dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
    if (ARCHIVE_EXTENSIONS.has(extension)) {
        return "archive";
    }
    if (VIDEO_EXTENSIONS.has(extension)) {
        return "video";
    }
    if (IMAGE_EXTENSIONS.has(extension)) {
        return "image";
    }
    if (AUDIO_EXTENSIONS.has(extension)) {
        return "audio";
    }
    if (DOCUMENT_EXTENSIONS.has(extension)) {
        return "document";
    }
    return "file";
}

function icon(kind) {
    const namespace = "http://www.w3.org/2000/svg";
    const node = document.createElementNS(namespace, "svg");
    node.setAttribute("class", "icon");
    node.setAttribute("aria-hidden", "true");
    const use = document.createElementNS(namespace, "use");
    use.setAttribute("href", "#icon-" + kind);
    node.append(use);
    return node;
}

function loadSort() {
    try {
        const value = localStorage.getItem(SORT_KEY);
        return SORT_MODES.includes(value) ? value : "name";
    } catch (_error) {
        return "name";
    }
}

function saveSort(value) {
    try {
        localStorage.setItem(SORT_KEY, value);
    } catch (_error) {
        // Storage may be disabled. Sorting still works for this page.
    }
}

function typeRank(item) {
    return TYPE_RANK[iconKind(item.name, item.kind)] ?? TYPE_RANK.file;
}

function sortItems(items) {
    const sorted = items.slice();
    sorted.sort((left, right) => {
        const leftFolder = left.kind === "folder";
        const rightFolder = right.kind === "folder";
        if (leftFolder !== rightFolder) {
            return leftFolder ? -1 : 1;
        }
        if (state.sort === "size") {
            const bySize = (right.size || 0) - (left.size || 0);
            if (bySize !== 0) {
                return bySize;
            }
        } else if (state.sort === "type") {
            const byType = typeRank(left) - typeRank(right);
            if (byType !== 0) {
                return byType;
            }
        }
        return left.name.localeCompare(right.name, state.locale, {
            sensitivity: "base",
            numeric: true,
        });
    });
    return sorted;
}

function renderControls() {
    const label = element("label", "", text("web.sort.label"));
    label.htmlFor = "sort-by";
    const select = element("select");
    select.id = "sort-by";
    for (const mode of SORT_MODES) {
        const option = element("option", "", text("web.sort." + mode));
        option.value = mode;
        option.selected = mode === state.sort;
        select.append(option);
    }
    select.addEventListener("change", () => {
        state.sort = select.value;
        saveSort(state.sort);
        refreshView();
    });
    controls.replaceChildren(label, select);
}

function refreshView() {
    content.replaceChildren();
    if (state.view === "root") {
        renderRoot(state.data);
    } else if (state.view === "folder") {
        renderFolder(state.data);
    }
}

function fileLink(path, label) {
    const link = element("a", "name", label);
    link.href = "/files/" + encodePath(path);
    return link;
}

function folderLink(path, label) {
    const link = element("a", "name", label);
    link.href = "/browse/" + encodePath(path);
    return link;
}

function itemRow(item) {
    const row = element("li", "entry");
    row.append(icon(iconKind(item.name, item.kind)));
    if (item.kind === "folder") {
        row.append(folderLink(item.path, item.name));
        return row;
    }

    row.append(fileLink(item.path, item.name));
    row.append(element("span", "meta", formatSize(item.size || 0)));
    if (isPreviewable(item.name)) {
        const preview = element("a", "action", text("web.preview"));
        preview.href = "/preview/" + encodePath(item.path);
        preview.target = "_blank";
        preview.rel = "noopener";
        row.append(preview);
    }
    const action = element("a", "action", text("web.download"));
    action.href = "/files/" + encodePath(item.path);
    row.append(action);
    return row;
}

function itemList(items) {
    const list = element("ul", "entries");
    for (const item of items) {
        list.append(itemRow(item));
    }
    return list;
}

function breadcrumb(crumbs) {
    const nav = element("nav", "breadcrumb");
    nav.setAttribute("aria-label", text("web.heading"));
    crumbs.forEach((crumb, index) => {
        if (index > 0) {
            nav.append(element("span", "", "/"));
        }
        nav.append(folderLink(crumb.path, crumb.name));
    });
    return nav;
}

function renderRoot(entries) {
    state.view = "root";
    state.data = entries;
    controls.hidden = false;
    heading.textContent = text("web.heading");
    if (entries.length === 0) {
        content.append(element("p", "empty", text("web.empty")));
        return;
    }
    content.append(itemList(sortItems(entries)));
}

function renderFolder(data) {
    state.view = "folder";
    state.data = data;
    controls.hidden = false;
    heading.textContent = data.entry.name;
    content.append(breadcrumb(data.breadcrumb));

    if (data.parent) {
        const parent = element("a", "parent", "← " + text("web.parent_folder"));
        parent.href = "/browse/" + encodePath(data.parent);
        content.append(parent);
    }

    if (data.items.length === 0) {
        content.append(element("p", "empty", text("web.folder_empty")));
        return;
    }
    content.append(itemList(sortItems(data.items)));
}

function renderError(message) {
    controls.hidden = true;
    heading.textContent = text("web.not_found");
    content.replaceChildren(
        element("p", "empty", message || text("error.internal")),
    );
}

async function render() {
    const path = location.pathname;
    if (path === "/" || path === "") {
        renderRoot(await getJson("/api/entries"));
        return;
    }
    if (path.startsWith("/browse/")) {
        renderFolder(await getJson("/api/browse/" + path.slice("/browse/".length)));
        return;
    }
    renderError(text("web.not_found"));
}

async function main() {
    try {
        const info = await getJson("/api/texts");
        state.texts = info.texts || {};
        state.locale = info.locale || "en";
        document.documentElement.lang = state.locale;
        document.title = text("app.title");
        renderControls();
        await render();
    } catch (error) {
        renderError(error.message);
    }
}

main();
