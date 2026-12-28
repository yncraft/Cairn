import { MenuRadioItem, MenuSub, MenuSubContent, MenuSubTrigger } from "../components/ui/menu";
import { shellLayout } from "../lib/shell-layout";
import { zoomChoices, type WindowPreferences } from "./preferences";

export function PreferenceMenus(props: { location: "brand" | "tray"; settings: WindowPreferences }) {
  const { settings, location } = props;
  const { label } = settings;
  return <>
    <MenuSub>
      <MenuSubTrigger testID={location + "-theme"}>{label("settings_theme_label")}</MenuSubTrigger>
      <MenuSubContent width={shellLayout.menuWidth.navigation}>
        <Each of={["system", "light", "dark"] as const}>{item =>
          <MenuRadioItem testID={location + "-theme-" + item()} value={item()} checked={settings.scheme() === item()}
            onSelect={() => settings.setScheme(item())}>
            {label("settings_theme_" + item())}
          </MenuRadioItem>}</Each>
      </MenuSubContent>
    </MenuSub>
    {location === "brand" && <MenuSub>
      <MenuSubTrigger testID="brand-zoom">{label("settings_zoom_label")}</MenuSubTrigger>
      <MenuSubContent width={shellLayout.menuWidth.shortChoice}>
        <Each of={zoomChoices}>{item =>
          <MenuRadioItem testID={"brand-zoom-" + item()[0]} value={item()[0]} checked={settings.zoom() === item()[1]}
            onSelect={() => settings.setZoom(item()[1])}>
            {label("settings_zoom_" + item()[0])}
          </MenuRadioItem>}</Each>
      </MenuSubContent>
    </MenuSub>}
    <MenuSub>
      <MenuSubTrigger testID={location + "-language"}>{label("settings_language_label")}</MenuSubTrigger>
      <MenuSubContent width={shellLayout.menuWidth.navigation}>
        <Each of={["system", "zh-CN", "en-US"]}>{item =>
          <MenuRadioItem testID={location + "-language-" + item()} value={item()} checked={settings.language() === item()}
            onSelect={() => settings.setLanguage(item())}>
            {label("settings_language_" + item().replace("-", "_").toLowerCase())}
          </MenuRadioItem>}</Each>
      </MenuSubContent>
    </MenuSub>
    <MenuSub>
      <MenuSubTrigger testID={location + "-close"}>{label("settings_close_action")}</MenuSubTrigger>
      <MenuSubContent width={shellLayout.menuWidth.navigation}>
        <Each of={["tray", "exit"] as const}>{item =>
          <MenuRadioItem testID={location + "-close-" + item()} value={item()} checked={settings.closeAction() === item()}
            onSelect={() => settings.setCloseAction(item())}>
            {label("settings_close_" + item())}
          </MenuRadioItem>}</Each>
      </MenuSubContent>
    </MenuSub>
  </>;
}
