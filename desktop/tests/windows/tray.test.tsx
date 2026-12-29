import { expect, open, test } from "nsh/test";
import { windowsOptions } from "./window";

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
