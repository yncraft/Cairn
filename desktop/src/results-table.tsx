import { AnimatedValue, cleanup, computed, effect, keymap, linkedSignal, PanResponder, reduceMotion, signal, Text, untracked, View, type ViewRef } from "nsh";
import type { DataTableCell } from "nsh/base";
import type { MenuItem } from "nsh/desktop";
import { Locale, Shell, type RenameOutcome, type SearchRow } from "cairn-native";
import { Icon } from "nsh-icon";
import { ChevronDown, ChevronUp } from "../lib/icons";
import { createColumnScrollbar, DataTable, type DataTableColumn, type DataTableRef } from "../components/ui/data-table";
import { CommandMenu, createCommandMenu } from "../components/command-menu";
import { ToolbarInput } from "../components/toolbar-input";
import type { SearchTab } from "./search-tab";
import { baseColumns, propertyColumns, type Column } from "./preferences";
import { colors, feedback, shape } from "../lib/ui/theme";
import { ResultStatus } from "./result-status";
import { shellLayout, searchMetrics, type SearchMetrics } from "../lib/shell-layout";
import { fadeTiming } from "../lib/shell-motion";
import type { Confirmation } from "../components/panel";
import type { ToastSink } from "../components/ui/toast";
import { fileActionFailed, resultPath } from "./file-actions";
import { openResult, resultCommandBindings, resultCommands, resultMenu, type ResultActions, type ResultCommand } from "./result-menu";
import { ContentPreview, createPreview } from "./content-preview";
import { resultIcons } from "./result-icon";
import { highlightSegments } from "./highlights";
import { measureTextAt, trackTruncation } from "../lib/ui/text";
import { createScrollHints, TooltipContent } from "../components/ui/tooltip";
import { createRejectShake } from "../lib/ui/motion";
import { createRowMotion } from "../lib/ui/row-motion";
import { RemainingRows } from "./search-rows";

import { isTextProperty, minimumWidths, type ResultColumns } from "./result-columns";

type Labels = (key: string) => string;
const standardMetrics = searchMetrics(1);
const tabularColumns = new Set<string>(["size", "modified", "created", "length", "dimensions", "framerate"]);

function ColumnDivider(props: { column: Column; width: number; resize: (width: number) => void; commit: () => void; fit: () => void }) {
  let start = 0;
  const pan = PanResponder.create({
    onStartShouldSetPanResponder: () => true,
    onPanResponderTerminationRequest: () => false,
    onPanResponderGrant: () => { start = props.width; },
    onPanResponderRelease: () => props.commit(),
    onPanResponderMove: (_, gesture) => props.resize(start + gesture.dx),
  });
  return <View {...pan.panHandlers} testID={"resize:" + props.column} class="absolute right-0 inset-y-0 w-2 items-center group"
    style={{ cursor: "col-resize" }} onPress={event => { if (event.clickCount === 2) props.fit(); }}>
    <View class="h-full w-px bg-transparent group-hover:bg-border group-active:bg-border" style={{ pointerEvents: "none" }} />
  </View>;
}

function ResultsReveal(props: { tab: SearchTab; top: number }) {
  const tab = props.tab;
  const revision = untracked(tab.reveal);
  const opacity = new AnimatedValue(reduceMotion() ? 0.18 : 0.65);
  const finish = () => {
    if (untracked(tab.reveal) === revision) tab.reveal.set(null);
  };
  let started = false;
  cleanup(() => { void opacity.stop(); finish(); });
  return <View testID="results-reveal" accessibilityElementsHidden importantForAccessibility="no-hide-descendants"
    class="absolute left-0 right-0 bottom-0 bg-card" style={{ top: props.top, pointerEvents: "none", opacity }}
    onLayout={() => {
      if (started) return;
      started = true;
      void opacity.timing(0, fadeTiming()).then(({ finished }) => { if (finished) finish(); });
    }} />;
}

type RenameFailure = Extract<RenameOutcome, { message: string }>;
export type TableEdit =
  | { stage: "editing"; row: SearchRow; failure?: RenameFailure }
  | { stage: "saving"; row: SearchRow };

export function createTableModes(reset: () => unknown) {
  const editing = linkedSignal<TableEdit | null>(() => { reset(); return null; });
  const contextMenu = createCommandMenu(reset);
  const busy = computed(() => editing() !== null || contextMenu() !== null);
  return { editing, contextMenu, busy };
}
export type TableModes = ReturnType<typeof createTableModes>;

export function ResultsTable(props: { tab: SearchTab; label: Labels; language: string; layout: ResultColumns; viewportWidth: number;
  files: ResultActions["files"]; trash: ResultActions["trash"]; toasts: ToastSink; confirm: (request: Confirmation) => void; blocked: boolean; metrics?: SearchMetrics; modes: TableModes; queryFocused?: boolean;
}) {
  const tab = untracked(() => props.tab);
  const metrics = () => props.metrics ?? standardMetrics;
  const awaiting = computed(() => props.tab.awaitingViewport());
  const { Hint, onScroll, onMouseMove } = createScrollHints(() => awaiting());
  const toasts = props.toasts;
  let degradedShown = false;
  const syncDegraded = (rows: ReturnType<SearchTab["rows"]>) => {
    const degraded = rows?.propertyIndexDisabled === true;
    if (degraded === degradedShown) return;
    degradedShown = degraded;
    if (degraded) toasts.show({ id: "property-index", kind: "warning", title: props.label("query_degraded_property_index") });
    else toasts.dismiss("property-index");
  };
  cleanup(tab.onResult(result => {
    syncDegraded(typeof result === "object" && "current" in result ? result : undefined);
  }));
  cleanup(() => {
    if (degradedShown) {
      degradedShown = false;
      toasts.dismiss("property-index");
    }
  });
  const range = signal({ start: tab.firstVisibleRow, end: tab.firstVisibleRow + 40 });
  const { editing, contextMenu } = props.modes;
  const isBin = () => props.tab.location().category === "bin";
  const title = (key: Column) => props.label("col_" + (isBin() && key === "path" ? "original_location" :
    isBin() && key === "modified" ? "deleted" : key));
  let table: DataTableRef | undefined;
  const { sync: syncColumns, ColumnScrollbar } = createColumnScrollbar(() => table);
  let surface: ViewRef | undefined;
  let liveOffset = { x: 0, y: 0 };
  let pendingRestore: { target: { x: number; y: number }; attempts: number } | null =
    tab.scrollOffset.x || tab.scrollOffset.y ? { target: { ...tab.scrollOffset }, attempts: 0 } : null;
  const restoreScroll = (node: DataTableRef) => {
    const target = tab.scrollOffset;
    const needsRestore = (target.x !== 0 || target.y !== 0)
      && (Math.abs(liveOffset.x - target.x) > 1 || Math.abs(liveOffset.y - target.y) > 1);
    pendingRestore = needsRestore ? { target: { ...target }, attempts: 0 } : null;
    node.scrollToOffset(target);
  };
  const cancelRestore = () => { pendingRestore = null; };
  effect(() => {
    const rows = tab.rows();
    if (table && rows && untracked(() => rows.current().length)) restoreScroll(table);
  });
  keymap.bind("ctrl+a", () => {
    if (props.blocked || contextMenu() || editing()) return;
    const selection = props.tab.selectAllLoaded();
    if (selection.truncated) toasts.show({ id: "selection-limit", kind: "warning",
      title: props.label("selection_limit_title"), description: Locale.selectionLimit(props.language, selection.count) });
    else toasts.dismiss("selection-limit");
  });
  const source = () => props.tab.rows()?.current();
  const rowMotion = createRowMotion(() => tab.rows(), (prior, rows) => {
    if (rows instanceof RemainingRows && rows.source === prior) return { index: rows.firstRemoved, direction: "remove" };
    if (prior instanceof RemainingRows && prior.source === rows) return { index: prior.firstRemoved, direction: "restore" };
    return null;
  });
  effect(() => {
    if (!props.queryFocused || props.blocked || contextMenu()) return;
    const enterTable = () => {
      if (!source()?.length) return;
      const row = Math.max(0, props.tab.selected());
      props.tab.plainSelect(row);
      table?.select({ row });
      table?.focus();
    };
    cleanup(keymap.bind({ up: enterTable, down: enterTable, enter: () => open(0) }, { when: "always" }));
  });
  const fitted = computed(() => props.layout.fit(props.viewportWidth).widths);
  const columns = computed(() => {
    const widths = fitted();
    return props.layout.order().map((key): DataTableColumn => {
      const next = props.layout.neighbor(key);
      return {
        key, title: title(key), hidden: props.layout.hidden().includes(key),
        width: widths[key], minWidth: minimumWidths[key],
        maxWidth: next && widths[key] + widths[next] - minimumWidths[next],
        ...(key === "name" ? { cellClass: "ps-3", renderCell: nameCell } : {}),
      };
    });
  });
  const visible = computed(() => {
    const data = source();
    if (!data) return [];
    const end = Math.min(range().end, data.length);
    const page: Partial<SearchRow>[] = [];
    for (let index = range().start; index < end; index++) {
      const row = data.at(index).result;
      page.push(row ? { ...row, ...row.details } : {});
    }
    return page;
  });
  const preview = createPreview(() => props.tab, range, () => props.blocked || !!contextMenu() || !!editing());
  let pressedPath: string | undefined;
  const open = (index: number) => {
    if (props.blocked) return;
    const row = source()?.at(index).result;
    if (!row) return;
    void openResult(row, props)?.catch(error => fileActionFailed(toasts, props.label, error));
  };
  const renameShake = createRejectShake();
  const failure = computed(() => {
    const draft = editing();
    return draft?.stage === "editing" ? draft.failure : undefined;
  });
  const invalidName = () => failure()?.kind === "invalidName";
  const beginName = (row: SearchRow) => editing.set({ row, stage: "editing" });
  const clearRenameError = () => {
    const draft = editing();
    if (draft?.stage === "editing" && draft.failure) beginName(draft.row);
  };
  const cancelName = () => {
    if (editing()?.stage !== "editing") return;
    editing.set(null);
    table?.focus();
  };
  const commitName = async (value: string) => {
    const draft = editing();
    if (draft?.stage !== "editing") return;
    if (value === draft.row.name) { cancelName(); return; }
    const request = { row: draft.row, stage: "saving" } as const;
    editing.set(request);
    const outcome = await Shell.rename(resultPath(draft.row), value, props.language)
      .catch((error: unknown): RenameFailure => ({
        kind: "operationFailed", message: error instanceof Error ? error.message : String(error),
      }));
    if (editing() !== request) return;
    if (outcome.kind === "renamed" || outcome.kind === "cancelled") {
      editing.set(null);
      if (outcome.kind === "renamed") tab.reload();
      table?.focus();
      return;
    }
    editing.set({ row: request.row, stage: "editing", failure: outcome });
    renameShake.play();
  };
  const measure = computed(() => measureTextAt(metrics().label));
  const measureMatch = computed(() => measureTextAt(metrics().label, 600));
  function cellLabel(cell: DataTableCell) {
    const searchable = cell.key === "name" || cell.key === "path";
    const segments = computed(() => {
      if (!searchable) return;
      const row = visible()[cell.row - range().start];
      const ranges = cell.key === "name" ? row?.nameHighlights : row?.pathHighlights;
      return ranges?.length ? highlightSegments(cell.text, ranges) : undefined;
    });
    const overflow = searchable || isTextProperty(cell.key) ? trackTruncation(() => segments()?.reduce((width, part) =>
      width + (part.match ? measureMatch() : measure())(part.text), 0) ?? measure()(cell.text)) : undefined;
    return <Text testID={overflow && cell.text ? "result-" + cell.key + "-" + cell.row : undefined}
      onLayout={overflow?.onLayout}
      tooltip={overflow && cell.text && !preview.active() ? <Hint when={overflow.truncated}>{cell.text}</Hint> : undefined}
      class={cell.selected ? "flex-1 min-w-0 text-foreground" : "flex-1 min-w-0 text-muted-foreground"}
      style={{ fontSize: metrics().label, numberOfLines: 1, textOverflow: "ellipsis",
        ...(tabularColumns.has(cell.key) ? { fontVariant: ["tabular-nums"] } : {}) }}>
      {segments()?.map(part => part.match
        ? <Text class="text-foreground" style={{ fontWeight: "600" }}>{part.text}</Text> : part.text) ?? cell.text}
    </Text>;
  }

  function nameCell(cell: DataTableCell) {
    const result = () => visible()[cell.row - range().start];
    const renaming = () => {
      const draft = editing()?.row;
      return draft != null && draft.name === cell.text && draft.path === result()?.path;
    };
    return <View class="flex-1 min-w-0 flex-row items-center"
      style={{ height: metrics().row, gap: shellLayout.itemGap - (renaming() ? shellLayout.panelInset : 0), ...rowMotion(cell.row) }}
      testID={cell.text && !renaming() ? "result-row-" + cell.row : undefined}>
      <View class="items-center justify-center shrink-0" style={{ width: shellLayout.iconSize }}>
        <If when={result()?.icon}>{icon =>
          <Icon icon={resultIcons[icon()]} size={metrics().icon} class="shrink-0 text-muted-foreground" />}
        </If>
      </View>
      <If when={renaming()} else={cellLabel(cell)}>
        <View class="flex-1 min-w-0" style={renameShake.style}
          tooltip={<TooltipContent open={!!failure()} side="bottom" align="start"
            role="alert" testID="rename-error" accessibilityLabel={failure()?.message}>
            {failure()?.message}
          </TooltipContent>}>
          <ToolbarInput testID="rename-result" focusStyle={feedback.focusRing({ ink: invalidName() ? colors.destructive : colors.mutedForeground })}
            autoFocus defaultValue={cell.text} submitBehavior="submit"
            readonly={editing()?.stage === "saving"} style={{ fontFamily: "system-ui", fontSize: metrics().label,
              paddingHorizontal: shellLayout.panelInset, borderRadius: shape.control, height: metrics().row - 2 }}
            accessibilityLabel={props.label("ctx_rename")} accessibilityDescription={failure()?.message} accessibilityState={{ invalid: invalidName() }}
            ref={node => {
              const dot = cell.text.lastIndexOf(".");
              node.setSelection(0, dot > 0 && dot + 1 < cell.text.length ? dot : cell.text.length);
            }}
            onKeyPress={({ key }) => { if (key === "Escape") cancelName(); }}
            onChange={clearRenameError}
            onBlur={() => { if (editing()?.stage === "editing") editing.set(null); }}
            onSubmit={({ text }) => void commitName(text)} />
        </View>
      </If>
      <If when={!renaming() && (result()?.snippetCount ?? 0) > 0}>
        <ContentPreview preview={preview} row={cell.row} count={result()!.snippetCount!} label={props.label("result_content_match")} />
      </If>
    </View>;
  }

  const actions: ResultActions = {
    files: props.files, trash: props.trash, rename: beginName, confirm: props.confirm, language: props.language, toasts, blocked: () => props.blocked,
    revealLimit: (count, limit) => Locale.revealLimit(props.language, count, limit),
  };
  for (const [command, binding] of Object.entries(resultCommandBindings) as [ResultCommand, (typeof resultCommandBindings)[ResultCommand]][]) {
    for (const key of binding.keys) {
      keymap.bind(key, () => {
        if (props.blocked || contextMenu() || editing()) return;
        const targets = props.tab.selectionTargets();
        if (targets) resultCommands(targets, props.tab, props.label, actions)[command]?.();
      }, { when: "notEditing", overFocused: true });
    }
  }
  const body = <View ref={node => { surface = node; }} class="flex-1" style={{ minHeight: 0 }}
    onLayout={() => syncDegraded(tab.rows())}
    onMouseUp={event => {
      if (event.button !== "left" || contextMenu()) return;
      const y = event.position.y;
      if (y < metrics().header || y >= metrics().header + (source()?.length ?? 0) * metrics().row) props.tab.clearSelection();
    }}>
    <DataTable ref={node => {
      table = node;
      if (tab.scrollOffset.x || tab.scrollOffset.y) restoreScroll(node);
    }} class="flex-1" testID="results-table" accessibilityLabel={props.label("result_list_label")}
    columns={columns()} classes={{ root: "bg-card border-0 rounded-none", row: "border-t-0 border-transparent",
      header: "bg-card border-b border-line", headerContent: "",
      headerCell: "ps-0 pe-0",
      rowSelected: "bg-accent", cell: "px-2" }}
    styles={{ row: { clipPath: `inset(0 ${shellLayout.panelInset}px round ${shape.control}px)` } }}
    style={{ borderWidth: 0 }} fontSize={metrics().label} rowCount={tab.tableRowCount()} dataStart={range().start}
    data={visible()} rowClasses={visible().map((_, offset) => props.tab.hasSelected(range().start + offset) ? "bg-accent" : "")}
    rowHeight={metrics().row} headerHeight={metrics().header} rowSelectable columnSelectable={false}
    cellSelectable={false} selectOnModifierPress={false} stripe={false} resizableColumns={false} horizontalScrollbar={false}
    movableColumns sort={{ key: props.tab.sort()[0].column, direction: props.tab.sort()[0].descending ? "descending" : "ascending" }}
    onColumnPress={({ column, shift }) => props.tab.order(props.layout.order()[column], shift)}
    onColumnResize={({ key, width }) => {
      props.layout.resize(key as Column, width, props.viewportWidth);
      props.layout.commitWidths();
    }}
    onColumnMove={({ order }) => props.layout.order.set(order as Column[])}
    onContextMenu={async event => {
      if (props.blocked || tab.awaitingViewport()) return;
      let items: MenuItem[] | undefined;
      if (event.row != null) {
        const row = source()?.at(event.row).result;
        if (!row) return;
        props.tab.focusRowForContext(event.row);
        const targets = props.tab.selectionTargets();
        if (!targets) return;
        items = resultMenu(targets, props.tab, props.label, actions);
      } else if (event.column != null) {
        const visibility = props.layout.hidden;
        const choices = isBin() ? [] : [...baseColumns, ...propertyColumns].map(key => ({
          label: title(key), checked: !visibility().includes(key), disabled: key === "name",
          onSelect: () => props.layout.toggle(key),
        }));
        const separator: MenuItem = { type: "separator" };
        items = [...choices.slice(0, baseColumns.length),
          ...(choices.length ? [separator] : []), ...choices.slice(baseColumns.length),
          ...(choices.length ? [separator] : []),
          { label: props.label("sort_reverse"), onSelect: () => props.tab.order(props.tab.sort()[0].column, true) }];
      }
      if (!items) return;
      // The event point is in root coordinates; the anchor is absolute within this surface.
      const origin = (await surface?.measure())?.pagePosition;
      if (!origin || tab.awaitingViewport()) return;
      const width = event.row != null ? shellLayout.menuWidth.results : shellLayout.menuWidth.navigation;
      contextMenu.set({ items, width, point: { x: event.x, y: event.y }, origin, outer: null });
    }}
    renderHeaderCell={cell => {
      const rank = () => props.tab.sort().findIndex(item => item.column === cell.key);
      const key = cell.key as Column;
      return <View class="flex-1 min-w-0" style={{ height: metrics().header }}>
        <View class="group flex-1 flex-row items-center min-w-0">
          <View testID={"header-fill-" + key} class={`absolute inset-0 rounded group-${feedback.hoverClass} group-${feedback.pressClass}`}
            style={{ margin: shellLayout.panelInset, pointerEvents: "none" }} />
          <View testID={"column-" + key} class="flex-1 flex-row items-center min-w-0 mr-1" style={{ marginLeft: key === "name" ? shellLayout.contentInset : shellLayout.itemGap }}>
            <Text class="flex-1 min-w-0 text-muted-foreground" style={{ fontSize: metrics().label, numberOfLines: 1 }}>{cell.title}</Text>
            <If when={rank() >= 0}><View class="flex-row items-center shrink-0 mr-1" testID={"sort-" + cell.key + (props.tab.sort()[rank()]?.descending ? "-desc" : "-asc")}>
              <If when={props.tab.sort().length > 1}><Text class="text-xs text-muted-foreground">{rank() + 1}</Text></If>
              <Icon icon={props.tab.sort()[rank()]?.descending ? ChevronDown : ChevronUp} size={12} class="text-muted-foreground" />
            </View></If>
          </View>
        </View>
        <If when={props.layout.neighbor(key)}><ColumnDivider column={key} width={fitted()[key]}
          resize={width => props.layout.resize(key, width, props.viewportWidth)} commit={() => props.layout.commitWidths()}
          fit={() => { void table?.fitColumn(key); }} /></If>
      </View>;
    }}
    selection={props.tab.hasSelected(props.tab.selected()) ? { row: props.tab.selected() } : {}}
    onSelectionChange={selection => {
      if (!selection) props.tab.clearSelection();
      else if (selection.range) props.tab.selectRangeRows(selection.range.start.row, selection.range.end.row, selection.row ?? selection.range.end.row);
      else if (selection.row != null) props.tab.plainSelect(selection.row);
    }}
    onRowPress={({ row, control, shift, clicks }) => {
      const result = source()?.at(row).result;
      const path = result ? result.binKey ?? resultPath(result) : undefined;
      const plain = !control && !shift;
      const activate = plain && clicks === 2 && path != null && path === pressedPath && props.tab.hasSelected(row);
      pressedPath = plain && clicks === 1 ? path : undefined;
      props.tab.pressRow(row, control, shift);
      if (activate) open(row);
    }}
    onRowActivate={({ row }) => open(row)}
    renderCell={cell => <View class="flex-1 min-w-0 flex-row items-center" style={{ height: metrics().row, ...rowMotion(cell.row) }}>
      {cellLabel(cell)}
    </View>}
    onScroll={event => {
      const { offset, contentSize, size } = event;
      liveOffset = offset;
      if (!tab.rows()) {
        syncColumns(event);
        return;
      }
      if (pendingRestore) {
        if (size.height <= 0 || contentSize.height <= 0) return;
        const target = {
          x: Math.min(pendingRestore.target.x, Math.max(0, contentSize.width - size.width)),
          y: Math.min(pendingRestore.target.y, Math.max(0, contentSize.height - size.height)),
        };
        const atTarget = Math.abs(offset.x - target.x) <= 1 && Math.abs(offset.y - target.y) <= 1;
        if (!atTarget && offset.x === 0 && offset.y === 0 && pendingRestore.attempts < 8) {
          pendingRestore.attempts++;
          table?.scrollToOffset(target);
          return;
        }
        pendingRestore = null;
      }
      syncColumns(event);
      if (offset.x !== tab.scrollOffset.x || offset.y !== tab.scrollOffset.y) onScroll();
      tab.scrollOffset = offset;
    }}
    onVisibleRowsChange={({ range: next }) => {
      if (!tab.rows() || pendingRestore) return;
      if (next.end > next.start) {
        tab.firstVisibleRow = next.start;
        tab.visibleRowCount = next.end - next.start;
      }
      if (range().start !== next.start || range().end !== next.end) range.set(next);
    }}
    />
    <If when={props.tab.notice() || source()?.length === 0}>
      <ResultStatus tab={props.tab} label={props.label} language={props.language} top={metrics().header} />
    </If>
    <If when={props.tab.reveal() != null}><ResultsReveal tab={props.tab} top={metrics().header} /></If>
    <CommandMenu menu={contextMenu} onClose={() => table?.clearMenuTarget()} />
  </View>;
  return <View class="flex-1 min-h-0" onTouchStart={event => { cancelRestore(); event.stopPropagation(); }}
    onWheel={() => { cancelRestore(); onScroll(); }} onMouseMove={onMouseMove}>
    {body}
    <ColumnScrollbar />
  </View>;
}
