import { computed, effect, linkedSignal, signal } from "nsh";
import { expect, test } from "nsh/test";
import { createDesktop } from "../../src/desktop";
import { createSearchInputMode } from "../../src/search-input-mode";
import { searchInputMenu } from "../../src/search-input-menu";
import { SearchTab } from "../../src/search-tab";

test("exiting from the tray disposes its icon without opening a hidden main window", async () => {
  const preferences = { closeAction: () => "tray" as const, error: signal("") };
  let disposed = 0;
  const desktop = createDesktop(preferences, {
    launch: () => ({ hidden: true, collapsed: false, settings: false, query: null }),
    pressedShortcutKeys: () => [],
    registerHotkey() {},
    canPaste: async () => false,
    performEdit() {},
    async installTray() {
      return { dispose() { disposed++; } };
    },
  });
  await Promise.resolve();

  expect(desktop.opening()).toBeNull();
  desktop.dispatch("exit");
  expect(disposed).toBe(1);
});

test("search input focus changes do not re-trigger composition-gated shortcut effects", () => {
  let runs = 0;
  const input = createSearchInputMode();
  effect(() => {
    input.composing();
    runs++;
  });
  expect(runs).toBe(1);
  input.focus();
  input.blur();
  input.focus();
  expect(runs).toBe(1);
  input.composition(true);
  expect(runs).toBe(2);
  input.composition(false);
  expect(runs).toBe(3);
});

test("searchInputMenu cut and copy stay reactive to late selection updates", () => {
  const selected = signal(false);
  const location: SearchTab["location"] = signal({ category: "all", text: "cairn", source: null });
  const items = searchInputMenu(
    { location, navigate() { return true; } },
    { label: key => key, search: () => ({ excludeHidden: false, excludeSystem: false, ignorePunctuation: false, ignoreWhitespace: false, ignoreDiacritics: false }), toggle() {} },
    { selected, canPaste: () => true, focus() {}, perform() {} },
  );
  const cut = items.find(item => "label" in item && item.label === "query_cut");
  const copy = items.find(item => "label" in item && item.label === "query_copy");
  expect(cut && "disabled" in cut && cut.disabled).toBe(true);
  expect(copy && "disabled" in copy && copy.disabled).toBe(true);
  selected.set(true);
  expect(cut && "disabled" in cut && cut.disabled).toBe(false);
  expect(copy && "disabled" in copy && copy.disabled).toBe(false);
});

test("search selection survives category navigation without clearing when query text is unchanged", () => {
  const active = signal({ id: "1", location: signal({ category: "all" as "all" | "doc", text: "yz", source: null }) });
  const scope = computed(() => `${active().id}\0${active().location().text}`);
  const selected = linkedSignal(() => { scope(); return false; });

  selected.set(true);
  expect(selected()).toBe(true);

  active().location.set({ category: "doc", text: "yz", source: null });
  expect(selected()).toBe(true);

  active().location.set({ category: "doc", text: "q", source: null });
  expect(selected()).toBe(false);

  selected.set(true);
  active.set({ id: "2", location: signal({ category: "doc", text: "q", source: null }) });
  expect(selected()).toBe(false);
});

test("editing query text does not invalidate category, bin mode, sort, or forward state", () => {
  const client = {
    search: async () => ({
      session: 1, totalCount: 0, totalSize: 0, page: [], pageStart: 0,
      degraded: false, queryMs: 0, excessContentTerms: false,
    }),
    fetchPage: async () => [],
    cancel: () => {},
    dispose: () => {},
  };
  const tab = new SearchTab(client as unknown as ConstructorParameters<typeof SearchTab>[0]);
  let runs = 0;
  effect(() => {
    tab.category();
    tab.isBin();
    tab.sort();
    tab.canForward();
    runs++;
  });
  expect(runs).toBe(1);

  for (const text of ["c", "ca", "cai", "cair", "cairn"]) tab.edit(text);
  expect(tab.location().text).toBe("cairn");
  expect(runs).toBe(1);

  tab.navigate({ category: "bin" });
  expect(tab.isBin()).toBe(true);
  expect(runs).toBe(2);

  tab.close();
});
