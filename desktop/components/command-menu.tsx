import { space } from "../lib/ui/spacing";
import { computed, linkedSignal, pixelRatio, View, windowSize } from "nsh";
import { ContextMenu } from "nsh/base";
import type { MenuItem } from "nsh/desktop";
import { MenuCheckboxItem, MenuItem as MenuRow, menuPopup, MenuSeparator } from "./ui/menu";
import { tooltipBubble } from "./ui/tooltip";

export type CommandMenuItem = MenuItem & { readonly disabledReason?: string };

const menuClientInset = space.related;
type Point = { x: number; y: number };
type MenuPlacement = {
  items: CommandMenuItem[];
  width: number;
  point: Point;
  origin: Point;
  outer: { width: number; height: number } | null;
};

export function createCommandMenu(reset: () => unknown) {
  return linkedSignal<MenuPlacement | null>(() => { reset(); return null; });
}

export function CommandMenu(props: {
  menu: ReturnType<typeof createCommandMenu>;
  onClose?: () => void;
  onCancel?: () => void;
}) {
  const contextMenu = props.menu;
  const chrome = menuPopup({ get width() { return contextMenu()?.width; } });
  const menuItems = computed(() => contextMenu()?.items);
  const menuAnchor = computed(() => {
    const menu = contextMenu();
    if (!menu) return { x: 0, y: 0 };
    if (!menu.outer) return { x: menu.point.x - menu.origin.x, y: menu.point.y - menu.origin.y };
    const size = windowSize();
    const scale = pixelRatio();
    const pixels = (value: number) => Math.round(value * scale);
    const inset = Math.ceil(menuClientInset * scale);
    const fit = (start: number, end: number) => Math.max(inset, Math.min(start, end)) / scale;
    const lastX = pixels(size.width) - inset - pixels(menu.outer.width);
    const lastY = pixels(size.height) - inset - pixels(menu.outer.height);
    const clickY = pixels(menu.point.y);
    const rootX = fit(pixels(menu.point.x), lastX);
    const rootY = fit(clickY <= lastY ? clickY : clickY - pixels(menu.outer.height), lastY);
    return { x: rootX - menu.origin.x, y: rootY - menu.origin.y };
  });
  return <ContextMenu open={contextMenu() != null} presentation="popover" offset={0} margin={menuClientInset}
    popupStyle={chrome.popupStyle} popupStartingStyle={chrome.popupStartingStyle}
    backdropStyle={chrome.backdropStyle}
    onOpenChange={event => {
      if (event.open) return;
      contextMenu.set(null);
      if (event.reason === "cancel") props.onCancel?.();
    }}
    onClose={props.onClose}
    onPosition={event => {
      const menu = contextMenu();
      if (!menu) return;
      const { width, height } = event.bounds.size;
      if (menu.outer?.width === width && menu.outer?.height === height) return;
      contextMenu.set({ ...menu, outer: { width, height } });
    }}
    trigger={<View style={{ position: "absolute", left: menuAnchor().x, top: menuAnchor().y, width: 0, height: 0 }} />}>
    {menuItems()?.map((item, index) => "type" in item ? <MenuSeparator /> :
      item.checked != null ? <MenuCheckboxItem testID={"context-menu-item-" + index} accessibilityLabel={item.label} checked={item.checked} disabled={item.disabled} shortcut={item.shortcut}
        onSelect={() => item.onSelect?.()}>{item.label}</MenuCheckboxItem> :
      <MenuRow testID={"context-menu-item-" + index} accessibilityLabel={item.label} accessibilityDescription={item.disabledReason}
        tooltip={item.disabledReason ? tooltipBubble(item.disabledReason) : undefined}
        disabled={item.disabled} destructive={item.destructive} shortcut={item.shortcut} onSelect={() => item.onSelect?.()}>{item.label}</MenuRow>)}
  </ContextMenu>;
}
