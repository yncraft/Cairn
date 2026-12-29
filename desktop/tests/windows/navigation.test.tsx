import { expect, open, test } from "nsh/test";
import { windowsOptions } from "./window";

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
