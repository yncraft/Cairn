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
