import { cleanup, computed, effect, reduceMotion, signal, Text, View } from "nsh";
import { windowState } from "nsh/desktop";
import { DesktopShell } from "cairn-native";
import { alpha, font, shape } from "../lib/ui/theme";

const modifiers = new Set(["Ctrl", "Alt", "Shift"]);
const pollMs = 32;
const pressed = signal<ReadonlySet<string>>(new Set());
const subscribers = new Map<string, number>();
let timer: ReturnType<typeof setInterval> | undefined;

function poll() {
  const down = DesktopShell.pressedShortcutKeys([...subscribers.keys()]);
  const current = pressed();
  if (down.length !== current.size || down.some(key => !current.has(key))) pressed.set(new Set(down));
}

function observe(chord: string[]) {
  const keys = new Set([...chord, ...modifiers]);
  for (const key of keys) subscribers.set(key, (subscribers.get(key) ?? 0) + 1);
  if (timer === undefined) timer = setInterval(poll, pollMs);
  return () => {
    for (const key of keys) {
      const count = subscribers.get(key)!;
      if (count === 1) subscribers.delete(key);
      else subscribers.set(key, count - 1);
    }
    if (subscribers.size) return;
    clearInterval(timer);
    timer = undefined;
    pressed.set(new Set());
  };
}

type ShortcutHintProps = {
  chord: string;
  enabled: boolean;
  ink: string;
  testID?: string;
};

export function ShortcutHint(props: ShortcutHintProps) {
  const keys = computed(() => props.chord.split("+"));
  const active = () => props.enabled && !!windowState()?.focused;
  effect(() => {
    if (active()) cleanup(observe(keys()));
  });
  const matches = computed(() => {
    const held = pressed();
    return held.size === keys().length && keys().every(key => held.has(key));
  });
  const glyph = () => ({ fontSize: font.size("detail"), lineHeight: font.lineHeight("detail"), color: props.ink });

  return <View testID={props.testID} class="flex-row items-center shrink-0" accessible
    accessibilityLabel={props.chord} style={{ pointerEvents: "none" }}>
    <Each of={keys()}>{(key, index) => {
      const down = () => active() && (modifiers.has(key()) ? pressed().has(key()) : matches());
      const timing = () => ({ transitionDuration: down() ? 65 : 120, transitionTimingFunction: "ease-out" as const });
      return <>
        <If when={index() > 0}><Text style={{ ...glyph(), opacity: 0.64, marginHorizontal: 1 }}>+</Text></If>
        <View testID={"keycap-" + props.chord + "-" + key()} class="items-center justify-center"
          style={{ minWidth: font.lineHeight("detail"), height: 18, paddingHorizontal: 3,
            transform: [{ scale: down() && !reduceMotion() ? 0.94 : 1 }],
            transitionProperty: "transform", ...timing() }}>
          <View class="absolute inset-0" testID={"key-fill-" + props.chord + "-" + key()}
            style={{ borderRadius: shape.control, backgroundColor: alpha(props.ink, 0.12),
              opacity: down() ? 1 : 0, transitionProperty: "opacity", ...timing() }} />
          <Text style={{ ...glyph(), opacity: 0.74, textAlign: "center" }}>{key()}</Text>
        </View>
      </>;
    }}</Each>
  </View>;
}
