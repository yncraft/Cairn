import { cleanup, mount, setColorScheme } from "nsh";
import { FileDialog } from "nsh/desktop";
import { Setup } from "cairn-maintenance";
import { SetupWindow } from "./src/setup-window";

mount(() => {
  const client = new Setup();
  cleanup(() => client.dispose());
  const dark = client.dark();
  setColorScheme(dark == null ? "system" : dark ? "dark" : "light");
  return <SetupWindow client={client} openFolder={FileDialog.openFolder} />;
});
