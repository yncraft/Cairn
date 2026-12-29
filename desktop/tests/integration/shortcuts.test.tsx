import { expect, test } from "nsh/test";
import { openApp } from "./harness";

const field = "id:search-input";

test("keyboard focus hints, tooltips, and modal shortcut isolation", async () => {
  const app = await openApp({ clock: {} });
  await app.waitFor(field);
  expect(app.shows("id:search-shortcut")).toBe(false);
  await app.keyboard.press("Tab");
  await app.waitFor("id:search-shortcut");
  await app.keyboard.press("ctrl+f");
  await app.waitFor("id:search-shortcut", { state: "gone" });
  await app.type(field, "Cairn");
  await app.keyboard.press("Tab");
  expect(app.shows("id:search-shortcut")).toBe(false);
  await app.keyboard.press("ctrl+f");
  await app.keyboard.press("Backspace");
  expect(app.value(field)).toBe("");

  await app.hover("id:refresh-results");
  await app.clock!.runFor(600);
  await app.waitFor("text:刷新");
  await app.hover("id:match-case");
  await app.clock!.runFor(600);
  await app.waitFor("Ctrl+I");
  await app.hover("id:sidebar-toggle");
  await app.clock!.runFor(600);
  await app.waitFor("Ctrl+\\");
  const trigger = app.layout("id:sidebar-toggle")!;
  const shortcut = app.layout("label:Ctrl+\\")!;
  for (const glyph of ["Ctrl", "+", "\\"]) {
    const key = app.layout("text:" + glyph)!;
    expect(key.x).toBeGreaterThanOrEqual(shortcut.x);
    expect(key.x + key.width).toBeLessThanOrEqual(shortcut.x + shortcut.width);
    expect(key.clipped).toBe(false);
  }
  expect(shortcut.y).toBeGreaterThanOrEqual(trigger.y + trigger.height);
  expect(shortcut.clipped).toBe(false);
  await app.keyboard.press("ctrl+\\");
  await app.clock!.runFor(250);
  await app.waitUntil(() => (app.layout("id:sidebar-seat")?.width ?? 0) < 1);

  const brandTrigger = "id:brand-menu";
  const bounds = app.layout(brandTrigger);
  for (const key of ["ctrl+,", "alt+,"]) {
    await app.keyboard.press(key);
    await app.waitFor("id:open-folders");
    expect(app.accessibility(brandTrigger)?.expanded).toBe(true);
    expect(app.layout(brandTrigger)).toEqual(bounds);
    await app.keyboard.press("Escape");
    await app.waitFor("id:open-folders", { state: "gone" });
    expect(app.accessibility(brandTrigger)?.expanded).toBe(false);
  }

  await app.type(field, "Cairn");
  await app.press("id:scope-select");
  await app.waitFor("id:scope-manage");
  await app.keyboard.press("ctrl+t");
  await app.keyboard.press("ctrl+3");
  await app.keyboard.press("Escape");
  await app.waitFor("id:scope-manage", { state: "gone" });
  expect(app.value(field)).toBe("Cairn");
  expect(app.shows("id:sort-name-asc")).toBe(true);
});

test("sort shortcuts, zoom presets, and layered Escape behavior", async () => {
  const app = await openApp();
  await app.waitFor(field);
  for (const [key, sort] of [["2", "path-asc"], ["2", "path-desc"], ["3", "size-asc"],
    ["4", "modified-asc"], ["1", "name-asc"], ["5", "created-asc"], ["6", "ext"]]) {
    await app.keyboard.press("ctrl+" + key);
    await app.waitFor("id:sort-" + sort);
  }
  await app.press("id:category-bin");
  await app.waitFor("id:sort-modified-desc");
  await app.keyboard.press("ctrl+3");
  await app.keyboard.press("ctrl+5");
  await app.keyboard.press("ctrl+6");
  expect(app.shows("id:sort-size-asc")).toBe(true);
  expect(app.shows("id:sort-ext")).toBe(false);
  await app.press("id:category-all");

  await app.type(field, "Cairn");
  await app.waitFor("id:result-row-0");
  const heights = () => [field, "id:result-row-0", "id:category-doc", "id:document-tabs"].map(id => app.layout(id)!.height);
  const normal = heights();
  await app.press("id:brand-menu");
  await app.press("id:brand-zoom");
  expect(app.accessibility("id:brand-zoom-standard")?.checked).toBe("true");
  await app.press("id:brand-zoom-compact");
  await app.waitFor("id:brand-zoom", { state: "gone" });
  expect(heights()[0]).toBeLessThan(normal[0]);
  await app.keyboard.press("ctrl+=");
  expect(heights()).toEqual(normal);
  await app.keyboard.press("ctrl+=");
  const large = heights();
  expect(large[0]).toBeGreaterThan(normal[0]);
  expect(large[1]).toBeGreaterThan(normal[1]);
  expect(large[2]).toBeGreaterThan(normal[2]);
  expect(large[3]).toBe(normal[3]);
  await app.press("id:brand-menu");
  await app.press("id:brand-zoom");
  expect(app.accessibility("id:brand-zoom-relaxed")?.checked).toBe("true");
  await app.keyboard.press("Escape");
  await app.keyboard.press("Escape");
  await app.keyboard.press("ctrl+shift+=");
  expect(heights()).toEqual(large);
  await app.keyboard.press("ctrl+-");
  expect(heights()).toEqual(normal);
  await app.keyboard.press("ctrl+-");
  expect(heights()[1]).toBeLessThan(normal[1]);
  await app.keyboard.press("ctrl+0");
  expect(heights()).toEqual(normal);

  await app.press("id:category-bin");
  await app.type(field, "tmp");
  await app.keyboard.press("Escape");
  expect(app.value(field)).toBe("");
  await app.keyboard.press("Escape");
  expect(app.value(field)).toBe("Cairn");
  await app.waitFor("id:result-row-0");
  await app.keyboard.press("Escape");
  expect(app.value(field)).toBe("");
  expect(app.window("main").state()?.visible).toBe(true);
  await app.keyboard.press("Escape");
  await app.waitUntil(() => app.window("main").state()?.visible === false);
});

test("the search menu suspends window shortcuts and omits index filters in the recycle bin", async () => {
  const app = await openApp();
  await app.waitFor(field);
  await app.rightClick(field);
  await app.waitFor("role:menuitem[撤销]");
  for (const shortcut of ["Ctrl+Z", "Ctrl+Y", "Ctrl+X", "Ctrl+C", "Ctrl+V", "Ctrl+A"]) {
    const hint = "label:" + shortcut;
    expect(app.shows(hint)).toBe(true);
    expect(app.layout(hint)?.clipped).toBe(false);
    for (const glyph of shortcut.split("+")) expect(app.shows(hint + " >> text:" + glyph)).toBe(true);
  }
  for (const action of ["剪切", "复制", "粘贴", "全选", "清空搜索"]) {
    expect(app.accessibility("role:menuitem[" + action + "]")?.disabled).toBe(true);
  }
  const plain = app.layout("role:menuitem[清空搜索]")!;
  expect(app.layout("role:menuitem[撤销]")!.height).toBe(plain.height);
  await app.keyboard.press("ctrl+t");
  expect(app.shows("id:search-tab-2")).toBe(false);
  await app.keyboard.press("Escape");
  await app.waitFor("role:menu", { state: "gone" });
  await app.press("id:category-bin");
  await app.rightClick(field);
  await app.waitFor("role:menuitem[全选]");
  expect(app.shows("role:menuitemcheckbox[排除隐藏文件]")).toBe(false);
  expect(app.shows("role:menuitemcheckbox[排除系统文件]")).toBe(false);
});

test("menu focus moves the row highlight without changing shortcut text or fill", async () => {
  const app = await openApp();
  await app.waitFor(field);
  await app.rightClick(field);
  await app.waitFor("role:menuitem[重做]");
  const redo = "id:keycap-Ctrl+Y-Y";
  const ink = () => app.viewStyle(redo + " >> text:Y")!.effectiveOpacity;
  const row = (name: string) => app.viewStyle("role:menuitem[" + name + "]")?.backgroundColor;
  await app.hover("role:menuitem[粘贴]");
  const resting = ink();
  const position = app.layout(redo);
  const idleRow = row("重做");
  await app.hover("role:menuitem[重做]");
  expect(row("重做")).not.toEqual(idleRow);
  expect(ink()).toBe(resting);
  expect(app.viewStyle("id:key-fill-Ctrl+Y-Y")!.opacity).toBe(0);
  expect(app.layout(redo)).toEqual(position);
  await app.hover("role:menuitem[撤销]");
  expect(row("撤销")).not.toEqual(idleRow);
  expect(row("重做")).toEqual(idleRow);
  expect(app.viewStyle("id:key-fill-Ctrl+Z-Z")!.opacity).toBe(0);
  await app.keyboard.press("ArrowDown");
  await app.waitUntil(() => row("重做") !== idleRow);
  expect(row("撤销")).toEqual(idleRow);
  expect(ink()).toBe(resting);
  expect(app.viewStyle("id:key-fill-Ctrl+Y-Y")!.opacity).toBe(0);
  expect(app.layout(redo)).toEqual(position);
});

test("held modifiers fill every enabled keycap across search, tooltips and menus", async () => {
  const app = await openApp({
    clock: {}, clipboard: "Cairn", modules: { "cairn-native": { "DesktopShell.pressedShortcutKeys": ["Ctrl"] } },
  });
  const fill = (name: string) => app.viewStyle("id:key-fill-" + name)!.opacity;
  await app.waitFor(field);
  await app.keyboard.press("Tab");
  await app.waitFor("id:search-shortcut");
  await app.waitUntil(() => fill("Ctrl+F-Ctrl") === 1);
  expect(fill("Ctrl+F-F")).toBe(0);
  await app.hover("id:match-case");
  await app.waitFor("label:Ctrl+I");
  await app.waitUntil(() => fill("Ctrl+I-Ctrl") === 1);
  expect(fill("Ctrl+I-I")).toBe(0);
  await app.rightClick(field);
  await app.waitFor("role:menuitem[撤销]");
  await app.waitUntil(() => fill("Ctrl+Z-Ctrl") === 1);
  for (const key of ["Z", "Y", "V"]) {
    expect(fill("Ctrl+" + key + "-Ctrl")).toBe(1);
    expect(fill("Ctrl+" + key + "-" + key)).toBe(0);
  }
  expect(app.accessibility("role:menuitem[复制]")?.disabled).toBe(true);
  expect(fill("Ctrl+C-Ctrl")).toBe(0);
});

test("the primary key fills only its matching command while all held modifiers stay filled", async () => {
  const app = await openApp({
    clock: {}, modules: { "cairn-native": { "DesktopShell.pressedShortcutKeys": ["Ctrl", "Z"] } },
  });
  await app.waitFor(field);
  await app.rightClick(field);
  await app.waitFor("role:menuitem[撤销]");
  await app.hover("role:menuitem[重做]");
  const key = (name: string) => app.viewStyle("id:key-fill-" + name)!;
  await app.waitUntil(() => key("Ctrl+Z-Z").opacity === 1);
  expect(key("Ctrl+Z-Z").backgroundColor != null).toBe(true);
  expect(key("Ctrl+Z-Ctrl").opacity).toBe(1);
  expect(key("Ctrl+Y-Ctrl").opacity).toBe(1);
  expect(key("Ctrl+Y-Y").opacity).toBe(0);
  expect(key("Ctrl+C-Ctrl").opacity).toBe(0);
});

test("disabled back explains why it cannot run and ignores its shortcut", async () => {
  const app = await openApp({
    clock: {}, modules: { "cairn-native": { "DesktopShell.pressedShortcutKeys": ["Alt", "←"] } },
  });
  await app.waitFor("id:search-input");
  await app.hover("id:nav-back-hint");
  await app.clock!.runFor(450);
  await app.waitFor("没有可后退的位置");
  expect(app.viewStyle("id:key-fill-Alt+←-Alt")!.opacity).toBe(0);
  expect(app.viewStyle("id:key-fill-Alt+←-←")!.opacity).toBe(0);
});

test("title bar navigation does not add a disabled-hint tab stop", async () => {
  const app = await openApp({ clock: {} });
  await app.waitFor("id:search-input");
  for (let step = 0; step < 20; step++) {
    await app.keyboard.press("Tab");
    expect(app.shows("没有可后退的位置")).toBe(false);
    expect(app.shows("没有可前进的位置")).toBe(false);
  }
});
