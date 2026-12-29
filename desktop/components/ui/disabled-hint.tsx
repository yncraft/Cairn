import type { JSX, ViewStyle } from "nsh";
import { View } from "nsh";

import { buttonCorner, feedback, motion, rounded } from "../../lib/ui/theme";
import { TooltipContent } from "./tooltip";

export function DisabledHint(props: {
  disabled?: boolean;
  reason?: string;
  testID?: string;
  style?: ViewStyle;
  shortcut?: string;
  children?: JSX.Element;
} & ({ reach: "hover"; label?: never } | { reach?: "keyboard"; label: string })) {
  const active = () => !!props.disabled && !!props.reason;
  const keyboard = () => props.reach !== "hover";
  return (
    <View
      testID={props.testID}
      focusable={active() && keyboard()}
      role={active() && keyboard() ? "group" : undefined}
      accessibilityLabel={active() ? props.label : undefined}
      accessibilityDescription={active() ? props.reason : undefined}
      focusVisibleStyle={active() && keyboard() ? feedback.focusRing() : undefined}
      tooltip={
        active() ? (
          <TooltipContent delay={motion.delay.disabledHint} shortcut={props.shortcut} shortcutDisabled side={keyboard() ? "top" : "bottom"}>
            {props.reason}
          </TooltipContent>
        ) : undefined
      }
      style={[rounded(buttonCorner("sm")), props.style ?? null]}
    >
      {props.children}
    </View>
  );
}
