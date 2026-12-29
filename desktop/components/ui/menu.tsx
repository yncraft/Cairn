// Derived from NSH examples/nsh-gallery-ui (Apache-2.0, © Longbridge); modified. See NOTICE.

import { space } from "../../lib/ui/spacing";
import type { JSX, TextStyle, ViewProps, ViewStyle } from "nsh";
import { computed, keymap, split, Text, View } from "nsh";
import {
  Menu as BaseMenu,
  MenuItem as BaseMenuItem,
  MenuSeparator as BaseMenuSeparator,
  type MenuItemProps as BaseMenuItemProps,
  type MenuProps as BaseMenuProps,
  type MenuSeparatorProps as BaseMenuSeparatorProps,
  Submenu as BaseSubmenu,
} from "nsh/base";

import {
  colors,
  control,
  controlHeight,
  cornerCurve,
  feedback,
  iconSize,
  pairedInk,
  rounded,
  font,
  shape,
  stroke,
  surfaceBorderWidth,
} from "../../lib/ui/theme";
import { ShortcutHint } from "../shortcut-hint";
import { fillInkClass } from "../../lib/ui/feedback";
import { ChevronLeft, ChevronRight, Icon, type IconSource } from "../../lib/ui/icons";
import { layerMaterial } from "../../lib/ui/layer";
import { joinClass, lookClasses, tintClass, weightClass } from "../../lib/ui/look";
import {
  backdrop,
  MenuMark,
  menuIndicator,
  popInStyles,
  popupSurface,
  itemRadius,
  itemSpacing,
  listPadding,
  menuPresentsPopup,
  type MenuPresentation,
  sheetGrabber,
  sheetTopBand,
  type PopupPositioning,
  type PopupSide,
  rowVerticalPad,
} from "../../lib/ui/popup";
import { AsText, pointer } from "../../lib/ui/utils";

export interface MenuItemDimensions {
  height: number;
  font: number;
  note: number;
  icon: number;
}

export interface MenuItemLookOptions {
  inset?: boolean;
  style?: ViewStyle;
}

export interface MenuItemTextOptions {
  destructive?: boolean;
}

export interface MenuPopupOptions {
  side?: PopupSide;
  width?: number;
  presentation?: MenuPresentation;
}

export type SubmenuRowProps = Omit<ViewProps, "children"> & {
  children?: string | JSX.Element;
  lead?: JSX.Element;
  disabled?: boolean;
  inset?: boolean;
};

type MenuProps = Omit<BaseMenuProps, "placement" | "offset" | "margin"> &
  PopupPositioning & { width?: number; children?: JSX.Element };

export type MenuItemProps = Omit<
  BaseMenuItemProps,
  | "children"
  | "onSelect"
  | "checked"
  | "checkedStyle"
  | "role"
  | "indicator"
  | "indicatorClass"
  | "indicatorStyle"
> & {
  onSelect?: () => void;
  children?: string | JSX.Element;
  inset?: boolean;
  icon?: IconSource;
  description?: string;
  command?: string;
  shortcut?: string;
};

type CheckedItemProps = MenuItemProps & { checked?: boolean | null };

export type MenuSeparatorProps = BaseMenuSeparatorProps;

export function SubmenuRow(props: SubmenuRowProps) {
  const [, rest] = split(props, ["children", "lead", "disabled", "inset", "style"]);
  return (
    <SubmenuRowFrame {...rest} disabled={props.disabled} inset={props.inset} style={props.style}>
      {props.lead}
      {(() => {
        const kids = props.children;
        if (kids == null) return null;
        return typeof kids === "string" ? (
          <AsText style={menuItemLabel()}>{kids}</AsText>
        ) : (
          <View style={{ flexGrow: 1, flexShrink: 1 }}>{kids}</View>
        );
      })()}
      <Icon icon={ChevronRight} class="shrink-0" size={submenuChevron} tint={colors.mutedForeground} />
    </SubmenuRowFrame>
  );
}

export function SubmenuBack(props: Omit<ViewProps, "children"> & { label: string }) {
  const [, rest] = split(props, ["label", "class", "style"]);
  const look = menuRowLook({ style: { gap: space.related } }, "back");
  return (
    <View
      {...rest}
      class={joinClass(look.class, props.class)}
      activeStyle={[look.activeStyle, props.activeStyle ?? null]}
      style={[look.style, props.style ?? null]}
    >
      <Icon icon={ChevronLeft} size={14} tint={colors.primaryInk} />
      <Text
        class={joinClass("text-primary-ink", weightClass(font.weight("title")))}
        style={{ fontSize: menuItemSize.font }}
      >
        {props.label}
      </Text>
    </View>
  );
}

function MenuItems(props: { width?: number; children?: JSX.Element }) {
  const contentWidth = () => {
    if (props.width == null) return undefined;
    const inset = itemSpacing.inset + (popupSurface().borderWidth ?? 0);
    return props.width - 2 * inset;
  };
  return <View style={{ width: contentWidth() }}>{props.children}</View>;
}

export function Menu(props: MenuProps) {
  const [, rest] = split(props, [
    "children",
    "class",
    "popupStyle",
    "backdropStyle",
    "popupStartingStyle",
    "side",
    "align",
    "sideOffset",
    "collisionPadding",
    "width",
  ]);
  const chrome = menuPopup({
    get side() {
      return props.side ?? "bottom";
    },
    get presentation() {
      return props.presentation;
    },
  });
  return (
    <BaseMenu
      {...rest}
      placement={props.side ?? "bottom"}
      align={props.align ?? "start"}
      offset={props.sideOffset ?? space.inline}
      margin={props.collisionPadding}
      popupClass={joinClass(props.popupClass, props.class)}
      popupStyle={[chrome.popupStyle, props.popupStyle ?? null]}
      popupMacos={props.popupMacos ?? chrome.popupMacos}
      popupWindows={props.popupWindows ?? chrome.popupWindows}
      backdropStyle={[chrome.backdropStyle, props.backdropStyle ?? null]}
      popupStartingStyle={
        props.popupStartingStyle !== undefined
          ? props.popupStartingStyle
          : chrome.popupStartingStyle
      }
      closeOnPressOutside={props.closeOnPressOutside ?? true}
      grabber={props.grabber ?? !menuPresentsPopup(props.presentation)}
      grabberStyle={props.grabberStyle ?? sheetGrabber()}
      grabberAccessibilityLabel={props.grabberAccessibilityLabel}
    >
      <MenuItems width={props.width}>{props.children}</MenuItems>
    </BaseMenu>
  );
}

export function MenuItem(props: MenuItemProps) {
  return <MenuRow {...props} />;
}

type MenuRowProps = MenuItemProps & {
  checked?: boolean | null;
  role?: BaseMenuItemProps["role"];
};

function MenuRow(props: MenuRowProps) {
  const [, rest] = split(props, [
    "children",
    "inset",
    "icon",
    "description",
    "checked",
    "role",
    "class",
    "style",
    "hoverStyle",
    "focusStyle",
    "activeStyle",
    "disabledStyle",
    "onSelect",
    "command",
    "shortcut",
  ]);
  const chord = computed(() => menuShortcutText(props));
  const look = menuItemLook({ inset: props.inset });
  return (
    <BaseMenuItem
      {...rest}
      role={props.role}
      checked={props.checked}
      onSelect={props.onSelect}
      indicatorClass={props.checked != null ? menuIndicator : undefined}
      indicator={
        props.checked != null ? (
          <MenuMark kind="check" size={submenuChevron} tint={colors.primaryInk} />
        ) : undefined
      }
      class={joinClass(look.class, props.class)}
      style={[
        look.style,
        chord() && !props.description ? { paddingVertical: 0 } : null,
        props.checked != null ? { flexDirection: "row-reverse", gap: space.inline } : null,
        props.style ?? null,
      ]}
      hoverStyle={props.hoverStyle}
      focusStyle={[look.highlightStyle, props.focusStyle ?? null]}
      activeStyle={[look.activeStyle, props.activeStyle ?? null]}
      disabledStyle={props.disabledStyle}
    >
      {menuItemContent(props, chord)}
    </BaseMenuItem>
  );
}

function menuItemContent(props: MenuItemProps, chord: () => string | undefined) {
  const kids = props.children;
  const destructive = { destructive: props.destructive };
  const shortcut = (
    <If when={chord()}>
      {(text) => (
        <View class="ml-auto shrink-0 pl-1">
          <ShortcutHint chord={text()} enabled={!props.disabled} ink={colors.foreground} />
        </View>
      )}
    </If>
  );
  if (
    !(typeof kids === "string" || kids == null) ||
    (!props.icon && props.description === undefined)
  ) {
    return (
      <>
        <AsText style={menuItemLabel()}>{kids}</AsText>
        {shortcut}
      </>
    );
  }
  return (
    <>
      {props.icon ? (
        <Icon icon={props.icon} {...menuItemGlyph(destructive)} class={tintClass(props.class)} />
      ) : null}
      <View style={{ flex: 1, minWidth: 0 }}>
        <Text style={menuItemLabel()}>{kids}</Text>
        {props.description
          ? (() => {
              const note = menuItemNote(destructive);
              return (
                <Text class={note.class} style={note.style}>
                  {props.description}
                </Text>
              );
            })()
          : null}
      </View>
      {shortcut}
    </>
  );
}

export function MenuCheckboxItem(props: CheckedItemProps) {
  return <MenuRow {...props} role="menuitemcheckbox" checked={props.checked ?? false} />;
}

export function MenuRadioItem(props: CheckedItemProps) {
  return <MenuRow {...props} role="menuitemradio" checked={props.checked ?? false} />;
}

export function MenuSeparator(props: MenuSeparatorProps = {}) {
  const [, rest] = split(props, ["class", "style"]);
  return (
    <BaseMenuSeparator
      {...rest}
      class={joinClass("shrink-0 bg-line", props.class)}
      style={[
        { height: stroke.hairline, marginVertical: space.inline, marginHorizontal: itemSpacing.inset },
        props.style ?? null,
      ]}
    />
  );
}

export function MenuSub(props: { testID: string; label: string; width: number; children?: JSX.Element }) {
  return (
    <BaseSubmenu
      trigger={<SubmenuRow testID={props.testID}>{props.label}</SubmenuRow>}
      back={pointer ? undefined : <SubmenuBack label={props.label} />}
      offset={space.inline}
    >
      <MenuItems width={props.width}>{props.children}</MenuItems>
    </BaseSubmenu>
  );
}

export const menuItemSize: MenuItemDimensions = {
  get height() {
    return pointer ? controlHeight.sm : controlHeight.md;
  },
  get font() {
    return font.size(pointer ? "detail" : "body");
  },
  get note() {
    return font.size("detail");
  },
  get icon() {
    return iconSize.md;
  },
};

export const menuHighlight = (): ViewStyle => ({ backgroundColor: control("list").hover });

export function menuItemLook(o?: MenuItemLookOptions) {
  return menuRowLook(o, "item");
}

function menuRowLook(o: MenuItemLookOptions | undefined, role: "item" | "trigger" | "back") {
  const row = lookClasses(menuRow(o));
  const fade = role === "trigger" ? feedback.disabled.triggerOpacity : feedback.disabled.contentOpacity;
  const highlight = (state: "focus" | "hover") =>
    joinClass(fillInkClass(pairedInk(control("list").hover, "accent"), state), lookClasses(menuHighlight(), state).class);
  return {
    get class(): string {
      return [
        "group text-popover-foreground data-destructive:text-destructive",
        row.class,
        highlight("focus"),
        role === "back" ? highlight("hover") : null,
        lookClasses(menuPressed(), "active").class,
        lookClasses({ opacity: fade }, "disabled").class,
      ]
        .filter(Boolean)
        .join(" ");
    },
    get style(): ViewStyle {
      return row.rest ?? {};
    },
    get highlightStyle(): ViewStyle | undefined {
      return lookClasses(menuHighlight()).rest;
    },
    get activeStyle(): ViewStyle | undefined {
      return lookClasses(menuPressed()).rest;
    },
  };
}

function menuRow(o?: MenuItemLookOptions): ViewStyle {
  return {
    flexDirection: "row",
    alignItems: "center",
    gap: space.related,
    minHeight: menuItemSize.height,
    paddingVertical: rowVerticalPad(),
    paddingHorizontal: itemSpacing.pad,
    ...(o?.inset ? { paddingStart: itemSpacing.pad + markRoom() } : {}),
    ...rounded(itemRadius()),
    ...o?.style,
  };
}

export function menuItemLabel(): TextStyle {
  return {
    numberOfLines: 1,
    minWidth: 0,
    flexGrow: 1,
    flexShrink: 1,
    textOverflow: "ellipsis",
    fontSize: menuItemSize.font,
  };
}

export function menuItemNote(o?: MenuItemTextOptions): { class: string; style: TextStyle } {
  return {
    class: o?.destructive ? "text-destructive" : "text-muted-foreground",
    style: { fontSize: menuItemSize.note },
  };
}

export function menuItemGlyph(o?: MenuItemTextOptions) {
  return {
    size: menuItemSize.icon,
    get tint() {
      return o?.destructive ? colors.destructive : colors.mutedForeground;
    },
  };
}

export function menuPopup(o?: MenuPopupOptions) {
  const popup = () => menuPresentsPopup(o?.presentation);
  return {
    get popupStyle(): ViewStyle {
      if (popup()) {
        return {
          ...popupSurface(),
          ...listPadding(),
          width: o?.width,
          ...popInStyles(o?.side).style,
        };
      }
      const modal = layerMaterial("modal").style;
      return {
        ...modal,
        borderTopWidth: surfaceBorderWidth(modal.borderColor as string | undefined),
        borderTopLeftRadius: shape.modal,
        borderTopRightRadius: shape.modal,
        ...cornerCurve,
        ...listPadding(),
        ...sheetTopBand(),
        paddingBottom: "calc(env(safe-area-inset-bottom) + 8px)",
      };
    },
    get popupStartingStyle(): ViewStyle | undefined {
      return popup() ? popInStyles(o?.side).starting : undefined;
    },
    get backdropStyle(): ViewStyle {
      return backdrop();
    },
    get popupMacos() {
      return layerMaterial(popup() ? "popover" : "modal").popupMacos;
    },
    get popupWindows() {
      return layerMaterial(popup() ? "popover" : "modal").popupWindows;
    },
  };
}

const markRoom = () => menuItemSize.icon + space.related;

const menuPressed = (): ViewStyle =>
  feedback.pressOverlay > 0
    ? feedback.pressStyle("surface")
    : feedback.pressStyle("ghost", { ink: "foreground" });

const submenuChevron = pointer ? 12 : 14;

function menuShortcutText(props: { shortcut?: string; command?: string }): string | undefined {
  if (props.shortcut !== undefined) return keymap.label(props.shortcut);
  if (props.command === undefined) return undefined;
  const keystroke = keymap.keystrokesFor(props.command)[0];
  return keystroke === undefined ? undefined : keymap.label(keystroke);
}

function SubmenuRowFrame(
  props: Omit<ViewProps, "children"> & {
    disabled?: boolean;
    inset?: boolean;
    children?: JSX.Element;
  },
) {
  const [, rest] = split(props, ["disabled", "inset", "class", "style", "children"]);
  const look = menuRowLook({ inset: props.inset }, "trigger");
  return (
    <View
      {...rest}
      disabled={props.disabled}
      class={joinClass(look.class, props.class)}
      hoverStyle={props.hoverStyle}
      focusStyle={[look.highlightStyle, props.focusStyle ?? null]}
      activeStyle={[look.activeStyle, props.activeStyle ?? null]}
      disabledStyle={props.disabledStyle}
      style={[look.style, props.style ?? null]}
    >
      {props.children ?? <View />}
    </View>
  );
}
