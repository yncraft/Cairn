import { expect, open, test } from "nsh/test";
import { windowsOptions } from "./window";
import { hasSelectedResult } from "../selection";

const results = (category: "all" | "bin", filename = "fictional-report.txt") => open("../result-name-hints.tsx", {
  platform: "windows", width: 1280, height: 800, host: { params: { category, filename } },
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
