import { expect, test } from "nsh/test";
import { TRAY_SHADOW_INSET, trayPosition } from "../../src/tray-menu";

test("the tray fits the work area on a scaled display left of the primary monitor", () => {
  const origin = { x: -1280, y: -100 };
  const screen = {
    scaleFactor: 1.5,
    bounds: { origin, size: { width: 1280, height: 800 } },
    visibleBounds: { origin, size: { width: 1280, height: 760 } },
  };
  const size = { width: 180, height: 300 };
  const at = (x: number, y: number) => trayPosition({ display: "secondary", x, y }, screen, size);
  expect(at(300, 150)).toEqual({ x: -1080, y: 0 });
  expect(at(1890, 1170)).toEqual({ x: -200, y: 360 });
  expect(at(0, 0)).toEqual(origin);
});

test("the shadow inset offsets the transparent popup window while aligning the visible card", () => {
  const origin = { x: 0, y: 0 };
  const screen = {
    scaleFactor: 1,
    bounds: { origin, size: { width: 1280, height: 800 } },
    visibleBounds: { origin, size: { width: 1280, height: 760 } },
  };
  const card = { width: 180, height: 300 };
  const padded = { width: card.width + TRAY_SHADOW_INSET * 2, height: card.height + TRAY_SHADOW_INSET * 2 };
  const topLeft = trayPosition({ display: "primary", x: 100, y: 100 }, screen, padded, TRAY_SHADOW_INSET);
  expect({ x: topLeft.x + TRAY_SHADOW_INSET, y: topLeft.y + TRAY_SHADOW_INSET }).toEqual({ x: 100, y: 100 });
  const bottomRight = trayPosition({ display: "primary", x: 1270, y: 750 }, screen, padded, TRAY_SHADOW_INSET);
  expect({ x: bottomRight.x + TRAY_SHADOW_INSET, y: bottomRight.y + TRAY_SHADOW_INSET }).toEqual({ x: 1090, y: 450 });
});
