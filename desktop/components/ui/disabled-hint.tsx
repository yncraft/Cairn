import type { JSX, ViewStyle } from "nsh";
import { View } from "nsh";

import { buttonCorner, feedback, rounded } from "../../lib/ui/theme";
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
    <If when={active()} else={props.children}>
      <View
        testID={props.testID}
        focusable={keyboard()}
        role={keyboard() ? "group" : undefined}
        accessibilityLabel={props.label}
        accessibilityDescription={props.reason}
        focusVisibleStyle={keyboard() ? feedback.focusRing() : undefined}
        tooltip={<TooltipContent delay={400} shortcut={props.shortcut} side={keyboard() ? "top" : "bottom"}>{props.reason}</TooltipContent>}
        style={[rounded(buttonCorner("sm")), props.style ?? null]}
      >
        {props.children}
      </View>
    </If>
  );
}
