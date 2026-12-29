// Derived from NSH examples/nsh-gallery-ui (Apache-2.0, © Longbridge); modified. See NOTICE.

import { space } from "../../lib/ui/spacing";
import { type JSX, type ViewStyle, cleanup, keyboardFrame, reduceMotion, safeArea, signal, View, windowSize } from "nsh";
import { Dialog as BaseDialog, type DialogProps as BaseDialogProps } from "nsh/base";

import {
  colors,
  layerSurface,
  motion,
  rounded,
  surfaceBorderWidth,
  terminal,
  shape,
  stroke,
  type ResolvedSurface,
} from "../../lib/ui/theme";
import { isTopModalRoot, Layers, setModalRootOpen } from "../../lib/ui/layer";
import { lookClasses } from "../../lib/ui/look";
import { cssMotion, presetFrameStyles } from "../../lib/ui/motion";
import { backdrop } from "../../lib/ui/popup";
import { SurfaceFrame, titleBarInset } from "../../lib/ui/surface";

type DialogProps = Pick<BaseDialogProps, "accessibilityLabel" | "backdropTestID" | "onOpen" | "onOpenChange" | "closeOnEscape" | "closeOnBackdropPress"> & {
  width: number;
  style: ViewStyle;
  boxStyle?: ViewStyle;
  children?: JSX.Element;
};

export function Dialog(props: DialogProps) {
  const instant = () => terminal || reduceMotion();
  const root = {};
  const frames = presetFrameStyles("dialogEnter");
  const entered = signal(instant());
  let enterFrame: number | undefined;
  function startEnter() {
    if (entered() || instant()) {
      entered.set(true);
      return;
    }
    cancelAnimationFrame(enterFrame);
    enterFrame = requestAnimationFrame(() => {
      enterFrame = requestAnimationFrame(() => { entered.set(true); });
    });
  }
  cleanup(() => {
    cancelAnimationFrame(enterFrame);
    setModalRootOpen(root, false);
  });
  setModalRootOpen(root, true);
  const backdropPhase = (): ViewStyle | null => {
    if (instant()) return null;
    return {
      ...cssMotion(motion.fast),
      transitionProperty: "opacity",
      opacity: entered() ? 1 : 0,
    };
  };
  const phaseStyle = (): ViewStyle | null => entered() ? null : frames.starting ?? null;
  const card = () => lookClasses(dialogCard());
  return (
    <BaseDialog
      animation="none"
      accessibilityLabel={props.accessibilityLabel}
      backdropTestID={props.backdropTestID}
      closeOnEscape={props.closeOnEscape}
      closeOnBackdropPress={props.closeOnBackdropPress}
      onOpenChange={props.onOpenChange}
      onOpen={() => { startEnter(); props.onOpen?.(); }}
      backdropClass={lookClasses(backdrop()).class}
      backdropStyle={backdropPhase()}
      style={dialogBox(props.width, props.boxStyle)}
    >
      <>
        <SurfaceFrame
          look={cardSurface(layerSurface("modal"), props.style)}
          class={card().class}
          style={[card().rest, props.style, frames.style, phaseStyle()]}
        >
          <View style={{ flexGrow: 1, flexShrink: 1, minHeight: 0 }}>{props.children}</View>
        </SurfaceFrame>
        {() => (isTopModalRoot(root) ? <Layers /> : null)}
      </>
    </BaseDialog>
  );
}

function dialogCap(): number {
  return Math.max(
    0,
    windowSize().height -
      safeArea().top -
      titleBarInset("top") -
      Math.max(safeArea().bottom, keyboardFrame().height) -
      48,
  );
}

function dialogBox(width: number, style: ViewStyle = {}): ViewStyle {
  const cap = dialogCap();
  const clamp = <T extends ViewStyle["height"]>(value: T): T =>
    (typeof value === "number" ? Math.min(value, cap) : value) as T;
  return {
    margin: "auto",
    width,
    maxWidth: "90%",
    alignSelf: "center",
    ...style,
    maxHeight: clamp(style.maxHeight ?? cap),
    height: clamp(style.height),
  };
}

function dialogCard(): ViewStyle {
  const modal = terminal ? null : layerSurface("modal").materialStyle;
  const edge = modal?.borderColor;
  return {
    flexGrow: 1,
    flexShrink: 1,
    minHeight: 0,
    ...rounded(shape.modal),
    borderWidth: terminal
      ? stroke.hairline
      : surfaceBorderWidth(typeof edge === "string" ? edge : undefined),
    padding: space.frame,
    gap: space.group,
    ...(modal ?? {}),
    ...(terminal ? { borderColor: colors.border } : null),
  };
}

function cardSurface(modal: ResolvedSurface, own: ViewStyle): ResolvedSurface {
  return own.backgroundColor === undefined ? modal : { ...modal, platformProps: {} };
}
