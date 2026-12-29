import { computed, fontScale, OffscreenCanvas, signal, type Bounds } from "nsh";

export function measureTextAt(size: number, weight = 400) {
  const context = new OffscreenCanvas(1, 1).getContext("2d");
  context.font = `${weight} ${size * fontScale()}px system-ui`;
  return (text: string) => context.measureText(text).width;
}

export function trackTruncation(textWidth: () => number) {
  const available = signal(0);
  return {
    onLayout: ({ bounds }: { bounds: Bounds }) => available.set(bounds.size.width),
    truncated: computed(() => available() > 0 && textWidth() > available()),
  };
}
