import { batch, signal, type ReadonlyListSource } from "nsh";
import type { BinMatches, ContentSnippet, SearchSnapshot } from "cairn-native";

export type VisibleRow = { index: number; result: ReturnType<SearchSnapshot["row"]> };

export interface ResultRows {
  current(): ReadonlyListSource<VisibleRow>;
  readonly propertyIndexDisabled?: boolean;
  readonly indexVersion?: string | null;
  readonly totalSize: string | null;
  preview?(index: number): ContentSnippet[];
  /** Reads the cache without requesting a page. */
  peek(index: number): VisibleRow["result"];
  /** Up to `limit` cached indices in ascending order. */
  loadedIndices(limit: number): number[];
  readonly loadedCount: number;
  /** Sorted, merged cache ranges `[start, end)`. */
  loadedRanges(): { start: number; end: number }[];
  dispose(): void;
}

/** A sparse selection changes display ranks, without fetching any additional pages. */
export class RemainingRows implements ResultRows {
  constructor(readonly source: ResultRows, readonly removed: readonly number[]) {}

  private countBefore(index: number, visible: boolean) {
    let lo = 0, hi = this.removed.length;
    while (lo < hi) {
      const mid = (lo + hi) >>> 1;
      const before = visible ? this.removed[mid] - mid <= index : this.removed[mid] < index;
      if (before) lo = mid + 1; else hi = mid;
    }
    return lo;
  }

  original(index: number) { return index + this.countBefore(index, true); }
  get firstRemoved() { return this.removed[0]; }
  originalSpans(first: number, last: number): (readonly [number, number])[] {
    const spans: [number, number][] = [];
    let start = this.original(first);
    const end = this.original(last);
    for (let i = start - first; i < this.removed.length && this.removed[i] < end; i++) {
      const gap = this.removed[i];
      if (start < gap) spans.push([start, gap - 1]);
      start = gap + 1;
    }
    spans.push([start, end]);
    return spans;
  }

  rank(index: number) { return index - this.countBefore(index, false); }
  get propertyIndexDisabled() { return this.source.propertyIndexDisabled; }
  get indexVersion() { return this.source.indexVersion; }
  get loadedCount() { return this.source.loadedCount - this.removed.length; }
  readonly totalSize = null;
  current(): ReadonlyListSource<VisibleRow> {
    const base = this.source.current();
    return {
      length: base.length - this.removed.length,
      at: index => ({ index, result: base.at(this.original(index)).result }),
    };
  }
  preview(index: number) { return this.source.preview?.(this.original(index)) ?? []; }
  peek(index: number) { return this.source.peek(this.original(index)); }
  loadedRanges() {
    return this.source.loadedRanges().map(({ start, end }) => ({ start: this.rank(start), end: this.rank(end) }))
      .filter(range => range.start < range.end);
  }
  loadedIndices(limit: number) {
    const out: number[] = [];
    for (const { start, end } of this.loadedRanges()) {
      for (let i = start; i < end && out.length < limit; i++) out.push(i);
      if (out.length === limit) break;
    }
    return out;
  }
  dispose() { this.source.dispose(); }
}

export function binRows(matches: BinMatches): ResultRows {
  const source: ReadonlyListSource<VisibleRow> = {
    length: matches.count,
    at: index => ({ index, result: matches.row(index) }),
  };
  return { current: () => source, totalSize: matches.totalSize, peek: index => matches.row(index),
    loadedIndices: limit => Array.from({ length: Math.min(limit, matches.count) }, (_, index) => index),
    loadedCount: matches.count, loadedRanges: () => matches.count ? [{ start: 0, end: matches.count }] : [],
    dispose: () => matches.dispose() };
}

class RowSource implements ReadonlyListSource<VisibleRow> {
  constructor(
    readonly length: number,
    readonly revision: number,
    private owner: SearchRows,
    private changedPage?: number,
  ) {}

  at(index: number): VisibleRow {
    return this.owner.read(index, this.revision);
  }

  spliceFrom(previous: readonly VisibleRow[] | ReadonlyListSource<VisibleRow>): readonly [number, number, number] | undefined {
    if (!(previous instanceof RowSource) || previous.owner !== this.owner ||
        previous.revision + 1 !== this.revision || this.changedPage === undefined) return undefined;
    const start = this.changedPage * this.owner.pageSize;
    const size = Math.min(this.owner.pageSize, this.length - start);
    return [start, size, size] as const;
  }
}

export class SearchRows {
  readonly propertyIndexDisabled;
  readonly indexVersion;
  readonly pageSize: number;
  readonly totalSize;
  readonly current;
  private readonly available = new Map([[0, 0]]);
  private readonly pending = new Set<number>();
  private revision = 0;
  private state: "active" | "expired" | "disposed" = "active";

  constructor(private snapshot: SearchSnapshot, private onError: (message: string) => void, private onExpired: () => void,
    private onPage?: (rows: SearchRows, start: number, end: number) => void) {
    this.indexVersion = snapshot.indexVersion;
    this.propertyIndexDisabled = snapshot.propertyIndexDisabled;
    this.pageSize = snapshot.pageSize;
    this.totalSize = snapshot.totalSize;
    this.current = signal(new RowSource(snapshot.count, this.revision, this));
  }

  get expired() { return this.state === "expired"; }

  async prepareViewport(start: number, end: number) {
    const count = this.snapshot.count;
    const first = Math.max(1, Math.floor(Math.min(start, count - 1) / this.pageSize));
    for (let page = first; page * this.pageSize < Math.min(count, end); page++) {
      if (!await this.snapshot.load(page * this.pageSize)) return false;
      this.available.set(page, 0);
    }
    return true;
  }

  read(index: number, revision: number): VisibleRow {
    if (this.state === "disposed") return { index, result: null };
    const page = Math.floor(index / this.pageSize);
    const version = this.available.get(page);
    if (version !== undefined && version <= revision) return { index, result: this.snapshot.row(index) };
    if (this.state === "active" && version === undefined && !this.pending.has(page)) void this.load(page);
    return { index, result: null };
  }

  private async load(page: number) {
    this.pending.add(page);
    try {
      const available = await this.snapshot.load(page * this.pageSize);
      if (this.state !== "active") return;
      if (!available) {
        this.state = "expired";
        this.onExpired();
        return;
      }
      this.available.set(page, ++this.revision);
      const start = page * this.pageSize;
      batch(() => {
        this.onPage?.(this, start, Math.min(start + this.pageSize, this.snapshot.count));
        this.current.set(new RowSource(this.snapshot.count, this.revision, this, page));
      });
    } catch (error) {
      if (this.state === "active") this.onError(String(error));
    } finally {
      this.pending.delete(page);
      if (this.state === "disposed" && !this.pending.size) this.snapshot.dispose();
    }
  }

  preview(index: number) {
    return this.state === "disposed" ? [] : this.snapshot.preview(index);
  }

  peek(index: number): VisibleRow["result"] {
    if (this.state === "disposed") return null;
    const page = Math.floor(index / this.pageSize);
    const version = this.available.get(page);
    if (version === undefined || version > this.revision) return null;
    return this.snapshot.row(index);
  }

  loadedIndices(limit: number): number[] {
    const indices: number[] = [];
    for (const page of [...this.available.keys()].sort((a, b) => a - b)) {
      if (this.available.get(page)! > this.revision) continue;
      const start = page * this.pageSize;
      const end = Math.min(start + this.pageSize, this.snapshot.count);
      for (let index = start; index < end && indices.length < limit; index++) indices.push(index);
      if (indices.length >= limit) break;
    }
    return indices;
  }

  get loadedCount(): number {
    let count = 0;
    for (const page of this.available.keys()) {
      if (this.available.get(page)! > this.revision) continue;
      count += Math.max(0, Math.min(this.pageSize, this.snapshot.count - page * this.pageSize));
    }
    return count;
  }

  loadedRanges(): { start: number; end: number }[] {
    if (this.state === "disposed") return [];
    const ranges: { start: number; end: number }[] = [];
    for (const page of [...this.available.keys()].sort((a, b) => a - b)) {
      if (this.available.get(page)! > this.revision) continue;
      const start = page * this.pageSize;
      const end = Math.min(start + this.pageSize, this.snapshot.count);
      const last = ranges[ranges.length - 1];
      if (last && last.end === start) last.end = end; else ranges.push({ start, end });
    }
    return ranges;
  }

  dispose() {
    if (this.state === "disposed") return;
    this.state = "disposed";
    if (!this.pending.size) this.snapshot.dispose();
  }
}
