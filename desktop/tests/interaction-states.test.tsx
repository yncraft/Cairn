import { expect, open, test } from "nsh/test";

const options = { platform: "windows", width: 1280, height: 800, locale: "zh-CN", clock: {} } as const;

test("saving keeps its size, name and neighbour while suppressing repeated activations", async () => {
  const app = await open("./interaction-states.tsx", options);
  const button = "id:apply";
  const width = app.layout(button)!.width;
  const next = app.layout("id:other")!.x;
  const name = app.accessibility(button)?.name;
  expect(name).toBe("保存工作区设置");
  await app.press(button);
  await app.press(button);
  for (const delta of [90, 380, 800, 1900]) {
    await app.clock!.runFor(delta);
    expect(app.layout(button)!.width).toBe(width);
    expect(app.layout("id:other")!.x).toBe(next);
    expect(app.accessibility(button)?.name).toBe(name);
  }
  expect(app.texts()).toContain("1");
  expect(app.texts()).toContain("保存工作区设置");
  expect(app.accessibility(button)?.busy).toBe(false);
});

test("async buttons hide the spinner for fast work and keep width through the check", async () => {
  const app = await open("./interaction-states.tsx", options);
  await app.waitFor("id:async-action");
  const width = app.layout("id:async-action")!.width;
  app.clock!.pause();
  await app.press("id:async-action");
  expect(app.accessibility("id:async-action")?.busy).toBe(true);
  await app.clock!.runFor(40);
  expect(app.shows("id:async-action >> id:action-mark-spinner")).toBe(false);
  expect(app.layout("id:async-action")!.width).toBe(width);
  await app.clock!.runFor(100);
  expect(app.shows("id:async-action >> id:action-mark-check")).toBe(true);
  expect(app.layout("id:async-action")!.width).toBe(width);
  await app.clock!.runFor(1400);
  expect(app.shows("id:async-action >> id:action-mark-check")).toBe(false);
  expect(app.texts()).toContain("保存");
  expect(app.layout("id:async-action")!.width).toBe(width);
});

test("slow actions replace the label with a spinner and hold it through completion", async () => {
  const app = await open("./interaction-states.tsx", options);
  const button = app.layout("id:async-slow")!;
  app.clock!.pause();
  await app.press("id:async-slow");
  expect(app.accessibility("id:async-slow")?.busy).toBe(true);
  await app.clock!.runFor(80);
  expect(app.texts()).toContain("慢保存");
  expect(app.shows("id:async-slow >> id:action-mark-spinner")).toBe(false);
  await app.clock!.runFor(160);
  expect(app.layout("id:async-slow")).toEqual(button);
  expect(app.shows("id:async-slow >> id:action-mark-spinner")).toBe(true);
  expect(app.texts()).not.toContain("慢保存");
  expect(app.accessibility("id:async-slow")?.name).toBe("慢保存");
  await app.host.send("finish", null);
  await app.clock!.runFor(200);
  expect(app.texts()).not.toContain("慢保存");
  await app.clock!.runFor(500);
  expect(app.shows("id:async-slow >> id:action-mark-check")).toBe(true);
  await app.clock!.runFor(1400);
  expect(app.texts()).toContain("慢保存");
  expect(app.layout("id:async-slow")).toEqual(button);
});

test("failed async work restores the label without a success check", async () => {
  const app = await open("./interaction-states.tsx", options);
  app.clock!.pause();
  await app.press("id:async-fail");
  expect(app.accessibility("id:async-fail")?.busy).toBe(true);
  await app.clock!.runFor(60);
  expect(app.accessibility("id:async-fail")?.busy).toBe(false);
  expect(app.shows("id:async-fail >> id:action-mark-check")).toBe(false);
  expect(app.texts()).toContain("失败");
  await app.clock!.runFor(140);
  expect(app.shows("id:async-fail >> id:action-mark-check")).toBe(false);
  expect(app.texts()).toContain("失败");
});

test("plain async buttons do not keep a success check", async () => {
  const app = await open("./interaction-states.tsx", options);
  app.clock!.pause();
  await app.press("id:async-plain");
  expect(app.accessibility("id:async-plain")?.busy).toBe(true);
  await app.clock!.runFor(60);
  expect(app.accessibility("id:async-plain")?.busy).toBe(false);
  expect(app.shows("id:async-plain >> id:action-mark-check")).toBe(false);
  expect(app.texts()).toContain("普通");
  await app.clock!.runFor(140);
  expect(app.shows("id:async-plain >> id:action-mark-check")).toBe(false);
});

test("disabled and busy icon buttons stay put", async () => {
  const app = await open("./interaction-states.tsx", options);
  const busyIcon = app.layout("id:busy-icon")!;
  expect(app.enabled("id:disabled-icon")).toBe(false);
  await expect(app.press("id:disabled-icon")).rejects.toThrow();
  expect(app.texts("id:disabled-presses")).toEqual(["0"]);
  app.clock!.pause();
  await app.press("id:async-slow");
  await app.clock!.runFor(140);
  expect(app.accessibility("id:busy-icon")?.busy).toBe(true);
  expect(app.shows("id:busy-icon >> id:action-mark-spinner")).toBe(true);
  expect(app.layout("id:busy-icon")).toEqual(busyIcon);
  await app.host.send("finish", null);
});

test("dragging out of a match button cancels the press without changing the selection", async () => {
  const app = await open("./interaction-states.tsx", options);
  const button = "id:match-case";
  const rest = app.layout(button)!;
  for (const selected of [false, true]) {
    await app.drag(button, { y: -rest.height * 2 });
    expect(app.accessibility(button)?.selected).toBe(selected);
    expect(app.layout(button)).toEqual(rest);
    await app.press(button);
    expect(app.accessibility(button)?.selected).toBe(!selected);
  }
});

test("pressing again during release restores the unselected match state", async () => {
  const app = await open("./interaction-states.tsx", options);
  const button = "id:match-case";
  app.clock!.pause();
  await app.hover(button);
  const rest = app.layout(button)!;
  const hover = app.viewStyle(button)?.backgroundColor;
  await app.dragAndHold(button, { y: 1 });
  await app.clock!.runFor(100);
  await app.drop();
  expect(app.accessibility(button)?.selected).toBe(true);
  expect(app.viewStyle(button)?.backgroundColor).not.toEqual(hover);
  await app.clock!.runFor(60);
  await app.press(button);
  expect(app.accessibility(button)?.selected).toBe(false);
  await app.clock!.runFor(300);
  expect(app.viewStyle(button)?.backgroundColor).toEqual(hover);
  expect(app.layout(button)).toEqual(rest);
});
