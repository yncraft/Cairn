import { host, mount } from "nsh";
import { recordFileCommands } from "./file-commands";
import { DesktopShell, type DesktopCommand } from "cairn-native";
import { mainWindow } from "../src/main-window";

mount(() => {
  const files = recordFileCommands();
  if (!host.params.tray) return mainWindow(DesktopShell, files);
  let dispatch: (command: DesktopCommand) => void;
  host.on<DesktopCommand>("tray", command => dispatch(command));
  return mainWindow({
    registerHotkey() {},
    async installTray(_language, _update, listener) { dispatch = listener; },
  }, files);
});
