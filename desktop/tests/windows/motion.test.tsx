import { expect, open, test } from "nsh/test";
import { windowsOptions } from "./window";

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
