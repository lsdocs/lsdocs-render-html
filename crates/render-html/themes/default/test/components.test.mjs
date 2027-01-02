// The default theme's pure helpers, on the compiled modules (assets/js).
// Run with `nur test theme`.

import assert from "node:assert/strict";
import test from "node:test";

import { codeText } from "../assets/js/copy.js";
import { gradient, numbers, parseLines, runs } from "../assets/js/lines.js";
import { closesMenu } from "../assets/js/menu.js";
import { nextScheme } from "../assets/js/palette.js";
import { linkedTabs } from "../assets/js/tabs.js";
import { currentEntry, currentSection, hashId, openBranches, scrollToShow } from "../assets/js/toc.js";
import { consent, dismissed, query, scheme } from "../assets/js/state.js";

test("next_scheme_cycles", () => {
  assert.equal(nextScheme("auto"), "light");
  assert.equal(nextScheme("light"), "dark");
  assert.equal(nextScheme("dark"), "auto");
});

test("linked_tabs_switch_together", () => {
  const groups = [
    ["Rust", "Python", "Node.js"],
    ["Python", "Node.js"],
    ["C", "C++"],
  ];
  assert.deepEqual(linkedTabs(groups, "Python"), [1, 0, null]);
  assert.deepEqual(linkedTabs(groups, "C++"), [null, null, 1]);
  assert.deepEqual(linkedTabs(groups, "Go"), [null, null, null]);
  assert.deepEqual(linkedTabs([], "Rust"), []);
});

test("current_section_is_the_last_one_above_the_fold", () => {
  const sections = [
    { id: "a", top: -400 },
    { id: "b", top: -20 },
    { id: "c", top: 64 },
    { id: "d", top: 500 },
  ];
  assert.equal(currentSection(sections, 64), "c");
  assert.equal(currentSection(sections, 63), "b");
  assert.equal(currentSection(sections, 0), "b");
  assert.equal(currentSection(sections.slice(2), 10), null);
  assert.equal(currentSection([], 10), null);
});

test("a_followed_link_wins", () => {
  const sections = [
    { id: "a", top: -400 },
    { id: "b", top: 200 },
    { id: "c", top: 300 },
  ];
  assert.equal(currentEntry(sections, 64, false, null), "a");
  assert.equal(currentEntry(sections, 64, true, null), "c");
  assert.equal(currentEntry(sections, 64, true, "b"), "b");
  assert.equal(currentEntry(sections, 64, false, "b"), "b");
  // A link to something that is not in the list.
  assert.equal(currentEntry(sections, 64, true, "x"), "c");
  assert.equal(currentEntry(sections, 64, false, "x"), "a");
  assert.equal(currentEntry([], 64, true, null), null);
});

test("what_a_closed_tab_holds_is_not_being_read", () => {
  const sections = [
    { id: "a", top: -100 },
    { id: "hidden", top: null },
    { id: "b", top: 500 },
    { id: "last", top: null },
  ];
  assert.equal(currentEntry(sections, 64, false, null), "a");
  assert.equal(currentEntry(sections, 64, true, null), "b");
  assert.equal(currentEntry(sections, 64, false, "hidden"), "a");
});

test("a_hash_names_an_id", () => {
  assert.equal(hashId("#py.f"), "py.f");
  assert.equal(hashId("#gr%C3%B6%C3%9Fe"), "gr\u00f6\u00dfe");
  // An id with a percent sign of its own.
  assert.equal(hashId("#cpp.A.operator%"), "cpp.A.operator%");
  assert.equal(hashId("#cpp.A%3Cbool%3E.operator%="), "cpp.A<bool>.operator%=");
  // What is no UTF-8 stays as it is.
  assert.equal(hashId("#a%ff"), "a%ff");
  assert.equal(hashId("#"), null);
  assert.equal(hashId(""), null);
});

test("only_the_branch_being_read_is_open", () => {
  const parents = new Map([["m", null], ["c", "m"], ["f", "c"], ["d", "m"]]);
  assert.deepEqual(openBranches(parents, "f"), new Set(["f", "c", "m"]));
  assert.deepEqual(openBranches(parents, "m"), new Set(["m"]));
  assert.deepEqual(openBranches(parents, null), new Set());
});

test("the_entry_is_kept_in_view", () => {
  // The sidebar shows 200 to 300 of its list.
  assert.equal(scrollToShow(200, 220, 100, 200), 200);
  assert.equal(scrollToShow(280, 300, 100, 200), 200);
  assert.equal(scrollToShow(150, 170, 100, 200), 150);
  assert.equal(scrollToShow(400, 420, 100, 200), 320);
  // One that does not fit shows its start.
  assert.equal(scrollToShow(400, 550, 100, 200), 400);
});

test("state_works_without_storage_or_a_page", () => {
  assert.equal(scheme.value, "auto");
  assert.equal(query.value, "");
  assert.deepEqual(dismissed.value, []);
  assert.equal(consent.value, null);
  scheme.value = nextScheme(scheme.value);
  assert.equal(scheme.value, "light");
});

test("emphasized_lines_parse_within_the_block", () => {
  assert.deepEqual(parseLines("1,3-4", 10), [1, 3, 4]);
  assert.deepEqual(parseLines(" 4-3 , 2,2, 9-12", 10), [2, 9, 10]);
  assert.deepEqual(parseLines("0-1,x,1-2-3,", 5), [1]);
  assert.deepEqual(parseLines("", 5), []);
});

test("emphasized_lines_paint_one_band_per_run", () => {
  assert.deepEqual(runs([1, 3, 4, 5, 8]), [[1, 1], [3, 5], [8, 8]]);
  assert.deepEqual(runs([]), []);
  assert.equal(
    gradient([2, 3]),
    "linear-gradient(transparent, transparent calc(var(--lsd-code-pad) + 1lh), " +
      "var(--lsd-code-hl) calc(var(--lsd-code-pad) + 1lh), " +
      "var(--lsd-code-hl) calc(var(--lsd-code-pad) + 3lh), " +
      "transparent calc(var(--lsd-code-pad) + 3lh), transparent)",
  );
});

test("line_numbers_count_from_the_start", () => {
  assert.equal(numbers(3, 5), "5\n6\n7");
  assert.equal(numbers(1, 1), "1");
});

test("links_in_the_page_close_the_menu", () => {
  const page = "https://example.com/guide/a.html?q=1#top";
  assert.equal(closesMenu("https://example.com/guide/a.html?q=1#b", page), true);
  assert.equal(closesMenu("https://example.com/guide/a.html?q=1#", page), true);
  // The same page without a hash loads again, as others load.
  assert.equal(closesMenu("https://example.com/guide/a.html?q=1", page), false);
  assert.equal(closesMenu("https://example.com/guide/a.html#b", page), false);
  assert.equal(closesMenu("https://example.com/guide/b.html#b", page), false);
  assert.equal(closesMenu("https://example.com/guide/b.html", page), false);
});

test("a_session_is_copied_as_its_code", () => {
  const text = (value) => ({ childNodes: [], textContent: value });
  const span = (classes, ...childNodes) => ({
    childNodes,
    classList: { contains: (name) => classes.split(" ").includes(name) },
    get textContent() {
      return childNodes.map((node) => node.textContent).join("");
    },
  });
  const prompt = (value) => span("hl-punctuation hl-separator hl-prompt", text(value));
  const session = span(
    "language-pycon",
    prompt(">>> "),
    span(
      "hl-source hl-python",
      text("x = "),
      span("hl-string", text("\"\"\"a\n"), prompt("... "), text("b\"\"\"\n")),
    ),
    prompt(">>> "),
    span("hl-source hl-python", text("x\n")),
    text("'a\\nb'\n"),
    span("lsd-link", text("output")),
  );
  assert.equal(codeText(session), "x = \"\"\"a\nb\"\"\"\nx");
  // Batch has a scope of that name too (`set /p`).
  const batch = span("", span("hl-source", text("set /p "), span("hl-meta hl-prompt hl-set", text("A=?"))));
  assert.equal(codeText(batch), "set /p A=?");
  // Anything else as it is.
  const code = span("", span("hl-source", text("a\n")), text("b\n\n"));
  assert.equal(codeText(code), "a\nb\n");
  assert.equal(codeText(span("", text("a"))), "a");
});
