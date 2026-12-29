// Derived from NSH examples/nsh-gallery-ui (Apache-2.0, © Longbridge); modified. See NOTICE.

import type { JSX, ViewProps, ViewStyle } from "nsh";
import { context, split, untracked, View } from "nsh";
import { titleBar } from "nsh/desktop";

import {
  colors,
  layerSurface,
  rounded,
  shape,
  stroke,
  surface,
  surfaceBody,
  surfaceBorderWidth,
  terminal,
  TERMINAL_COLUMN,
  TERMINAL_ROW,
  type ResolvedSurface,
} from "./theme";
import { density } from "./sizes";

export function titleBarInset(edge: "top" | "bottom" | "left" | "right"): number {
  const bar = titleBar();
  const height = bar.height > 0 ? bar.height : 0;
  if (height === 0) return 0;
  if (edge === "left") return bar.left > 0 ? height : 0;
  if (edge === "right") return bar.right > 0 ? height : 0;
  return height;
}

interface CardSurfaceOptions {
  padded?: boolean;
  corner?: number;
  elevation?: boolean;
  terminalBox?: boolean;
}

export function cardSurface(o?: CardSurfaceOptions): ViewStyle {
  if (terminal && o?.terminalBox !== false) {
    return {
      borderWidth: stroke.hairline,
      borderColor: colors.border,
      paddingVertical: TERMINAL_ROW - 1,
      paddingHorizontal: 2 * TERMINAL_COLUMN - 1,
    };
  }
  const card = (o?.elevation === false ? surfaceBody("card") : surface("card")).style;
  return {
    ...card,
    ...rounded(o?.corner ?? shape.container),
    borderWidth: surfaceBorderWidth(card.borderColor as string | undefined),
    ...(o?.padded ? { padding: density.pad } : {}),
  };
}

const GlassContext = context<() => boolean>(() => false);

function drawnSurface(look: ResolvedSurface, nested = false): ResolvedSurface {
  if (!nested || look.material === null) return look;
  if (look.layer !== undefined) return layerSurface(look.layer, { nested: true });
  if (look.role === undefined) return look;
  return surface(look.role, { nested: true });
}

interface SurfaceFrameProps extends Omit<ViewProps, "children"> {
  readonly look: ResolvedSurface;
  readonly children?: JSX.Element;
}

export function SurfaceFrame(props: SurfaceFrameProps) {
  const [, rest] = split(props, ["look", "children"]);
  const parent = GlassContext();
  const look = () => drawnSurface(props.look, parent());
  const ownsGlass = untracked(() => props.look.material !== null);
  const inside = () => ownsGlass || parent();
  const frameStyle = () => {
    if (props.look.material === null || !parent()) return rest.style;
    const resolved = look();
    const baseStyle = Array.isArray(rest.style)
      ? [...rest.style]
      : rest.style != null
        ? [rest.style]
        : [];
    return [
      ...baseStyle,
      {
        backgroundColor: resolved.materialStyle.backgroundColor,
        backdropFilter: resolved.materialStyle.backdropFilter,
        glassEffect: resolved.materialStyle.glassEffect,
        glassTintColor: resolved.materialStyle.glassTintColor,
      },
    ];
  };
  return (
    <GlassContext.Provider value={inside}>
      <View
        ios={look().platformProps.ios}
        macos={look().platformProps.macos}
        windows={look().platformProps.windows}
        android={look().platformProps.android}
        {...rest}
        style={frameStyle()}
      >
        {props.children}
      </View>
    </GlassContext.Provider>
  );
}
