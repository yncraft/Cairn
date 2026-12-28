import { cleanup, computed, effect, reduceMotion, signal, untracked } from "nsh";
import { motion } from "./theme";

type Phase =
  | { kind: "idle" }
  | { kind: "waiting"; until: number }
  | { kind: "spinning"; visible: number }
  | { kind: "settling"; until: number; spinning: boolean; success: boolean }
  | { kind: "confirmed"; until: number }
  | { kind: "leaving"; until: number; success: boolean };

export function usePendingAck(o: {
  pending: () => boolean;
  failed: () => boolean;
  acknowledge: () => boolean;
}) {
  const pending = computed(o.pending);
  const time = motion.acknowledgement;
  const elapsed = signal(0);
  const phase = computed<Phase>((previous = { kind: "idle" }) => {
    const now = performance.now();
    const fired = elapsed();
    if (pending()) {
      if (previous.kind === "spinning") return previous;
      if (previous.kind === "waiting") {
        return fired < previous.until ? previous : { kind: "spinning", visible: now };
      }
      return { kind: "waiting", until: now + time.labelOut };
    }

    const success = o.failed() ? false : untracked(o.acknowledge);
    switch (previous.kind) {
      case "waiting":
        return success
          ? { kind: "settling", until: previous.until, spinning: false, success }
          : { kind: "idle" };
      case "spinning":
        return { kind: "settling", until: previous.visible + motion.delay.spinnerMinimum, spinning: true, success };
      case "settling": {
        const confirm = previous.success && success;
        if (!confirm && !previous.spinning) return { kind: "idle" };
        if (fired < previous.until) return confirm === previous.success ? previous : { ...previous, success: false };
        if (!confirm) return { kind: "leaving", until: now + time.exit, success: false };
        const duration = reduceMotion() ? 0 : previous.spinning ? time.morph : time.draw;
        return { kind: "confirmed", until: now + duration + motion.delay.confirmationHold };
      }
      case "confirmed":
        return fired < previous.until ? previous : { kind: "leaving", until: now + time.exit, success: true };
      case "leaving":
        return fired < previous.until ? previous : { kind: "idle" };
      case "idle":
        return previous;
    }
  });

  effect(() => {
    const state = phase();
    if (!("until" in state)) return;
    const timer = setTimeout(() => elapsed.set(state.until), Math.max(0, state.until - performance.now()));
    cleanup(() => clearTimeout(timer));
  });

  return {
    busy: () => pending() || phase().kind === "settling",
    showLabel: () => {
      const state = phase();
      return state.kind === "idle" || state.kind === "leaving" ||
        (reduceMotion() && (state.kind === "waiting" || (state.kind === "settling" && !state.spinning)));
    },
    leaving: () => phase().kind === "leaving",
    indicator: () => {
      const state = phase();
      switch (state.kind) {
        case "spinning": return "spinner";
        case "settling": return state.spinning ? "spinner" : null;
        case "confirmed": return "check";
        case "leaving": return state.success ? "check" : "spinner";
        default: return null;
      }
    },
  };
}
