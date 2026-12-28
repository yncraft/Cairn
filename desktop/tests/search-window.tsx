import { host, mount, Storage } from "nsh";
import { recordFileCommands } from "./file-commands";
import type { DesktopCommand } from "cairn-native";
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
    return mainWindow({ ...nativeDesktop, performEdit: role => { void Storage.setItem("edit", role); } }, files);
  }
  if (!host.params.tray) return mainWindow(nativeDesktop, files);
  let dispatch: (command: DesktopCommand) => void;
  host.on<DesktopCommand>("tray", command => dispatch(command));
  return mainWindow({
    ...nativeDesktop,
    registerHotkey() {},
    async installTray(_language, _update, listener) { dispatch = listener; },
  }, files);
});
