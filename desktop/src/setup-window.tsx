import { space } from "../lib/ui/spacing";
import { Animated, cleanup, computed, createAnimatedValue, effect, keymap, List, reduceMotion, registerFont, signal, Text, View, type InputRef, type ListRef, type ViewRef } from "nsh";
import { Progress } from "nsh/base";
import { Application, type FileDialog, Window } from "nsh/desktop";
import { ScrollbarSettings, Setup, type SetupAction, type SetupProgress, type SetupState } from "cairn-maintenance";
import { Icon } from "nsh-icon";
import { CircleAlert, CircleCheck, X } from "../lib/icons";
import { Button, IconButton } from "../components/ui/button";
import { DisabledHint } from "../components/ui/disabled-hint";
import { Panel } from "../components/panel";
import { useScrollbars } from "../components/ui/scrollbar";
import { TitleBar } from "../components/title-bar";
import { ToolbarInput } from "../components/toolbar-input";
import { colors, font, motion, shape, stroke } from "../lib/ui/theme";
import { shellLayout } from "../lib/shell-layout";
import { followProgress, statusOpacity } from "../lib/shell-motion";

type Client = Pick<Setup, "state" | "title" | "label" | "percent" | "submit" | "pathError" | "uninstall" | "log" | "openInstalled">;
type Label = (key: string) => string;
type Flow =
  | { kind: "ready"; state: SetupState }
  | { kind: "browse" | "log"; state: SetupState }
  | { kind: "working"; state: SetupState; progress: SetupProgress };

const size = { width: 520, height: 240 };
const titleHeight = shellLayout.titleHeight;
const actionSize = { size: "sm", style: { minHeight: shellLayout.rowHeight } } as const;
const mark = "data:image/svg+xml," + encodeURIComponent(Setup.mark());
const copy = { fontSize: shellLayout.labelSize, lineHeight: shellLayout.labelSize * 1.5 };
const headingLine = { fontSize: 16, lineHeight: 20 };
const chinese = /\p{Script=Han}/u;
const latinHeading = { fontFamily: "Cormorant", fontWeight: 600 } as const;
const chineseHeading = { fontFamily: "Noto Serif SC", fontWeight: 400 } as const;
void registerFont(Setup.wordmarkFont());
void registerFont(Setup.descriptorFont());
void registerFont(Setup.chineseHeadingFont());

function SetupTitle(props: { subtitle: string }) {
  const descriptor = chinese.test(props.subtitle) ? chineseHeading.fontFamily : latinHeading.fontFamily;
  return <TitleBar contentClass="flex-row items-center" contentStyle={{ gap: space.related }}
    style={{ height: titleHeight, minHeight: titleHeight, backgroundColor: colors.background }}>
    <Icon icon={mark} size={20} class="text-foreground" />
    <View class="flex-row gap-2" style={{ alignItems: "baseline" }}>
      <Text class="text-foreground" style={{ ...headingLine, ...latinHeading }}>Cairn</Text>
      <Text class="text-muted-foreground" style={{ fontSize: copy.fontSize, lineHeight: copy.fontSize * 1.25, fontFamily: descriptor }}>{props.subtitle}</Text>
    </View>
  </TitleBar>;
}

function Heading(props: { text: string; log?: boolean }) {
  const runs = computed(() => props.text.match(/\p{Script=Han}+|\P{Script=Han}+/gu) ?? []);
  return <Text role="header"
    class="text-foreground" style={props.log ? { fontSize: 14, lineHeight: 20 } : headingLine}>
    <Each of={runs()}>{run =>
      <Text style={chinese.test(run()) ? chineseHeading : latinHeading}>{run()}</Text>
    }</Each>
  </Text>;
}

function TransactionProgress(props: { progress: SetupProgress; client: Client }) {
  const caption = () => props.client.label(props.progress.caption);
  const value = () => props.progress.percent;
  const waiting = computed(() => value() == null);
  const width = signal(0);
  const segment = 0.25;
  const fraction = followProgress(() => (value() ?? 0) / 100);
  const sweep = createAnimatedValue(0);
  effect(() => {
    if (!waiting()) return;
    if (reduceMotion()) {
      sweep.set(0.5);
      return;
    }
    const loop = Animated.loop(Animated.timing(sweep, {
      toValue: 1, duration: motion.sweep.duration, easing: motion.sweep.timingFunction,
    }));
    void loop.start();
    cleanup(() => loop.stop());
  });
  const offset = computed(() => waiting()
    ? sweep.mul(1 + segment).sub(segment).mul(width())
    : fraction.sub(1).mul(width()));
  return <View class="gap-2">
    <View class="flex-row items-center justify-between gap-2">
      <Text class="flex-1 min-w-0 text-muted-foreground" style={copy} accessibilityLiveRegion="polite">{caption()}</Text>
      <If when={!waiting()}>
        <Text testID="setup-percent" class="shrink-0 text-muted-foreground" style={{ ...copy, fontVariant: "tabular-nums" }}>
          {props.client.percent(value()!)}
        </Text>
      </If>
    </View>
    <Progress testID="setup-progress" accessibilityLabel={caption()} indeterminate={waiting()} value={value() ?? undefined}
      onLayout={({ bounds }) => width.set(bounds.size.width)}
      trackClass="h-2 bg-muted overflow-hidden" trackStyle={{ borderRadius: shape.control }}
      indicatorClass="h-2 bg-primary"
      indicatorStyle={{ width: waiting() ? `${segment * 100}%` : "100%", borderRadius: shape.control,
        opacity: width() ? waiting() ? 0.6 : 1 : 0, transform: [{ translateX: offset() }] }} />
  </View>;
}

function SetupLog(props: { lines: string[]; label: Label; close: () => void }) {
  const rowHeight = 18;
  let pageHeight = 0;
  let list: ListRef | undefined;
  let offset = 0;
  function move(delta: number) {
    list?.scrollToOffset({ offset: Math.max(0, offset + delta), animated: false });
  }
  cleanup(keymap.bind({
    home: () => list?.scrollToOffset({ offset: 0, animated: false }),
    end: () => list?.scrollToEnd({ animated: false }),
    up: () => move(-rowHeight), down: () => move(rowHeight),
    pageup: () => move(-pageHeight), pagedown: () => move(pageHeight),
  }, { when: "always" }));
  const title = props.label("log_viewer_title");
  return <Panel name={title} width={488} boxStyle={{ height: "100%" }} close={props.close}>
    <View class="flex-row items-center justify-between px-3" style={{ height: 36 }}>
      <Heading text={title} log />
      <IconButton icon={X} size="sm" {...shellLayout.compactIconButton}
        accessibilityLabel={props.label("window_close")} onPress={props.close} />
    </View>
    <View selectable class="flex-1 min-h-0 mb-3">
      <List testID="setup-log" ref={node => { list = node; }} each={props.lines} scrollbar
        class="flex-1 min-h-0" estimatedItemSize={rowHeight}
        onLayout={({ bounds }) => { pageHeight = Math.floor(bounds.size.height / rowHeight) * rowHeight; }}
        onScroll={event => { offset = event.offset.y; }}>
        {line => <Text class="text-foreground px-3" style={{ fontFamily: "Consolas", fontSize: copy.fontSize, lineHeight: rowHeight }}>{line()}</Text>}
      </List>
    </View>
  </Panel>;
}

const actionKey: Record<SetupAction, string> = {
  install: "action_install", uninstall: "action_uninstall", open: "action_open_app",
  removeFiles: "action_remove_remaining", retry: "action_retry", rediscover: "action_retry",
};

export function SetupWindow(props: { client: Client; openFolder: typeof FileDialog.openFolder }) {
  const client = props.client;
  const label = (key: string) => client.label(key);
  const uninstall = client.uninstall();
  const initial = client.state();
  const flow = signal<Flow>({ kind: "ready", state: initial });
  const state = () => flow().state;
  const progress = computed(() => {
    const current = flow();
    return current.kind === "working" ? current.progress : current.state.progress;
  });
  const busy = () => flow().kind !== "ready" || !!progress();
  const heading = computed(() => progress() ? label(uninstall ? "uninstall_progress_title" : "progress_title") : state().heading);
  const action = () => state().action;
  const closeLabel = () => label(state().page === "uninstalled" ? "action_finish" : state().page === "uninstall" ? "action_cancel" : "action_close");
  const folder = signal(initial.folder);
  const error = signal<{ kind: "path" | "action"; message: string } | null>(null);
  const pathError = () => error()?.kind === "path" ? error()?.message : undefined;
  function validatePath(value: string) {
    const message = client.pathError(value);
    error.set(message ? { kind: "path", message } : null);
    return !message;
  }
  const log = signal<string[] | null>(null);
  const location = () => state().page === "location";
  let input: InputRef | undefined;
  let logButton: ViewRef | undefined;

  function close() {
    if (busy()) return;
    if (log()) {
      log.set(null);
      logButton?.focus();
    } else Application.quit();
  }

  async function auxiliary(task: "browse" | "log") {
    if (busy()) return;
    const previous = flow();
    flow.set({ kind: task, state: previous.state });
    error.set(null);
    try {
      if (task === "browse") {
        const path = await props.openFolder({ title: label("location_title") });
        if (path != null) folder.set(path);
      } else log.set(await client.log());
    } catch {
      error.set({ kind: "action", message: label(task === "log" ? "error_open_log" : "error_browse") });
    } finally {
      flow.set(previous);
      if (task === "browse") input?.focus();
    }
  }

  async function submit() {
    const next = action();
    if (busy() || !next) return;
    error.set(null);
    if (next === "open") {
      try { client.openInstalled(); close(); }
      catch { error.set({ kind: "action", message: label("error_launch") }); }
      return;
    }
    if (location() && !validatePath(folder())) {
      input?.focus();
      return;
    }
    const previous = flow();
    function publish(update: SetupProgress) {
      flow.set({ kind: "working", state: previous.state, progress: update });
    }
    publish({ caption: uninstall ? "uninstall_progress_working" : "progress_preparing" });
    try {
      const result = await client.submit(folder(), update => {
        if (flow().kind === "working") publish(update);
      });
      folder.set(result.folder);
      flow.set({ kind: "ready", state: result });
    } catch {
      flow.set(previous);
      error.set({ kind: "action", message: label("error_maintenance") });
    }
  }

  function content() {
    useScrollbars(ScrollbarSettings.autoHide);
    effect(() => {
      if (log()) return;
      cleanup(keymap.bind("escape", close, { when: "always" }));
    });
    const opacity = statusOpacity(() => progress() ? "working" : state().page);
    return <View class="flex-1 bg-background">
      <SetupTitle subtitle={label(uninstall ? "uninstall_subtitle" : "setup_subtitle")} />
      <View class="flex-1 bg-card">
        <View class="px-3 py-4 gap-3" style={{ opacity }}>
          <View class="flex-row items-center gap-2">
            <Heading text={heading()} />
            <If when={!progress() && state().page === "failed"}>
              <Icon icon={CircleAlert} size={shellLayout.iconSize} class="text-destructive" />
            </If>
            <If when={!progress() && ["maintenance", "finished", "uninstalled"].includes(state().page)}>
              <Icon icon={CircleCheck} size={shellLayout.iconSize} class="text-foreground" />
            </If>
          </View>
          <If when={progress()} else={<View class="gap-2">
            <If when={location()}>
              <View class="flex-row items-stretch gap-2">
                <View class="flex-1 min-w-0 flex-row items-center border rounded px-2" style={{ borderColor: pathError() ? colors.destructive : colors.input }}>
                  <ToolbarInput testID="setup-path" ref={node => { input = node; }} value={folder()} disabled={busy()}
                    style={{ fontFamily: font.sans, fontSize: copy.fontSize }}
                    accessibilityLabel={heading()} accessibilityDescription={pathError()}
                    accessibilityState={{ invalid: !!pathError() }} onSubmit={() => void submit()}
                    onChange={event => { folder.set(event.value); if (pathError()) validatePath(event.value); }} />
                </View>
                <DisabledHint label={label("action_browse")} disabled={busy()} reason={label("setup_busy")}>
                  <Button size="sm" style={{ flexGrow: 1 }} testID="setup-browse" variant="outline" disabled={busy()} onPress={() => void auxiliary("browse")}>
                    {label("action_browse")}
                  </Button>
                </DisabledHint>
              </View>
            </If>
            <If when={!location() || !error()}>
              <Text class="text-muted-foreground" style={copy}>{state().description}</Text>
            </If>
            <Each of={state().notices}>{notice =>
              <Text class="text-muted-foreground" style={copy}>{notice()}</Text>
            }</Each>
            <If when={error()}>{failure =>
              <Text testID="setup-error" role="alert" class="text-destructive" style={copy}>
                {failure().message}
              </Text>
            }</If>
          </View>}>{value => <TransactionProgress client={client} progress={value()} />}</If>
        </View>
      </View>
      <View style={{ height: stroke.hairline, backgroundColor: colors.line }} />
      <View class="flex-row items-center justify-between px-3" style={{ height: 40, opacity }}>
        <If when={progress()} else={<>
          <View>
            <If when={state().hasLog}>
              <DisabledHint label={label("action_view_log")} disabled={busy()} reason={label("setup_busy")}>
                <Button {...actionSize} testID="setup-view-log" ref={node => { logButton = node; }} variant="ghost" disabled={busy()} onPress={() => void auxiliary("log")}>
                  {label("action_view_log")}
                </Button>
              </DisabledHint>
            </If>
          </View>
          <View class="flex-row items-center gap-2">
            <If when={!location()}>
              <DisabledHint label={closeLabel()} disabled={busy()} reason={label("setup_busy")}>
                <Button {...actionSize} testID="setup-close" variant={action() ? "ghost" : "default"} disabled={busy()} onPress={close}>
                  {closeLabel()}
                </Button>
              </DisabledHint>
            </If>
            <If when={action()}>{next =>
              <DisabledHint label={label(actionKey[next()])} disabled={busy()} reason={label("setup_busy")}>
                <Button {...actionSize} testID={"setup-" + next()} disabled={busy()} onPress={() => void submit()}
                  variant={next() === "uninstall" || next() === "removeFiles" ? "destructive" : "default"}>
                  {label(actionKey[next()])}
                </Button>
              </DisabledHint>
            }</If>
          </View>
        </>}>
          <Text class="text-muted-foreground" style={copy}>{label(uninstall ? "progress_do_not_close_uninstall" : "progress_do_not_close")}</Text>
        </If>
      </View>
      <If when={log()}>{lines => <SetupLog lines={lines()} label={label} close={close} />}</If>
    </View>;
  }

  return <Window id="main" title={client.title()} defaultSize={size} defaultPosition="center"
    resizable={false} maximizable={false} closable={!busy()} closeOnPress={false} onClosePress={close}
    titleBar={{ style: "hidden", height: titleHeight, controlsOffset: { x: 0, y: 0 } }}>{content}</Window>;
}
