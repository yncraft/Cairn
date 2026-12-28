import { pixelRatio } from "nsh";

export type SearchMetrics = ReturnType<typeof searchMetrics>;

export function searchMetrics(zoom: number) {
  const fit = (value: number) => Math.round(value * zoom);
  return {
    row: fit(shellLayout.rowHeight), header: fit(shellLayout.rowHeight) + 2 * shellLayout.panelInset,
    icon: fit(shellLayout.iconSize), label: Math.max(12, shellLayout.labelSize * zoom),
    input: fit(14), control: Math.max(compactTargetSize, fit(compactTargetSize)), gap: fit(shellLayout.itemGap),
  };
}

const compactButtonSize = 21;
const compactTargetSize = 24;
const contentInset = 12;
const iconSize = 14;
const itemGap = 8;
const panelInset = 4;
const searchBorderWidth = 1;
const iconColumnCenter = contentInset + iconSize / 2;

export const shellLayout = {
  windowSize: { width: 1280, height: 800 },
  sidebarWidth: 208,
  titleHeight: 34,
  titleTopInset: 4,
  titleButtonSize: compactButtonSize,
  get compactIconButton() {
    const scale = pixelRatio();
    const side = Math.floor(compactButtonSize * scale) / scale;
    return { pressScale: false, style: { width: side, height: side }, hitSlop: (compactTargetSize - side) / 2 };
  },
  get queryIconButton() {
    const { style, hitSlop } = this.compactIconButton;
    return { ...this.compactIconButton, style: { ...style, marginHorizontal: hitSlop } };
  },
  rowHeight: 28,
  contentInset,
  itemGap,
  iconColumnCenter,
  searchFieldPaddingLeft: iconColumnCenter - panelInset - searchBorderWidth - compactTargetSize / 2,
  labelSize: 12.25,
  iconSize,
  panelRadius: 6,
  panelInset,
  tabMinWidth: 124,
  tabMaxWidth: 180,
  hintWidth: 360,
  menuWidth: {
    shortChoice: 112,
    navigation: 136,
    command: 152,
    search: 160,
    results: 256,
    scopeLimit: 440,
  },
} as const;
