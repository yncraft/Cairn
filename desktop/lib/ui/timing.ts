const quick = 100;
const brief = 120;
const fast = 160;
const slow = 200;

export const themeTiming = {
  instant: { duration: 83, easing: "decelerate" },
  fast: { duration: fast, easing: "decelerate" },
  base: { duration: 180, easing: "decelerate" },
  slow: { duration: slow, easing: "decelerate" },
  slower: { duration: 240, easing: "decelerate" },
  presets: {
    press: { timing: { duration: quick, easing: "press-in" }, spring: false },
    shake: { duration: fast, easing: "out-cubic" },
    spin: { duration: 900, easing: "linear" },
    sweep: { duration: 1200, easing: "linear" },
  },
} as const;

export const feedbackTiming = {
  release: { duration: 220, easing: "decelerate" },
  subtleFade: 90,
  statusFade: brief,
  keycap: { down: 65, up: brief },
  stagger: { retract: 35, lift: 55 },
  acknowledgement: {
    labelOut: brief, labelIn: 260,
    exit: quick, draw: slow, morph: quick + slow,
  },
  delay: {
    previewOpen: 180, previewClose: 120, disabledHint: 400,
    scrollbarIdle: 900, spinnerMinimum: 500, confirmationHold: 1100,
  },
} as const;
