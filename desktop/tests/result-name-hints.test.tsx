import { expect, open, test } from "nsh/test";
import type { RenameOutcome } from "cairn-native";
import { hasSelectedResult } from "./selection";
import { shellLayout } from "../lib/shell-layout";

test("scrolling results dismisses visible and pending path hints until a new hover", async () => {
  const parent = "C:\\fictional\\Engineering\\Desktop\\Search\\Test files\\Reference materials\\2026";
  const app = await open("./result-name-hints.tsx", {
    platform: "windows", width: 1280, height: 800, host: { params: { many: true, parent } }, clock: {},
  });
  const path = (row: number) => parent + "\\folder-" + row;
  const y = () => app.layout("id:result-name-7")!.y;
  await app.waitFor(path(7));
  const start = y();
  await app.hover(path(7));
  await app.waitUntil(() => app.count(path(7)) === 2);
  await app.scroll("id:results-table", 28);
  expect(y()).toBe(start - 28);
  expect(app.count(path(7))).toBe(1);
  await app.clock!.runFor(650);
  expect(app.count(path(7))).toBe(1);
  await app.hover(path(8));
  await app.waitUntil(() => app.count(path(8)) === 2);
  await app.scroll("id:results-table", 8);
  expect(y()).toBe(start - 36);
  expect(app.count(path(8))).toBe(1);
  await app.scroll("id:results-table", -8);
  await app.hover("id:column-name");
  await app.clock!.runFor(650);
  await app.hover(path(9));
  await app.clock!.runFor(100);
  await app.scroll("id:results-table", -28);
  await app.clock!.runFor(650);
  expect(y()).toBe(start);
  expect(app.count(path(9))).toBe(1);
});

test("fully visible result names and paths do not repeat on hover", async () => {
  const app = await open("./result-name-hints.tsx", { platform: "windows", width: 1280, height: 800, clock: {} });
  await app.waitFor("id:result-row-0");
  for (const column of ["name", "path"]) {
    const id = "id:result-" + column + "-0";
    const text = "text:" + app.accessibility(id)!.name;
    const count = app.count(text);
    await app.hover(id);
    await app.clock!.runFor(700);
    expect(app.count(text)).toBe(count);
  }
});

test("only truncated authors and tags show their full text on hover", async () => {
  const app = await open("./result-name-hints.tsx", {
    platform: "windows", width: 1280, height: 800, host: { params: { properties: true } }, clock: {},
  });
  await app.waitFor("id:result-author-0");
  for (const column of ["author", "tags"]) {
    for (const row of [0, 1]) {
      const id = "id:result-" + column + "-" + row;
      const text = "text:" + app.accessibility(id)!.name;
      expect(app.count(text)).toBe(1);
      await app.hover(id);
      await app.clock!.runFor(700);
      expect(app.count(text)).toBe(row === 0 ? 2 : 1);
    }
  }
});

test("renaming one result keeps the name hint on a namesake in another folder", async () => {
  const filename = "Engineering reference materials for desktop search and accessibility.pdf";
  const app = await open("./result-name-hints.tsx", {
    platform: "windows", width: 800, height: 600, clock: {}, host: { params: { filename } },
  });
  await app.rightClick("id:result-row-0");
  await app.press("role:menuitem[Rename]");
  await app.waitFor("id:rename-result");
  const name = "text:" + filename;
  const before = app.count(name);
  await app.hover("id:rename-result");
  await app.clock!.runFor(700);
  expect(app.count(name)).toBe(before);
  await app.hover("id:result-row-1");
  await app.clock!.runFor(700);
  expect(app.count(name)).toBe(before + 1);
  await app.keyboard.press("Escape");
  await app.waitFor("id:rename-result", { state: "gone" });
});

test("content preview follows hover, pin, Escape and the selected row", async () => {
  const app = await open("./result-name-hints.tsx", { platform: "windows", width: 1280, height: 800, clock: {},
    host: { params: { content: true, filename: "Windows 文件搜索使用指南与常见问题解答（中文修订版）.txt" } } });
  await app.waitFor("id:content-match-0");
  expect(app.layout("id:content-match-1")).toBeNull();
  const outside = "text:C:\\fictional\\archive";
  const name = app.layout("id:result-name-0")!;
  expect(name.x + name.width).toBeLessThan(app.layout("id:content-match-0")!.x);
  await app.hover("id:content-match-0");
  await app.clock!.runFor(220);
  await app.waitFor("id:content-preview");
  await app.hover("id:content-preview");
  await app.clock!.runFor(400);
  expect(app.layout("id:content-preview")).not.toBeNull();
  await app.hover(outside);
  await app.clock!.runFor(400);
  await app.waitFor("id:content-preview", { state: "gone" });
  await app.press("id:content-match-0");
  await app.hover(outside);
  await app.clock!.runFor(400);
  await app.waitFor("id:content-preview");
  await app.keyboard.press("Escape");
  await app.waitFor("id:content-preview", { state: "gone" });
  await app.press("id:result-row-0");
  await app.keyboard.press("alt+space");
  await app.waitFor("id:content-preview");
  await app.press(outside);
  await app.waitFor("id:content-preview", { state: "gone" });
});

test("toast limits keep one notice per operation and leave results available", async () => {
  const app = await open("./result-name-hints.tsx", { platform: "windows", width: 1280, height: 800,
    host: { params: { many: true } } });
  await app.press("id:result-row-0");
  await app.keyboard.press("ctrl+a");
  await app.waitFor("已达到选择上限");
  await app.keyboard.press("ctrl+a");
  expect(app.count("id:toast-selection-limit")).toBe(1);
  expect(app.accessibility("id:toast-selection-limit")?.role).toBe("status");
  await app.keyboard.press("ctrl+enter");
  await app.waitFor("未打开文件夹");
  expect(app.shows("id:toast-selection-limit")).toBe(true);
  expect(app.shows("id:result-row-0")).toBe(true);
  expect(app.shows("applied=0")).toBe(true);
});

test("toast for a degraded query keeps the listing and clears on recovery", async () => {
  const app = await open("./result-name-hints.tsx", { platform: "windows", width: 1280, height: 800,
    host: { params: { degraded: true } } });
  await app.waitFor("开启属性索引后才能按属性搜索");
  expect(app.shows("id:result-row-0")).toBe(true);
  await app.press("id:reload");
  await app.waitFor("id:results-reveal", { state: "gone" });
  expect(app.count("id:toast-property-index")).toBe(1);
  await app.press("id:reload");
  await app.waitFor("id:toast-property-index", { state: "gone" });
  expect(app.shows("id:result-row-0")).toBe(true);
});

for (const [category, query, message] of [
  ["all", "", "The index is empty. Check whether the scan has finished"],
  ["bin", "   ", "The Recycle Bin is empty"],
  ["bin", "report", "No matches. Clear the search to see all items"],
]) test("empty results distinguish " + message, async () => {
  const app = await open("./result-name-hints.tsx", { platform: "windows", width: 1280, height: 800,
    host: { params: { empty: true, category, query } } });
  await app.waitFor(message);
  expect(app.accessibility("id:empty-results")!.name).toBe(message);
  expect(app.layout("id:result-row-0")).toBeNull();
});

test("result notice replaces stale rows and recovers through the inline action", async () => {
  const app = await open("./result-name-hints.tsx", { platform: "windows", width: 1280, height: 800, clock: {},
    host: { params: { recovery: true, content: true } } });
  await app.waitFor("无法连接后台服务");
  expect(app.layout("id:result-row-0")).toBeNull();
  const body = app.layout("id:empty-results")!;
  const art = app.layout("id:empty-illustration")!;
  const checkLayout = () => {
    const message = app.layout("id:empty-message")!;
    const action = app.layout("id:result-retry")!;
    expect(Math.abs((art.y + action.y + action.height) / 2 - body.y - body.height / 2)).toBeLessThan(1);
    expect(Math.abs((message.x + action.x + action.width) / 2 - body.x - body.width / 2)).toBeLessThan(1);
    expect(action.x).toBeGreaterThan(message.x + message.width);
    expect(Math.abs(message.y + message.height / 2 - action.y - action.height / 2)).toBeLessThan(1);
  };
  checkLayout();
  expect(app.accessibility("id:result-retry")!.name).toBe("重新连接");
  await app.hover("id:result-retry");
  await app.clock!.runFor(600);
  await app.waitFor("text:重新连接");
  await app.press("id:result-retry");
  await app.waitFor("无法读取内容搜索状态");
  checkLayout();
  expect(app.accessibility("id:result-retry")!.name).toBe("刷新");
  await app.press("id:result-retry");
  await app.waitFor("id:result-row-0");
  expect(app.layout("id:empty-results")).toBeNull();
});

const results = (category: "all" | "bin", filename = "fictional-report.txt") => open("./result-name-hints.tsx", {
  platform: "windows", width: 1280, height: 800, host: { params: { category, filename } },
});

test("Delete does nothing when Ctrl has cleared the selection but kept focus", async () => {
  const app = await open("./result-name-hints.tsx", { platform: "windows", width: 1280, height: 800, clock: {} });
  await app.press("id:result-row-0");
  await app.keyboard.down("Control");
  for (const index of [1, 0, 1]) await app.press("id:result-row-" + index);
  await app.keyboard.up("Control");
  expect(hasSelectedResult(app.accessibility("id:results-table")!)).toBe(false);
  await app.keyboard.press("Delete");
  expect(app.shows("id:toast-action-trash")).toBe(false);
  await app.clock!.runFor(7000);
  expect(app.shows("applied=0")).toBe(true);
});

test("undo during row movement restores the original file and keeps the next selection", async () => {
  const app = await open("./result-name-hints.tsx", { platform: "windows", width: 1280, height: 800, clock: {} });
  await app.press("id:result-row-0");
  app.clock!.pause();
  await app.keyboard.press("Delete");
  await app.clock!.runFor(80);
  expect(app.accessibility("id:outcome")?.name).toBe("Rows 1");
  await app.press("id:result-row-0");
  await app.keyboard.press("Escape");
  await app.clock!.runFor(300);
  expect(app.accessibility("id:outcome")?.name).toBe("Rows 2");
  expect(app.shows("applied=0")).toBe(true);
  await app.keyboard.press("ctrl+c");
  await app.waitUntil(() => !!app.storage().fileCommands);
  expect(JSON.parse(app.storage().fileCommands)).toEqual([{ name: "writeText", data: "C:\\fictional\\archive\\fictional-report.txt" }]);
});

test("a delayed identity check cannot consume the undo period or revive a cancelled move", async () => {
  const app = await open("./result-name-hints.tsx", {
    platform: "windows", width: 1280, height: 800, host: { params: { hold: true } }, clock: {},
  });
  await app.press("id:result-row-0");
  await app.keyboard.press("Delete");
  await app.waitFor("id:toast-action-trash");
  await app.clock!.runFor(8000);
  expect(app.shows("applied=0")).toBe(true);
  await app.host.send("ready");
  await app.clock!.runFor(5000);
  await app.press("id:toast-action-trash");
  expect(app.accessibility("id:outcome")?.name).toBe("Rows 2");
  await app.press("id:result-row-1");
  await app.keyboard.press("Delete");
  await app.waitFor("id:toast-action-trash");
  await app.press("id:toast-action-trash");
  await app.host.send("ready");
  await app.clock!.runFor(7000);
  expect(app.shows("applied=0")).toBe(true);
});

test("a partly completed batch re-queries the remaining items and clears the old selection", async () => {
  const app = await open("./result-name-hints.tsx", {
    platform: "windows", width: 1280, height: 800, host: { params: { reject: "partial" } }, clock: {},
  });
  await app.press("id:result-row-0");
  await app.keyboard.press("ctrl+a");
  await app.keyboard.press("Delete");
  await app.waitFor("id:toast-action-trash");
  expect(app.accessibility("id:outcome")?.name).toBe("Rows 0");
  await app.clock!.runFor(6800);
  await app.waitFor("Access denied");
  await app.waitFor("id:result-row-0");
  expect(app.accessibility("id:outcome")?.name).toBe("Rows 1");
  expect(app.texts()).toContain("C:\\fictional\\archive");
  expect(hasSelectedResult(app.accessibility("id:results-table")!)).toBe(false);
});

test("only a double press on the same result opens it", async () => {
  const app = await open("./result-name-hints.tsx", {
    platform: "windows", width: 1280, height: 800, clock: {},
  });
  await app.press("id:result-row-0");
  expect(app.storage().fileCommands).toBeUndefined();
  await app.press("id:result-row-0");
  await app.waitUntil(() => !!app.storage().fileCommands);
  expect(JSON.parse(app.storage().fileCommands)).toEqual([{ name: "open", data: { path: "C:\\fictional\\draft\\fictional-report.txt", language: "en-US" } }]);
});

test("Ctrl or Shift double press adjusts selection without opening a result", async () => {
  const app = await open("./result-name-hints.tsx", {
    platform: "windows", width: 1280, height: 800, clock: {},
  });
  await app.keyboard.down("Control");
  await app.press("id:result-row-0");
  await app.press("id:result-row-0");
  await app.keyboard.up("Control");
  expect(app.storage().fileCommands).toBeUndefined();
  await app.keyboard.down("Shift");
  await app.press("id:result-row-1");
  await app.press("id:result-row-1");
  await app.keyboard.up("Shift");
  expect(app.storage().fileCommands).toBeUndefined();
});

test("copy feedback stays visible above a pending move and leaves undo available", async () => {
  const app = await open("./result-name-hints.tsx", {
    platform: "windows", width: 1280, height: 800, clock: {},
  });
  await app.press("id:result-row-0");
  await app.keyboard.press("Delete");
  await app.waitFor("id:toast-action-trash");
  await app.press("id:result-row-0");
  await app.keyboard.press("ctrl+c");
  await app.waitFor("id:toast-copy");
  await app.waitUntil(() => !!app.storage().fileCommands);
  expect(JSON.parse(app.storage().fileCommands)).toEqual([{ name: "writeText", data: "C:\\fictional\\archive\\fictional-report.txt" }]);
  await app.clock!.runFor(450);
  const copy = app.layout("id:toast-copy")!;
  const undo = app.layout("id:toast-trash")!;
  expect(app.layout("id:toast-stack")!.height).toBeGreaterThan(copy.height + undo.height);
  expect(app.accessibility("id:toast-close-copy")?.name).toBe("Dismiss notification");
  await app.press("id:toast-action-trash");
  await app.clock!.runFor(7000);
  expect(app.shows("applied=0")).toBe(true);
  expect(app.accessibility("id:outcome")?.name).toBe("Rows 2");
});

for (const reducedMotion of [false, true]) {
  test("only natural expiry releases one recycle request, including after duplicate Delete, reduced motion " + reducedMotion, async () => {
    const app = await open("./result-name-hints.tsx", {
      platform: "windows", width: 1280, height: 800, host: {}, clock: {}, reducedMotion,
    });
    await app.press("id:result-row-0");
    await app.keyboard.press("Delete");
    await app.waitFor("id:toast-action-trash");
    expect(app.accessibility("id:outcome")?.name).toBe("Rows 1");
    expect(app.texts()).not.toContain("C:\\fictional\\draft");
    await app.hover("id:toast-action-trash");
    await app.clock!.runFor(7000);
    expect(app.shows("applied=0")).toBe(true);
    await app.press("id:toast-action-trash");
    expect(app.accessibility("id:outcome")?.name).toBe("Rows 2");
    expect(app.texts()).toContain("C:\\fictional\\draft");
    await app.clock!.runFor(7000);
    expect(app.shows("applied=0")).toBe(true);
    await app.press("id:result-row-0");
    await app.keyboard.press("Delete");
    await app.waitFor("id:toast-action-trash");
    await app.keyboard.press("Delete");
    await app.clock!.runFor(5000);
    expect(app.shows("applied=0")).toBe(true);
    await app.clock!.runFor(1800);
    expect(app.shows("applied=1")).toBe(true);
    expect(app.shows("id:toast-action-trash")).toBe(false);
  });
}

test("closing the move notice preserves the remaining undo time and submits once", async () => {
  const app = await open("./result-name-hints.tsx", { platform: "windows", width: 1280, height: 800, clock: {} });
  await app.press("id:result-row-0");
  await app.keyboard.press("Delete");
  await app.waitFor("id:toast-close-trash");
  await app.clock!.runFor(3000);
  expect(app.accessibility("id:toast-close-trash")?.name).toBe("Dismiss notification");
  await app.press("id:toast-close-trash");
  await app.waitFor("id:toast-trash", { state: "gone" });
  expect(app.accessibility("id:outcome")?.name).toBe("Rows 1");
  await app.rightClick("id:result-row-0");
  expect(app.accessibility("role:menuitem[Delete]")?.description).toBe("Wait for the previous move to the Recycle Bin to finish.");
  await app.keyboard.press("Escape");
  await app.clock!.runFor(2000);
  expect(app.shows("applied=0")).toBe(true);
  await app.clock!.runFor(1800);
  expect(app.shows("applied=1")).toBe(true);
  await app.clock!.runFor(6500);
  expect(app.shows("applied=1")).toBe(true);
});

for (const reject of ["prepare", "move"] as const) {
  test("a rejected recycle request restores the original row at " + reject, async () => {
    const app = await open("./result-name-hints.tsx", {
      platform: "windows", width: 1280, height: 800, host: { params: { reject } }, clock: {},
    });
    await app.press("id:result-row-0");
    await app.keyboard.press("Delete");
    if (reject === "move") {
      await app.waitFor("id:toast-action-trash");
      expect(app.accessibility("id:outcome")?.name).toBe("Rows 1");
      await app.clock!.runFor(6500);
    }
    await app.waitFor(reject === "move" ? "Selection changed" : "Access denied");
    expect(app.accessibility("id:outcome")?.name).toBe("Rows 2");
    expect(app.texts()).toContain("C:\\fictional\\draft");
    await app.clock!.runFor(7000);
    expect(app.texts()).toContain(reject === "move" ? "applied=1" : "applied=0");
  });
}

test("F2 selects the stem and a rejected name stays editable", async () => {
  const app = await results("all", "𐐀.归档.txt");
  const name = app.layout("id:result-name-0")!;
  const path = app.layout("id:result-path-0")!;
  expect(path.y + path.height / 2).toBe(name.y + name.height / 2);
  const start = name.x;
  await app.press("id:result-row-0");
  await app.keyboard.press("F2");
  await app.waitFor("id:rename-result");
  expect(app.layout("id:rename-result")!.x + shellLayout.panelInset).toBe(start);
  await app.type("id:rename-result", "CON");
  expect(app.value("id:rename-result")).toBe("CON.txt");
  await app.keyboard.press("Enter");
  await app.waitFor("Windows reserves this name. Choose a different name.");
  expect(app.shows("id:toast-rename-1")).toBe(false);
  expect(app.accessibility("id:rename-error")).toMatchObject({
    role: "alert", name: "Windows reserves this name. Choose a different name.",
  });
  expect(app.shows("id:toast-action-rename-1")).toBe(false);
  expect(app.enabled("id:rename-result")).toBe(true);
  expect(app.value("id:rename-result")).toBe("CON.txt");
  await app.type("id:rename-result", "2");
  await app.waitFor("id:rename-error", { state: "gone" });
  expect(app.value("id:rename-result")).toBe("CON2.txt");
  expect(app.accessibility("id:rename-result")?.description ?? "").toBe("");
  await app.keyboard.press("Backspace");
  expect(app.value("id:rename-result")).toBe("CON.txt");
  await app.keyboard.press("Enter");
  await app.waitFor("id:rename-error");
  await app.keyboard.press("Escape");
  await app.waitFor("id:rename-result", { state: "gone" });
  await app.waitFor("id:rename-error", { state: "gone" });
});

test("a name conflict fits the hint and keeps the draft available for retry until Windows cancels", async () => {
  const message = "An item with this name already exists here. Choose another name.";
  let attempts = 0;
  const app = await open("./result-name-hints.tsx", {
    platform: "windows", width: 1280, height: 800,
    modules: { "cairn-native": {
      "Shell.rename": async (): Promise<RenameOutcome> =>
        attempts++ === 0 ? { kind: "operationFailed", message } : { kind: "cancelled" },
    } },
  });
  await app.press("id:result-row-0");
  await app.keyboard.press("F2");
  await app.type("id:rename-result", "report");
  await app.keyboard.press("Enter");
  await app.waitFor("id:rename-error");
  expect(app.accessibility("id:rename-error")).toMatchObject({ role: "alert", name: message });
  const hint = app.layout("id:rename-error")!;
  const text = app.layout("text:" + message)!;
  expect(text.x + text.width).toBeLessThanOrEqual(hint.x + hint.width);
  expect(text.y + text.height).toBeLessThanOrEqual(hint.y + hint.height);
  expect(app.accessibility("id:rename-result")?.description).toBe(message);
  expect(app.value("id:rename-result")).toBe("report.txt");
  await app.keyboard.press("Enter");
  await app.waitFor("id:rename-result", { state: "gone" });
  expect(app.shows("id:rename-error")).toBe(false);
  expect(app.shows("id:result-row-0")).toBe(true);
});

test("whole bin commands ask about all items and allow cancellation", async () => {
  const app = await results("bin");
  for (const [action, description, confirm] of [
    ["Restore all items", "All items will return to their original locations.", "Restore all"],
    ["Empty Recycle Bin", "This permanently deletes everything in the Recycle Bin. You can't undo this.", "Empty bin"],
  ]) {
    await app.rightClick("id:result-row-0");
    await app.press("role:menuitem[" + action + "]");
    await app.waitFor(description);
    expect(app.texts().includes(confirm)).toBe(true);
    await app.press("id:confirm-cancel");
    await app.waitFor("id:confirmation", { state: "gone" });
    await app.waitFor("applied=0");
  }
});

test("menu shortcuts sharing Enter cannot press each other", async () => {
  const app = await open("./result-name-hints.tsx", {
    platform: "windows", width: 1280, height: 800, clock: {}, host: { params: { category: "all" } },
    modules: { "cairn-native": { "DesktopShell.pressedShortcutKeys": ["Alt", "Enter"] } },
  });
  await app.rightClick("id:result-row-0");
  await app.waitFor("label:Alt+Enter");
  const fill = (chord: string) => app.viewStyle("id:key-fill-" + chord + "-Enter")!.opacity;
  await app.waitUntil(() => fill("Alt+Enter") === 1);
  expect(fill("Enter")).toBe(0);
  expect(fill("Ctrl+Enter")).toBe(0);
});

test("row context menu shows the shortcut beside each bound command", async () => {
  const app = await results("all");
  await app.rightClick("id:result-row-0");
  await app.waitFor("text:F2");
  const end = app.layout("label:F2")!;
  for (const label of ["F2", "Enter", "Del", "Ctrl+Enter", "Alt+Enter", "Ctrl+C", "Ctrl+Shift+N"]) {
    const hint = "label:" + label;
    expect(app.shows(hint)).toBe(true);
    const bounds = app.layout(hint)!;
    expect(bounds.clipped).toBe(false);
    expect(Math.abs(bounds.x + bounds.width - end.x - end.width)).toBeLessThan(1);
    for (const glyph of label.split("+")) expect(app.shows(hint + " >> text:" + glyph)).toBe(true);
  }
});
