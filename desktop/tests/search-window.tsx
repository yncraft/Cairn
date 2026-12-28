import { host, mount, Storage } from "nsh";
import { displays } from "nsh/desktop";
import { recordFileCommands } from "./file-commands";
import type { TrayCommand } from "../src/tray-menu";
import { nativeDesktop } from "../src/desktop";
import { mainWindow } from "../src/main-window";

mount(() => {
  const files = recordFileCommands();
  const writes = host.params.writes;
  if (Array.isArray(writes)) {
    files.writeText = async () => {
      const write = writes.shift();
      if (write !== "written" && write !== "failed" && write !== "requested" && write !== "rejected") {
        throw new Error("Unexpected clipboard request");
      }
      await Storage.setItem("write", write);
      if (write === "rejected") throw new Error("clipboard unavailable");
      return write;
    };
  }
  if (host.params.recordEdits) {
    return mainWindow({ ...nativeDesktop, canPaste: async () => true, performEdit: role => { void Storage.setItem("edit", role); } }, files);
  }
  if (!host.params.tray) return mainWindow(nativeDesktop, files);
  return mainWindow({
    ...nativeDesktop,
    launch: () => nativeDesktop.launch(host.params.hidden ? ["--autostart"] : []),
    registerHotkey(dispatch) { host.on<TrayCommand>("tray", dispatch); },
    async installTray(listener) {
      host.on<{ display: string; x: number; y: number } | null>("trayMenu", anchor => {
        if (anchor) return listener(anchor);
        const screen = displays().find(display => display.primary)!;
        const size = screen.bounds.size;
        listener({ display: screen.id, x: Math.round(size.width * screen.scaleFactor) - 30,
          y: Math.round(size.height * screen.scaleFactor) - 30 });
      });
      return { dispose() {} };
    },
  }, files);
});
