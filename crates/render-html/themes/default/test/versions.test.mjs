// The version picker's pure helpers (versions.ts), on the compiled module.
// Run with `nur test theme`.

import assert from "node:assert/strict";
import test from "node:test";

import { fromMike, fromRtd, pick, targetUrl } from "../assets/js/versions.js";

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
