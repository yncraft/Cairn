import { mount } from "nsh";
import { DesktopShell } from "cairn-native";
import { nativeFiles } from "./src/file-actions";
import { mainWindow } from "./src/main-window";

mount(() => mainWindow(DesktopShell, nativeFiles));
