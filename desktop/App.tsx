import { mount } from "nsh";
import { nativeFiles } from "./src/file-actions";
import { nativeDesktop } from "./src/desktop";
import { mainWindow } from "./src/main-window";

mount(() => mainWindow(nativeDesktop, nativeFiles));
