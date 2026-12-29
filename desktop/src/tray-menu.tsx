import { View, type Size } from "nsh";
import { currentWindow, Window, type Display } from "nsh/desktop";
import type { TrayAnchor } from "cairn-native";
import { Menu, MenuContent, MenuItem, MenuSeparator } from "../components/ui/menu";
import { shellLayout } from "../lib/shell-layout";
import { space } from "../lib/ui/spacing";
import { PreferenceMenus } from "./preference-menus";
import type { WindowPreferences } from "./preferences";

export const TRAY_SHADOW_INSET = 24;
export type TrayCommand = "show" | "search" | "settings" | "journal" | "update" | "exit";

type TrayWindowProps = {
  anchor: TrayAnchor;
  display: Display;
  settings: WindowPreferences;
  updateLabel: () => string;
  choose: (command: TrayCommand) => void;
  close: () => void;
};

export function trayPosition(
  anchor: TrayAnchor,
  display: Pick<Display, "bounds" | "visibleBounds" | "scaleFactor">,
  size: Size,
  inset = 0,
) {
  const { origin, size: work } = display.visibleBounds;
  const x = display.bounds.origin.x + anchor.x / display.scaleFactor;
  const y = display.bounds.origin.y + anchor.y / display.scaleFactor;
  const cardWidth = Math.max(0, size.width - inset * 2);
  const cardHeight = Math.max(0, size.height - inset * 2);
  const fit = (start: number, length: number, at: number, span: number) =>
    Math.max(start, Math.min(at + span <= start + length ? at : at - span, start + length - span));
  return {
    x: fit(origin.x, work.width, x, cardWidth) - inset,
    y: fit(origin.y, work.height, y, cardHeight) - inset,
  };
}

const menuWidth = shellLayout.menuWidth.command;
const windowWidth = menuWidth + space.inline + shellLayout.menuWidth.navigation + 2 * TRAY_SHADOW_INSET;

function TrayContent(props: TrayWindowProps & { left: boolean }) {
  const win = currentWindow();
  const { label } = props.settings;
  function fit(height: number) {
    const size = { width: windowWidth, height: Math.ceil(height) + 2 * TRAY_SHADOW_INSET };
    const origin = trayPosition(props.anchor, props.display, size, TRAY_SHADOW_INSET);
    win.setBounds({ origin, size });
  }
  return <View style={{ padding: TRAY_SHADOW_INSET, alignItems: props.left ? "flex-end" : "flex-start" }}>
    <View style={{ width: menuWidth }}>
      <Menu defaultOpen onOpenChange={open => { if (!open) props.close(); }}>
        <MenuContent width={menuWidth} sideOffset={0} collisionPadding={0}
          onPosition={({ bounds }) => fit(bounds.size.height)}>
          <MenuItem testID="tray-show" onSelect={() => props.choose("show")}>{label("tray_show")}</MenuItem>
          <MenuItem testID="tray-search" onSelect={() => props.choose("search")}>{label("tray_search")}</MenuItem>
          <MenuItem testID="tray-settings" onSelect={() => props.choose("settings")}>{label("menu_settings")}</MenuItem>
          <MenuItem testID="tray-journal" onSelect={() => props.choose("journal")}>{label("menu_index_journal_open")}</MenuItem>
          <MenuSeparator />
          <PreferenceMenus location="tray" settings={props.settings} />
          <MenuSeparator />
          <MenuItem testID="tray-update" onSelect={() => props.choose("update")}>{label(props.updateLabel())}</MenuItem>
          <MenuItem testID="tray-exit" onSelect={() => props.choose("exit")}>{label("tray_exit")}</MenuItem>
        </MenuContent>
      </Menu>
    </View>
  </View>;
}

export function TrayWindow(props: TrayWindowProps) {
  const size = { width: windowWidth, height: 2 * TRAY_SHADOW_INSET };
  const origin = trayPosition(props.anchor, props.display, size, TRAY_SHADOW_INSET);
  const x = props.display.bounds.origin.x + props.anchor.x / props.display.scaleFactor;
  return <Window id="tray" kind="popup" title="Cairn" transparent shadow={false} display={props.display.id}
    movable={false} closeOnEscape={false} onOpenChange={({ open }) => { if (!open) props.close(); }}
    defaultSize={size} defaultPosition={origin}>
    {() => <TrayContent {...props} left={x > origin.x + size.width / 2} />}
  </Window>;
}
