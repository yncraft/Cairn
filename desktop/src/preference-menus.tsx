import { MenuRadioItem, MenuSub } from "../components/ui/menu";
import { shellLayout } from "../lib/shell-layout";
import { zoomChoices, type WindowPreferences } from "./preferences";

export function PreferenceMenus(props: { location: "brand" | "tray"; settings: WindowPreferences }) {
  const { settings, location } = props;
  const { label } = settings;
  return <>
    <MenuSub testID={location + "-theme"} label={label("settings_theme_label")} width={shellLayout.menuWidth.navigation}>
        <Each of={["system", "light", "dark"] as const}>{item =>
          <MenuRadioItem testID={location + "-theme-" + item()} checked={settings.scheme() === item()}
            onSelect={() => settings.setScheme(item())}>
            {label("settings_theme_" + item())}
          </MenuRadioItem>}</Each>
    </MenuSub>
    {location === "brand" && <MenuSub testID="brand-zoom" label={label("settings_zoom_label")} width={shellLayout.menuWidth.shortChoice}>
        <Each of={zoomChoices}>{item =>
          <MenuRadioItem testID={"brand-zoom-" + item()[0]} checked={settings.zoom() === item()[1]}
            onSelect={() => settings.setZoom(item()[1])}>
            {label("settings_zoom_" + item()[0])}
          </MenuRadioItem>}</Each>
    </MenuSub>}
    <MenuSub testID={location + "-language"} label={label("settings_language_label")} width={shellLayout.menuWidth.navigation}>
        <Each of={["system", "zh-CN", "en-US"]}>{item =>
          <MenuRadioItem testID={location + "-language-" + item()} checked={settings.language() === item()}
            onSelect={() => settings.setLanguage(item())}>
            {label("settings_language_" + item().replace("-", "_").toLowerCase())}
          </MenuRadioItem>}</Each>
    </MenuSub>
    <MenuSub testID={location + "-close"} label={label("settings_close_action")} width={shellLayout.menuWidth.navigation}>
        <Each of={["tray", "exit"] as const}>{item =>
          <MenuRadioItem testID={location + "-close-" + item()} checked={settings.closeAction() === item()}
            onSelect={() => settings.setCloseAction(item())}>
            {label("settings_close_" + item())}
          </MenuRadioItem>}</Each>
    </MenuSub>
  </>;
}
