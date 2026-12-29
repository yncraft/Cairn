// Derived from NSH examples/nsh-gallery-ui (Apache-2.0, © Longbridge); modified. See NOTICE.

import type { ViewStyle } from "nsh";

import { colors, feedback, resolveColor } from "./theme";
import { lookClasses, stateClass, type LookState, type LookVariant } from "./look";

export function disabledClass(state = "disabled"): string {
  const fade = `opacity-[${feedback.disabled.contentOpacity}]`;
  return state ? `${state}:${fade}` : fade;
}

export function disabledFadeClass(state = "disabled"): string {
  return feedback.disabled.replaceFace ? "" : disabledClass(state);
}

export function disabledFaceClass(
  face: ViewStyle | null | undefined,
  state: LookState = "disabled",
): string {
  const faceClass = face ? lookClasses(face, state).class : "";
  return [faceClass, disabledFadeClass(state)].filter(Boolean).join(" ");
}

export function enabledStateClass(
  disabled: boolean,
  style: ViewStyle | null | undefined,
  state: LookState,
): string | undefined {
  return disabled ? undefined : lookClasses(style, state).class;
}

export function fillInkClass(ink: string | undefined, state?: LookVariant): string {
  if (!ink || ink === resolveColor(colors.foreground)) return "";
  const plain = lookClasses({ color: ink }).class;
  return state ? stateClass(plain, state) : plain;
}
