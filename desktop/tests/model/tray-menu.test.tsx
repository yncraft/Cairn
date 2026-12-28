import { expect, test } from "nsh/test";
import { trayPosition } from "../../src/tray-menu";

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
