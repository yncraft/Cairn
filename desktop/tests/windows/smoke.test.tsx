import { expect, open, test } from "nsh/test";
import { shellLayout } from "../../lib/shell-layout";
import { hasSelectedResult } from "../selection";

const windowsOptions = { platform: "windows", width: 1280, height: 800, locale: "zh-CN" } as const;
const results = (category: "all" | "bin", filename = "fictional-report.txt") => open("../result-name-hints.tsx", {
  platform: "windows", width: 1280, height: 800, host: { params: { category, filename } },
});

test("tray restore hides and restores the exact vertical position after paging and partial scrolling", async () => {
  const app = await open("../search-window.tsx", { ...windowsOptions, host: { params: { tray: true } } });
  const window = app.window("main");
  const anchor = "id:result-row-175";
  await app.waitFor("id:result-row-0");
  await app.keyboard.press("down");
  await app.waitFor("id:selected-count");
  const table = app.layout("id:results-table")!;
  const first = app.layout("id:result-row-0")!;
  const pageSize = Math.floor((table.y + table.height - first.y) / first.height);
  for (let page = 1; page <= 8; page++) {
    await app.keyboard.press("pagedown");
    await app.waitUntil(() => app.layout("id:result-row-" + page * pageSize)?.clipped === false);
  }
  await app.waitFor(anchor);
  async function restoreAt(y: number) {
    await window.pressClose();
    await app.waitUntil(() => window.state()?.visible === false);
    expect(app.windowIds()).toContain("main");
    await app.waitFor(anchor, { state: "gone" });
    await app.host.send("tray", "show");
    await app.waitUntil(() => window.state()?.visible === true);
    await app.waitFor(anchor);
    expect(app.layout(anchor)!.y).toBe(y);
    expect(app.shows("id:selected-count")).toBe(false);
  }
  const paged = app.layout(anchor)!.y;
  await restoreAt(paged);
  await app.scroll("id:results-table", 11);
  await app.waitUntil(() => app.layout(anchor)!.y < paged);
  const partial = app.layout(anchor)!.y;
  await restoreAt(partial);
  await app.keyboard.press("ctrl+t");
  await app.waitFor("id:search-tab-2");
  await app.keyboard.press("ctrl+w");
  await app.waitFor(anchor);
  expect(app.layout(anchor)!.y).toBe(partial);
});

test("a restored horizontal scrollbar follows the table without resetting either axis", async () => {
  const app = await open("../search-window.tsx", {
    ...windowsOptions, storage: { preferences: JSON.stringify({ table: { hidden: ["framerate"] } }) },
  });
  const table = "id:results-table";
  const row = "id:result-row-10";
  const x = () => app.layout("id:column-modified")!.x;
  const y = () => app.layout(row)!.y;
  await app.waitFor(row);
  await app.waitFor("id:data-table-scrollbar");
  const start = { x: x(), y: y() };
  await app.scroll(table, 70);
  await app.wheel(table, { x: 44, y: 0 });
  await app.waitUntil(() => x() < start.x && y() < start.y);
  const scrolled = { x: x(), y: y() };
  await app.keyboard.press("ctrl+t");
  await app.waitFor("id:search-tab-2");
  await app.keyboard.press("ctrl+w");
  await app.waitFor(row);
  await app.waitFor("id:data-table-scrollbar");
  const bar = "label:Scrollbar >> nth=1";
  await app.hover(bar);
  expect({ x: x(), y: y() }).toEqual(scrolled);
  await app.press(row);
  await app.waitFor("id:selected-count");
  await app.drag(bar, { x: 34 });
  expect(app.shows("id:selected-count")).toBe(true);
  expect(x()).toBeLessThan(scrolled.x);
  expect(y()).toBe(scrolled.y);
});

test("the first tray command opens its destination while the main window is hidden", async () => {
  const app = await open("../search-window.tsx", { ...windowsOptions, host: { params: { tray: true } } });
  const window = app.window("main");
  await app.waitFor("id:result-row-0");
  for (const [command, control] of [["settings", "brand-index"], ["journal", "journal-filter"]] as const) {
    await window.pressClose();
    await app.waitUntil(() => window.state()?.visible === false);
    await app.host.send("tray", command);
    await app.waitFor("id:" + control);
    await app.keyboard.press("Escape");
    await app.waitFor("id:" + control, { state: "gone" });
  }
});

test("tray preferences take effect before the first search window opens", async () => {
  const app = await open("../search-window.tsx", {
    ...windowsOptions, host: { params: { tray: true, hidden: true } },
  });
  const main = app.window("main");
  expect(main.state()).toBeNull();
  await app.host.send("trayMenu", { display: "disconnected", x: 180, y: 180 });
  await app.waitFor("id:tray-theme");
  const tray = app.window("tray");
  const select = async (group: string, value: string) => {
    await app.hover("id:tray-" + group);
    const item = "id:tray-" + group + "-" + value;
    await app.waitFor(item);
    const row = app.layout(item)!;
    const bounds = tray.state()!.bounds;
    expect(row.x).toBeGreaterThanOrEqual(0);
    expect(row.x + row.width).toBeLessThanOrEqual(bounds.size.width);
    await app.press(item);
    await app.waitUntil(() => tray.state() == null);
    expect(main.state()).toBeNull();
  };
  await select("theme", "dark");
  await app.host.send("trayMenu", null);
  await app.waitFor("id:tray-language");
  await select("language", "en-US");
  await app.host.send("trayMenu", null);
  await app.waitFor("id:tray-search");
  expect(app.accessibility("id:tray-settings")?.name).toBe("Settings");
  expect(main.state()).toBeNull();
  await app.press("id:tray-search");
  await app.waitFor("id:search-input");
  expect(main.state()?.visible).toBe(true);
  expect(tray.state()).toBeNull();
  await app.press("id:brand-menu");
  await app.hover("id:brand-theme");
  await app.waitFor("id:brand-theme-dark");
  expect(app.accessibility("id:brand-theme-dark")?.checked).toBe("true");
  await app.hover("id:brand-language");
  await app.waitFor("id:brand-language-en-US");
  expect(app.accessibility("id:brand-language-en-US")?.checked).toBe("true");
  await app.press("id:brand-language-zh-CN");
  await main.pressClose();
  await app.waitUntil(() => main.state()?.visible === false);
  await app.host.send("trayMenu", null);
  await app.waitFor("id:tray-language");
  expect(app.accessibility("id:tray-settings")?.name).toBe("设置");
  await app.press("id:tray-language");
  await app.waitFor("id:tray-language-zh-CN");
  expect(app.accessibility("id:tray-language-zh-CN")?.checked).toBe("true");
});

test("the tray menu can be dismissed or used without showing the hidden search window first", async () => {
  const app = await open("../search-window.tsx", {
    ...windowsOptions, host: { params: { tray: true } }, storage: { preferences: JSON.stringify({ language: "en-US" }) },
  });
  const main = app.window("main");
  const tray = app.window("tray");
  await app.waitFor("id:result-row-0");
  await main.pressClose();
  await app.waitUntil(() => main.state()?.visible === false);
  const openTray = async () => {
    await app.host.send("trayMenu", null);
    await app.waitFor("id:tray-search");
    expect(tray.state()?.focused).toBe(true);
    expect(main.state()?.visible).toBe(false);
    expect(app.menu()).toBeNull();
    expect(app.layout("id:tray-show")!.y).toBeGreaterThanOrEqual(0);
    const last = app.layout("id:tray-exit")!;
    expect(last.y + last.height).toBeLessThanOrEqual(tray.state()!.bounds.size.height);
    for (const id of ["show", "search", "settings", "journal", "theme", "language", "close", "update", "exit"]) {
      expect(app.accessibility("id:tray-" + id)?.role).toBe("menuitem");
    }
  };
  await openTray();
  await app.keyboard.press("End");
  await app.keyboard.press("ArrowUp");
  await app.keyboard.press("ArrowUp");
  await app.keyboard.press("ArrowRight");
  await app.waitFor("id:tray-close-tray");
  await app.keyboard.press("Escape");
  await app.waitFor("id:tray-close-tray", { state: "gone" });
  expect(tray.state()?.focused).toBe(true);
  await app.keyboard.press("Escape");
  await app.waitUntil(() => tray.state() === null);
  expect(main.state()?.visible).toBe(false);
  await openTray();
  const trayWidth = app.layout("id:tray-show")!.width;
  await app.press("id:tray-close");
  await app.waitFor("id:tray-close-exit");
  expect(app.accessibility("id:tray-close-tray")).toMatchObject({ role: "menuitemradio", checked: "true" });
  await app.press("id:tray-close-exit");
  await app.waitUntil(() => tray.state() === null);
  await openTray();
  expect(app.layout("id:tray-show")!.width).toBe(trayWidth);
  await app.press("id:tray-close");
  await app.waitFor("id:tray-close-tray");
  expect(app.accessibility("id:tray-close-exit")?.checked).toBe("true");
  await app.press("id:tray-close-tray");
  await app.waitUntil(() => tray.state() === null);
  await openTray();
  await app.press("id:tray-settings");
  await app.waitFor("id:brand-index");
  expect(tray.state()).toBeNull();
  await app.keyboard.press("Escape");
  await app.waitFor("id:brand-index", { state: "gone" });
  await main.pressClose();
  await app.waitUntil(() => main.state()?.visible === false);
  await openTray();
  await app.keyboard.press("Home");
  await app.keyboard.press("ArrowDown");
  await app.keyboard.press("ArrowDown");
  await app.keyboard.press("ArrowDown");
  await app.keyboard.press("Enter");
  await app.waitFor("id:journal-filter");
  expect(tray.state()).toBeNull();
});

test("a result count change preserves a partially scrolled row on Windows", async () => {
  const app = await open("../result-name-hints.tsx", { ...windowsOptions, host: { params: { many: true } } });
  const anchor = "id:result-row-7";
  await app.waitFor(anchor);
  const start = app.layout(anchor)!.y;
  const distance = 61;
  await app.scroll("id:results-table", distance);
  await app.waitUntil(() => Math.abs(start - app.layout(anchor)!.y - distance) < 1);
  const y = app.layout(anchor)!.y;
  for (const count of [300, 330]) {
    await app.host.send("rowCount", count);
    await app.waitFor("label:Rows " + count);
    expect(app.layout(anchor)!.y).toBe(y);
  }
});

for (const [language, excludeHidden] of [
  ["zh-CN", "排除隐藏文件"],
  ["en-US", "Exclude hidden files"],
] as const) {
  test("the search field exposes its edit commands in " + language, async () => {
    const app = await open("../search-window.tsx", {
      ...windowsOptions, storage: { preferences: JSON.stringify({ language }) },
    });
    await app.waitFor("id:result-row-0");
    expect(app.shows("id:toast-close-hotkey")).toBe(false);
    await app.keyboard.press("x");
    expect(app.value("id:search-input")).toBe("x");
    const option = "role:menuitemcheckbox[" + excludeHidden + "]";
    await app.rightClick("id:search-input");
    await app.waitFor(option);
    expect(app.menu()).toBeNull();
    const menu = app.layout("role:menu")!;
    expect(menu.width).toBe(shellLayout.menuWidth.search);
    expect(app.accessibility(option)?.checked).toBe("false");
    await app.press(option);
    await app.waitFor(option, { state: "gone" });
    await app.rightClick("id:search-input");
    await app.waitFor(option);
    expect(app.accessibility(option)?.checked).toBe("true");
    const checked = app.layout("role:menu")!;
    expect(checked.width).toBe(menu.width);
    expect(checked.height).toBe(menu.height);
    await app.keyboard.press("Escape");
    await app.waitFor(option, { state: "gone" });
    expect(app.value("id:search-input")).toBe("x");
    await app.rightClick("id:scope-select");
    await app.waitFor("id:scope-manage");
  });
}

test("search editing keeps native history and selection across menu focus changes", async () => {
  const app = await open("../search-window.tsx", {
    ...windowsOptions, storage: { preferences: JSON.stringify({ language: "en-US" }) },
  });
  const field = "id:search-input";
  await app.waitFor(field);
  const choose = async (label: string) => {
    const item = "role:menuitem[" + label + "]";
    await app.rightClick(field);
    await app.waitFor(item);
    await app.press(item);
    await app.waitFor(item, { state: "gone" });
  };
  await app.keyboard.press("x");
  await choose("Undo");
  expect(app.value(field)).toBe("");
  await choose("Redo");
  expect(app.value(field)).toBe("x");
  await choose("Select all");
  await app.keyboard.press("y");
  expect(app.value(field)).toBe("y");
  await app.keyboard.press("shift+f10");
  await app.waitFor("role:menuitem[Undo]");
  await app.keyboard.press("Escape");
  await app.waitFor("role:menu", { state: "gone" });
  await app.keyboard.press("z");
  expect(app.value(field)).toBe("yz");
  await app.keyboard.press("ctrl+f");
  await app.keyboard.press("alt+p");
  await app.keyboard.press("shift+f10");
  await app.waitFor("role:menuitem[Copy]");
  expect(app.enabled("role:menuitem[Copy]")).toBe(true);
  await app.keyboard.press("Escape");
  await app.waitFor("role:menu", { state: "gone" });
  await app.keyboard.press("q");
  expect(app.value(field)).toBe("q");
  await choose("Clear search");
  expect(app.value(field)).toBe("");
});

test("the search menu preserves a partial selection and routes clipboard commands to the editor", async () => {
  const app = await open("../search-window.tsx", {
    ...windowsOptions, host: { params: { recordEdits: true } },
    storage: { preferences: JSON.stringify({ language: "en-US" }) },
  });
  const field = "id:search-input";
  await app.waitFor(field);
  await app.type(field, "cairn");
  await app.rightClick(field);
  await app.waitFor("role:menuitem[Cut]");
  expect(app.accessibility("role:menuitem[Cut]")?.disabled).toBe(true);
  expect(app.accessibility("role:menuitem[Copy]")?.disabled).toBe(true);
  await app.keyboard.press("Escape");
  await app.waitFor("role:menu", { state: "gone" });
  await app.keyboard.press("shift+left");
  await app.keyboard.press("shift+left");
  for (const [label, role] of [["Copy", "copy"], ["Cut", "cut"], ["Paste", "paste"]]) {
    const item = "role:menuitem[" + label + "]";
    await app.rightClick(field);
    await app.waitFor(item);
    // The RichEdit selection event can arrive after the menu mounts (longbridge/nsh#8716).
    await app.waitUntil(() => app.enabled(item));
    await app.press(item);
    await app.waitUntil(() => app.storage().edit === role);
    await app.waitFor(item, { state: "gone" });
  }
  await app.keyboard.press("x");
  expect(app.value(field)).toBe("caix");
});

test("the search window routes file commands to the selected directory", async () => {
  const app = await open("../search-window.tsx", {
    ...windowsOptions,
    storage: { preferences: JSON.stringify({ language: "zh-CN" }) },
  });
  await app.waitFor("id:result-row-0");
  await app.press("id:result-row-0");
  expect(app.storage().fileCommands).toBeUndefined();
  for (const key of ["Enter", "ctrl+enter", "alt+enter"]) await app.keyboard.press(key);
  const path = "C:\\Workspace\\Cairn";
  await app.waitUntil(() => !!app.storage().fileCommands && JSON.parse(app.storage().fileCommands).length >= 3);
  expect(JSON.parse(app.storage().fileCommands)).toEqual([
    { name: "open", data: { path, language: "zh-CN" } },
    { name: "reveal", data: path },
    { name: "properties", data: path },
  ]);
});

test("the folder toolbar restores text selection on keyboard return", async () => {
  const app = await open("../management-dialogs.tsx", { ...windowsOptions, clock: {} });
  await app.press("id:folders");
  await app.waitFor("id:rescan-1");
  expect(app.enabled("id:folder-add")).toBe(false);
  await app.keyboard.press("Shift+Tab");
  await app.waitFor("text:选择要索引的文件夹");
  await app.keyboard.press("Tab");
  expect(app.value("id:folder-path")).toBe("");
  await app.type("id:folder-path", "C:\\Projects");
  expect(app.enabled("id:folder-add")).toBe(true);
  await app.keyboard.press("Tab");
  await app.keyboard.press("Shift+Tab");
  await app.keyboard.press("Backspace");
  expect(app.value("id:folder-path")).toBe("");
  expect(app.enabled("id:folder-add")).toBe(false);
  await app.keyboard.press("Escape");
  await app.waitFor("id:folder-path", { state: "gone" });
  expect(app.shows("id:folders")).toBe(true);
});

for (const reducedMotion of [false, true]) {
  test("match press feedback respects reduced motion " + reducedMotion, async () => {
    const app = await open("../interaction-states.tsx", { ...windowsOptions, clock: {}, reducedMotion });
    const button = "id:match-case";
    const rest = app.layout(button)!;
    const fill = () => app.viewStyle(button)?.backgroundColor;
    await app.hover(button);
    const hover = fill();
    app.clock!.pause();
    await app.dragAndHold(button, { y: 1 });
    expect(app.accessibility(button)?.selected).toBe(false);
    const down = await app.screenshot();
    await app.clock!.runFor(120);
    const pressed = fill();
    expect(pressed).not.toEqual(hover);
    expect(app.layout(button)).toEqual(rest);
    const held = await app.screenshot();
    expect(down.length === held.length && down.every((byte, i) => byte === held[i])).toBe(reducedMotion);
    await app.drop();
    expect(app.accessibility(button)?.selected).toBe(true);
    expect(fill()).not.toEqual(pressed);
    expect(app.layout(button)).toEqual(rest);
    await app.press(button);
    expect(app.accessibility(button)?.selected).toBe(false);
  });

  test("folder rows move only when motion is enabled and return on undo, reduced motion " + reducedMotion, async () => {
    const app = await open("../management-dialogs.tsx", {
      ...windowsOptions, reducedMotion,
      host: { params: { removable: true, sourceCount: 3 } }, clock: {},
    });
    await app.press("id:folders");
    await app.waitUntil(() => app.enabled("id:remove-1"));
    const y = () => app.layout("id:folder-source-2")!.y;
    async function firstFrames() {
      const frames: number[] = [];
      for (let i = 0; i < 5; i++) {
        await app.clock!.runFor(16);
        frames.push(y());
      }
      return frames;
    }
    const original = y();
    app.clock!.pause();
    await app.press("id:remove-1");
    expect(app.shows("id:folder-source-1")).toBe(false);
    const removal = await firstFrames();
    await app.clock!.runFor(200);
    const settled = y();
    expect(settled).toBeLessThan(original);
    await app.press("id:toast-action-remove-source");
    expect(app.shows("id:folder-source-1")).toBe(true);
    const restoration = await firstFrames();
    await app.clock!.runFor(200);
    expect(y()).toBe(original);
    if (reducedMotion) {
      expect(removal.every(position => position === settled)).toBe(true);
      expect(restoration.every(position => position === original)).toBe(true);
    } else {
      expect(removal.at(-1)!).toBeLessThan(original);
      expect(removal.at(-1)!).toBeGreaterThan(settled);
      expect(restoration.at(-1)!).toBeGreaterThan(settled);
      expect(restoration.at(-1)!).toBeLessThan(original);
      expect(removal).toEqual(removal.toSorted((a, b) => b - a));
      expect(restoration).toEqual(restoration.toSorted((a, b) => a - b));
    }
  });
}

test("Delete offers undo for the exact selection and Escape cancels it", async () => {
  const app = await results("all");
  await app.press("id:result-row-0");
  await app.keyboard.press("Delete");
  await app.waitFor("id:toast-action-trash");
  expect(app.shows("id:confirmation")).toBe(false);
  expect(app.texts()).toContain("Moving to the Recycle Bin");
  expect(app.texts()).toContain("fictional-report.txt");
  expect(app.texts()).toContain("Undo");
  expect(app.accessibility("id:outcome")?.name).toBe("Rows 1");
  await app.keyboard.press("Escape");
  await app.waitFor("id:toast-trash", { state: "gone" });
  await app.waitFor("applied=0");
  expect(app.accessibility("id:outcome")?.name).toBe("Rows 2");
  await app.keyboard.press("ctrl+a");
  await app.keyboard.press("Delete");
  await app.waitFor("id:toast-action-trash");
  const title = app.texts().find(text => text.startsWith("Moving "))?.replace(/[\u2068\u2069]/g, "");
  expect(title).toBe("Moving 2 items to the Recycle Bin");
  expect(app.accessibility("id:outcome")?.name).toBe("Rows 0");
  await app.press("id:toast-action-trash");
  await app.waitFor("id:toast-trash", { state: "gone" });
  await app.waitFor("applied=0");
});

test("permanent removal names the selection and requires confirmation", async () => {
  const app = await results("bin");
  await app.press("id:result-row-0");
  await app.keyboard.press("Delete");
  await app.waitFor("id:confirmation");
  const single = app.accessibility("id:confirm-title")!;
  expect(single.name?.replace(/[\u2068\u2069]/g, "")).toBe("Delete “fictional-report.txt” permanently?");
  expect(single.description).toBe("C:\\fictional\\draft");
  expect(app.texts()).toContain("You can't restore this item after deletion.");
  await app.keyboard.press("Escape");
  await app.waitFor("id:confirmation", { state: "gone" });
  await app.waitFor("applied=0");
  await app.keyboard.press("ctrl+a");
  await app.keyboard.press("Delete");
  await app.waitFor("id:confirmation");
  const title = app.texts().find(text => text.startsWith("Delete "))?.replace(/[\u2068\u2069]/g, "");
  expect(title).toBe("Delete 2 items permanently?");
  expect(app.accessibility("id:confirm-title")?.description ?? "").toBe("");
  await app.keyboard.press("Enter");
  await app.waitFor("applied=1");
  await app.waitFor("id:confirmation", { state: "gone" });
});

test("only truncated confirmation titles show their full text without moving the actions", async () => {
  const openTitle = async (filename: string) => {
    const app = await open("../result-name-hints.tsx", {
      ...windowsOptions, clock: {}, host: { params: { category: "bin", filename } },
    });
    await app.waitFor("id:result-row-0");
    await app.press("id:result-row-0");
    await app.keyboard.press("Delete");
    await app.waitFor("id:confirm-title");
    return app;
  };
  const positions = (app: Awaited<ReturnType<typeof openTitle>>) =>
    ["confirmation", "confirm-title", "confirm-action", "confirm-cancel"].map(id => {
      const { x, y, width, height } = app.layout("id:" + id)!;
      return { x, y, width, height };
    });
  const hint = "id:confirm-title-hint";
  const short = await openTitle("engineering-April.doc");
  const baseline = positions(short);
  await short.hover("id:confirm-title");
  await short.clock!.runFor(750);
  expect(short.shows(hint)).toBe(false);
  await short.keyboard.press("Tab");
  await short.keyboard.press("Enter");
  await short.waitFor("id:confirmation", { state: "gone" });
  expect(short.shows("applied=0")).toBe(true);

  for (const filename of ["engineering-April-quarterly.docx", "A".repeat(120) + "Lake" + "D".repeat(120) + ".pdf"]) {
    const app = await openTitle(filename);
    expect(positions(app)).toEqual(baseline);
    const title = app.accessibility("id:confirm-title")!;
    expect(title.name?.replace(/[\u2068\u2069]/g, "")).toBe("Delete “" + filename + "” permanently?");
    expect(title.description).toBe("C:\\fictional\\draft");
    expect(app.shows(hint)).toBe(false);
    await app.keyboard.press("shift+tab");
    await app.waitFor(hint);
    expect(app.accessibility(hint)?.name).toBe(filename);
    const tip = app.layout(hint)!;
    expect(tip.y + tip.height).toBeLessThanOrEqual(baseline[1].y);
    expect(tip.x).toBeGreaterThanOrEqual(0);
    expect(tip.x + tip.width).toBeLessThanOrEqual(windowsOptions.width);
    await app.keyboard.press("Tab");
    await app.waitFor(hint, { state: "gone" });
    await app.hover("id:confirm-title");
    await app.clock!.runFor(750);
    expect(app.accessibility(hint)?.name).toBe(filename);
    expect(positions(app)).toEqual(baseline);
    await app.keyboard.press("Escape");
    await app.waitFor("id:confirmation", { state: "gone" });
    expect(app.shows("applied=0")).toBe(true);
  }
});

test("Tab moves the default action to Cancel without moving either button", async () => {
  const app = await results("bin");
  await app.press("id:result-row-0");
  await app.keyboard.press("Delete");
  await app.waitFor("id:confirmation");
  const buttons = () => ["id:confirm-action", "id:confirm-cancel"].map(id => app.layout(id));
  const before = buttons();
  await app.keyboard.press("Tab");
  expect(buttons()).toEqual(before);
  await app.keyboard.press("Enter");
  await app.waitFor("id:confirmation", { state: "gone" });
  await app.waitFor("applied=0");
});

for (const category of ["all", "bin"] as const) test("a click below the final result clears its selection in " + category, async () => {
  const app = await results(category);
  await app.waitFor(category === "bin" ? "Original location" : "Location");
  const selected = () => hasSelectedResult(app.accessibility("id:results-table")!);
  await app.press("id:result-row-1");
  expect(selected()).toBe(true);
  await app.drag("id:results-table", { x: 0, y: 0 });
  expect(selected()).toBe(false);
});

test("IME composition suspends global shortcuts and commits or cancels the query", async () => {
  const app = await open("./ime-composition.tsx", { platform: "windows", width: 500, height: 300 });
  await app.waitFor("id:ime-input");
  await app.compose("id:ime-input", "Cairn");
  await app.waitFor("text:mode:composing");
  expect(app.shows("text:value:<empty>")).toBe(true);
  await app.keyboard.press("ctrl+t");
  expect(app.shows("text:tabs:0")).toBe(true);
  await app.keyboard.press("Enter");
  await app.waitFor("text:value:Cairn");
  await app.waitFor("text:mode:query");
  await app.keyboard.press("ctrl+t");
  await app.waitFor("text:tabs:1");
  await app.compose("id:ime-input", "husky");
  await app.waitFor("text:mode:composing");
  await app.keyboard.press("Escape");
  await app.waitFor("text:mode:query");
  expect(app.shows("text:value:Cairn")).toBe(true);
  await app.keyboard.press("ctrl+t");
  await app.waitFor("text:tabs:2");
});
