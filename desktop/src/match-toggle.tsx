import { computed, Text, View } from "nsh";
import { Button as ToggleButton } from "nsh/base";

import { tooltipBubble } from "../components/ui/tooltip";
import { createPressScale } from "../lib/ui/press-scale";
import { colors, feedback, font } from "../lib/ui/theme";
import type { SearchMetrics } from "../lib/shell-layout";

export function MatchToggle(props: {
  testID: string;
  selected: boolean;
  label: string;
  shortcut?: string;
  text: string;
  metrics: SearchMetrics;
  onPress: () => void;
}) {
  const press = createPressScale();
  const fill = computed(() => props.selected ? { backgroundColor: colors.primary } : undefined);
  return (
    <ToggleButton
      testID={props.testID}
      selected={props.selected}
      accessibilityLabel={props.label}
      tooltip={tooltipBubble(props.label, { shortcut: props.shortcut })}
      onPress={props.onPress}
      onPressDown={press.down}
      onPressUp={press.up}
      class="items-center justify-center rounded"
      focusVisibleStyle={feedback.focusRing()}
      hitSlop={props.metrics.matchHitSlop}
      style={{
        width: props.metrics.row,
        height: props.metrics.matchHeight,
        ...press.style,
      }}
      selectedStyle={fill()}
      hoverStyle={fill() ?? feedback.hoverStyle()}
      activeStyle={fill() ?? feedback.pressStyle("ghost")}
    >
      <View class="w-full" style={press.labelStyle}>
        <Text style={{ textAlign: "center", fontSize: props.metrics.label, color: props.selected ? colors.primaryForeground : colors.mutedForeground }}>
          <If when={props.text === ".*"} else={props.text}><Text style={{ fontWeight: font.weight("title") }}>.</Text>*</If>
        </Text>
      </View>
    </ToggleButton>
  );
}
