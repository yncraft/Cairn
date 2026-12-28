import { cleanup, keymap, View, type Size, type ViewRef } from "nsh";
import { currentWindow, Window, type Display } from "nsh/desktop";
import type { TrayAnchor } from "cairn-native";
import { MenuItem, MenuSeparator, menuPopup } from "../components/ui/menu";
import type { Label } from "./window-chrome";

const actions = [
  ["show", "tray_show"], ["search", "tray_search"], ["settings", "tray_settings"],
  ["journal", "menu_index_journal_open"], ["theme", "tray_theme_cycle"],
  ["language", "tray_language_cycle"], ["closeAction", "tray_close_cycle"],
  ["update", null], ["exit", "tray_exit"],
] as const;
export type TrayCommand = (typeof actions)[number][0];

type MenuProps = {
  label: Label;
  updateLabel: string;
  choose: (command: TrayCommand) => void;
};

type TrayWindowProps = MenuProps & { anchor: TrayAnchor; display: Display; close: () => void };

export function trayPosition(anchor: TrayAnchor, display: Pick<Display, "bounds" | "visibleBounds" | "scaleFactor">, size: Size) {
  const { origin, size: work } = display.visibleBounds;
  const x = display.bounds.origin.x + anchor.x / display.scaleFactor;
  const y = display.bounds.origin.y + anchor.y / display.scaleFactor;
  const fit = (start: number, length: number, at: number, span: number) =>
    Math.max(start, Math.min(at + span <= start + length ? at : at - span, start + length - span));
  return { x: fit(origin.x, work.width, x, size.width), y: fit(origin.y, work.height, y, size.height) };
}

export function TrayMenu(props: MenuProps) {
  const rows: ViewRef[] = [];
  let current = -1;
  const focus = (index: number) => rows[(index + rows.length) % rows.length]?.focus();
  cleanup(keymap.bind({
    down: () => focus(current + 1), up: () => focus(current < 0 ? -1 : current - 1),
    home: () => focus(0), end: () => focus(-1),
  }));
  const chrome = menuPopup();
  return <View role="menu" testID="tray-menu" accessibilityLabel="Cairn" style={chrome.popupStyle}>
    {actions.map(([id, key], index) => {
      const title = () => props.label(key ?? props.updateLabel);
      return <>
        <If when={id === "theme" || id === "update"}><MenuSeparator /></If>
        <MenuItem ref={node => { rows[index] = node; }} testID={"tray-" + id} accessibilityLabel={title()}
          onMouseMove={() => { if (current !== index) focus(index); }}
          onFocusIn={() => { current = index; }} onSelect={() => props.choose(id)}>{title()}</MenuItem>
      </>;
    })}
  </View>;
}

function TrayContent(props: TrayWindowProps) {
  const window = currentWindow();
  return <View style={{ padding: 24 }} onLayout={({ bounds }) => {
    window.setBounds({ origin: trayPosition(props.anchor, props.display, bounds.size) });
  }}>
    <View class="absolute inset-0" accessible={false} focusable={false} onPress={props.close} />
    <TrayMenu label={props.label} updateLabel={props.updateLabel} choose={props.choose} />
  </View>;
}

export function TrayWindow(props: TrayWindowProps) {
  const display = props.display;
  return <Window id="tray" kind="popup" title="Cairn" transparent shadow={false} display={display.id}
    movable={false} sizeToContent onOpenChange={props.close}
    defaultPosition={trayPosition(props.anchor, display, { width: 0, height: 0 })}>
    {() => <TrayContent {...props} />}
  </Window>;
}
