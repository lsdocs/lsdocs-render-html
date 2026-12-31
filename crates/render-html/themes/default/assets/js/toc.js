// `<lsd-toc>`: around a table of contents, marks the link to the section
// being read (`aria-current="true"` and the `lsd-active` class). An
// IntersectionObserver tells when a section's top crosses the fold (the
// top of the page below the header: the page's `scroll-padding-top`).
//
// Of the lists with API items in them (`ul.lsd-toc-items`), only those of
// the entry being read and of the entries above it are shown: they have
// `data-open`, and `data-follow` on the element hides the others.
/**
 * The section being read: the last one (in page order) whose top is at or
 * above `fold`; `null` when none is.
 */
export function currentSection(sections, fold) {
    let current = null;
    for (const section of sections) {
        if (section.top === null)
            continue;
        if (section.top > fold)
            break;
        current = section.id;
    }
    return current;
}
/**
 * The entry to mark, of the sections that are shown: the one whose link was
 * `followed`, if it is one of them; at the end of the page the last one, as
 * the last sections may never reach the fold; else the section being read.
 */
export function currentEntry(sections, fold, atEnd, followed) {
    const shown = sections.filter(({ top }) => top !== null);
    if (followed !== null && shown.some(({ id }) => id === followed))
        return followed;
    return atEnd ? (shown.at(-1)?.id ?? null) : currentSection(shown, fold);
}
/** `current` and every entry above it, by each entry's parent. */
export function openBranches(parents, current) {
    const open = new Set();
    for (let id = current; id !== null && !open.has(id); id = parents.get(id) ?? null)
        open.add(id);
    return open;
}
/**
 * Where to scroll a sidebar of `height`, now at `scrollTop`, to show an
 * entry from `top` to `bottom` (all in the list's coordinates): the same
 * place if it is in view.
 */
export function scrollToShow(top, bottom, height, scrollTop) {
    if (top < scrollTop || bottom - top > height)
        return top;
    return bottom > scrollTop + height ? bottom - height : scrollTop;
}
/** The keys that scroll a page. */
const SCROLL_KEYS = new Set([
    "ArrowUp",
    "ArrowDown",
    "PageUp",
    "PageDown",
    "Home",
    "End",
    " ",
]);
/** The id a link's or the page's `hash` names; `null` if it names none. */
export function hashId(hash) {
    const id = hash.slice(1);
    try {
        // A percent sign may be the id's own (C++'s `operator%`), which browsers
        // leave as it is.
        return decodeURIComponent(id.replace(/%(?![0-9a-f]{2})/gi, "%25")) || null;
    }
    catch {
        return id;
    }
}
/** Where the top of `element` is; `null` if it is not shown. */
function topOf(element) {
    return element.getClientRects().length ? element.getBoundingClientRect().top : null;
}
/** What scrolls around `link`: the contents' column, the navigation they
 * are in, or a list of the menu. */
function scroller(link) {
    const outer = link.closest(".lsd-nav") ?? link.closest(".lsd-toc-sidebar");
    for (let at = link.parentElement; at && outer?.contains(at); at = at.parentElement) {
        if (/^(auto|scroll)$/.test(getComputedStyle(at).overflowY))
            return at;
    }
    return null;
}
/** Scrolls what is around `link`, if it scrolls, to show it. */
function show(link) {
    const sidebar = scroller(link);
    if (!sidebar)
        return;
    const entry = link.getBoundingClientRect();
    // With some of what is around it.
    const top = entry.top - sidebar.getBoundingClientRect().top + sidebar.scrollTop - entry.height;
    const to = scrollToShow(top, top + 3 * entry.height, sidebar.clientHeight, sidebar.scrollTop);
    if (to !== sidebar.scrollTop)
        sidebar.scrollTop = to;
}
/** Defines `<lsd-toc>`. */
export function define() {
    if (customElements.get("lsd-toc"))
        return;
    customElements.define("lsd-toc", class extends HTMLElement {
        #abort = null;
        connectedCallback() {
            this.#abort?.abort();
            const abort = new AbortController();
            this.#abort = abort;
            const links = new Map();
            const parents = new Map();
            const lists = [];
            const targets = [];
            for (const link of this.querySelectorAll('a[href^="#"]')) {
                const id = hashId(link.hash);
                if (id === null)
                    continue;
                const entry = link.closest("li");
                const list = entry?.querySelector(":scope > .lsd-toc-items");
                if (list)
                    lists.push({ id, list });
                if (parents.has(id))
                    continue;
                const above = entry?.parentElement?.closest("li")?.querySelector(":scope > a");
                parents.set(id, above ? hashId(above.hash) : null);
                const section = document.getElementById(id);
                if (!section)
                    continue;
                links.set(id, link);
                // A section's heading, or an API item's signature: the
                // section's own box crosses the fold only on its way out.
                const start = section.querySelector(":scope > :is(h1, h2, h3, h4, h5, h6, .lsd-api-signature)");
                targets.push({ id, element: start ?? section });
            }
            if (!targets.length)
                return;
            // A pixel of slack: a link scrolls its section to the fold, give
            // or take rounding.
            const fold = () => (parseFloat(getComputedStyle(document.documentElement).scrollPaddingTop) || 0) + 1;
            let active = null;
            // The entry whose link was followed last, until the reader scrolls.
            let followed = hashId(location.hash);
            const update = () => {
                const end = scrollY > 0 && innerHeight + scrollY >= document.documentElement.scrollHeight - 1;
                const id = currentEntry(targets.map(({ id, element }) => ({ id, top: topOf(element) })), fold(), end, followed);
                const link = id === null ? null : (links.get(id) ?? null);
                if (link === active)
                    return;
                active?.removeAttribute("aria-current");
                active?.classList.remove("lsd-active");
                link?.setAttribute("aria-current", "true");
                link?.classList.add("lsd-active");
                active = link;
                const open = openBranches(parents, id);
                for (const { id, list } of lists)
                    list.toggleAttribute("data-open", open.has(id));
                if (link)
                    show(link);
            };
            const follow = (id) => {
                followed = id;
                update();
            };
            // The observed area starts at the fold, so a heading crossing
            // it changes its intersection.
            const observer = new IntersectionObserver(update, {
                rootMargin: `-${Math.round(fold())}px 0px 0px 0px`,
                threshold: [0, 1],
            });
            for (const { element } of targets)
                observer.observe(element);
            // A jump past whole sections (a link to the middle of a long one)
            // may cross no observed edge.
            const listen = { signal: abort.signal, passive: true };
            const settle = () => {
                // The page may be elsewhere without the reader scrolling as below:
                // at a match of a search in the page, or where it was before a
                // reload.
                const element = targets.find(({ id }) => id === followed)?.element;
                const box = element?.getBoundingClientRect();
                if (box && (box.bottom < 0 || box.top > innerHeight))
                    followed = null;
                update();
            };
            addEventListener("scrollend", settle, listen);
            addEventListener("load", settle, listen);
            // Following a link again does not change the address: listen to
            // clicks too, but not to those that open it elsewhere.
            this.addEventListener("click", (event) => {
                if (event.button || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey)
                    return;
                const link = event.target instanceof Element ? event.target.closest("a") : null;
                const id = link && this.contains(link) ? hashId(link.hash) : null;
                if (id !== null)
                    follow(id);
            }, listen);
            addEventListener("hashchange", () => follow(hashId(location.hash)), listen);
            // The reader scrolls: the next update is about where they are.
            const release = () => {
                followed = null;
            };
            addEventListener("wheel", release, listen);
            addEventListener("touchmove", release, listen);
            addEventListener("pointerdown", (event) => {
                // On the page's scroll bar.
                if (event.target === document.documentElement)
                    release();
            }, listen);
            addEventListener("keydown", (event) => {
                if (SCROLL_KEYS.has(event.key))
                    release();
            }, listen);
            abort.signal.addEventListener("abort", () => {
                observer.disconnect();
                active?.removeAttribute("aria-current");
                active?.classList.remove("lsd-active");
                this.removeAttribute("data-follow");
                for (const { list } of lists)
                    list.removeAttribute("data-open");
            });
            this.setAttribute("data-follow", "");
            update();
        }
        disconnectedCallback() {
            this.#abort?.abort();
            this.#abort = null;
        }
    });
}
