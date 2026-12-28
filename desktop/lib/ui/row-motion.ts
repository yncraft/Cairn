import { AnimatedValue, cleanup, effect, LayoutAnimation, linkedSignal, reduceMotion, untracked, type ViewStyle } from "nsh";
import { space } from "./spacing";
import { feedback, motion } from "./theme";

type RowChange = { index: number; direction: "remove" | "restore" };

export function createRowMotion<T>(
  layout: "list" | "table",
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
    if (!reduced && layout === "list") return { change, reduced, content: null };

    // DataTable recycles row positions. Move only the new cell content within its clip.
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
    if (!active.reduced) {
      const delay = layout === "list" ? duration / 2 : exit / 2;
      const fade = { type: "easeOut", property: "opacity" } as const;
      LayoutAnimation.configureNext({
        duration,
        delete: { ...fade, duration: exit },
        create: { ...fade, duration: duration - delay, delay },
        update: { type: "easeOut", duration: duration - exit, delay: active.change.direction === "remove" ? exit : 0 },
      });
    }
    if (!active.content) return;
    const { value } = active.content;
    cleanup(() => { void value.stop(); });
    void value.timing(active.reduced ? 1 : 0, {
      duration: active.reduced ? motion.instant.duration : duration - exit,
      delay: active.reduced ? 0 : exit,
      easing: motion.fast.timingFunction,
    }).then(({ finished }) => {
      if (finished && current() === active) current.set(null);
    });
  });

  return (index: number) => {
    const active = current();
    return active && index >= active.change.index ? active.content?.style : undefined;
  };
}
