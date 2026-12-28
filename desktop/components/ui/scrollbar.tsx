// Derived from NSH examples/nsh-gallery-ui (Apache-2.0, © Longbridge); modified. See NOTICE.

import { cleanup, effect, signal } from "nsh";
import { Scrollbar, type ScrollbarLook } from "nsh/base";
import { currentWindow } from "nsh/desktop";
import { space } from "../../lib/ui/spacing";
import { control, motion } from "../../lib/ui/theme";

export const scrollbarWidth = space.section;
export const scrollbarHeight = space.group;

function bar(axis: "vertical" | "horizontal"): ScrollbarLook {
  const horizontal = axis === "horizontal";
  const thickness = control("scrollbar").thickness;
  const track = horizontal ? "inset-x-0 bottom-0 px-1" : "inset-y-0 right-0 py-1";
  return {
    accessibilityLabel: "Scrollbar",
    class: `absolute ${track} items-center`,
    style: horizontal ? { height: scrollbarHeight } : { width: scrollbarWidth },
    thumbClass: "rounded-full bg-foreground/55 group-hover:bg-muted-foreground group-active:bg-foreground active:bg-foreground",
    thumbStyle: horizontal ? { height: thickness } : { width: thickness },
  };
}

export function useScrollbars(autoHide: () => boolean) {
  function preference() {
    try {
      return autoHide();
    } catch (error) {
      console.warn("Cannot read Windows scrollbar preference", error);
      return false;
    }
  }
  const hiddenWhenIdle = signal(preference());
  cleanup(currentWindow().on("focusChange", ({ focused }) => {
    if (focused) hiddenWhenIdle.set(preference());
  }));
  effect(() => {
    Scrollbar.setTheme({
      mode: hiddenWhenIdle() ? "hover" : "always",
      motion: { idle: motion.delay.scrollbarIdle, enter: motion.instant.duration, exit: motion.fast.duration },
      minThumbLength: 40,
      vertical: bar("vertical"),
      horizontal: bar("horizontal"),
    });
  });
}
