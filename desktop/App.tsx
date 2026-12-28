import { mount } from "nsh";
import { DesktopShell, Shell } from "cairn-native";
import { mainWindow } from "./src/main-window";

mount(() => mainWindow(DesktopShell, Shell));
