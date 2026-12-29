// Derived from NSH examples/nsh-gallery-ui (Apache-2.0, © Longbridge); modified. See NOTICE.

import type { StyleProp, TextProps, TextStyle, ViewStyle } from "nsh";
import {
  cleanup,
  createAnimatedValue,
  effect,
  reduceMotion,
  ScreenTransition,
  shadersAvailable,
  signal,
  split,
  Text,
  untracked,
} from "nsh";

import {
  animate as animateValue,
  colors,
  motion as themeMotion,
  press,
  terminal,
  type MotionSpringSpec,
  type Timing,
} from "./theme";
import { type Live, read } from "./utils";

export const motionScale = {
  grow: 0.5,
  pop: 0.9,
  swap: 0.86,
  swell: 1.08,
} as const;

export const motionRise = {
  mount: 6,
  roll: 10,
} as const;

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

export function loopMotionStyle(name: "spin" | "pulse"): ViewStyle {
  if (reduceMotion()) return {};
  const timing = name === "spin" ? themeMotion.spin : themeMotion.pulse;
  return {
    animationName: name,
    animationDuration: timing.duration,
    animationTimingFunction: timing.cssTimingFunction ?? "linear",
    animationIterationCount: "infinite",
  };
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

interface PressSinkOptions {
  readonly scale?: Live<number | undefined>;
  readonly compact?: boolean;
  readonly also?: string;
}

export function pressSink(o?: PressSinkOptions): {
  readonly activeStyle: ViewStyle;
  readonly transition: ViewStyle;
} {
  return {
    get activeStyle(): ViewStyle {
      if (reduceMotion() || press.scale >= 1) return {};
      const sink =
        o?.scale !== undefined
          ? (read(o.scale) ?? press.scale)
          : o?.compact
            ? press.compactScale
            : press.scale;
      return { transform: [{ scale: sink }] };
    },
    get transition(): ViewStyle {
      return pressTransition(o?.also);
    },
  };
}

export function compactSinkClass(state: "active" | "group-active" = "active"): string {
  if (press.scale >= 1) return "";
  return `${state}:scale-[${press.compactScale}]`;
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

export function Roll(
  props: Omit<TextProps, "children"> & {
    value: number;
    style?: StyleProp<TextStyle>;
    children: string;
  },
) {
  const [, rest] = split(props, ["value", "style", "children"]);
  const offset = createAnimatedValue(0);
  const opacity = createAnimatedValue(1);
  const shown = signal(props.value);
  let active = false;
  let generation = 0;
  effect(() => {
    const next = props.value;
    const at = shown();
    if (next === at) return;
    shown.set(next);
    if (reduceMotion()) {
      generation++;
      active = false;
      offset.set(0);
      opacity.set(1);
      return;
    }
    if (!active) {
      const away = next > at ? motionRise.roll : -motionRise.roll;
      offset.set(away);
      opacity.set(0);
    }
    const mine = ++generation;
    active = true;
    const timing = themeMotion.fast;
    void Promise.all([animateValue(offset, 0, timing), animateValue(opacity, 1, timing)]).then(
      (results) => {
        if (mine === generation && results.every((result) => result.finished)) active = false;
      },
    );
  });
  return (
    <Text
      {...rest}
      style={[
        { color: colors.foreground },
        props.style ?? null,
        { transform: [{ translateY: offset }], opacity },
      ]}
    >
      {props.children}
    </Text>
  );
}

export function mountEnter(o?: {
  readonly offsetY?: number;
  readonly timing?: Timing;
  readonly enabled?: () => boolean;
}): () => ViewStyle | null {
  const run = !terminal && !reduceMotion() && untracked(() => o?.enabled?.() ?? true);
  if (!run) return () => null;
  const opacity = createAnimatedValue(0);
  const offsetY = createAnimatedValue(o?.offsetY ?? motionRise.mount);
  const timing = o?.timing ?? themeMotion.base;
  cleanup(() => {
    void opacity.stop();
    void offsetY.stop();
  });
  effect(() => {
    untracked(() => {
      void Promise.all([animateValue(opacity, 1, timing), animateValue(offsetY, 0, timing)]);
    });
  });
  return () => ({ opacity, transform: [{ translateY: offsetY }] });
}

export interface ThemeTransitionProps {
  readonly value: string | number | boolean;
  readonly duration?: number;
}

export function ThemeTransition(props: ThemeTransitionProps) {
  return (
    <>
      {() => {
        const sw = themeMotion.themeSwitch;
        if (sw.kind === "none" || terminal) return null;
        if (sw.shader && shadersAvailable()) {
          return (
            <ScreenTransition
              value={props.value}
              source={sw.shader}
              duration={props.duration ?? sw.duration}
              fallback="fade"
            />
          );
        }
        return (
          <ScreenTransition
            value={props.value}
            duration={props.duration ?? sw.duration}
            fallback="fade"
          />
        );
      }}
    </>
  );
}
