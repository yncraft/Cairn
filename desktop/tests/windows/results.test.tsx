import { expect, open, test } from "nsh/test";
import { windowsOptions } from "./window";
import { hasSelectedResult } from "../selection";

const results = (category: "all" | "bin", filename = "fictional-report.txt") => open("../result-name-hints.tsx", {
  platform: "windows", width: 1280, height: 800, host: { params: { category, filename } },
});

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
