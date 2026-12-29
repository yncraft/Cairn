import { AnimatedValue, cleanup, computed, effect, linkedSignal, pixelRatio, reduceMotion, signal, untracked, type ViewStyle } from "nsh";
import { space } from "./spacing";
import { feedback, motion } from "./theme";

type RowChange = { index: number; direction: "remove" | "restore" };

function easeOutCubic(t: number) {
  const remaining = Math.max(0, 1 - Math.min(1, Math.max(0, t)));
  return 1 - remaining * remaining * remaining;
}

export function createRowMotion<T>(
  read: () => T,
  describe: (before: T, after: T) => RowChange | null,
) {
  let previous = untracked(read);
  const current = linkedSignal(() => {
    const next = read();
    const before = previous;
    previous = next;
    if (before === next) return null;
    const change = untracked(() => describe(before, next));
    if (!change) return null;
    const reduced = untracked(reduceMotion);
    const distance = change.direction === "remove" ? space.related : -space.related;
    const value = new AnimatedValue(reduced ? untracked(() => feedback.passive.valueOpacity) : distance);
    const style: ViewStyle = reduced ? { opacity: value } : { transform: [{ translateY: value }] };
    return { change, reduced, content: { value, style } };
  });

  effect(() => {
    const active = current();
    if (!active) return;
    const duration = motion.fast.duration;
    const exit = duration / 4;
    const { value } = active.content;
    cleanup(() => { void value.stop(); });
    void value.timing(active.reduced ? 1 : 0, {
      duration: active.reduced ? motion.instant.duration : duration - exit,
      delay: active.reduced ? 0 : active.change.direction === "remove" ? exit : 0,
      easing: motion.fast.timingFunction,
    }).then(({ finished }) => {
      if (finished && current() === active) current.set(null);
    });
  });

  return (index: number) => {
    const active = current();
    return active && index >= active.change.index ? active.content.style : undefined;
  };
}

export type ListRowItem<T> = { item: T; exiting: boolean };

/**
 * Choreographs list item removal and restoration with measured row/container height:
 * - Remove: exit fade (0..40ms) -> height collapse & neighbor glide (40..160ms, ease-out)
 * - Restore: height expand & neighbor glide (0..120ms, ease-out, retargeting mid-flight) -> enter fade (80..160ms)
 * - Reduced motion: instant height update + brief opacity cross-fade on affected rows
 */
export function createListRowMotion<T>(options: {
  all: () => readonly T[];
  visible: () => readonly T[];
  pending: () => T | null;
  same: (a: T, b: T) => boolean;
  rowHeight: number;
  visibleRows: number;
}) {
  const makeElapsed = () => signal(0);
  type Elapsed = ReturnType<typeof makeElapsed>;
  type SlotPhase =
    | { kind: "idle" }
    | { kind: "removing"; item: T; index: number; elapsed: Elapsed }
    | { kind: "restoring"; item: T; fromHeight: number; elapsed: Elapsed };

  const duration = () => motion.fast.duration;
  const exit = () => duration() / 4;
  const move = () => duration() - exit();

  const heightFor = (state: SlotPhase) => {
    if (state.kind === "idle") return 0;
    const t = state.elapsed();
    if (state.kind === "removing") {
      const progress = t <= exit() ? 0 : easeOutCubic((t - exit()) / move());
      return options.rowHeight * (1 - progress);
    }
    const progress = easeOutCubic(t / move());
    return state.fromHeight + (options.rowHeight - state.fromHeight) * progress;
  };

  let previous = untracked(options.pending);
  let lastState: SlotPhase = { kind: "idle" };
  const phase = linkedSignal<SlotPhase>(() => {
    const next = options.pending();
    const before = previous;
    previous = next;
    if (before === next || untracked(reduceMotion)) {
      lastState = { kind: "idle" };
      return lastState;
    }
    if (next && !before) {
      const all = untracked(options.all);
      const visible = untracked(options.visible);
      const index = all.findIndex(item => options.same(item, next));
      lastState = index < 0 || visible.length === 0
        ? { kind: "idle" }
        : { kind: "removing", item: next, index, elapsed: makeElapsed() };
      return lastState;
    }
    if (!next && before) {
      const all = untracked(options.all);
      if (!all.some(item => options.same(item, before))) {
        lastState = { kind: "idle" };
        return lastState;
      }
      const fromHeight = lastState.kind === "removing" && options.same(lastState.item, before)
        ? untracked(() => heightFor(lastState))
        : 0;
      lastState = { kind: "restoring", item: before, fromHeight: Math.max(1, fromHeight), elapsed: makeElapsed() };
      return lastState;
    }
    lastState = { kind: "idle" };
    return lastState;
  });

  const reducedFade = createRowMotion(options.pending, (before, after) => {
    if (!untracked(reduceMotion)) return null;
    const target = after ?? before;
    if (!target) return null;
    const index = options.all().findIndex(item => options.same(item, target));
    return index < 0 ? null : { index, direction: after ? "remove" : "restore" };
  });

  effect(() => {
    const state = phase();
    if (state.kind === "idle") return;
    const running = state;
    const total = duration();
    const start = performance.now();
    let frame = requestAnimationFrame(tick);
    function tick(now: number) {
      const next = Math.min(total, Math.max(0, now - start));
      running.elapsed.set(next);
      if (next < total) frame = requestAnimationFrame(tick);
      else if (untracked(phase) === running) {
        lastState = { kind: "idle" };
        phase.set(lastState);
      }
    }
    cleanup(() => cancelAnimationFrame(frame));
  });

  const snap = (value: number) => {
    const scale = pixelRatio();
    return Math.round(value * scale) / scale;
  };

  const entries = computed((): ListRowItem<T>[] => {
    const items = options.visible().map(item => ({ item, exiting: false }));
    const state = phase();
    if (state.kind === "removing" && items.length > 0) {
      const at = Math.min(state.index, items.length);
      items.splice(at, 0, { item: state.item, exiting: true });
    }
    return items;
  });

  const height = computed(() => {
    const visibleCount = options.visible().length;
    const max = options.visibleRows * options.rowHeight;
    const state = phase();
    if (state.kind === "removing" && visibleCount > 0) {
      return Math.min(max, snap(visibleCount * options.rowHeight + heightFor(state)));
    }
    if (state.kind === "restoring" && visibleCount > 0) {
      return Math.min(max, snap((visibleCount - 1) * options.rowHeight + heightFor(state)));
    }
    return Math.min(visibleCount, options.visibleRows) * options.rowHeight;
  });

  function rowStyle(entry: ListRowItem<T>, index: number): ViewStyle {
    const state = phase();
    if (entry.exiting && state.kind === "removing") {
      const t = state.elapsed();
      const opacity = t >= exit() ? 0 : 1 - easeOutCubic(t / exit());
      return { height: snap(heightFor(state)), opacity, overflow: "hidden", pointerEvents: "none" };
    }
    if (!entry.exiting && state.kind === "restoring" && options.same(entry.item, state.item)) {
      const t = state.elapsed();
      const enterStart = duration() / 2;
      const opacity = t <= enterStart ? 0.01 : 0.01 + 0.99 * easeOutCubic((t - enterStart) / (duration() - enterStart));
      return { height: snap(heightFor(state)), opacity, overflow: "hidden" };
    }
    return { height: options.rowHeight, ...reducedFade(index) };
  }

  return { entries, height, rowStyle };
}
