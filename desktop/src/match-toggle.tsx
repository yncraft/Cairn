import { createAnimatedValue, effect, reduceMotion, Text, View } from "nsh";
import { Button as ToggleButton } from "nsh/base";

import { tooltipBubble } from "../components/ui/tooltip";
import { colors, feedback } from "../lib/ui/theme";
import { withoutPressTransform } from "../lib/ui/press-stretch";
import type { SearchMetrics } from "../lib/shell-layout";

const BOUNCE = 1.12;
const UP_MS = 120;
const DOWN_MS = 180;

export function MatchToggle(props: {
  testID: string;
  selected: boolean;
  label: string;
  shortcut?: string;
  text: string;
  metrics: SearchMetrics;
  tabId: string;
  onPress: () => void;
}) {
  const scale = createAnimatedValue(1);
  let primed = false;
  let seenOn = props.selected;
  let seenTab = props.tabId;
  let bounce = 0;

  effect(() => {
    const on = props.selected;
    const tab = props.tabId;
    if (!primed || tab !== seenTab) {
      primed = true;
      seenOn = on;
      seenTab = tab;
      bounce++;
      void scale.stop();
      scale.set(1);
      return;
    }
    if (on && !seenOn && !reduceMotion()) {
      const mine = ++bounce;
      scale.set(1);
      void scale.timing(BOUNCE, { duration: UP_MS, easing: [0.3, 0.6, 0.3, 1] }).then((result) => {
        if (mine !== bounce || !result.finished) return;
        void scale.timing(1, { duration: DOWN_MS, easing: [0, 0, 0, 1] });
      });
    } else if (!on) {
      bounce++;
      void scale.stop();
      scale.set(1);
    }
    seenOn = on;
  });

  return (
    <ToggleButton
      testID={props.testID}
      selected={props.selected}
      accessibilityLabel={props.label}
      tooltip={tooltipBubble(props.label, { shortcut: props.shortcut })}
      onPress={props.onPress}
      class="items-center justify-center rounded"
      focusVisibleStyle={feedback.focusRing()}
      style={{
        width: props.metrics.row,
        height: props.metrics.control,
        borderWidth: 1,
        borderColor: "transparent",
        overflow: "visible",
      }}
      hoverStyle={props.selected ? undefined : feedback.hoverStyle()}
      activeStyle={props.selected ? undefined : withoutPressTransform(feedback.pressStyle("ghost"))}
      selectedStyle={{ backgroundColor: colors.primary }}
    >
      <View style={{ transform: [{ scale }], overflow: "visible" }}>
        <Text style={{ fontSize: props.metrics.label, color: props.selected ? colors.primaryForeground : colors.mutedForeground }}>
          {props.text}
        </Text>
      </View>
    </ToggleButton>
  );
}
