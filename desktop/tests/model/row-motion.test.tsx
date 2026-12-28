import { AnimatedValue, signal } from "nsh";
import { expect, test } from "nsh/test";
import { createListRowMotion, createRowMotion } from "../../lib/ui/row-motion";

test("createRowMotion drives compositor translateY only for rows at or after the changed index", () => {
  const removed = signal<number | null>(null);
  const styleAt = createRowMotion(removed, (before, after) => {
    if (before === null && after !== null) return { index: after, direction: "remove" };
    if (before !== null && after === null) return { index: before, direction: "restore" };
    return null;
  });

  expect(styleAt(0)).toBeUndefined();
  expect(styleAt(1)).toBeUndefined();

  removed.set(1);
  expect(styleAt(0)).toBeUndefined();
  const removeStyle = styleAt(1);
  expect(styleAt(2)).toBe(removeStyle);
  expect(Array.isArray(removeStyle?.transform)).toBe(true);
  const removeTransform = removeStyle?.transform?.[0];
  expect(typeof removeTransform === "object" && removeTransform !== null && "translateY" in removeTransform && removeTransform.translateY instanceof AnimatedValue).toBe(true);
  expect(removeStyle?.opacity).toBeUndefined();

  removed.set(null);
  expect(styleAt(0)).toBeUndefined();
  const restoreStyle = styleAt(1);
  expect(restoreStyle).not.toBe(removeStyle);
  const restoreTransform = restoreStyle?.transform?.[0];
  expect(typeof restoreTransform === "object" && restoreTransform !== null && "translateY" in restoreTransform && restoreTransform.translateY instanceof AnimatedValue).toBe(true);
  expect(restoreStyle?.opacity).toBeUndefined();
});

test("createListRowMotion keeps an exiting slot during removal and smoothly retargets on undo", () => {
  type Item = { id: number };
  const items: Item[] = [{ id: 1 }, { id: 2 }, { id: 3 }];
  const pending = signal<Item | null>(null);
  const visible = () => {
    const p = pending();
    return p ? items.filter(item => item.id !== p.id) : items;
  };
  const list = createListRowMotion({
    all: () => items,
    visible,
    pending,
    same: (a, b) => a.id === b.id,
    rowHeight: 40,
    visibleRows: 6,
  });

  expect(list.entries()).toEqual([
    { item: items[0], exiting: false },
    { item: items[1], exiting: false },
    { item: items[2], exiting: false },
  ]);
  expect(list.height()).toBe(120);

  pending.set(items[0]);
  expect(list.entries()).toEqual([
    { item: items[0], exiting: true },
    { item: items[1], exiting: false },
    { item: items[2], exiting: false },
  ]);
  expect(list.height()).toBe(120);
  expect(list.rowStyle(list.entries()[0], 0)).toMatchObject({ height: 40, opacity: 1, overflow: "hidden", pointerEvents: "none" });

  pending.set(null);
  expect(list.entries()).toEqual([
    { item: items[0], exiting: false },
    { item: items[1], exiting: false },
    { item: items[2], exiting: false },
  ]);
  expect(list.height()).toBe(120);
  expect(list.rowStyle(list.entries()[0], 0)).toMatchObject({ height: 40, overflow: "hidden" });
});
