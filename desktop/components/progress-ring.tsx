import { Canvas, type CanvasNumber } from "nsh";
import { colors, stroke } from "../lib/ui/theme";

export function ProgressRing(props: { size: number; fraction: CanvasNumber }) {
  const start = -Math.PI / 2;
  const turn = 2 * Math.PI;
  return <Canvas accessible={false} style={{ position: "absolute", top: 0, left: 0,
    width: props.size, height: props.size, pointerEvents: "none" }}
    draw={(cx, { width }) => {
      const center = width / 2;
      cx.lineWidth = stroke.progressRing;
      const radius = center - cx.lineWidth / 2;
      cx.strokeStyle = colors.border;
      cx.beginPath();
      cx.arc(center, center, radius, 0, turn);
      cx.stroke();
      const fraction = props.fraction;
      if (typeof fraction === "number" && fraction <= 0) return;
      const end = typeof fraction === "number" ? start + turn * fraction : fraction.mul(turn).add(start);
      cx.strokeStyle = colors.mutedForeground;
      cx.lineCap = "round";
      cx.beginPath();
      cx.arc(center, center, radius, start, end);
      cx.stroke();
    }} />;
}
