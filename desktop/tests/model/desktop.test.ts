import { signal } from "nsh";
import { expect, test } from "nsh/test";
import { createDesktop } from "../../src/desktop";

test("exiting from the tray disposes its icon without opening a hidden main window", async () => {
  const preferences = { closeAction: () => "tray" as const, error: signal("") };
  let disposed = 0;
  const desktop = createDesktop(preferences, {
    launch: () => ({ hidden: true, collapsed: false, settings: false, query: null }),
    pressedShortcutKeys: () => [],
    registerHotkey() {},
    canPaste: async () => false,
    performEdit() {},
    async installTray() {
      return { dispose() { disposed++; } };
    },
  });
  await Promise.resolve();

  expect(desktop.opening()).toBeNull();
  desktop.dispatch("exit");
  expect(disposed).toBe(1);
});
