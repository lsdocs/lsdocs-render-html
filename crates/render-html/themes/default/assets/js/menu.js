// The menu of narrow screens: checkboxes and CSS slide it and its tiers
// (theme.css, the layer lsd-menu). This adds what they cannot do: it
// closes on a link to a part of the page, on Escape and when the browser
// shows the page again, and opens the contents where the reader is.
/** Whether following `link` stays on `page` (both absolute URLs). */
export function closesMenu(link, page) {
    const [path, hash] = split(link);
    return hash && path === split(page)[0];
}
/** `url` without its hash, and whether it has one. */
function split(url) {
    const at = url.indexOf("#");
    return at < 0 ? [url, false] : [url.slice(0, at), true];
}
/** Adds the menu's behavior to the page, if it has a menu. */
export function define() {
    const drawer = document.querySelector("#lsd-drawer");
    const menu = document.querySelector(".lsd-drawer");
    if (!drawer || !menu)
        return;
    menu.addEventListener("click", (event) => {
        if (event.button || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey)
            return;
        const link = event.target instanceof Element ? event.target.closest("a") : null;
        if (link && closesMenu(link.href, location.href))
            drawer.checked = false;
    });
    addEventListener("keydown", (event) => {
        if (event.key !== "Escape" || !drawer.checked || document.querySelector("dialog[open]"))
            return;
        drawer.checked = false;
        drawer.focus();
    });
    // Back to this page, which the browser kept as it was left.
    addEventListener("pageshow", (event) => {
        if (event.persisted)
            drawer.checked = false;
    });
    // Of the contents, show the list with the entry being read: <lsd-toc>
    // marks that entry, and the lists of the entries above it and its own.
    drawer.addEventListener("change", () => {
        if (!drawer.checked)
            return;
        for (const tier of menu.querySelectorAll(".lsd-toc-items")) {
            const entry = tier.parentElement;
            const toggle = entry?.querySelector(":scope > .lsd-tier-toggle");
            const read = entry?.querySelector(":scope > .lsd-active");
            if (toggle)
                toggle.checked = tier.hasAttribute("data-open") && !read;
        }
    });
}
