"use strict";

const state = { texts: {}, locale: "en" };
const heading = document.getElementById("heading");
const content = document.getElementById("content");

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
    if (item.kind === "folder") {
        row.append(folderLink(item.path, item.name));
        return row;
    }

    row.append(fileLink(item.path, item.name));
    row.append(element("span", "meta", formatSize(item.size || 0)));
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
    heading.textContent = text("web.heading");
    if (entries.length === 0) {
        content.append(element("p", "empty", text("web.empty")));
        return;
    }
    content.append(itemList(entries));
}

function renderFolder(data) {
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
    content.append(itemList(data.items));
}

function renderError(message) {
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
        await render();
    } catch (error) {
        renderError(error.message);
    }
}

main();
