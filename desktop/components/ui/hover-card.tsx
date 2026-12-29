// Derived from NSH examples/nsh-gallery-ui (Apache-2.0, © Longbridge); modified. See NOTICE.

import type { JSX, StyleProp, ViewStyle } from "nsh";
import { split } from "nsh";
import {
  HoverCard as BaseHoverCard,
  type HoverCardProps as BaseHoverCardProps,
} from "nsh/base";

import { control, rounded } from "../../lib/ui/theme";
import { layerMaterial } from "../../lib/ui/layer";
import { joinClass, lookClasses } from "../../lib/ui/look";
import { PopIn, popInStyles, popoverSurface, type PopupPositioning } from "../../lib/ui/popup";
type HoverCardProps = Omit<BaseHoverCardProps, "placement" | "offset" | "margin"> &
  PopupPositioning & {
    compact?: boolean;
    width?: number;
    class?: string;
    classList?: Record<string, boolean | null | undefined>;
    style?: StyleProp<ViewStyle>;
    children?: JSX.Element;
  };

export function HoverCard(props: HoverCardProps) {
  const [, rest] = split(props, [
    "children",
    "compact",
    "width",
    "class",
    "classList",
    "style",
    "side",
    "align",
    "sideOffset",
    "collisionPadding",
    "testID",
  ]);
  const side = () => props.side ?? "bottom";
  const look = () => lookClasses(popoverSurface({ compact: props.compact, width: props.width }));
  return (
    <BaseHoverCard
      {...rest}
      placement={side()}
      align={props.align}
      offset={props.sideOffset}
      margin={props.collisionPadding}
      popupMacos={props.popupMacos ?? layerMaterial("popover").popupMacos}
      popupWindows={props.popupWindows ?? layerMaterial("popover").popupWindows}
      popupStyle={{
        ...rounded(control("popup").corner),
        ...popInStyles(side()).style,
      }}
      popupStartingStyle={popInStyles(side()).starting}
      popupEndingStyle={popInStyles(side()).ending}
    >
      <PopIn
        testID={props.testID}
        class={joinClass(look().class, props.class)}
        classList={props.classList}
        style={[look().rest, props.style ?? null]}
      >
        {props.children}
      </PopIn>
    </BaseHoverCard>
  );
}
