import { themeTiming } from "../lib/ui/timing";
import { space } from "../lib/ui/spacing";
import { defineTheme } from "../lib/ui/schema";
import winui from "./winui";

const hover = { color: "foreground", alpha: 0.07 } as const;
const floating = { background: "popover", material: null } as const;
const floatingSurface = { material: null, light: floating, dark: floating } as const;

function elevation(contact: number, middle: number, ambient: number) {
  const shadow = (y: number, opacity: number) => `0 ${y}px ${y * 2}px rgba(0,0,0,${opacity})`;
  const stack = (near: number, far: number) =>
    [shadow(1, contact), shadow(near, middle), shadow(far, ambient)].join(", ");
  return { md: stack(2, 6), lg: stack(4, 12), xl: stack(4, 16) };
}
const pressedTint = 0.11;
const raisedHover = {
  background: { color: "foreground", alpha: pressedTint },
  border: null, borderTop: null, borderBottom: null,
} as const;
const raisedPress = { ...raisedHover, background: { color: "foreground", alpha: 0.16 } } as const;
const primary = { background: "primary", border: null, borderBottom: null } as const;

const cairn = defineTheme({
  id: "cairn",
  label: "Cairn",
  accent: "theme",
  extends: winui.spec,
  tokens: {
    radius: { curve: "circular" },
    tints: {
      light: { destructive: "#fbecea" },
      dark: { destructive: "#463032" },
    },
  },
  metrics: {
    density: { pointer: { pad: space.group, gap: space.related } },
    control: { pointer: { padding: space.related, gap: space.related } },
    item: { pointer: { inset: space.inline, pad: space.related, bleed: space.inline } },
  },
  elevation: {
    light: elevation(0.065, 0.055, 0.055),
    dark: elevation(0.22, 0.16, 0.14),
  },
  surfaces: {
    overlay: { ...floatingSurface, shadow: "lg" },
    modal: { ...floatingSurface, shadow: "xl" },
    hint: { ...floatingSurface, shadow: "md" },
    primary: { light: primary, dark: primary },
  },
  feedback: {
    hover: { fill: hover, surface: { light: raisedHover, dark: raisedHover } },
    press: {
      scale: 0.97,
      compactScale: 0.92,
      tint: pressedTint,
      surface: { foreground: "foreground", light: raisedPress, dark: raisedPress },
      primary: { background: "primary", foreground: "primary-foreground", opacity: 0.85 },
    },
    disabled: { contentOpacity: 0.45 },
    focus: { style: "outline", width: 2, offset: 0 },
  },
  controls: {
    button: { secondary: { face: hover, edge: "none" }, shade: "none" },
    list: { item: { hover, highlight: "accent" } },
  },
  motion: {
    ...themeTiming,
    presets: {
      ...themeTiming.presets,
      dialogEnter: { fromScale: 1, fromY: 0, fromBlur: 0, timing: "base", spring: false },
      popoverEnter: { fromScale: 1, fromY: 0, fromBlur: 0, timing: "fast", spring: false },
    },
  },
});

export default cairn;
