import { expect, open, test } from "nsh/test";
import { windowsOptions } from "./window";
import { shellLayout } from "../../lib/shell-layout";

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
