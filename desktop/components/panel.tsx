import { cleanup, signal, Text, View, type JSX, type ViewStyle } from "nsh";
import { space } from "../lib/ui/spacing";
import { measureTextAt, trackTruncation } from "../lib/ui/text";
import { feedback, font } from "../lib/ui/theme";
import { TooltipContent } from "./ui/tooltip";
import { Button } from "./ui/button";
import { Dialog, DialogContent } from "./ui/dialog";
import { DisabledHint } from "./ui/disabled-hint";

export function Panel(props: {
  name: string; width: number; close: () => void; onOpen?: () => void; locked?: boolean; style?: ViewStyle; boxStyle?: ViewStyle; children?: JSX.Element;
}) {
  return <Dialog open onOpen={props.onOpen} onOpenChange={open => { if (!open && !props.locked) props.close(); }}>
    <DialogContent accessibilityLabel={props.name} backdropTestID="panel-backdrop" width={props.width} scroll={false}
      closeOnEscape={!props.locked} closeOnBackdropPress={!props.locked}
      boxStyle={props.boxStyle}
      style={{ padding: 0, overflow: "hidden", ...props.style }}>{props.children}</DialogContent>
  </Dialog>;
}

export type Confirmation = {
  title: string;
  item?: { name: string; location: string };
  description: string;
  action: string;
  destructive: boolean;
  apply: () => Promise<void>;
};

function ConfirmationTitle(props: { request: Confirmation }) {
  const size = font.size("label");
  const weight = 600;
  const title = () => props.request.title;
  const { onLayout, truncated } = trackTruncation(() => measureTextAt(size, weight)(title()));
  return <Text testID="confirm-title" role="header" class="min-w-0 rounded-sm text-foreground"
    style={{ fontSize: size, fontWeight: weight, lineHeight: font.lineHeight("label"), numberOfLines: 1, textOverflow: "ellipsis-middle" }}
    accessibilityLabel={title()} accessibilityDescription={props.request.item?.location}
    onLayout={onLayout} focusable={truncated()} focusVisibleStyle={feedback.focusRing()}
    tooltip={truncated() ? <TooltipContent testID="confirm-title-hint">{props.request.item?.name ?? title()}</TooltipContent> : undefined}>
    {title()}
  </Text>;
}

export function ConfirmationPanel(props: { request: Confirmation; cancel: string; busyReason?: string; close: () => void }) {
  const state = signal<"ready" | "running" | "closed" | { error: string }>("ready");
  cleanup(() => state.set("closed"));
  const running = () => state() === "running";
  const failure = () => {
    const value = state();
    return typeof value === "object" ? value.error : "";
  };
  async function apply() {
    if (running() || state() === "closed") return;
    state.set("running");
    try {
      await props.request.apply();
      if (state() === "running") props.close();
    } catch (error) {
      if (state() === "running") state.set({ error: String(error) });
    }
  }
  return <Panel name={props.request.title} width={360} close={props.close} locked={running()}>
    <View class="min-h-0 shrink" style={{ padding: space.section, gap: space.related }} testID="confirmation">
      <ConfirmationTitle request={props.request} />
      <Text class="text-muted-foreground" style={{ fontSize: 13, lineHeight: 18 }}>{props.request.description}</Text>
      <If when={failure()}><Text testID="confirm-error" role="alert" class="text-xs text-destructive">{failure()}</Text></If>
      <View class="flex-row-reverse items-center shrink-0" style={{ gap: space.related, paddingTop: space.section - space.related }}>
        <Button testID="confirm-action" size="sm" variant={props.request.destructive ? "destructive" : "default"}
          pending={running()} pendingFailed={!!failure()} acknowledge={false} onPress={apply}>{props.request.action}</Button>
        <DisabledHint label={props.cancel} testID="confirm-cancel-hint" disabled={running()} reason={props.busyReason}>
          <Button testID="confirm-cancel" size="sm" variant="secondary"
            disabled={running()}
            onPress={props.close}>{props.cancel}</Button>
        </DisabledHint>
      </View>
    </View>
  </Panel>;
}
