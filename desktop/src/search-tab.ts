import { batch, computed, signal } from "nsh";
import { RecycleBin, SearchClient, Shell, type QueryNotice, type SearchOptions, type SearchRow } from "cairn-native";
import { defaultSearch, defaultSort, type Column, type SearchPreferences, type SortKey, type WindowPreferences } from "./preferences";
import { binRows, RemainingRows, SearchRows, type ResultRows } from "./search-rows";

export const categories = ["all", "doc", "image", "audio", "video", "zip", "exe", "folder"] as const;
export type Category = typeof categories[number] | "bin";
export type MatchFlag = "caseSensitive" | "wholeWords" | "matchPath" | "regex" | "pinyin";
const SELECT_ALL_LIMIT = 1000;
const defaultBinSort: SortKey[] = [{ column: "modified", descending: true }];
export interface ResultTargets { source: ResultRows; indices: number[]; target: SearchRow; rows: SearchRow[]; renameTarget?: SearchRow }
/** Inclusive row indices in table order. */
export type RowInterval = readonly [number, number];
const noRows: ReadonlyArray<RowInterval> = [];

function mergedIntervals(intervals: readonly RowInterval[]): RowInterval[] {
  const sorted = [...intervals].sort((a, b) => a[0] - b[0]);
  const out: RowInterval[] = [];
  for (const [start, end] of sorted) {
    const last = out[out.length - 1];
    if (last && start <= last[1] + 1) out[out.length - 1] = [last[0], Math.max(last[1], end)];
    else out.push([start, end]);
  }
  return out;
}

function containsInterval(intervals: readonly RowInterval[], row: number): boolean {
  let lo = 0, hi = intervals.length - 1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    const [start, end] = intervals[mid];
    if (row < start) hi = mid - 1; else if (row > end) lo = mid + 1; else return true;
  }
  return false;
}

function toggledIntervals(intervals: readonly RowInterval[], row: number): RowInterval[] {
  if (!containsInterval(intervals, row)) return mergedIntervals([...intervals, [row, row]]);
  const out: RowInterval[] = [];
  for (const [start, end] of intervals) {
    if (row < start || row > end) { out.push([start, end]); continue; }
    if (start < row) out.push([start, row - 1]);
    if (row < end) out.push([row + 1, end]);
  }
  return out;
}

function intersectIntervals(intervals: readonly RowInterval[], ranges: { start: number; end: number }[]): RowInterval[] {
  const out: RowInterval[] = [];
  let selected = 0, held = 0;
  while (selected < intervals.length && held < ranges.length) {
    const [start, end] = intervals[selected];
    const range = ranges[held];
    const lastHeld = range.end - 1;
    const first = Math.max(start, range.start), last = Math.min(end, lastHeld);
    if (first <= last) out.push([first, last]);
    if (end <= lastHeld) selected++;
    if (lastHeld <= end) held++;
  }
  return out;
}
type Location = { text: string; category: Category; source: number | null };
export type TabSnapshot = {
  history: Location[];
  index: number;
  flags: Record<MatchFlag, boolean>;
  indexedSort: SortKey[];
  binSort: SortKey[];
};
type ResultChange = "replace" | "inPlace" | "renew";
export type ResultNotice = Exclude<QueryNotice, "sessionExpired"> | "binUnavailable";
export const refreshFailureLabels = {
  unreachable: "service_unreachable_title",
  timeout: "service_timeout_title",
  searchFailed: "search_failed_title",
} satisfies Partial<Record<ResultNotice, string>>;

function isRefreshFailure(notice: ResultNotice): notice is keyof typeof refreshFailureLabels {
  return notice in refreshFailureLabels;
}

function rowKey(row: SearchRow) {
  return JSON.stringify([row.path, row.name, row.indexedIdentity]);
}

type UnloadedViewport = { rowCount: number };
type QueryState = { kind: "ready" } | { kind: "scheduled"; timer: ReturnType<typeof setTimeout> } |
  { kind: "readingBin" | "startingService" } | { kind: "running" | "refreshing"; id: number } | { kind: "suspended" } | { kind: "closed" };
let nextId = 0;

export class SearchTab {
  readonly module = "search";
  readonly id = String(++nextId);
  private history: Location[] = [{ text: "", category: "all", source: null }];
  readonly location = signal<Location>(this.history[0]);
  readonly category = computed(() => this.location().category);
  readonly isBin = computed(() => this.category() === "bin");
  readonly flags = signal<Record<MatchFlag, boolean>>({
    caseSensitive: false, wholeWords: false, matchPath: false, regex: false, pinyin: false,
  });
  private searchDefaults: SearchPreferences;
  private settingsRevision = 0;
  private readonly indexedSort = signal(defaultSort);
  private readonly binSort = signal(defaultBinSort);
  private sortState() { return this.isBin() ? this.binSort : this.indexedSort; }
  sort() { return this.sortState()(); }
  readonly result = signal<ResultRows | ResultNotice | UnloadedViewport | undefined>();
  private readonly resultListeners = new Set<(result: ResultRows | ResultNotice) => void>();
  onResult(listener: (result: ResultRows | ResultNotice) => void): () => void {
    this.resultListeners.add(listener);
    return () => { this.resultListeners.delete(listener); };
  }
  private readonly moving = signal<ReadonlySet<string> | null>(null);
  private readonly remaining = signal<RemainingRows | null>(null);
  rows() {
    const result = this.result();
    const remaining = this.remaining();
    if (remaining && remaining.source === result) return remaining;
    return typeof result === "object" && "current" in result ? result : undefined;
  }
  tableRowCount() {
    const result = this.result();
    if (typeof result !== "object") return 0;
    return "current" in result ? this.rows()!.current().length : result.rowCount;
  }
  notice() {
    const result = this.result();
    return typeof result === "string" ? result : undefined;
  }
  canRetry() { return !!this.notice() && this.state().kind === "ready"; }
  scrollOffset = { x: 0, y: 0 };
  firstVisibleRow = 0;
  visibleRowCount = 0;
  readonly reveal = signal<number | null>(null);
  /** The focused row can lie outside the selection. */
  readonly selected = signal(-1);
  readonly selectedIntervals = signal(noRows);
  private anchor: number | null = null;
  readonly error = signal("");
  private readonly historyIndex = signal(0);
  private readonly historyLength = signal(1);
  private readonly state = signal<QueryState>({ kind: "ready" });
  private revision = 0;
  private bin?: Promise<RecycleBin>;
  private binWrite?: Promise<RecycleBin>;
  private serviceRequests = 0;

  title(label: WindowPreferences["label"]) {
    return this.location().text || label(this.categoryLabel());
  }

  categoryLabel() {
    return this.isBin() ? "sidebar_recycle_bin" : "filter_" + this.category();
  }

  constructor(private client = new SearchClient(), private preferences?: WindowPreferences, initial?: TabSnapshot | string) {
    this.searchDefaults = preferences?.search() ?? defaultSearch;
    const saved = typeof initial === "string" ? undefined : initial;
    this.indexedSort.set(saved?.indexedSort ?? preferences?.table().sort ?? defaultSort);
    if (typeof initial === "string") {
      this.history = [{ ...this.history[0], text: initial }];
      this.location.set(this.history[0]);
    } else if (saved) {
      this.history = saved.history.slice();
      this.historyIndex.set(saved.index);
      this.historyLength.set(this.history.length);
      this.location.set(this.history[saved.index]);
      this.flags.set(saved.flags);
      this.binSort.set(saved.binSort);
    }
  }

  snapshot(): TabSnapshot {
    return { history: this.history.slice(), index: this.historyIndex(), flags: this.flags(),
      indexedSort: this.indexedSort(), binSort: this.binSort() };
  }

  syncPreferences(search: SearchPreferences, hidden: Column[], indexRevision: number) {
    const changed = search !== this.searchDefaults;
    const indexChanged = this.settingsRevision !== indexRevision;
    this.settingsRevision = indexRevision;
    this.searchDefaults = search;
    const sort = this.indexedSort();
    const visible = sort.filter(key => key.column === "ext" || !hidden.includes(key.column));
    const reordered = visible.length !== sort.length;
    if (reordered) this.indexedSort.set(visible.length ? visible : defaultSort);
    if (this.location().category === "bin") return;
    if (changed || reordered) this.schedule("inPlace");
    else if (indexChanged && (this.result() != null || this.state().kind === "running")) this.schedule("renew");
  }

  private sortClause() {
    return this.sort().map(key => key.column + (key.descending ? "-desc" : "-asc")).join(",");
  }

  edit(text: string) {
    this.location.set({ ...this.location(), text });
    this.history[this.historyIndex()] = this.location();
    this.schedule("inPlace", 50);
  }

  escape(): "stay" | "hide" {
    const { category, text, source } = this.location();
    if (category === "bin") {
      if (text) this.edit("");
      else this.back();
    } else if (text || source != null) {
      if (this.state().kind === "running") {
        this.cancel();
        ++this.revision;
        this.state.set({ kind: "ready" });
      } else {
        this.location.set({ category, text: "", source: null });
        this.history[this.historyIndex()] = this.location();
        this.schedule("replace");
      }
    } else return "hide";
    return "stay";
  }

  navigate(change: Partial<Location>): boolean {
    const current = this.location();
    const next = { ...current, ...change };
    if (next.category === current.category && next.text === current.text && next.source === current.source) return false;
    this.history = [...this.history.slice(0, this.historyIndex() + 1), next].slice(-50);
    this.go(this.history.length - 1, this.history.length);
    return true;
  }

  selectCategory(category: Category) {
    const change: Partial<Location> = category === "bin" ? { category: "bin", text: "", source: null } : { category };
    if (category === "bin" && this.location().category === "bin") this.releaseBin();
    if (!this.navigate(change)) this.reload();
  }

  canBack() { return this.historyIndex() > 0; }
  canForward() { return !this.isBin() && this.historyIndex() + 1 < this.historyLength(); }
  back() { if (this.canBack()) this.go(this.historyIndex() - 1); }
  forward() { if (this.canForward()) this.go(this.historyIndex() + 1); }

  private go(index: number, length?: number) {
    if (index < 0 || index >= this.history.length) return;
    const next = this.history[index];
    const changedListing = (this.location().category === "bin") !== (next.category === "bin");
    const previous = this.rows();
    batch(() => {
      if (length !== undefined) this.historyLength.set(length);
      this.historyIndex.set(index);
      this.scrollOffset = { x: 0, y: 0 };
      this.firstVisibleRow = 0;
      this.location.set(next);
      this.clearSelection();
      this.remaining.set(null);
      this.result.set(undefined);
      this.error.set("");
    });
    previous?.dispose();
    if (changedListing) this.releaseBin();
    this.schedule("replace");
  }

  private releaseBin() {
    if (this.bin) void this.bin.then(list => list.dispose(), () => {});
    this.bin = undefined;
  }

  suspend() {
    if (this.state().kind === "suspended" || this.state().kind === "closed") return;
    this.cancel();
    ++this.revision;
    const rows = this.rows();
    const rowCount = this.tableRowCount();
    batch(() => {
      this.state.set({ kind: "suspended" });
      this.remaining.set(null);
      this.result.set({ rowCount });
      this.reveal.set(null);
      this.error.set("");
      this.clearSelection();
    });
    rows?.dispose();
    this.releaseBin();
    if (this.serviceRequests === 0) this.client.release();
  }

  awaitingViewport() {
    const result = this.result();
    return typeof result === "object" && "rowCount" in result;
  }

  resume() {
    if (this.state().kind === "suspended") return this.search(++this.revision, "renew");
  }

  async startService() {
    if (!this.canRetry() || this.notice() !== "serviceStopped") return;
    const revision = ++this.revision;
    this.state.set({ kind: "startingService" });
    this.error.set("");
    try {
      const started = await Shell.startService();
      if (revision === this.revision && started) this.reload();
    } catch (error) {
      if (revision === this.revision) this.error.set(this.preferences?.label("service_start_failed") ?? String(error));
    } finally {
      if (revision === this.revision) this.state.set({ kind: "ready" });
    }
  }

  reload() {
    if (this.state().kind === "closed" || this.state().kind === "suspended") return;
    this.releaseBin();
    this.schedule("replace");
  }

  toggle(flag: MatchFlag) {
    this.flags.set({ ...this.flags(), [flag]: !this.flags()[flag] });
    this.schedule("inPlace");
  }

  order(column: SortKey["column"], extend = false) {
    const current = this.sort();
    const existing = current.find(key => key.column === column);
    if (extend && !existing && current.length === 8) return;
    let next: SortKey[];
    if (!extend) {
      next = [{ column, descending: current.length === 1 && !!existing && !existing.descending }];
    } else if (existing) {
      next = current.map(key => key === existing ? { column, descending: !key.descending } : key);
    } else {
      next = [...current, { column, descending: false }];
    }
    batch(() => {
      this.clearSelection();
      this.sortState().set(next);
    });
    if (this.location().category !== "bin") this.preferences?.updateTable({ sort: this.indexedSort() });
    this.schedule("inPlace");
  }

  clearSelection() {
    this.selected.set(-1);
    this.selectedIntervals.set(noRows);
    this.anchor = null;
  }

  selectedCount(): number {
    return this.selectedIntervals().reduce((total, [start, end]) => total + end - start + 1, 0);
  }

  hasSelected(row: number): boolean {
    return containsInterval(this.selectedIntervals(), row);
  }

  plainSelect(row: number) {
    this.selectedIntervals.set([[row, row]]);
    this.selected.set(row);
    this.anchor = row;
  }

  pressRow(row: number, control: boolean, shift: boolean) {
    if (shift) {
      const anchor = this.anchor ?? (this.selected() >= 0 ? this.selected() : row);
      this.anchor = anchor;
      const span: RowInterval = [Math.min(anchor, row), Math.max(anchor, row)];
      this.selectedIntervals.set(control ? mergedIntervals([...this.selectedIntervals(), span]) : [span]);
      this.selected.set(row);
      return;
    }
    if (control) {
      this.selectedIntervals.set(toggledIntervals(this.selectedIntervals(), row));
      this.selected.set(row);
      this.anchor = row;
      return;
    }
    this.plainSelect(row);
  }

  selectRangeRows(start: number, end: number, focus: number) {
    this.selectedIntervals.set([[Math.min(start, end), Math.max(start, end)]]);
    this.selected.set(focus);
    if (this.anchor === null) this.anchor = start;
  }

  selectAllLoaded(): { count: number; truncated: boolean } {
    const rows = this.rows();
    if (!rows || rows.loadedCount === 0) return { count: 0, truncated: false };
    const indices = rows.loadedIndices(SELECT_ALL_LIMIT);
    const intervals: RowInterval[] = [];
    for (const index of indices) {
      const last = intervals[intervals.length - 1];
      if (last && index === last[1] + 1) intervals[intervals.length - 1] = [last[0], index];
      else intervals.push([index, index]);
    }
    this.selectedIntervals.set(intervals);
    this.selected.set(indices[0] ?? -1);
    this.anchor = this.selected();
    return { count: indices.length, truncated: rows.loadedCount > SELECT_ALL_LIMIT };
  }

  focusRowForContext(row: number) {
    if (!this.hasSelected(row)) this.plainSelect(row);
  }

  /** Menu actions use cached rows. Rename requires exactly one selection across all pages. */
  selectionTargets(): ResultTargets | undefined {
    const rows = this.rows();
    if (!rows) return undefined;
    const held: { index: number; row: SearchRow }[] = [];
    for (const [lo, hi] of intersectIntervals(this.selectedIntervals(), rows.loadedRanges()))
      for (let index = lo; index <= hi; index++) {
        const row = rows.peek(index);
        if (row) held.push({ index, row });
      }
    const focused = this.selected();
    const focusedRow = focused >= 0 ? held.find(entry => entry.index === focused)?.row : undefined;
    const target = focusedRow ?? (focused >= 0 ? rows.peek(focused) : null) ?? held[0]?.row;
    if (!target) return undefined;
    const renameTarget = this.selectedCount() === 1 ? held[0]?.row : undefined;
    return { source: rows, indices: held.map(entry => entry.index),
      target, rows: held.length ? held.map(entry => entry.row) : [target], renameTarget };
  }

  private excludeMoving(rows: ResultRows, start: number, end: number) {
    const moving = this.moving();
    if (!moving || this.result() !== rows) return;
    const found: number[] = [];
    for (let index = start; index < end; index++) {
      const row = rows.peek(index);
      if (row && moving.has(rowKey(row))) found.push(index);
    }
    if (!found.length) return;
    const prior = this.remaining();
    const removed = prior ? [...prior.removed, ...found].sort((a, b) => a - b) : found;
    const view = new RemainingRows(rows, removed);
    if (this.selected() >= 0) {
      const project = (index: number) => view.rank(prior ? prior.original(index) : index);
      const visible = (index: number) => project(index) === project(index + 1) ? null : project(index);
      const intervals = this.selectedIntervals().flatMap(([lo, hi]) => {
        const first = project(lo), after = project(hi + 1);
        return first < after ? [[first, after - 1] as const] : [];
      });
      this.selectedIntervals.set(intervals);
      this.selected.set(visible(this.selected()) ?? intervals[0]?.[0] ?? -1);
      if (this.anchor != null) this.anchor = visible(this.anchor);
    }
    this.remaining.set(view);
  }

  hideSelection(targets: ResultTargets) {
    if (this.moving() || !targets.indices.length || targets.source !== this.rows() || targets.source instanceof RemainingRows) return;
    const moving = new Set(targets.rows.map(rowKey));
    const original = new RemainingRows(targets.source, targets.indices);
    const selected = this.selected(), intervals = this.selectedIntervals(), anchor = this.anchor;
    batch(() => {
      this.clearSelection();
      this.moving.set(moving);
      this.remaining.set(original);
    });
    const undo = () => {
      if (this.moving() !== moving) return;
      batch(() => {
        this.moving.set(null);
        const view = this.remaining();
        if (!view || view.source !== this.result()) return;
        this.remaining.set(null);
        if (this.selected() >= 0) {
          this.selected.set(view.original(this.selected()));
          if (this.anchor != null) this.anchor = view.original(this.anchor);
          this.selectedIntervals.set(this.selectedIntervals().flatMap(([start, end]) => view.originalSpans(start, end)));
        } else if (view === original) {
          this.selected.set(selected);
          this.selectedIntervals.set(intervals);
          this.anchor = anchor;
        }
      });
    };
    const reconcile = () => {
      if (this.moving() !== moving) return;
      batch(() => {
        this.moving.set(null);
        if (this.location().category !== "bin") this.schedule("renew");
      });
    };
    return { undo, reconcile };
  }

  async binAction(language: string, ...[action, identities]: ["restore" | "delete", string[]] | ["restoreAll" | "empty"]) {
    const origin = this.bin;
    if (!origin || this.binWrite) return;
    const listing = await origin;
    if (this.bin !== origin || this.binWrite) return;
    const write = listing.perform(action, identities ?? [], language);
    this.binWrite = write;
    try {
      const updated = await write;
      const outcome = { failure: updated.failure };
      if (origin !== this.bin) {
        updated.dispose();
        if (this.location().category === "bin") this.reload();
        return outcome;
      }
      this.bin = write;
      listing.dispose();
      this.cancel();
      ++this.revision;
      this.state.set({ kind: "ready" });
      const next = binRows(updated.filter(this.location().text, this.flags().caseSensitive, this.sortClause()));
      this.installResult(next, "inPlace");
      return outcome;
    } finally {
      this.binWrite = undefined;
    }
  }

  private installResult(result: ResultRows | ResultNotice, change: ResultChange) {
    const previous = this.rows();
    const count = typeof result === "string" ? 0 : result.current().length;
    const focus = this.selected();
    const pendingFocus = change === "renew" && focus >= 0 && focus < count &&
      this.selectedCount() === 1 && this.hasSelected(focus) && !previous?.peek(focus);
    batch(() => {
      if (!pendingFocus) this.clearSelection();
      if (change !== "renew" || !count) this.scrollOffset = { x: 0, y: 0 };
      this.firstVisibleRow = change === "renew" ? Math.min(this.firstVisibleRow, Math.max(0, count - 1)) : 0;
      this.remaining.set(null);
      this.result.set(result);
      if (this.moving() && result instanceof SearchRows) {
        for (const { start, end } of result.loadedRanges()) this.excludeMoving(result, start, end);
      }
      this.error.set("");
      if (change === "replace") this.reveal.set(this.revision);
    });
    previous?.dispose();
    for (const listener of [...this.resultListeners]) listener(result);
  }

  private cancel() {
    const state = this.state();
    if (state.kind === "scheduled") clearTimeout(state.timer);
    if (state.kind === "running" || state.kind === "refreshing") {
      const id = state.id;
      void this.withService(client => client.cancel(id)).catch(error => console.error(String(error)));
    }
  }

  private async withService<T>(request: (client: SearchClient) => Promise<T>): Promise<T> {
    this.serviceRequests++;
    try {
      return await request(this.client);
    } finally {
      this.serviceRequests--;
      if (this.serviceRequests === 0) {
        if (this.state().kind === "closed") this.client.dispose();
        else if (this.state().kind === "suspended") this.client.release();
      }
    }
  }

  private schedule(change: ResultChange, delay = 0) {
    if (this.state().kind === "closed" || this.state().kind === "suspended") return;
    this.cancel();
    this.reveal.set(null);
    const revision = ++this.revision;
    this.state.set({ kind: "scheduled", timer: setTimeout(() => void this.search(revision, change), delay) });
  }

  canRefresh() {
    return this.state().kind === "ready" && !this.moving() && this.location().category !== "bin" &&
      (this.rows() != null || this.notice() === "unreachable" || this.notice() === "timeout");
  }

  async refreshLive(allowed: () => boolean) {
    const id = ++this.revision;
    await this.search(id, "renew", allowed);
    const rows = this.result();
    if (id === this.revision && rows instanceof SearchRows && rows.expired) {
      await this.search(++this.revision, "renew");
    }
  }

  private async queryRows(id: number, options: SearchOptions, change: ResultChange, current: () => boolean):
    Promise<SearchRows | QueryNotice | undefined> {
    const snapshot = await this.withService(client => client.query(id, options));
    if (!current()) { snapshot.dispose(); return; }
    const notice = snapshot.notice;
    if (notice) { snapshot.dispose(); return notice; }
    const rows = new SearchRows(snapshot,
      message => { if (this.result() === rows) this.error.set(message); },
      () => { if (this.result() === rows && this.state().kind === "ready") this.schedule("renew"); },
      (source, start, end) => this.excludeMoving(source, start, end));
    if (change !== "renew" || !this.visibleRowCount) return rows;
    const start = this.firstVisibleRow;
    try {
      if (await rows.prepareViewport(start, start + this.visibleRowCount)) return rows;
      rows.dispose();
      return "sessionExpired";
    } catch (error) {
      rows.dispose();
      throw error;
    }
  }

  private async search(id: number, change: ResultChange, allowed?: () => boolean) {
    const { text, category, source } = this.location();
    this.state.set(category === "bin" ? { kind: "readingBin" } : { kind: allowed ? "refreshing" : "running", id });
    const sort = this.sortClause();
    const options: SearchOptions = {
      text: category === "all" ? text : (category + ": " + text).trimEnd(), source,
      sort, ...this.flags(),
      ...this.searchDefaults,
    };
    const current = () => id === this.revision && (!allowed || allowed());
    const fail = (notice: ResultNotice) => {
      if (allowed && this.rows() && isRefreshFailure(notice)) {
        this.error.set(this.preferences?.label(refreshFailureLabels[notice]) ?? "");
      } else this.installResult(notice, change);
    };
    try {
      let rows: ResultRows;
      if (category === "bin") {
        const list = await (this.bin ??= RecycleBin.read());
        if (id !== this.revision) return;
        rows = binRows(list.filter(text, this.flags().caseSensitive, sort));
      } else {
        let result = await this.queryRows(id, options, change, current);
        if (result === "sessionExpired" && !allowed && current()) {
          result = await this.queryRows(id, options, change, current);
        }
        if (!current()) {
          if (typeof result === "object") result.dispose();
          return;
        }
        if (!result) return;
        if (typeof result === "string") {
          if (result !== "sessionExpired") fail(result);
          else if (!allowed) fail("searchFailed");
          return;
        }
        rows = result;
      }
      this.installResult(rows, change);
    } catch (error) {
      if (!current()) return;
      if (category === "bin") this.releaseBin();
      console.error(String(error));
      fail(category === "bin" ? "binUnavailable" : "searchFailed");
    } finally {
      if (id === this.revision) this.state.set({ kind: "ready" });
    }
  }

  close() {
    if (this.state().kind === "closed") return;
    this.cancel();
    ++this.revision;
    this.state.set({ kind: "closed" });
    this.rows()?.dispose();
    this.releaseBin();
    if (this.serviceRequests === 0) this.client.dispose();
  }
}
