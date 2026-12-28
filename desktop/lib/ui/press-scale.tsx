import type { ViewStyle } from "nsh";
import { Animated, cleanup, createAnimatedValue, reduceMotion } from "nsh";

import { animate, motion, press } from "./theme";

const WIDE_BUTTON = 240;
const WIDE_SCALE = 0.98;

function pressScaleEnabled(): boolean {
  return !reduceMotion() && press.scale < 1;
}

export function createPressScale(o?: { compact?: boolean; enabled?: () => boolean }) {
  const scale = createAnimatedValue(1);
  cleanup(() => { void scale.stop(); });
  let labelStyle: ViewStyle | undefined;
  let wide = false;

  const target = () => {
    if (o?.compact) return press.compactScale;
    return wide ? WIDE_SCALE : press.scale;
  };

  const allowed = () => (o?.enabled?.() ?? true) && pressScaleEnabled();

  return {
    setWide(width: number) {
      wide = width > WIDE_BUTTON;
    },
    down() {
      if (!allowed()) {
        scale.set(1);
        return;
      }
      void animate(scale, target(), motion.pressTiming);
    },
    up() {
      if (!allowed()) {
        scale.set(1);
        return;
      }
      void animate(scale, 1, motion.release);
    },
    get style(): ViewStyle {
      if (!allowed()) return {};
      return { transform: [{ scale }] };
    },
    get labelStyle(): ViewStyle {
      if (!allowed()) return {};
      return labelStyle ??= { transform: [{ scale: Animated.divide(createAnimatedValue(1), scale) }] };
    },
  };
}
