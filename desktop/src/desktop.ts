import { createShortcutKeys } from "../components/shortcut-hint";
import { Clipboard, cleanup, effect, signal, untracked } from "nsh";
import { Application, currentWindow, displays, Menu, type Display } from "nsh/desktop";
import { DesktopShell, type HotkeyEvent, type Launch, type TrayAnchor, type TrayIcon } from "cairn-native";
import type { TrayCommand } from "./tray-menu";
import type { EditRole } from "./search-input-menu";
import type { WindowPreferences } from "./preferences";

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

export function createDesktop(settings: WindowPreferences, integration: DesktopIntegration) {
  const startup = integration.launch();
  const opening = signal<Launch | null>(startup.hidden ? null : startup);
  const pending: Request[] = [];
  const tray = signal<{ anchor: TrayAnchor; display: Display } | null>(null);
  const closeTray = () => tray.set(null);
  let target: { deliver: (request: Request) => void; updateLabel: () => string } | undefined;
  const updateLabel = () => target?.updateLabel() ?? "tray_check_updates";
  function dispatch(request: Request) {
    closeTray();
    if (request === "exit") { Application.quit(); return; }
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
  const icon = integration.installTray(anchor => {
    if (!anchor) return dispatch("show");
    const display = displays().find(item => item.id === anchor.display);
    if (display) tray.set({ anchor, display });
    else closeTray();
  }).catch(reason => {
    settings.error.set(String(reason));
    if (!opening()) opening.set(startup);
  });
  cleanup(() => { void icon.then(handle => handle?.dispose()); });

  function attach(actions: WindowActions) {
    const handle = bindWindow(settings, actions);
    effect(() => {
      target = { deliver: handle, updateLabel: actions.updateLabel };
      untracked(() => pending.splice(0).forEach(handle));
      cleanup(() => { target = undefined; });
    });
  }
  const shortcuts = createShortcutKeys(integration.pressedShortcutKeys);
  return { opening, attach, tray, closeTray, dispatch, updateLabel, shortcuts, canPaste: integration.canPaste, performEdit: integration.performEdit };
}

function bindWindow(settings: WindowPreferences, actions: WindowActions) {
  const win = currentWindow();
  cleanup(win.on("closePress", () => {
    if (settings.closeAction() === "tray") win.hide();
    else Application.quit();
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
      case "theme": {
        const scheme = settings.scheme();
        void settings.setScheme(scheme === "system" ? "light" : scheme === "light" ? "dark" : "system");
        break;
      }
      case "language": {
        const language = settings.language();
        void settings.setLanguage(language === "system" ? "zh-CN" : language === "zh-CN" ? "en-US" : "system");
        break;
      }
      case "closeAction": void settings.setCloseAction(settings.closeAction() === "tray" ? "exit" : "tray"); break;
    }
  };
}
