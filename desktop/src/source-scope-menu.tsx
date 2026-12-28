import { measureTextAt, trackTruncation } from "../lib/ui/text";
import { space } from "../lib/ui/spacing";
import { computed, Text, type ViewRef } from "nsh";
import { ListFilter } from "../lib/icons";
import { IconButton } from "../components/ui/button";
import { Menu, MenuContent, MenuItem, MenuRadioItem, MenuSeparator, MenuTrigger, menuItemLabel, menuItemSize } from "../components/ui/menu";
import { tooltipBubble } from "../components/ui/tooltip";
import { shellLayout } from "../lib/shell-layout";

export function SourceScopeMenu(props: {
  sources: readonly { id: number; root: string }[];
  selected: number | null;
  label: (key: string) => string;
  refresh: () => void;
  select: (source: number | null) => void;
  manage: (origin?: ViewRef) => void;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const measure = computed(() => measureTextAt(menuItemSize.font));
  let trigger: ViewRef | undefined;
  let manageOnClose = false;
  function setOpen(value: boolean) {
    if (value && !props.open) props.refresh();
    props.onOpenChange(value);
  }
  return <Menu open={props.open} onOpenChange={setOpen} onClose={() => {
    if (manageOnClose) props.manage(trigger);
    manageOnClose = false;
  }}>
    <MenuTrigger>
      <IconButton ref={node => { trigger = node; }} {...shellLayout.queryIconButton} testID="scope-select" icon={ListFilter} size="xs"
        accessibilityLabel={props.label("scope_select")} tooltip={tooltipBubble(props.label("scope_select"))}
        onContextMenu={() => setOpen(true)} />
    </MenuTrigger>
    <MenuContent sideOffset={space.related} collisionPadding={space.related}
      popupStyle={{ minWidth: shellLayout.menuWidth.command, maxWidth: shellLayout.menuWidth.scopeLimit }}>
      <MenuRadioItem value="all" checked={props.selected == null} onSelect={() => props.select(null)}>{props.label("scope_all")}</MenuRadioItem>
      <Each of={props.sources} key={item => item.id}>{item => {
        const root = () => item().root;
        const { onLayout, truncated } = trackTruncation(() => measure()(root()));
        return <MenuRadioItem value={String(item().id)} accessibilityLabel={root()} checked={props.selected === item().id} onSelect={() => props.select(item().id)}>
          <Text onLayout={onLayout} tooltip={truncated() ? tooltipBubble(root()) : undefined}
            style={{ ...menuItemLabel(), textOverflow: "ellipsis-middle" }}>{root()}</Text>
        </MenuRadioItem>;
      }}</Each>
      <MenuSeparator />
      <MenuItem testID="scope-manage" onSelect={() => { manageOnClose = true; }}>{props.label("scope_manage")}</MenuItem>
    </MenuContent>
  </Menu>;
}
