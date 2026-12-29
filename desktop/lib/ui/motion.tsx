// Derived from NSH examples/nsh-gallery-ui (Apache-2.0, © Longbridge); modified. See NOTICE.

import type { ViewStyle } from "nsh";
import { cleanup, createAnimatedValue, reduceMotion } from "nsh";

import { motion as themeMotion, terminal, type MotionSpringSpec, type Timing } from "./theme";
export function cssMotion(
  m: Timing,
  spring?: MotionSpringSpec,
): {
  transitionProperty?: ViewStyle["transitionProperty"];
  transitionDuration?: number;
  transitionTimingFunction?: ViewStyle["transitionTimingFunction"];
} {
  if (reduceMotion()) return { transitionProperty: "none", transitionDuration: 0 };
  if (spring) {
    return { transitionTimingFunction: themeMotion.springCss(spring) };
  }
  const curve = m.timingFunction;
  return {
    transitionDuration: m.duration,
    transitionTimingFunction: Array.isArray(curve)
      ? `cubic-bezier(${curve.join(", ")})`
      : "ease-out",
  };
}

export function presetFrameStyles(
  name: Parameters<typeof themeMotion.preset>[0],
  options?: {
    readonly side?: "top" | "bottom" | "left" | "right";
    readonly distance?: number;
    readonly fromScale?: number;
  },
): { style: ViewStyle; starting?: ViewStyle; ending?: ViewStyle } {
  if (terminal || reduceMotion()) return { style: {} };
  const preset = themeMotion.preset(name);
  const enter = themeMotion.enterSpec(name, options);
  const exit = themeMotion.exitSpec(
    name,
    options ? { side: options.side, distance: options.distance } : undefined,
  );
  const enterFrames = enter.keyframes;
  const exitFrames = exit.keyframes;
  if (!enterFrames || !exitFrames || Array.isArray(enterFrames) || Array.isArray(exitFrames)) {
    return { style: {} };
  }
  const num = (value: unknown): number | undefined => {
    if (typeof value === "number") return value;
    if (typeof value === "string") return Number(value);
    return undefined;
  };
  const frame = (frames: typeof enterFrames, at: 0 | 1): ViewStyle => {
    const transform: NonNullable<ViewStyle["transform"]> = [];
    const scale = num(frames.scale?.[at]);
    const translateX = num(frames.translateX?.[at]);
    const translateY = num(frames.translateY?.[at]);
    if (scale !== undefined) transform.push({ scale });
    if (translateX !== undefined) transform.push({ translateX });
    if (translateY !== undefined) transform.push({ translateY });
    const opacity = num(frames.opacity?.[at]);
    return {
      ...(opacity !== undefined ? { opacity } : {}),
      ...(transform.length > 0 ? { transform } : {}),
      ...(preset.fromBlur > 0 ? { filter: `blur(${preset.fromBlur}px)` } : {}),
    };
  };
  const properties = preset.fromBlur > 0 ? "opacity, transform, filter" : "opacity, transform";
  return {
    style: themeMotion.presetTransition(name, properties),
    starting: frame(enterFrames, 0),
    ending: {
      ...frame(exitFrames, 1),
      ...themeMotion.presetTransition(name, properties, true),
    },
  };
}

export type MotionProperty = "colors" | "opacity" | "transform" | "shadow";

export function motionClass(
  property: MotionProperty | readonly MotionProperty[],
  timing: Timing = themeMotion.instant,
): string {
  const groups = typeof property === "string" ? [property] : property;
  const utility = groups.length === 1 ? `transition-${groups[0]}` : "transition";
  const curve = timing.timingFunction;
  const ease = Array.isArray(curve) ? `ease-[cubic-bezier(${curve.join(",")})]` : "ease-out";
  return `${utility} duration-[${timing.duration}ms] ${ease} motion-reduce:transition-none`;
}

export function pressTransition(also?: string): ViewStyle {
  const spring = themeMotion.pressSpring;
  return {
    transitionProperty: also ? `${also}, transform` : "transform",
    ...cssMotion(themeMotion.pressTiming, spring && !reduceMotion() ? spring : undefined),
  };
}

export function buttonStateTransition(): ViewStyle {
  return pressTransition("background-color, border-color, box-shadow, opacity");
}

export function createRejectShake() {
  const offset = createAnimatedValue(0);
  cleanup(() => { void offset.stop(); });
  return {
    style: { transform: [{ translateX: offset }] } satisfies ViewStyle,
    play() {
      if (reduceMotion()) return;
      const timing = themeMotion.shake;
      void offset.keyframes(
        [{ offset: 0.2, value: -2 }, { offset: 0.6, value: 2 }, -1, 0],
        { duration: timing.duration, easing: timing.timingFunction },
      );
    },
  };
}
