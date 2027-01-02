// The version picker (versions.ts), on the compiled module: its pure
// helpers, and the element on the little of a DOM that it uses.
// Run with `nur test theme`.

import assert from "node:assert/strict";
import test from "node:test";

import { define, fromMike, fromRtd, pick, targetUrl } from "../assets/js/versions.js";

test("from_mike_reads_a_mike_list", () => {
  const list = [
    { version: "2.1", title: "2.1 (stable)", aliases: ["latest"], properties: { x: 1 } },
    { version: "2.0", title: "2.0", aliases: [] },
    { version: "1.0" },
  ];
  assert.deepEqual(fromMike(list), [
    { id: "2.1", label: "2.1 (stable)", aliases: ["latest"] },
    { id: "2.0", label: "2.0", aliases: [] },
    { id: "1.0", label: "1.0", aliases: [] },
  ]);
});

test("from_mike_refuses_anything_else", () => {
  assert.equal(fromMike({}), null);
  assert.equal(fromMike(null), null);
  assert.equal(fromMike([{ title: "x" }]), null);
  assert.equal(fromMike([{ version: 1 }]), null);
});

test("from_rtd_reads_addons_data", () => {
  const data = {
    versions: {
      current: { slug: "latest" },
      active: [
        { slug: "latest", urls: { documentation: "https://p.rtfd.io/en/latest/" } },
        { slug: "stable", urls: { documentation: "https://p.rtfd.io/en/stable/" } },
      ],
    },
  };
  assert.deepEqual(fromRtd(data), {
    current: "latest",
    items: [
      { id: "latest", label: "latest", aliases: [], url: "https://p.rtfd.io/en/latest/" },
      { id: "stable", label: "stable", aliases: [], url: "https://p.rtfd.io/en/stable/" },
    ],
  });
  assert.equal(fromRtd({}), null);
  assert.equal(fromRtd({ versions: { current: { slug: "x" }, active: "no" } }), null);
});

test("target_url_is_the_page_in_the_other_version", () => {
  assert.equal(targetUrl("../versions.json", "2.0", "guide/a.html"), "../2.0/guide/a.html");
  assert.equal(targetUrl("../../versions.json", "2.0", "guide/a.html"), "../../2.0/guide/a.html");
  assert.equal(targetUrl("https://x.org/versions.json", "2.0", "index.html"), "https://x.org/2.0/index.html");
});

test("pick_falls_back_to_home", async () => {
  const seen = [];
  const answer = (result) => async (url, init) => {
    seen.push([url, init?.method]);
    if (result instanceof Error) throw result;
    return { ok: result === 200, status: result };
  };
  assert.equal(await pick("t.html", "home.html", answer(200)), "t.html");
  assert.equal(await pick("t.html", "home.html", answer(404)), "home.html");
  assert.equal(await pick("t.html", "home.html", answer(new Error("offline"))), "home.html");
  assert.deepEqual(seen[0], ["t.html", "HEAD"]);
});

class FakeElement extends EventTarget {
  dataset = {};
  children = [];
  hidden = true;
  disabled = false;
  selected = false;
  setAttribute() {}
  append(child) {
    this.children.push(child);
  }
  replaceChildren(...children) {
    this.children = children;
  }
}

/** As in a browser: the option set as selected, else the first enabled one. */
class FakeSelect extends FakeElement {
  get chosen() {
    return this.children.find((o) => o.selected) ?? this.children.find((o) => !o.disabled);
  }
  get value() {
    return this.chosen.value;
  }
  /** What a reader does: no event for what is chosen already. */
  choose(id) {
    const option = this.children.find((o) => o.value === id && !o.disabled);
    if (option === this.chosen) return;
    for (const o of this.children) o.selected = o === option;
    this.dispatchEvent(new Event("change"));
  }
}

globalThis.HTMLElement = FakeElement;
globalThis.document = Object.assign(new EventTarget(), {
  getElementById: () => null,
  createElement: (tag) => (tag === "select" ? new FakeSelect() : new FakeElement()),
});
globalThis.window = { location: {} };
let Picker;
globalThis.customElements = { get: () => undefined, define: (_name, element) => (Picker = element) };
define();

const settled = () => new Promise((resolve) => setImmediate(resolve));
const mike = (...ids) => ids.map((version) => ({ version, title: `v${version}`, aliases: [] }));
const answer = (body, ok = true) => () => Promise.resolve({ ok, json: async () => JSON.parse(body) });
const rtd = (current, ...slugs) => ({
  versions: {
    current: { slug: current },
    active: slugs.map((slug) => ({ slug, urls: { documentation: `https://p.rtfd.io/en/${slug}/` } })),
  },
});

/** The picker of a page with `dataset`, once `fetchList` has answered and
 * ReadTheDocs has sent `addons`: its select, `undefined` if it is hidden. */
async function shown(t, dataset, fetchList, addons) {
  t.mock.method(globalThis, "fetch", (_url, init) =>
    init?.method === "HEAD" ? Promise.resolve({ ok: true }) : fetchList(),
  );
  const picker = new Picker();
  Object.assign(picker.dataset, { page: "guide/a.html" }, dataset);
  picker.connectedCallback();
  t.after(() => picker.disconnectedCallback());
  if (addons) {
    const detail = { data: () => addons };
    document.dispatchEvent(new CustomEvent("readthedocs-addons-data-ready", { detail }));
  }
  await settled();
  const [select] = picker.children;
  assert.equal(picker.hidden, select === undefined);
  return select;
}

const texts = (select) => select.children.map((o) => o.textContent);

test("the_pages_version_is_the_chosen_one", async (t) => {
  const list = JSON.stringify(mike("2.1", "2.0"));
  const select = await shown(t, { list: "../../versions.json", current: "2.0" }, answer(list));
  assert.deepEqual(texts(select), ["v2.1", "v2.0"]);
  assert.equal(select.value, "2.0");
  assert.ok(select.children.every((o) => !o.disabled));
});

test("a_version_that_the_list_lacks_is_the_chosen_one_on_its_pages", async (t) => {
  const list = JSON.stringify(mike("2.1", "2.0"));
  const select = await shown(t, { list: "../../versions.json", current: "1.0" }, answer(list));
  assert.deepEqual(texts(select), ["1.0", "v2.1", "v2.0"]);
  assert.equal(select.value, "1.0");
  assert.deepEqual(select.children.map((o) => o.disabled), [true, false, false]);
  // So each version of the list can be picked, the first too.
  for (const id of ["2.1", "2.0"]) {
    select.choose(id);
    await settled();
    assert.equal(window.location.href, `../../${id}/guide/a.html`);
  }
});

test("a_version_that_read_the_docs_does_not_list_is_the_chosen_one", async (t) => {
  const select = await shown(t, {}, undefined, rtd("hidden", "latest", "stable"));
  assert.deepEqual(texts(select), ["hidden", "latest", "stable"]);
  assert.equal(select.value, "hidden");
  select.choose("latest");
  await settled();
  assert.equal(window.location.href, "https://p.rtfd.io/en/latest/guide/a.html");
});

test("the_picker_shows_with_a_version_to_switch_to", async (t) => {
  const on = (current, ...ids) =>
    shown(t, { list: "../versions.json", current }, answer(JSON.stringify(mike(...ids))));
  assert.equal(await on("2.0", "2.0"), undefined);
  assert.equal(await on("2.0"), undefined);
  assert.equal((await on("1.0", "2.0"))?.value, "1.0");
});

test("a_list_that_cannot_be_loaded_is_the_one_of_the_build", async (t) => {
  const dataset = {
    list: "../versions.json",
    current: "2.0",
    fallback: JSON.stringify(mike("2.0", "1.0")),
  };
  const failures = {
    "not found": answer("[]", false),
    "file://": () => Promise.reject(new TypeError("Failed to fetch")),
    "not JSON": answer("<!doctype html>"),
    "not a list": answer("{}"),
  };
  for (const [name, fetchList] of Object.entries(failures)) {
    const select = await shown(t, dataset, fetchList);
    assert.deepEqual(texts(select), ["v2.0", "v1.0"], name);
    assert.equal(select.value, "2.0", name);
  }
  assert.equal(await shown(t, { ...dataset, fallback: "no" }, failures["not found"]), undefined);
});

test("lsdocs_own_list_wins_over_read_the_docs", async (t) => {
  const addons = rtd("latest", "latest", "stable");
  const dataset = { list: "../versions.json", current: "2.0" };
  const own = await shown(t, dataset, answer(JSON.stringify(mike("2.0", "1.0"))), addons);
  assert.deepEqual(texts(own), ["v2.0", "v1.0"]);
  // Also when it cannot be loaded.
  const failed = () => Promise.reject(new TypeError("Failed to fetch"));
  assert.equal(await shown(t, dataset, failed, addons), undefined);
  assert.deepEqual(texts(await shown(t, {}, undefined, addons)), ["latest", "stable"]);
});
