import { Animated, Canvas, cleanup, createAnimatedValue, Easing, effect, reduceMotion } from "nsh";
import { motion } from "../../lib/ui/theme";

export function ActionMark(props: { size: number; tint: string; complete: boolean }) {
  const time = motion.acknowledgement;
  const turn = Math.PI * 2;
  const angle = createAnimatedValue(0);
  const drawn = createAnimatedValue(0);
  const arc = createAnimatedValue(props.complete ? 0 : 1);
  let spinning = false;
  effect(() => {
    if (!props.complete) {
      spinning = true;
      arc.set(1);
      drawn.set(0);
      if (reduceMotion()) {
        angle.set(0);
        return;
      }
      const spin = Animated.loop(Animated.timing(angle, {
        toValue: turn, duration: motion.spin.duration, easing: motion.spin.timingFunction,
      }));
      void spin.start();
      cleanup(() => spin.stop());
      return;
    }
    const fromSpinner = spinning;
    spinning = false;
    if (reduceMotion()) {
      arc.set(0);
      drawn.set(1);
      return;
    }
    drawn.set(0);
    if (!fromSpinner) arc.set(0);
    const check = Animated.timing(drawn, {
      toValue: 1, duration: time.draw, easing: Easing.bezier(0.3, 0.3, 0.2, 1),
    });
    const animation = fromSpinner
      ? Animated.sequence([
          Animated.timing(arc, { toValue: 0, duration: time.exit, easing: Easing.linear }),
          check,
        ])
      : check;
    void animation.start();
    cleanup(() => animation.stop());
  });
  const start = angle.sub(Math.PI * 1.6).mul(arc).add(Math.PI);
  const end = angle.sub(Math.PI * 0.4).mul(arc).add(Math.PI);
  const bend = drawn.interpolate({ inputRange: [0, 0.35], outputRange: [0, 1] });
  const tip = drawn.interpolate({ inputRange: [0.35, 1], outputRange: [0, 1] });
  return <Canvas testID={props.complete ? "action-mark-check" : "action-mark-spinner"} accessible={false} style={{ width: props.size, height: props.size, pointerEvents: "none" }}
    draw={(cx, { width }) => {
      cx.scale(width / 24, width / 24);
      cx.strokeStyle = props.tint;
      cx.lineWidth = 2.25;
      cx.lineCap = "round";
      cx.lineJoin = "round";
      cx.beginPath();
      cx.arc(12, 12, 9, start, end);
      cx.stroke();
      cx.beginPath();
      cx.globalAlpha = bend;
      cx.moveTo(3, 12);
      const x = bend.mul(6).add(3);
      const y = bend.mul(6).add(12);
      cx.lineTo(x, y);
      cx.lineTo(x.add(tip.mul(12)), y.sub(tip.mul(12)));
      cx.stroke();
    }} />;
}
