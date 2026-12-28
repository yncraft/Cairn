import { Clipboard, cleanup, effect, signal, untracked } from "nsh";
import { Application, currentWindow, displays, Menu, type Display } from "nsh/desktop";
import { DesktopShell, type HotkeyEvent, type Launch, type TrayAnchor, type TrayIcon } from "cairn-native";
import type { TrayCommand } from "./tray-menu";
import type { EditRole } from "./search-input-menu";
import type { WindowPreferences } from "./preferences";
import { createShortcutKeys } from "../components/shortcut-hint";

type DesktopPreferences = Pick<WindowPreferences, "closeAction" | "error">;

type WindowActions = {
  modal: () => boolean;
  launch: (plan: Launch) => void;
  search: () => void;
  settings: () => void;
  journal: () => void;
  updateLabel: () => string;
  update: () => void;
  hotkeyUnavailable: () => void;
};

type Request = TrayCommand | HotkeyEvent | Launch;

export type DesktopIntegration = {
  launch: typeof DesktopShell.launch;
  pressedShortcutKeys: typeof DesktopShell.pressedShortcutKeys;
  registerHotkey(dispatch: (event: Request) => void): void;
  canPaste(): Promise<boolean>;
  performEdit(role: EditRole): void;
  installTray(listener: (anchor: TrayAnchor | null) => void): Promise<Pick<TrayIcon, "dispose">>;
};

export const nativeDesktop: DesktopIntegration = {
  launch: DesktopShell.launch,
  pressedShortcutKeys: DesktopShell.pressedShortcutKeys,
  registerHotkey: DesktopShell.registerHotkey,
  installTray: DesktopShell.installTray,
  canPaste: () => Clipboard.hasText(),
  performEdit: role => Menu.perform(role),
};

export function createDesktop(settings: DesktopPreferences, integration: DesktopIntegration) {
  Application.setQuitMode("explicit");
  const startup = integration.launch();
  const opening = signal<Launch | null>(startup.hidden ? null : startup);
  const pending: Request[] = [];
  const tray = signal<{ anchor: TrayAnchor; display: Display } | null>(null);
  const closeTray = () => tray.set(null);
  let target: { deliver: (request: Request) => void; updateLabel: () => string } | undefined;
  type TrayState = { kind: "installing" } | { kind: "ready"; handle: Pick<TrayIcon, "dispose"> } | { kind: "disposed" };
  let icon: TrayState = { kind: "installing" };
  const disposeTray = () => {
    const active = icon;
    icon = { kind: "disposed" };
    if (active.kind === "ready") active.handle.dispose();
  };
  const quit = () => {
    disposeTray();
    Application.quit();
  };
  const trayUpdateLabel = () => target?.updateLabel() ?? "tray_check_updates";
  function dispatch(request: Request) {
    closeTray();
    if (request === "exit") { quit(); return; }
    if (target) { target.deliver(request); return; }
    if (!opening() && typeof request === "object") {
      opening.set(request);
      return;
    }
    pending.push(request === "toggle" ? "search" : request);
    if (request !== "hotkeyUnavailable" && !opening()) opening.set(startup);
  }
  cleanup(Application.on("secondInstance", ({ args }) => {
    const plan = integration.launch(args);
    if (!plan.hidden) dispatch(plan);
  }));
  integration.registerHotkey(dispatch);
  void integration.installTray(anchor => {
    if (!anchor) return dispatch("show");
    const available = displays();
    const display = available.find(item => item.id === anchor.display)
      ?? available.find(item => item.primary)
      ?? available[0];
    if (display) tray.set({ anchor, display });
    else closeTray();
  }).then(handle => {
    if (icon.kind === "disposed") handle.dispose();
    else icon = { kind: "ready", handle };
  }).catch(reason => {
    if (icon.kind === "disposed") return;
    icon = { kind: "disposed" };
    settings.error.set(String(reason));
    if (!opening()) opening.set(startup);
  });
  cleanup(disposeTray);

  function attach(actions: WindowActions) {
    const handle = bindWindow(settings, actions, quit);
    effect(() => {
      target = { deliver: handle, updateLabel: actions.updateLabel };
      untracked(() => pending.splice(0).forEach(handle));
      cleanup(() => { target = undefined; });
    });
  }
  const shortcuts = createShortcutKeys(integration.pressedShortcutKeys);
  return { opening, attach, tray, closeTray, dispatch, quit, trayUpdateLabel, shortcuts, canPaste: integration.canPaste, performEdit: integration.performEdit };
}

function bindWindow(settings: DesktopPreferences, actions: WindowActions, quit: () => void) {
  const win = currentWindow();
  cleanup(win.on("closePress", () => {
    if (settings.closeAction() === "tray") win.hide();
    else quit();
  }));
  const launches = signal<Launch[]>([]);
  effect(() => {
    const [next, ...rest] = launches();
    if (!next || actions.modal()) return;
    untracked(() => { actions.launch(next); launches.set(rest); });
  });
  return (command: Request) => {
    if (command === "hotkeyUnavailable") { actions.hotkeyUnavailable(); return; }
    const state = win.state();
    if (command === "toggle" && state?.visible && state.focused) { win.hide(); return; }
    if (state?.minimized) win.restore();
    if (!state?.visible) win.show();
    win.focus();
    if (typeof command === "object") {
      launches.update(items => [...items, command]);
      return;
    }
    if (actions.modal()) return;
    switch (command) {
      case "toggle":
      case "search": actions.search(); break;
      case "settings": actions.settings(); break;
      case "journal": actions.journal(); break;
      case "update": actions.update(); break;
    }
  };
}
