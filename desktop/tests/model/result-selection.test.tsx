import { computed } from "nsh";
import { recordFileCommands } from "../file-commands";
import { expect, test } from "nsh/test";
import type { SearchClient, SearchRow, SearchSnapshot } from "cairn-native";
import type { ToastMessage } from "../../components/ui/toast";
import { SearchRows, type ResultRows } from "../../src/search-rows";
import { ResultColumns } from "../../src/result-columns";
import { SearchTab } from "../../src/search-tab";
import { createRecycleSelection } from "../../src/recycle-selection";
import { resultCommands, resultMenu, revealTargets } from "../../src/result-menu";
import type { Confirmation } from "../../components/panel";
import { highlightSegments } from "../../src/highlights";

const fictionalRow = (index: number, bin = false): SearchRow => ({
  name: "fictional-" + index + ".txt", path: "C:\\fictional", size: "0", modified: "",
  directory: false, icon: "file", snippetCount: 0, payload: bin ? "fictional-payload-" + index : null,
  indexedIdentity: null, binKey: bin ? "fictional-bin-" + index : null, created: null, details: null, nameHighlights: [], pathHighlights: [],
});

function fakeRows(total: number, held: Set<number>, bin = false): ResultRows & { peekCalls: number[] } {
  const peekCalls: number[] = [];
  const peek = (index: number) => { peekCalls.push(index); return held.has(index) ? fictionalRow(index, bin) : null; };
  return {
    current: () => ({ length: total, at: index => ({ index, result: peek(index) }) }),
    totalSize: null, peek, loadedCount: held.size,
    loadedIndices: limit => [...held].sort((a, b) => a - b).slice(0, limit),
    loadedRanges: () => {
      const ranges: { start: number; end: number }[] = [];
      for (const index of [...held].sort((a, b) => a - b)) {
        const last = ranges[ranges.length - 1];
        if (last && last.end === index) last.end = index + 1; else ranges.push({ start: index, end: index + 1 });
      }
      return ranges;
    },
    dispose() {}, peekCalls,
  };
}

function fictionalTab(rows: ResultRows): SearchTab {
  const client = { query: async () => { throw new Error("unused"); }, cancel: async () => {}, dispose() {} };
  const tab = new SearchTab(client as unknown as SearchClient);
  tab.result.set(rows);
  return tab;
}

const selectedList = (tab: SearchTab) => tab.selectedIntervals()
  .flatMap(([start, end]) => Array.from({ length: end - start + 1 }, (_, offset) => start + offset));

const revealNotice = (count: number, limit: number) => `folders=${count}, limit=${limit}`;

test("plain, ctrl toggle and shift range follow one anchor model", () => {
  const tab = fictionalTab(fakeRows(20, new Set(Array.from({ length: 20 }, (_, i) => i))));
  tab.pressRow(2, false, false);
  expect(selectedList(tab)).toEqual([2]);
  tab.pressRow(4, true, false);
  expect(selectedList(tab)).toEqual([2, 4]);
  tab.pressRow(4, true, false);
  expect(selectedList(tab)).toEqual([2]);
  expect(tab.selected()).toBe(4);
  tab.pressRow(6, false, true);
  expect(selectedList(tab)).toEqual([4, 5, 6]);
  tab.pressRow(0, false, true);
  expect(selectedList(tab)).toEqual([0, 1, 2, 3, 4]);
  tab.pressRow(5, true, true);
  expect(selectedList(tab)).toEqual([0, 1, 2, 3, 4, 5]);
  expect(tab.selected()).toBe(5);
});

test("ctrl+a selects only held rows, capped, without reading unheld rows", () => {
  const all = fakeRows(2500, new Set(Array.from({ length: 2500 }, (_, i) => i)));
  const tab = fictionalTab(all);
  const capped = tab.selectAllLoaded();
  expect(capped).toEqual({ count: 1000, truncated: true });
  expect(tab.selectedIntervals()).toEqual([[0, 999]]);
  expect(tab.selectedCount()).toBe(1000);
  expect(tab.selected()).toBe(0);
  expect(all.peekCalls).toEqual([]);

  const partial = fakeRows(2500, new Set(Array.from({ length: 128 }, (_, i) => 128 + i)));
  const other = fictionalTab(partial);
  expect(other.selectAllLoaded()).toEqual({ count: 128, truncated: false });
  expect(other.selectedIntervals()).toEqual([[128, 255]]);
  expect(partial.peekCalls).toEqual([]);
});

test("the first Shift press anchors later extensions from an empty selection", () => {
  const tab = fictionalTab(fakeRows(10, new Set([2, 4, 6])));
  tab.pressRow(4, false, true);
  tab.pressRow(6, false, true);
  tab.pressRow(2, false, true);
  expect(tab.selectedIntervals()).toEqual([[2, 4]]);
});

test("context focus keeps a multi-row selection and replaces any other row", () => {
  const tab = fictionalTab(fakeRows(20, new Set(Array.from({ length: 20 }, (_, i) => i))));
  tab.plainSelect(1);
  tab.pressRow(3, true, false);
  tab.focusRowForContext(3);
  expect(selectedList(tab)).toEqual([1, 3]);
  tab.focusRowForContext(9);
  expect(selectedList(tab)).toEqual([9]);
});

test("menu targets resolve the focused held row and held selected rows only", () => {
  const held = new Set(Array.from({ length: 10 }, (_, i) => i));
  const tab = fictionalTab(fakeRows(20, held));
  tab.plainSelect(2);
  tab.pressRow(5, true, false);
  tab.pressRow(7, true, false);
  const multi = tab.selectionTargets()!;
  expect(multi.target.name).toBe("fictional-7.txt");
  expect(multi.rows.map(row => row.name)).toEqual(["fictional-2.txt", "fictional-5.txt", "fictional-7.txt"]);
  expect(multi.renameTarget).toBe(undefined);

  tab.pressRow(9, true, false);
  held.delete(9);
  const unheldFocus = tab.selectionTargets()!;
  expect(unheldFocus.target.name).toBe("fictional-2.txt");
  expect(unheldFocus.rows.map(row => row.name)).toEqual(["fictional-2.txt", "fictional-5.txt", "fictional-7.txt"]);

  tab.plainSelect(3);
  const sole = tab.selectionTargets()!;
  expect(sole.renameTarget?.name).toBe("fictional-3.txt");
  expect(sole.rows.map(row => row.name)).toEqual(["fictional-3.txt"]);
});

test("a shift span over four million rows stays spans and the menu reads only held pages", () => {
  const held = new Set<number>([...Array.from({ length: 128 }, (_, i) => i),
    ...Array.from({ length: 128 }, (_, i) => 4_000_000 + i)]);
  const rows = fakeRows(4_000_128, held);
  const tab = fictionalTab(rows);
  tab.pressRow(0, false, false);
  tab.pressRow(4_000_127, false, true);
  expect(tab.selectedIntervals()).toEqual([[0, 4_000_127]]);
  expect(tab.selectedCount()).toBe(4_000_128);
  expect(rows.peekCalls).toEqual([]);

  tab.focusRowForContext(4_000_127);
  const targets = tab.selectionTargets()!;
  expect(targets.renameTarget).toBe(undefined);
  expect(targets.rows.length).toBe(256);
  expect(targets.rows[0].name).toBe("fictional-0.txt");
  expect(targets.rows[255].name).toBe("fictional-4000127.txt");
  expect(rows.peekCalls.length).toBe(256);
  expect(rows.peekCalls.every(index => held.has(index))).toBe(true);

  tab.pressRow(2_000_000, true, false);
  expect(tab.selectedIntervals()).toEqual([[0, 1_999_999], [2_000_001, 4_000_127]]);
  expect(tab.selectedCount()).toBe(4_000_127);
  tab.pressRow(2_000_000, true, false);
  expect(tab.selectedIntervals()).toEqual([[0, 4_000_127]]);
});

test("hiding sparse results maps cached rows and restores the selection across page gaps", () => {
  const rows = fakeRows(4_000_000, new Set([0, 1, 3_999_997, 3_999_998, 3_999_999]));
  const tab = fictionalTab(rows);
  tab.plainSelect(1);
  tab.pressRow(3_999_997, false, true);
  const removal = tab.hideSelection(tab.selectionTargets()!)!;
  expect(rows.peekCalls.toSorted((a, b) => a - b)).toEqual([1, 3_999_997]);
  expect(tab.tableRowCount()).toBe(3_999_998);
  expect(tab.rows()!.loadedCount).toBe(3);
  expect(tab.rows()!.loadedIndices(3)).toEqual([0, 3_999_996, 3_999_997]);
  expect(tab.rows()!.current().at(3_999_996).result?.name).toBe("fictional-3999998.txt");
  expect(tab.selectionTargets()).toBe(undefined);
  removal.undo();
  expect(tab.tableRowCount()).toBe(4_000_000);
  expect(tab.selectedIntervals()).toEqual([[1, 3_999_997]]);
  expect(tab.selected()).toBe(3_999_997);
});

test("undo keeps a new selection on the same names and never overwrites a replacement query", () => {
  const tab = fictionalTab(fakeRows(6, new Set([0, 1, 2, 3, 4, 5])));
  tab.selectRangeRows(1, 2, 2);
  tab.pressRow(4, true, false);
  const removal = tab.hideSelection(tab.selectionTargets()!)!;
  tab.selectAllLoaded();
  const names = () => tab.selectionTargets()!.rows.map(row => row.name);
  expect(names()).toEqual(["fictional-0.txt", "fictional-3.txt", "fictional-5.txt"]);
  removal.undo();
  expect(names()).toEqual(["fictional-0.txt", "fictional-3.txt", "fictional-5.txt"]);
  const stale = tab.hideSelection(tab.selectionTargets()!)!;
  tab.result.set(fakeRows(1, new Set([0])));
  tab.plainSelect(0);
  stale.undo();
  stale.reconcile();
  expect(tab.tableRowCount()).toBe(1);
  expect(names()).toEqual(["fictional-0.txt"]);
});

const actions = { files: recordFileCommands(), trash: { busy: () => false, start: async () => {} }, toasts: { show: (_message: ToastMessage) => {}, dismiss: () => {} }, language: "en-US", blocked: () => false, revealLimit: revealNotice, rename: () => {}, confirm: () => {} };

test("result commands refuse to run while the table is blocked", async () => {
  const tab = fictionalTab(fakeRows(1, new Set([0])));
  const row = fictionalRow(0);
  const confirmations: Confirmation[] = [];
  const commands = resultCommands({ source: tab.rows()!, indices: [0], target: row, rows: [row] }, tab, key => key, {
    ...actions, blocked: () => true, confirm: request => confirmations.push(request),
  });
  commands.remove!();
  await Promise.resolve();
  expect(confirmations).toEqual([]);
});

test("a completed move refreshes every open bin, including a tab navigated during undo", async () => {
  const tab = fictionalTab(fakeRows(1, new Set([0])));
  const bin = fictionalTab(fakeRows(0, new Set()));
  const other = fictionalTab(fakeRows(0, new Set()));
  const showBin = (view: SearchTab) => view.location.set({ category: "bin", text: "", source: null });
  showBin(bin);
  const refreshed: SearchTab[] = [];
  const tabs = [tab, bin, other];
  for (const view of tabs) view.reload = () => { refreshed.push(view); };
  let expire: (() => void) | undefined;
  const trash = createRecycleSelection({
    ...actions.toasts, cancel() {},
    show(message) {
      if (message.action && "onTimeout" in message.action) expire = message.action.onTimeout;
    },
  }, () => tabs, {
    async trashTargets(items) { return items.map(item => ({ path: item.path, identity: "fixture" })); },
    async trash() { return true; },
  });
  const row: SearchRow = { ...fictionalRow(0), indexedIdentity: { kind: "folder", identity: "fixture" } };
  await trash.start({ targets: { source: tab.rows()!, indices: [0], target: row, rows: [row] },
    tab, title: "Move", label: key => key, language: "en-US" });
  showBin(tab);
  expect(refreshed.length).toBe(0);
  await expire!();
  expect(refreshed.map(view => tabs.indexOf(view))).toEqual([0, 1]);
});

test("a pending move blocks permanent deletion and emptying in an open Recycle Bin menu", () => {
  const tab = fictionalTab(fakeRows(1, new Set([0])));
  const row = fictionalRow(0, true);
  const targets = { source: tab.rows()!, indices: [0], target: row, rows: [row] };
  let busy = true;
  const context = { ...actions, trash: { ...actions.trash, busy: () => busy } };
  const commands = resultCommands(targets, tab, key => key, context);
  const menu = resultMenu(targets, tab, key => key, context);
  const destructive = menu.filter(item => "destructive" in item && item.destructive);
  expect(destructive.length).toBe(2);
  expect(commands.remove).toBeUndefined();
  expect(commands.restore).toBeDefined();
  for (const item of destructive) expect(item).toMatchObject({ disabled: true, disabledReason: "trash_busy" });
  busy = false;
  for (const item of destructive) expect(item).toMatchObject({ disabled: false, disabledReason: undefined });
});

test("rename operates on the sole selected row even when another row has focus", async () => {
  const tab = fictionalTab(fakeRows(20, new Set(Array.from({ length: 20 }, (_, i) => i))));
  const label = (key: string) => key;
  tab.plainSelect(1);
  tab.pressRow(2, true, false);
  const multi = resultMenu(tab.selectionTargets()!, tab, label, actions);
  expect(multi.find(item => "label" in item && item.label === "ctx_rename")).toMatchObject({ disabled: true });
  tab.pressRow(2, true, false);
  tab.focusRowForContext(1);
  const targets = tab.selectionTargets()!;
  expect(targets.target.name).toBe("fictional-2.txt");
  const renamed: string[] = [];
  const sole = resultMenu(targets, tab, label, { ...actions, rename: row => renamed.push(row.name) });
  const item = sole.find(item => "label" in item && item.label === "ctx_rename");
  expect(item).toMatchObject({ disabled: false });
  if (item && "onSelect" in item) item.onSelect?.();
  await Promise.resolve();
  expect(renamed).toEqual(["fictional-1.txt"]);
});

test("result menu advertises the primary shortcut of each bound command", () => {
  const tab = fictionalTab(fakeRows(2, new Set([0, 1])));
  const label = (key: string) => key;
  const shortcuts = (items: ReturnType<typeof resultMenu>) => Object.fromEntries(items.flatMap(item =>
    "label" in item && item.shortcut ? [[item.label, item.shortcut]] : []));
  const row = fictionalRow(0);
  expect(shortcuts(resultMenu({ source: tab.rows()!, indices: [0], target: row, rows: [row] }, tab, label, actions))).toEqual({
    ctx_open: "enter", ctx_rename: "f2", ctx_open_path: "ctrl+enter", ctx_copy_path: "ctrl+c",
    ctx_copy_name: "ctrl+shift+n", ctx_delete: "delete", ctx_properties: "alt+enter",
  });
  const trashed = fictionalRow(0, true);
  expect(shortcuts(resultMenu({ source: tab.rows()!, indices: [0], target: trashed, rows: [trashed] }, tab, label, actions))).toEqual({
    ctx_open: "enter", ctx_copy_original_location: "ctrl+c", ctx_copy_name: "ctrl+shift+n", ctx_delete_permanently: "delete",
  });
});

test("reveal targets keep the first row per parent folder", () => {
  const at = (path: string, name: string): SearchRow => ({ ...fictionalRow(0), path, name });
  const rows = [at("C:\\fictional\\a", "one.txt"), at("C:\\fictional\\a", "two.txt"),
    at("C:\\FICTIONAL\\A", "three.txt"), at("C:\\fictional\\b", "four.txt")];
  expect(revealTargets(rows).map(row => row.name)).toEqual(["one.txt", "four.txt"]);
});

test("reveal over the folder cap opens nothing and reports the limit", async () => {
  const rows = Array.from({ length: 9 }, (_, i) => ({
    ...fictionalRow(i), path: "C:\\fictional\\folder-" + i,
  }));
  const tab = fictionalTab(fakeRows(9, new Set(rows.map((_, i) => i))));
  const messages: ToastMessage[] = [];
  const menu = resultMenu({ source: tab.rows()!, indices: rows.map((_, index) => index), target: rows[0], rows }, tab, key => key, {
    ...actions, toasts: { ...actions.toasts, show: message => messages.push(message) },
  });
  const item = menu.find(entry => "label" in entry && entry.label === "ctx_open_path") as { onSelect?: () => void };
  item.onSelect?.();
  await Promise.resolve();
  await Promise.resolve();
  expect(messages).toEqual([{ id: "reveal-limit", kind: "warning", title: "reveal_limit_title", description: "folders=9, limit=8" }]);
  expect(tab.error()).toBe("");
});

test("the permanent deletion title and preview identify the item submitted after Ctrl deselection", async () => {
  const tab = fictionalTab(fakeRows(2, new Set([0, 1]), true));
  tab.plainSelect(0);
  tab.pressRow(1, true, false);
  tab.pressRow(1, true, false);
  const confirmations: Confirmation[] = [];
  const commands = resultCommands(tab.selectionTargets()!, tab, key => key, {
    ...actions, confirm: request => confirmations.push(request),
  });
  const deleted: string[] = [];
  tab.binAction = async (_language, ...args) => {
    if (args[0] === "delete") deleted.push(...args[1]);
    return { failure: null };
  };
  commands.remove!();
  await Promise.resolve();
  const request = confirmations[0];
  expect(request.title).toContain("fictional-0.txt");
  expect(request.item).toEqual({ name: "fictional-0.txt", location: "C:\\fictional" });
  await request.apply();
  expect(deleted).toEqual(["fictional-bin-0"]);
});

test("a recycle bin toast reports unfinished items after a write and clears on success", async () => {
  const tab = fictionalTab(fakeRows(1, new Set([0])));
  const row = fictionalRow(0, true);
  const notices = new Map<string, ToastMessage>();
  const confirmations: Confirmation[] = [];
  const commands = resultCommands({ source: tab.rows()!, indices: [0], target: row, rows: [row] }, tab, key => key, {
    ...actions, confirm: request => confirmations.push(request),
    toasts: { show: message => notices.set(message.id, message), dismiss: id => notices.delete(id) },
  });
  const failure = "fictional-0.txt: access denied";
  tab.binAction = async () => ({ failure });
  commands.restoreAll!();
  await Promise.resolve();
  await confirmations[0].apply();
  expect([...notices.values()]).toEqual([{
    id: "bin-restoreAll", kind: "error", title: "recycle_bin_restore_failed", description: failure,
  }]);
  tab.binAction = async () => ({ failure: null });
  commands.restoreAll!();
  await Promise.resolve();
  await confirmations[1].apply();
  expect(notices.size).toBe(0);
});

test("highlight segments merge valid ranges and keep the rest plain", () => {
  expect(highlightSegments("abcdefgh", [{ start: 2, end: 4 }, { start: 3, end: 6 }, { start: 0, end: 0 }, { start: 6, end: 99 }]))
    .toEqual([{ text: "ab", match: false }, { text: "cdef", match: true }, { text: "gh", match: false }]);
  expect(highlightSegments("中文文件.txt", [{ start: 2, end: 4 }]))
    .toEqual([{ text: "中文", match: false }, { text: "文件", match: true }, { text: ".txt", match: false }]);
  expect(highlightSegments("plain", undefined)).toEqual([{ text: "plain", match: false }]);
  expect(highlightSegments("", [{ start: 0, end: 1 }])).toEqual([]);
});

function pagedSnapshot(calls: number[]) {
  return {
    count: 300, pageSize: 128, totalSize: null,
    row: (index: number) => fictionalRow(index),
    load: async (index: number) => { calls.push(index); return true; },
    dispose() {}, [Symbol.dispose]() {},
    preview: () => [],
    indexVersion: "1:1", notice: null, propertyIndexDisabled: false,
  } satisfies SearchSnapshot;
}

test("a pending move follows its file through sorting and late pages without hiding a namesake", async () => {
  const pages: number[] = [];
  const tab = new SearchTab({
    async query() {
      return { ...pagedSnapshot(pages), row: index => {
        if (index === 129) return fictionalRow(1);
        if (index === 1) return { ...fictionalRow(1), path: "C:\\other" };
        return fictionalRow(index);
      } };
    },
    async cancel() {}, release() {}, dispose() {}, [Symbol.dispose]() {},
  });
  tab.result.set(fakeRows(3, new Set([0, 1, 2])));
  tab.plainSelect(1);
  const move = tab.hideSelection(tab.selectionTargets()!)!;
  const sorted = new Promise(resolve => tab.onResult(resolve));
  tab.order("size");
  await sorted;
  expect(tab.rows()!.peek(1)?.path).toBe("C:\\other");
  expect(pages).toEqual([]);
  tab.rows()!.current().at(129);
  await Promise.resolve();
  expect(pages).toEqual([128]);
  expect(tab.rows()!.peek(129)?.name).toBe("fictional-130.txt");
  tab.plainSelect(129);
  move.undo();
  expect(tab.rows()!.peek(129)?.name).toBe("fictional-1.txt");
  expect(tab.selectionTargets()!.target.name).toBe("fictional-130.txt");
  tab.close();
});

test("a late last row cannot leave a hidden focus or shift anchor, and undo resumes live refresh", async () => {
  const tab = new SearchTab({
    async query() { return pagedSnapshot([]); },
    async cancel() {}, release() {}, dispose() {}, [Symbol.dispose]() {},
  });
  tab.result.set(fakeRows(300, new Set([299])));
  tab.plainSelect(299);
  const move = tab.hideSelection(tab.selectionTargets()!)!;
  const sorted = new Promise(resolve => tab.onResult(resolve));
  tab.order("size");
  await sorted;
  const refreshable = computed(() => tab.canRefresh());
  expect(refreshable()).toBe(false);
  tab.rows()!.current().at(299);
  tab.plainSelect(299);
  await Promise.resolve();
  expect(tab.tableRowCount()).toBe(299);
  expect(tab.selected()).toBe(-1);
  expect(tab.selectedCount()).toBe(0);
  tab.pressRow(298, false, true);
  expect(selectedList(tab)).toEqual([298]);
  tab.clearSelection();
  move.undo();
  expect(refreshable()).toBe(true);
  expect(tab.tableRowCount()).toBe(300);
  tab.close();
});

test("a live refresh prepares only the pages intersecting a deep viewport", async () => {
  const calls: number[] = [];
  const rows = new SearchRows(pagedSnapshot(calls), message => { throw new Error(message); }, () => {});
  expect(await rows.prepareViewport(255, 279)).toBe(true);
  expect(calls).toEqual([128, 256]);
  expect(rows.peek(255)?.name).toBe("fictional-255.txt");
  expect(rows.peek(278)?.name).toBe("fictional-278.txt");
  rows.dispose();
});

test("a live refresh preserves table geometry while only the visible pages are reloaded", async () => {
  const pages: number[] = [];
  const client = {
    query: async () => pagedSnapshot(pages),
    release() {}, dispose() {},
  };
  const tab = new SearchTab(client as unknown as SearchClient);
  tab.result.set(fakeRows(330, new Set([175])));
  tab.firstVisibleRow = 160;
  tab.visibleRowCount = 25;
  tab.suspend();
  expect(tab.rows()).toBe(undefined);
  expect(tab.tableRowCount()).toBe(330);
  const ready = tab.resume();
  expect(tab.awaitingViewport()).toBe(true);
  expect(tab.tableRowCount()).toBe(330);
  await ready;
  expect(tab.awaitingViewport()).toBe(false);
  expect(tab.tableRowCount()).toBe(300);
  expect(tab.firstVisibleRow).toBe(160);
  expect(tab.rows()?.peek(175)?.name).toBe("fictional-175.txt");
  expect(pages).toEqual([128]);
  tab.close();
});

test("tray restore renews an invalidated snapshot once and never mixes its pages", async () => {
  for (const expiredAt of ["query", "viewport", "both"]) {
    const pages: number[] = [];
    let queries = 0, disposed = 0;
    const client = {
      query: async () => {
        const initial = ++queries === 1;
        const snapshot = pagedSnapshot(pages);
        return {
          ...snapshot,
          notice: initial && expiredAt === "query" ? "sessionExpired" : null,
          load: initial || expiredAt === "both" ? async () => false : snapshot.load,
          dispose() { disposed++; },
        };
      },
      release() {}, dispose() {},
    };
    const tab = new SearchTab(client as unknown as SearchClient);
    tab.result.set(fakeRows(300, new Set([175])));
    tab.firstVisibleRow = 161;
    tab.visibleRowCount = 25;
    tab.suspend();
    await tab.resume();
    expect(queries).toBe(2);
    if (expiredAt === "both") {
      expect(tab.notice()).toBe("searchFailed");
      expect(tab.canRetry()).toBe(true);
    } else {
      expect(tab.firstVisibleRow).toBe(161);
      expect(tab.rows()?.peek(175)?.name).toBe("fictional-175.txt");
      expect(pages).toEqual([128]);
    }
    tab.close();
    expect(disposed).toBe(2);
  }
});

test("paging into an expired session during a live refresh keeps the requested page reachable", async () => {
  let requests = 0;
  let finish!: (snapshot: SearchSnapshot) => void;
  const pending = new Promise<SearchSnapshot>(resolve => { finish = resolve; });
  const client = {
    query: async () => {
      requests++;
      if (requests === 1) return { ...pagedSnapshot([]), load: async () => false };
      if (requests === 2) return pending;
      return pagedSnapshot([]);
    },
    cancel: async () => {}, release() {}, dispose() {},
  };
  const tab = new SearchTab(client as unknown as SearchClient);
  tab.suspend();
  await tab.resume();
  const refresh = tab.refreshLive(() => !tab.selectedCount());
  tab.firstVisibleRow = 161;
  tab.visibleRowCount = 25;
  tab.plainSelect(184);
  const source = tab.rows()!.current();
  expect(source.at(175).result).toBe(null);
  await Promise.resolve();
  finish(pagedSnapshot([]));
  await refresh;
  expect(tab.rows()?.peek(175)?.name).toBe("fictional-175.txt");
  expect(tab.hasSelected(184)).toBe(true);
  expect(tab.firstVisibleRow).toBe(161);
  expect(requests).toBe(3);
  tab.close();
});

test("a live refresh keeps the current page when a selection starts or the service times out", async () => {
  const page = fakeRows(2, new Set([0, 1]));
  let disposals = 0;
  const client = {
    query: async () => ({ ...pagedSnapshot([]), notice: "timeout", dispose() { disposals++; } }),
    dispose() {},
  };
  const tab = new SearchTab(client as unknown as SearchClient);
  tab.result.set(page);
  const refresh = tab.refreshLive(() => !tab.selectedCount());
  tab.pressRow(1, false, false);
  await refresh;
  expect(tab.hasSelected(1)).toBe(true);
  tab.clearSelection();
  await tab.refreshLive(() => true);
  expect(tab.rows()).toBe(page);
  expect(disposals).toBe(2);
  tab.close();
});

test("a live refresh keeps the last page through a lost connection, then replaces it on recovery", async () => {
  const calls: number[] = [];
  const responses = ["unreachable", null] as const;
  let queries = 0;
  const tab = new SearchTab({
    query: async () => ({ ...pagedSnapshot(calls), notice: responses[queries++] }),
    async cancel() {}, release() {}, dispose() {}, [Symbol.dispose]() {},
  });
  const previous = fakeRows(300, new Set([175]));
  tab.result.set(previous);
  tab.firstVisibleRow = 161;
  tab.visibleRowCount = 25;
  await tab.refreshLive(() => true);
  expect(tab.rows()).toBe(previous);
  expect(tab.firstVisibleRow).toBe(161);
  expect(tab.rows()?.peek(175)?.name).toBe("fictional-175.txt");
  await tab.refreshLive(() => true);
  expect(tab.rows()?.indexVersion).toBe("1:1");
  expect(tab.firstVisibleRow).toBe(161);
  expect(calls).toEqual([128]);
  expect(tab.error()).toBe("");
  tab.close();
});

test("a live refresh cannot repopulate a suspended tab and releases the pipe after cancellation", async () => {
  let finish!: (snapshot: SearchSnapshot) => void;
  const reply = new Promise<SearchSnapshot>(resolve => { finish = resolve; });
  const calls: string[] = [];
  const client = {
    query: () => reply,
    cancel: async () => { calls.push("cancel"); },
    release: () => { calls.push("release"); },
    dispose: () => { calls.push("dispose"); },
  };
  const tab = new SearchTab(client as unknown as SearchClient);
  tab.result.set(fakeRows(300, new Set([255])));
  tab.firstVisibleRow = 255;
  const refresh = tab.refreshLive(() => true);
  tab.pressRow(255, false, false);
  tab.suspend();
  tab.suspend();
  expect(calls).toEqual(["cancel"]);
  finish({ ...pagedSnapshot([]), dispose() { calls.push("discard"); } });
  await refresh;
  expect(tab.rows()).toBe(undefined);
  expect(tab.selectedCount()).toBe(0);
  expect(tab.firstVisibleRow).toBe(255);
  expect(tab.awaitingViewport()).toBe(true);
  expect(tab.canRefresh()).toBe(false);
  tab.close();
  expect(calls).toEqual(["cancel", "release", "discard", "dispose"]);
});

test("SearchRows peek and held listing never fetch a page", () => {
  const calls: number[] = [];
  const snapshot = pagedSnapshot(calls);
  const rows = new SearchRows(snapshot, message => { throw new Error(message); }, () => {});
  expect(rows.peek(5)?.name).toBe("fictional-5.txt");
  expect(rows.peek(200)).toBe(null);
  expect(rows.loadedCount).toBe(128);
  expect(rows.loadedIndices(3)).toEqual([0, 1, 2]);
  expect(rows.loadedRanges()).toEqual([{ start: 0, end: 128 }]);
  expect(calls).toEqual([]);
  rows.dispose();
});

test("re-selecting the current category refreshes with a reveal and keeps history unchanged", async () => {
  let queries = 0;
  let onQuery!: () => void;
  let queried = new Promise<void>(resolve => { onQuery = resolve; });
  const tab = new SearchTab({
    query: async () => {
      queries++;
      const snapshot = pagedSnapshot([]);
      onQuery();
      return snapshot;
    },
    async cancel() {}, release() {}, dispose() {}, [Symbol.dispose]() {},
  });
  tab.selectCategory("all");
  await queried;
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(queries).toBe(1);
  expect(tab.canBack()).toBe(false);
  expect(tab.reveal()).not.toBeNull();
  const firstReveal = tab.reveal();
  queried = new Promise<void>(resolve => { onQuery = resolve; });
  tab.selectCategory("all");
  await queried;
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(queries).toBe(2);
  expect(tab.canBack()).toBe(false);
  expect(tab.reveal()).not.toBe(firstReveal);
  expect(tab.reveal()).not.toBeNull();
  tab.close();
});

test("sorting clears the selection before replacement rows arrive", () => {
  const tab = new SearchTab();
  tab.result.set(fakeRows(3, new Set([0, 1, 2])));
  tab.plainSelect(1);
  tab.order("size");
  expect(tab.selectedCount()).toBe(0);
  expect(tab.selected()).toBe(-1);
  tab.close();
});

test("recycle bin defaults to deleted date descending independently of indexed sort", () => {
  const tab = new SearchTab({
    query: async () => pagedSnapshot([]),
    async cancel() {}, release() {}, dispose() {}, [Symbol.dispose]() {},
  });
  expect(tab.sort()).toEqual([{ column: "name", descending: false }]);
  tab.order("size");
  expect(tab.sort()).toEqual([{ column: "size", descending: false }]);
  tab.location.set({ category: "bin", text: "", source: null });
  expect(tab.sort()).toEqual([{ column: "modified", descending: true }]);
  tab.order("modified");
  expect(tab.sort()).toEqual([{ column: "modified", descending: false }]);
  tab.location.set({ category: "all", text: "", source: null });
  expect(tab.sort()).toEqual([{ column: "size", descending: false }]);
  tab.close();
});

test("base columns share the viewport by weight until their minimum widths", () => {
  const layout = new ResultColumns();
  const widths = (room: number) => {
    const { name, path, size, modified } = layout.fit(room).widths;
    return [name, path, size, modified];
  };
  expect(widths(940)).toEqual([310, 360, 110, 160]);
  expect(widths(1880)).toEqual([620, 720, 220, 320]);
  expect(widths(400)).toEqual([168, 112, 84, 132]);
  const [name, path, size, modified] = widths(600);
  expect(size).toBe(84);
  expect(modified).toBe(132);
  expect(Math.round(name + path)).toBe(384);
  expect(Math.round(name / path * 360)).toBe(310);
});

test("optional columns preserve readable names and paths before widening author and tag cells", () => {
  const layout = new ResultColumns(true);
  layout.hidden.set(["framerate"]);
  const total = (room: number) => {
    const { widths } = layout.fit(room);
    return layout.order().filter(key => !layout.hidden().includes(key)).reduce((sum, key) => sum + widths[key], 0);
  };
  const minimum = total(0);
  expect(total(minimum - 1)).toBe(minimum);
  expect(total(minimum)).toBe(minimum);
  const tight = layout.fit(minimum).widths;
  const middle = layout.fit(minimum + 24).widths;
  const ample = layout.fit(minimum + 96).widths;
  expect(tight.created).toBe(tight.modified);
  expect(middle.author).toBeGreaterThan(tight.author);
  expect(middle.name).toBe(tight.name);
  expect(middle.path).toBe(tight.path);
  expect(middle.tags).toBe(middle.author);
  expect(ample.tags).toBeGreaterThan(middle.tags);
  expect(ample.path).toBeGreaterThan(middle.path);
  expect(total(minimum + 96)).toBe(minimum + 96);
  layout.resize("name", tight.name + 32, 1068);
  const resized = layout.fit(1068).widths;
  expect(resized.name).toBe(tight.name + 32);
  expect(resized.path).toBe(tight.path - 32);
  expect(total(1068)).toBe(minimum);
  layout.hidden.set(["framerate", "author"]);
  expect(layout.fit(minimum).widths.tags).toBe(ample.tags);
});

test("resizing trades width with the next visible base column and keeps the new proportions", () => {
  const layout = new ResultColumns(true);
  layout.resize("path", 380, 940);
  const { name, path, size, modified } = layout.fit(940).widths;
  expect([name, path, size, modified]).toEqual([310, 380, 90, 160]);
  expect(layout.fit(1880).widths.size).toBe(180);
  layout.resize("path", 600, 940);
  expect(layout.fit(940).widths.size).toBe(84);
  layout.hidden.set(["path", "created", "length", "author", "tags", "dimensions", "framerate"]);
  layout.order.set(["name", "path", "modified", "size"]);
  expect(layout.neighbor("name")).toBe("modified");
  const before = layout.fit(1068).widths;
  layout.resize("name", before.name - 20, 1068);
  const after = layout.fit(1068).widths;
  expect(Math.round(after.modified - before.modified)).toBe(20);
  expect(Math.round(after.size - before.size)).toBe(0);
});

test("publishes a fetched page as a splice without changing the preceding snapshot", async () => {
  const calls: number[] = [];
  const snapshot = {
    count: 100_000, pageSize: 128, totalSize: null,
    row: (index: number) => ({ name: String(index), path: "", directory: false, icon: "file", snippetCount: 0, size: "0", modified: "", payload: null, indexedIdentity: null, binKey: null, created: null, details: null, nameHighlights: [], pathHighlights: [] }),
    load: async (index: number) => { calls.push(index); return true; },
    dispose() {}, [Symbol.dispose]() {},
    preview: () => [],
    indexVersion: "1:1", notice: null, propertyIndexDisabled: false,
  } satisfies SearchSnapshot;
  const rows = new SearchRows(snapshot, message => { throw new Error(message); }, () => { throw new Error("expired"); });
  const before = rows.current();
  expect(before.at(99_999).result).toBe(null);
  expect(before.at(99_998).result).toBe(null);
  await Promise.resolve();
  const after = rows.current();
  expect(calls).toEqual([99_968]);
  expect(after.spliceFrom(before)).toEqual([99_968, 32, 32]);
  expect(before.at(99_999).result).toBe(null);
  expect(after.at(99_999).result?.name).toBe("99999");
  rows.dispose();
});

test("an expired session asks for one fresh query while its cached page stays visible", async () => {
  const calls: number[] = [];
  let refreshes = 0;
  const snapshot = {
    count: 500, pageSize: 128, totalSize: null,
    row: (index: number) => ({ name: String(index), path: "", directory: false, icon: "file", snippetCount: 0, size: "0", modified: "", payload: null, indexedIdentity: null, binKey: null, created: null, details: null, nameHighlights: [], pathHighlights: [] }),
    load: async (index: number) => { calls.push(index); return false; },
    dispose() {}, [Symbol.dispose]() {},
    preview: () => [],
    indexVersion: "1:1", notice: null, propertyIndexDisabled: false,
  } satisfies SearchSnapshot;
  const rows = new SearchRows(snapshot, message => { throw new Error(message); }, () => { refreshes++; });
  const source = rows.current();
  source.at(128);
  source.at(256);
  await Promise.resolve();
  expect(source.at(384).result).toBe(null);
  expect(source.at(0).result?.name).toBe("0");
  expect(refreshes).toBe(1);
  expect(calls).toEqual([128, 256]);
  rows.dispose();
});
