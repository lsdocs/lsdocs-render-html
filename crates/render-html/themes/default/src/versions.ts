// `<lsd-versions>`: the version picker in the header. Its versions come
// from lsdocs' own list (`data-list`: mike's `versions.json`, written by
// the `versions` plugin, fetched so that older versions show newer ones;
// `data-fallback`: the list as it was when the page was built), else from
// ReadTheDocs Addons' data. It shows only with two versions or more, the
// page's own included, which the list may lack (removed from it, or never
// in it); switching goes to the same page in the chosen version, or to
// that version's home page when it has no such page.

import { label } from "./labels.js";

/** A version to pick. */
export interface Item {
  /** The version's folder name (or ReadTheDocs slug). */
  id: string;
  /** Its label. */
  label: string;
  /** Names that point at it. */
  aliases: string[];
  /** Its home page, when it is not next to the list (ReadTheDocs). */
  url?: string;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function strings(value: unknown): string[] {
  return Array.isArray(value) ? value.filter((v): v is string => typeof v === "string") : [];
}

/** The versions of a mike `versions.json`; `null` for anything else. */
export function fromMike(list: unknown): Item[] | null {
  if (!Array.isArray(list)) return null;
  const items: Item[] = [];
  for (const entry of list) {
    if (!isObject(entry) || typeof entry["version"] !== "string") return null;
    const id = entry["version"];
    const title = entry["title"];
    items.push({
      id,
      label: typeof title === "string" && title !== "" ? title : id,
      aliases: strings(entry["aliases"]),
    });
  }
  return items;
}

/** The versions in ReadTheDocs Addons' data (`event.detail.data()`), with
 * the current one; `null` if it has none. */
export function fromRtd(data: unknown): { current: string; items: Item[] } | null {
  if (!isObject(data) || !isObject(data["versions"])) return null;
  const versions = data["versions"];
  const current = isObject(versions["current"]) ? versions["current"]["slug"] : undefined;
  const active = versions["active"];
  if (typeof current !== "string" || !Array.isArray(active)) return null;
  const items: Item[] = [];
  for (const version of active) {
    if (!isObject(version) || typeof version["slug"] !== "string") continue;
    const urls = version["urls"];
    const url = isObject(urls) ? urls["documentation"] : undefined;
    if (typeof url !== "string") continue;
    items.push({ id: version["slug"], label: version["slug"], aliases: [], url });
  }
  return { current, items };
}

/** The URL of `page` (a path from a version's root) in the version `id`,
 * whose folder is next to the list at `listUrl`. */
export function targetUrl(listUrl: string, id: string, page: string): string {
  const folder = listUrl.slice(0, listUrl.lastIndexOf("/") + 1);
  return `${folder}${id}/${page}`;
}

/** `target` if it exists (a `HEAD` request succeeds), else `home`. */
export async function pick(
  target: string,
  home: string,
  fetchFn: (url: string, init?: { method: string }) => Promise<{ ok: boolean }>,
): Promise<string> {
  try {
    const response = await fetchFn(target, { method: "HEAD" });
    return response.ok ? target : home;
  } catch {
    return home;
  }
}

/** Defines `<lsd-versions>`. */
export function define(): void {
  if (customElements.get("lsd-versions")) return;
  customElements.define(
    "lsd-versions",
    class extends HTMLElement {
      #abort: AbortController | null = null;

      connectedCallback(): void {
        this.#abort?.abort();
        const abort = new AbortController();
        this.#abort = abort;
        const list = this.dataset["list"];
        const page = this.dataset["page"] ?? "index.html";
        if (list !== undefined) {
          // lsdocs' own list wins: ReadTheDocs' is not listened for.
          const current = this.dataset["current"] ?? "";
          const show = (items: Item[]) => {
            if (abort.signal.aborted) return;
            this.#show(items, current, (item) => ({
              target: targetUrl(list, item.id, page),
              home: targetUrl(list, item.id, "index.html"),
            }));
          };
          fetch(list, { signal: abort.signal })
            .then((response) => (response.ok ? response.json() : null))
            .then((json: unknown) => fromMike(json) ?? this.#fallback())
            .catch(() => this.#fallback())
            .then(show);
          return;
        }
        document.addEventListener(
          "readthedocs-addons-data-ready",
          (event) => {
            const detail = (event as CustomEvent<{ data?: () => unknown }>).detail;
            const data = fromRtd(detail?.data?.());
            if (!data) return;
            this.#show(data.items, data.current, (item) => {
              const home = item.url ?? "";
              return { target: `${home}${page}`, home };
            });
          },
          { signal: abort.signal },
        );
      }

      disconnectedCallback(): void {
        this.#abort?.abort();
        this.#abort = null;
        this.replaceChildren();
        this.hidden = true;
      }

      /** The list the page was built with (`data-fallback`). */
      #fallback(): Item[] {
        try {
          return fromMike(JSON.parse(this.dataset["fallback"] ?? "null")) ?? [];
        } catch {
          return [];
        }
      }

      /** Shows `items` as a select, with `current` selected, also when it
       * is not one of them; picking one goes to `urls(item).target`, else
       * `.home`. */
      #show(items: Item[], current: string, urls: (item: Item) => { target: string; home: string }) {
        const unlisted = current !== "" && !items.some((item) => item.id === current);
        if (items.length + (unlisted ? 1 : 0) < 2) return;
        const select = document.createElement("select");
        select.className = "lsd-versions-select";
        const name = label("version");
        select.setAttribute("aria-label", name);
        select.title = name;
        if (unlisted) {
          // Else the first item would look chosen, and could not be picked.
          const option = document.createElement("option");
          option.value = current;
          option.textContent = current;
          option.disabled = true;
          option.selected = true;
          select.append(option);
        }
        for (const item of items) {
          const option = document.createElement("option");
          option.value = item.id;
          option.textContent =
            item.aliases.length > 0 ? `${item.label} (${item.aliases.join(", ")})` : item.label;
          option.selected = item.id === current;
          select.append(option);
        }
        select.addEventListener("change", () => {
          const item = items.find((i) => i.id === select.value);
          if (!item) return;
          const { target, home } = urls(item);
          void pick(target, home, (url, init) => fetch(url, init)).then((url) => {
            window.location.href = url;
          });
        });
        this.replaceChildren(select);
        this.hidden = false;
      }
    },
  );
}
