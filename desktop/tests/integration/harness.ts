import { open, type OpenOptions } from "nsh/test";
import type { RenameOutcome } from "cairn-native";

const defaultModules = {
  "cairn-native": {
    "Locale.system": "zh-CN",
    "DesktopShell.registerHotkey": () => {},
    "Shell.open": async () => {},
    "Shell.reveal": async () => {},
    "Shell.properties": async () => {},
    "Shell.rename": async (): Promise<RenameOutcome> => ({ kind: "renamed" }),
    "Shell.trashTargets": async (items: { path: string }[]) => items.map(({ path }, index) => ({ path, identity: String(index) })),
    "Shell.trash": async () => true,
  },
};

export function openApp(overrides: OpenOptions = {}) {
  const nativeOverrides = overrides.modules?.["cairn-native"] ?? {};
  return open("../../App.tsx", {
    platform: "windows",
    width: 1280,
    height: 800,
    locale: "zh-CN",
    ...overrides,
    modules: {
      ...overrides.modules,
      "cairn-native": { ...defaultModules["cairn-native"], ...nativeOverrides },
    },
  });
}
