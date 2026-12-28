import { expect, test } from "nsh/test";
import { buttonLook, iconButtonLook } from "../../components/ui/button";
import { colors } from "../../lib/ui/theme";
import cairn from "../../themes/cairn";
import palette from "../../theme.json";
import { contrastRatio, luminance, mix } from "../../lib/ui/relative-color";
import { searchMetrics, shellLayout } from "../../lib/shell-layout";
import { zoomChoices } from "../../src/preferences";

test("cairn floating surfaces are opaque popovers without material in both appearances", () => {
  for (const name of ["overlay", "modal", "hint"] as const) {
    for (const mode of ["light", "dark"] as const) {
      expect(cairn.spec.surfaces[name][mode]?.material).toBeNull();
      expect(cairn.spec.surfaces[name][mode]?.background).toBe("popover");
    }
  }
});

test("search and setup field edges retain non-text contrast on the card surface", () => {
  for (const { input, card } of [palette.cssVars.light, palette.cssVars.dark]) {
    expect(contrastRatio(input, card)).toBeGreaterThanOrEqual(3);
  }
});

test("destructive actions keep a distinct focus ring for labels and icons", () => {
  expect(iconButtonLook({ variant: "destructive" }).style.backgroundColor)
    .toBe(iconButtonLook({ variant: "ghost" }).style.backgroundColor);
  for (const variant of ["destructive", "ghost"] as const) {
    const ink = variant === "destructive" ? colors.destructive : colors.ring;
    for (const look of [buttonLook(variant), iconButtonLook({ variant })]) {
      expect(look.focusVisibleStyle?.outlineColor).toBe(ink);
    }
  }
});

test("focus stays visible against the control and the surrounding surface", () => {
  for (const mode of ["light", "dark"] as const) {
    const theme = palette.cssVars[mode];
    for (const fill of [theme.background, theme.popover, cairn.spec.tokens.tints![mode]!.destructive!]) {
      expect(contrastRatio(theme.destructive, fill)).toBeGreaterThanOrEqual(3);
    }
    expect(contrastRatio(theme["muted-foreground"], theme.accent)).toBeGreaterThanOrEqual(3);
    for (const fill of [theme.background, theme.card, theme.popover, theme.primary]) {
      expect(contrastRatio(theme.ring, fill)).toBeGreaterThanOrEqual(3);
    }
  }
});

test("hover changes the lightness of every neutral surface by at least five points", () => {
  const hover = cairn.spec.feedback.hover.fill;
  if (typeof hover !== "object" || !("color" in hover) || hover.color !== "foreground") {
    throw new Error("Resolve the hover ink before checking surface lightness");
  }
  function lightness(color: string) {
    const y = luminance(color);
    return y > (6 / 29) ** 3 ? 116 * Math.cbrt(y) - 16 : y * (29 / 3) ** 3;
  }
  for (const theme of [palette.cssVars.light, palette.cssVars.dark]) {
    for (const surface of [theme.background, theme.card, theme.popover]) {
      const hovered = mix(surface, theme.foreground, hover.alpha);
      expect(Math.abs(lightness(hovered) - lightness(surface))).toBeGreaterThanOrEqual(5);
    }
  }
});

test("search text remains legible and columns align at every supported zoom", () => {
  for (const [, zoom] of zoomChoices) {
    const metrics = searchMetrics(zoom);
    expect(Math.min(metrics.input, metrics.label)).toBeGreaterThanOrEqual(12);
    expect(metrics.header).toBe(metrics.row + 2 * shellLayout.panelInset);
  }
});

test("shell transitions decelerate and finish within 300 ms", () => {
  const { fast, base, slow } = cairn.spec.motion;
  for (const timing of [fast, base, slow]) {
    expect(timing.easing).toBe("decelerate");
    expect(timing.duration).toBeGreaterThan(0);
    expect(timing.duration).toBeLessThanOrEqual(300);
  }
});
