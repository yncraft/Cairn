import { space } from "../lib/ui/spacing";
import { cleanup, computed, context, effect, reduceMotion, signal, Text, View } from "nsh";
import { windowState } from "nsh/desktop";
import { alpha, font, motion, shape } from "../lib/ui/theme";

const modifiers = new Set(["Ctrl", "Alt", "Shift"]);
const pollMs = 32;

export function createShortcutKeys(readShortcutKeys: (keys: string[]) => string[]) {
  const pressed = signal<ReadonlySet<string>>(new Set());
  const subscribers = new Map<string, number>();
  let timer: ReturnType<typeof setInterval> | undefined;

  function poll() {
    const down = readShortcutKeys([...subscribers.keys()]);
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

  return { pressed, observe };
}

export const ShortcutKeys = context<ReturnType<typeof createShortcutKeys> | null>(null);

type ShortcutHintProps = {
  chord: string;
  enabled: boolean;
  ink: string;
  testID?: string;
};

export function ShortcutHint(props: ShortcutHintProps) {
  const keyboard = ShortcutKeys();
  const keys = computed(() => props.chord.split("+"));
  const active = () => props.enabled && !!windowState()?.focused;
  effect(() => {
    if (keyboard && active()) cleanup(keyboard.observe(keys()));
  });
  const matches = computed(() => {
    if (!keyboard) return false;
    const held = keyboard.pressed();
    return held.size === keys().length && keys().every(key => held.has(key));
  });
  const glyph = () => ({ fontSize: font.size("detail"), lineHeight: font.lineHeight("detail"), color: props.ink });

  return <View testID={props.testID} class="flex-row items-center shrink-0" accessible
    accessibilityLabel={props.chord} style={{ pointerEvents: "none" }}>
    <Each of={keys()}>{(key, index) => {
      const down = () => active() && (modifiers.has(key()) ? keyboard?.pressed().has(key()) : matches());
      return <>
        <If when={index() > 0}><Text style={{ ...glyph(), opacity: 0.64 }}>+</Text></If>
        <View testID={"keycap-" + props.chord + "-" + key()} class="items-center justify-center"
          style={{ minWidth: 16, height: 18, paddingHorizontal: space.inline }}>
          <View class="absolute inset-0" testID={"key-fill-" + props.chord + "-" + key()}
            style={{
              borderRadius: shape.control,
              backgroundColor: alpha(props.ink, 0.12),
              opacity: down() ? 1 : 0,
              transform: [{ scale: down() && !reduceMotion() ? 0.94 : 1 }],
              transitionProperty: "opacity, transform",
              transitionDuration: down() ? motion.keycap.down : motion.keycap.up,
              transitionTimingFunction: "ease-out",
            }} />
          <Text style={{ ...glyph(), opacity: 0.74, textAlign: "center" }}>{key()}</Text>
        </View>
      </>;
    }}</Each>
  </View>;
}
