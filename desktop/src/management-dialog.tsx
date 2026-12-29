import { measureTextAt, trackTruncation } from "../lib/ui/text";
import { space } from "../lib/ui/spacing";
import { createListRowMotion } from "../lib/ui/row-motion";
import { cleanup, computed, createAnimatedValue, List, signal, split, Text, View, windowSize, type JSX } from "nsh";
import { Checkbox, type InputProps } from "nsh/base";
import { FileDialog } from "nsh/desktop";
import { IndexClient, Locale, type JournalEntry, type JournalPage, type Source } from "cairn-native";
import { createToasts, Toaster } from "../components/ui/toast";
import { Icon } from "nsh-icon";
import { Check, FolderOpen, ListFilter, Plus, RefreshCw, Search, Trash2 } from "../lib/icons";
import { IconButton, Button } from "../components/ui/button";
import { scrollbarWidth } from "../components/ui/scrollbar";
import { alpha, colors, controlHeight, feedback, iconSize } from "../lib/ui/theme";
import { Panel } from "../components/panel";
import { ToolbarInput, toolbarSecondaryInk } from "../components/toolbar-input";
import { Menu, MenuContent, MenuRadioItem, MenuTrigger } from "../components/ui/menu";
import type { Label, Management } from "./window-chrome";
import { createScrollHints, tooltipBubble } from "../components/ui/tooltip";
import { DisabledHint } from "../components/ui/disabled-hint";
import { shellLayout } from "../lib/shell-layout";

const dialogLayout = {
  folderWidth: 496, toolbarHeight: 36, footerHeight: 32,
  emptyHeight: 44, folderRowHeight: 40, folderFade: 16,
  visibleRows: 6, listInset: space.related, rowInset: space.related,
  surface: { borderWidth: 0 },
  primaryText: { fontSize: 13, lineHeight: 18 },
  secondaryText: { fontSize: 12, lineHeight: 16 },
} as const;
const journalLayout = {
  width: 560, rowHeight: 32, fade: 12, columnGap: space.group,
  timeWidth: 68, minKindWidth: 52,
} as const;
const divider = () => alpha(colors.foreground, 0.065);
const leadingSize = 16;
const contentInsets = {
  paddingLeft: shellLayout.contentInset + leadingSize + space.related,
  paddingRight: scrollbarWidth,
};
const rowInsets = {
  marginHorizontal: dialogLayout.rowInset,
  paddingLeft: contentInsets.paddingLeft - dialogLayout.rowInset,
  paddingRight: contentInsets.paddingRight - dialogLayout.rowInset,
  borderRadius: shellLayout.panelRadius,
};
const pathText = { fontSize: shellLayout.labelSize, lineHeight: 18, numberOfLines: 1, textOverflow: "ellipsis-middle" } as const;
const pathInk = () => alpha(colors.foreground, 0.88);

function ManagementToolbar(props: Omit<InputProps, "children"> & {
  leading: JSX.Element; children?: JSX.Element;
}) {
  const [own, input] = split(props, ["leading", "children"]);
  return <View class="flex-row items-center border-b"
    style={{ height: dialogLayout.toolbarHeight, paddingRight: contentInsets.paddingRight, borderBottomColor: divider() }}>
    <View class="shrink-0 items-center justify-center"
      style={{ width: contentInsets.paddingLeft, paddingLeft: shellLayout.contentInset - space.related }}>{own.leading}</View>
    <ToolbarInput {...input} autoFocus />
    <View class="shrink-0 flex-row items-center" style={{ marginLeft: space.related, gap: space.related }}>{own.children}</View>
  </View>;
}

function operation() {
  type State = { kind: "idle"; error: string } | { kind: "pending"; action: string } | { kind: "closed" };
  const state = signal<State>({ kind: "idle", error: "" });
  cleanup(() => state.set({ kind: "closed" }));
  async function run<T>(request: () => Promise<T>, apply: (value: T) => void, action: string) {
    if (state().kind !== "idle") return;
    state.set({ kind: "pending", action });
    try {
      const value = await request();
      if (state().kind !== "pending") return;
      apply(value);
      state.set({ kind: "idle", error: "" });
    } catch (reason) {
      if (state().kind === "pending") state.set({ kind: "idle", error: reason instanceof Error ? reason.message : String(reason) });
    }
  }
  const action = computed(() => {
    const current = state();
    return current.kind === "pending" ? current.action : "";
  });
  const error = computed(() => {
    const current = state();
    return current.kind === "idle" ? current.error : "";
  });
  return { run, error, action, busy: () => state().kind !== "idle" };
}

type ManagementClient = Pick<IndexClient, "sources" | "addFolder" | "removeFolder" | "rescan" | "journal" | "setJournalEnabled">;
type DialogProps = {
  label: Label; language: string; close: () => void; client: ManagementClient;
  sources: Source[]; updateSources: (sources: Source[]) => void;
};

function ManagementStatus(props: { kind: Management; error: string; message: string; children?: JSX.Element }) {
  return <View testID={props.kind + "-status"} class="flex-row items-center gap-2 py-1"
    style={{ ...contentInsets, minHeight: dialogLayout.emptyHeight }}>
    <Text testID={props.kind + "-empty"} accessibilityLiveRegion="polite" style={dialogLayout.primaryText}
      class={props.error ? "flex-1 min-w-0 text-destructive" : "flex-1 min-w-0 text-muted-foreground"}>
      {props.error || props.message}
    </Text>
    {props.children}
  </View>;
}

function ManagementList<T>(props: {
  testID: string; each: readonly T[]; rowHeight: number; fade: number; height?: number;
  hints: ReturnType<typeof createScrollHints>; children: (item: () => T, index: () => number) => JSX.Element;
}) {
  const offset = createAnimatedValue(0);
  const overflow = computed(() => Math.max(0, props.each.length - dialogLayout.visibleRows) * props.rowHeight);
  const top = offset.interpolate({ inputRange: [0, props.rowHeight], outputRange: [0, 1] });
  const bottom = computed(() => offset.interpolate({
    inputRange: [overflow() - props.rowHeight, overflow()], outputRange: [1, 0],
  }));
  const edge = { left: dialogLayout.rowInset, right: scrollbarWidth, height: props.fade, pointerEvents: "none" } as const;
  return <View style={{ marginVertical: dialogLayout.listInset }}>
    <List testID={props.testID} each={props.each} scrollbar={overflow() > 0} scrollValue={offset}
      estimatedItemSize={props.rowHeight} style={{ height: props.height ?? listHeight(props.each.length, props.rowHeight) }}
      onScroll={props.hints.onScroll} onMouseMove={props.hints.onMouseMove}>
      {props.children}
    </List>
    <If when={overflow() > 0}>
      <View accessible={false} class="absolute top-0 bg-popover" style={{ ...edge, transformOrigin: "50% 0%",
        transform: [{ scaleY: top }], maskImage: "linear-gradient(to bottom, black, transparent)" }} />
      <View accessible={false} class="absolute bottom-0 bg-popover" style={{ ...edge, transformOrigin: "50% 100%",
        transform: [{ scaleY: bottom() }], maskImage: "linear-gradient(to top, black, transparent)" }} />
    </If>
  </View>;
}

function FolderSources(props: DialogProps) {
  const hints = createScrollHints();
  const { Hint, keyboard } = hints;
  const measure = computed(() => measureTextAt(pathText.fontSize));
  const draft = signal("");
  const task = operation();
  const toasts = createToasts(task.busy);
  const removing = signal<Source | null>(null);
  const sources = computed(() => props.sources.filter(source => source.kind === "folder"));
  const folders = computed(() => {
    const pending = removing();
    return pending ? sources().filter(item => item.id !== pending.id || item.root !== pending.root) : sources();
  });
  const rowMotion = createListRowMotion({
    all: sources,
    visible: folders,
    pending: removing,
    same: (a, b) => a.id === b.id && a.root === b.root,
    rowHeight: dialogLayout.folderRowHeight,
    visibleRows: dialogLayout.visibleRows,
  });
  const refresh = (name = "load") => task.run(() => props.client.sources(), props.updateSources, name);
  function rescan(source: Source) {
    const id = "rescan-" + source.id;
    toasts.dismiss(id);
    return task.run(async () => {
      const accepted = await props.client.rescan(source.id);
      if (!accepted) throw new Error(props.label("toast_rescan_failed_title"));
      if (task.action() === id) toasts.show({ id, kind: "info", title: props.label("toast_rescan_started_title"), description: source.root });
      return props.client.sources();
    }, props.updateSources, id);
  }
  const remove = (source: Source) => {
    if (removing()) return;
    const { id, root } = source;
    removing.set(source);
    const restore = () => removing.set(null);
    toasts.show({
      id: "remove-source", kind: "info", title: props.label("folder_remove_pending"), description: root,
      action: {
        label: props.label("toast_undo"),
        onCancel: restore,
        onTimeout: () => {
          if (!props.sources.some(folder => folder.id === id && folder.root === root)) return restore();
          void task.run(() => props.client.removeFolder(root), props.updateSources, "remove").finally(restore);
        },
      },
    });
  };
  const addBlocked = () => !draft().trim() || !!removing() || (task.busy() && task.action() !== "add");
  const addReason = () => props.label(removing() ? "folder_wait_removal" : !draft().trim() ? "folder_sources_empty" : "folder_sources_busy");
  const add = () => {
    const path = draft().trim();
    if (addBlocked()) return;
    void task.run(() => props.client.addFolder(path), sources => {
      props.updateSources(sources);
      if (draft().trim() === path) draft.set("");
    }, "add");
  };
  void refresh();
  return <Panel name={props.label("settings_source_kind_folder")} width={dialogLayout.folderWidth} close={props.close} style={dialogLayout.surface}>
    <ManagementToolbar testID="folder-path"
        leading={<DisabledHint label={props.label("settings_folder_picker_title")} disabled={task.busy()} reason={props.label("folder_sources_busy")}>
          <IconButton {...shellLayout.queryIconButton} testID="folder-picker" size="sm" icon={FolderOpen} accessibilityLabel={props.label("settings_folder_picker_title")}
          tooltip={task.busy() ? undefined : tooltipBubble(props.label("settings_folder_picker_title"))} disabled={task.busy()}
          accessibilityHint={task.busy() ? props.label("folder_sources_busy") : undefined}
          onPress={() => void task.run(() => FileDialog.openFolder({ title: props.label("settings_folder_picker_title") }), path => { if (path) draft.set(path); }, "pick")} />
        </DisabledHint>}
        accessibilityLabel={props.label("folder_sources_path_label")} placeholder={props.label("folder_sources_path_label")}
        value={draft()} onChange={event => draft.set(event.value)} onSubmit={add}>
      <DisabledHint testID="folder-add-hint" label={props.label("folder_sources_add")} disabled={addBlocked()} reason={addReason()}>
        <IconButton testID="folder-add" size="sm" icon={Plus} accessibilityLabel={props.label("folder_sources_add")}
          tooltip={!addBlocked() && !task.busy() ? tooltipBubble(props.label("settings_add_folder_source")) : undefined} onPress={add}
          pending={task.action() === "add"} pendingFailed={!!task.error()} acknowledge
          disabled={addBlocked()} />
      </DisabledHint>
    </ManagementToolbar>
    <If when={folders().length > 0}>
      <ManagementList testID="folder-list" each={rowMotion.entries()} height={rowMotion.height()} hints={hints}
        rowHeight={dialogLayout.folderRowHeight} fade={dialogLayout.folderFade}>
        {(entry, index) => {
          const item = () => entry().item;
          const exiting = () => entry().exiting;
          const path = trackTruncation(() => measure()(item().root));
          const actionHint = (label: string) => <Hint>
            <View class="gap-1" style={{ maxWidth: shellLayout.hintWidth }}>
              <Text class="text-foreground" style={dialogLayout.secondaryText}>{label}</Text>
              <If when={keyboard() && path.truncated()}>
                <Text class="text-muted-foreground" style={dialogLayout.secondaryText}>{item().root}</Text>
              </If>
            </View>
          </Hint>;
          return <View testID={exiting() ? undefined : "folder-source-" + item().id}
            accessibilityElementsHidden={exiting()}
            importantForAccessibility={exiting() ? "no-hide-descendants" : "auto"}
            style={rowMotion.rowStyle(entry(), index())}>
            <View class="flex-row items-center" style={{ height: dialogLayout.folderRowHeight, ...rowInsets, gap: space.related }} hoverStyle={exiting() ? undefined : feedback.hoverStyle()}>
              <View class="flex-1 min-w-0">
                <Text onLayout={path.onLayout} tooltip={!exiting() && path.truncated() ? <Hint>{item().root}</Hint> : undefined}
                  style={{ ...pathText, color: pathInk() }}>{item().root}</Text>
                <Text style={{ ...dialogLayout.secondaryText, color: toolbarSecondaryInk(), fontVariant: ["tabular-nums"] }}>
                  {props.label("source_state_" + item().state)} · {item().count}
                </Text>
              </View>
              <If when={!exiting()} else={
                <>
                  <View class="shrink-0 items-center justify-center" style={{ width: controlHeight.sm, height: controlHeight.sm }}>
                    <Icon icon={RefreshCw} size={iconSize.sm} class="text-muted-foreground" />
                  </View>
                  <View class="shrink-0 items-center justify-center" style={{ width: controlHeight.sm, height: controlHeight.sm }}>
                    <Icon icon={Trash2} size={iconSize.sm} class="text-destructive" />
                  </View>
                </>
              }>
                <Each of={[item()]} key={source => source.id}>{source => {
                  const id = "rescan-" + source().id;
                  const pending = () => task.action() === id;
                  const blocked = () => task.busy() && !pending();
                  const label = () => props.label("folder_sources_rescan");
                  return <DisabledHint label={label()} disabled={blocked()} reason={props.label("folder_sources_busy")}>
                    <IconButton testID={id} icon={RefreshCw} size="sm"
                      pending={pending()} pendingFailed={!!task.error()} acknowledge disabled={blocked()}
                      accessibilityLabel={label()} accessibilityDescription={source().root}
                      tooltip={task.busy() ? undefined : actionHint(label())}
                      onPress={() => rescan(source())} />
                  </DisabledHint>;
                }}</Each>
                <DisabledHint label={props.label("folder_sources_remove")} disabled={task.busy() || !!removing()}
                  reason={props.label(removing() ? "folder_wait_removal" : "folder_sources_busy")}>
                  <IconButton testID={"remove-" + item().id} icon={Trash2} variant="destructive" size="sm" disabled={task.busy() || !!removing()}
                    accessibilityLabel={props.label("folder_sources_remove")} accessibilityDescription={item().root}
                    accessibilityHint={task.busy() || removing() ? props.label(removing() ? "folder_wait_removal" : "folder_sources_busy") : undefined}
                    tooltip={task.busy() || removing() ? undefined : actionHint(props.label("folder_sources_remove"))}
                    onPress={() => remove(item())} />
                </DisabledHint>
              </If>
            </View>
          </View>;
        }}
      </ManagementList>
    </If>
    <If when={!folders().length || !!task.error() || task.action() === "refresh"}>
      <ManagementStatus kind="folders" error={task.error()} message={task.busy() ? "" : props.label("folder_sources_empty")}>
        <If when={!!task.error() || task.action() === "refresh"}><Button testID="folder-refresh" size="sm" variant="ghost" pending={task.action() === "refresh"} acknowledge={false} onPress={() => refresh("refresh")}>{props.label("status_refresh")}</Button></If>
      </ManagementStatus>
    </If>
    <Toaster queue={toasts} dismissLabel={props.label("toast_dismiss")} blocked />
  </Panel>;
}

const kinds = ["all", "created", "modified", "renamed", "deleted", "attribute_changed", "overflow_rescan"];

type MeasureText = (text: string) => number;

function shortenPrefix(prefix: string, tail: string, width: number, measure: MeasureText) {
  const letters = Array.from(prefix);
  const suffix = (start: number) => "…" + letters.slice(start).join("") + tail;
  let start = 1;
  let end = letters.length;
  while (start < end) {
    const middle = Math.floor((start + end) / 2);
    if (measure(suffix(middle)) <= width) end = middle;
    else start = middle + 1;
  }
  return suffix(start);
}

function renameLabels(before: string, after: string, width: number, measure: MeasureText) {
  let directory = 0;
  let common = 0;
  for (const char of before) {
    if (!after.startsWith(char, common)) break;
    common += char.length;
    if (char === "\\" || char === "/") directory = common;
  }
  const prefix = before.slice(directory, common);
  const from = before.slice(directory);
  const to = after.slice(directory);
  const fromWidth = measure(from);
  const toWidth = measure(to);
  const namesWidth = width - measure("→") - 2 * space.related;
  const fromLimit = Math.max(namesWidth / 2, namesWidth - toWidth);
  const toLimit = Math.max(namesWidth / 2, namesWidth - fromWidth);
  return {
    before: {
      text: prefix && fromWidth > fromLimit ? shortenPrefix(prefix, before.slice(common), fromLimit, measure) : from,
      style: { ...pathText, maxWidth: fromLimit },
    },
    after: {
      text: prefix && toWidth > toLimit ? shortenPrefix(prefix, after.slice(common), toLimit, measure) : to,
      style: { ...pathText, maxWidth: toLimit },
    },
  };
}

function RenamePath(props: { before: string; after: string; measure: MeasureText }) {
  const width = signal(0);
  const names = computed(() => width() > 0 ? renameLabels(props.before, props.after, width(), props.measure) : null);
  return <View class="flex-1 min-w-0 flex-row items-center" style={{ gap: space.related, height: pathText.lineHeight }}
    onLayout={({ bounds }) => width.set(bounds.size.width)}>
    <If when={names()}>{pair => <>
      <Text class="text-muted-foreground" style={pair().before.style}>{pair().before.text}</Text>
      <Text class="text-muted-foreground" style={pathText}>→</Text>
      <Text style={{ ...pair().after.style, color: pathInk() }}>{pair().after.text}</Text>
    </>}</If>
  </View>;
}

function listHeight(count: number, rowHeight: number) {
  return Math.min(count, dialogLayout.visibleRows) * rowHeight;
}

function journalTop(count: number) {
  const body = count ? listHeight(count, journalLayout.rowHeight) + 2 * dialogLayout.listInset : dialogLayout.emptyHeight;
  return (windowSize().height - dialogLayout.toolbarHeight - body - dialogLayout.footerHeight) / 2;
}

function journalTime(timestamp: string) {
  const now = new Date();
  const year = String(now.getFullYear());
  const month = String(now.getMonth() + 1).padStart(2, "0");
  const day = String(now.getDate()).padStart(2, "0");
  if (timestamp.startsWith(year + "." + month + "." + day + " ")) return timestamp.slice(11);
  if (timestamp.startsWith(year + ".")) return timestamp.slice(5);
  return timestamp.slice(0, 10);
}

function JournalRow(props: {
  entry: JournalEntry; kind: string; kindWidth: number; measure: MeasureText;
  hints: ReturnType<typeof createScrollHints>;
}) {
  const { Hint, keyboard, pointer } = props.hints;
  const overTime = signal(false);
  const timeOnly = () => pointer() && overTime() && !!props.entry.timestamp;
  const before = () => props.entry.oldPath === props.entry.path ? null : props.entry.oldPath;
  const label = () => [props.kind, before() ? before() + " → " + props.entry.path : props.entry.path, props.entry.timestamp].filter(Boolean).join(" · ");
  return <View testID={"journal-entry-" + props.entry.seq} style={{ height: journalLayout.rowHeight }}>
    <View class="flex-1 flex-row items-center" style={{ ...rowInsets, gap: journalLayout.columnGap }} focusable accessibilityLabel={label()}
      hoverStyle={pointer() ? feedback.hoverStyle() : null} focusVisibleStyle={keyboard() ? feedback.focusRing() : null}
      tooltip={<Hint align={timeOnly() ? "end" : "start"} collisionPadding={8}>
        <View class="gap-1" style={{ maxWidth: journalLayout.width }}>
          <If when={!timeOnly()}>
            <If when={before()}>{old => <Text class="text-muted-foreground" style={dialogLayout.secondaryText}>{old()}</Text>}</If>
            <Text class="text-foreground" style={dialogLayout.secondaryText}>{(before() ? "→ " : "") + props.entry.path}</Text>
          </If>
          <If when={(keyboard() || timeOnly()) && props.entry.timestamp}>
            <Text class={timeOnly() ? "text-foreground" : "text-muted-foreground"} style={dialogLayout.secondaryText}>{props.entry.timestamp}</Text>
          </If>
        </View>
      </Hint>}>
      <If when={before()} else={<Text class="flex-1 min-w-0" style={{ ...pathText, color: pathInk() }}>{props.entry.path}</Text>}>
        {old => <RenamePath before={old()} after={props.entry.path} measure={props.measure} />}
      </If>
      <Text class="shrink-0" style={{ ...dialogLayout.secondaryText, color: toolbarSecondaryInk(), width: props.kindWidth }}>{props.kind}</Text>
      <Text testID={"journal-time-" + props.entry.seq} class="shrink-0" accessibilityLabel={props.entry.timestamp}
        onMouseEnter={() => overTime.set(true)} onMouseLeave={() => overTime.set(false)}
        style={{ ...dialogLayout.secondaryText, width: journalLayout.timeWidth, color: toolbarSecondaryInk(), textAlign: "right", fontVariant: ["tabular-nums"] }}>
        {journalTime(props.entry.timestamp)}
      </Text>
    </View>
  </View>;
}

function IndexJournal(props: DialogProps) {
  const hints = createScrollHints();
  const task = operation();
  const page = signal<JournalPage | null>(null);
  const keyword = signal("");
  const kind = signal("all");
  const measure = computed(() => measureTextAt(pathText.fontSize));
  const kindName = (key: string) => props.label(key === "all" ? "settings_journal_filter_all" : "journal_kind_" + key);
  const kindLabel = () => props.label("journal_dialog_col_kind") + " · " + kindName(kind());
  const kindWidth = computed(() => {
    const width = Math.max(journalLayout.minKindWidth, ...kinds.slice(1).map(key => measure()(kindName(key))));
    return Math.ceil(width / space.inline) * space.inline;
  });
  const emptyMessage = () => {
    const data = page();
    if (!data) return "";
    if (data.entries.length) return props.label("settings_journal_no_match");
    return props.label(data.status.enabled ? "journal_dialog_empty" : "journal_dialog_empty_off");
  };
  const entries = computed(() => {
    const needle = keyword().trim().toLowerCase();
    return (page()?.entries ?? []).filter(entry => (kind() === "all" || entry.kind === kind()) &&
      (!needle || [entry.path, entry.oldPath ?? "", kindName(entry.kind)].some(text => text.toLowerCase().includes(needle))));
  });
  const refresh = (name = "load") => task.run(() => props.client.journal(page()?.status.newest), value => page.set(value), name);
  const recording = () => page()?.status.enabled ?? false;
  const setRecording = (enabled: boolean) => task.run(async () => {
    const status = await props.client.setJournalEnabled(enabled);
    return props.client.journal(status.newest);
  }, value => page.set(value), "record");
  void refresh();
  return <Panel name={props.label("journal_dialog_title")} width={journalLayout.width} close={props.close}
    style={dialogLayout.surface}
    boxStyle={{ marginTop: journalTop(page()?.entries.length ?? dialogLayout.visibleRows) }}>
    <ManagementToolbar testID="journal-filter" value={keyword()}
        leading={<Icon testID="journal-filter-icon" icon={Search} size={leadingSize} strokeWidth={1.7} class="shrink-0 text-muted-foreground" />}
        accessibilityLabel={props.label("settings_journal_keyword_label")} placeholder={props.label("settings_journal_keyword_label")}
        onChange={event => keyword.set(event.value)}>
      <Menu><MenuTrigger variant="ghost">
        <If when={kind() === "all"} else={
          <Button testID="journal-kind-trigger" size="sm" variant="ghost" icon={ListFilter} accessibilityLabel={kindLabel()}>{kindName(kind())}</Button>
        }>
          <IconButton testID="journal-kind-trigger" size="sm" icon={ListFilter} accessibilityLabel={kindLabel()} tooltip={tooltipBubble(kindLabel())} />
        </If>
      </MenuTrigger>
        <MenuContent width={shellLayout.menuWidth.shortChoice} collisionPadding={space.related}><Each of={kinds}>{key =>
          <MenuRadioItem testID={"journal-kind-" + key()} value={key()} checked={kind() === key()} onSelect={() => kind.set(key())}>{kindName(key())}</MenuRadioItem>
        }</Each></MenuContent></Menu>
      <DisabledHint label={props.label("journal_dialog_refresh")} testID="journal-refresh-hint" disabled={task.busy() && task.action() !== "refresh"} reason={props.label("journal_dialog_busy")}>
        <IconButton testID="journal-refresh" size="sm" icon={RefreshCw} accessibilityLabel={props.label("journal_dialog_refresh")}
          tooltip={task.busy() ? undefined : tooltipBubble(props.label("journal_dialog_refresh"))}
          pending={task.action() === "refresh"} pendingFailed={!!task.error()} acknowledge
          disabled={task.busy() && task.action() !== "refresh"} onPress={() => refresh("refresh")} />
      </DisabledHint>
    </ManagementToolbar>
    <If when={entries().length > 0}>
      <ManagementList testID="journal-list" each={entries()} hints={hints}
        rowHeight={journalLayout.rowHeight} fade={journalLayout.fade}>
        {entry => <JournalRow entry={entry()} kind={kindName(entry().kind)} kindWidth={kindWidth()} measure={measure()} hints={hints} />}
      </ManagementList>
    </If>
    <If when={!entries().length || !!task.error()}>
      <ManagementStatus kind="journal" error={task.error()} message={emptyMessage()} />
    </If>
    <View class="flex-row items-center pr-3 border-t" style={{ borderTopColor: divider(), height: dialogLayout.footerHeight, paddingLeft: shellLayout.contentInset - space.related }}>
      <DisabledHint testID="journal-record-hint" label={props.label("journal_dialog_record_toggle")}
        disabled={task.busy() || !page()} reason={props.label(page() ? "journal_dialog_busy" :
          task.error() ? "journal_dialog_retry" : "journal_dialog_loading")}>
        <Checkbox testID="journal-record" checked={recording()} disabled={task.busy() || !page()}
          onChange={({ checked }) => void setRecording(checked)}
          class="flex-row items-center rounded disabled:opacity-50"
          style={{ height: shellLayout.rowHeight, paddingHorizontal: space.related, gap: space.related }}
          hoverStyle={feedback.hoverStyle()} focusVisibleStyle={feedback.focusRing()} activeStyle={feedback.pressStyle("ghost")}
          accessibilityHint={recording() ? props.label("journal_dialog_disable_hint") : undefined}
          tooltip={!task.busy() && recording() ? tooltipBubble(props.label("journal_dialog_disable_hint")) : undefined}
          indicatorClass="items-center justify-center rounded border border-ring"
          indicatorStyle={{ width: leadingSize, height: leadingSize }}
          indicator={<If when={recording()}><Icon icon={Check} size={12} class="text-muted-foreground" /></If>}>
          <Text testID="journal-record-label" class="text-muted-foreground" style={dialogLayout.secondaryText}>{props.label("journal_dialog_record_toggle")}</Text>
        </Checkbox>
      </DisabledHint>
      <View class="flex-1" />
      <If when={page()}>{data => <Text style={{ ...dialogLayout.secondaryText, color: toolbarSecondaryInk(), fontVariant: ["tabular-nums"] }}>
        {Locale.journalSummary(props.language, data().status.count, data().status.size)}
      </Text>}</If>
    </View>
  </Panel>;
}

export function ManagementPanel(props: DialogProps & { which: Management }) {
  return <If when={props.which === "folders"} else={<IndexJournal {...props} />}><FolderSources {...props} /></If>;
}
