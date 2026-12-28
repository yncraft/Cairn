import { space } from "./ui/spacing";

export type SearchMetrics = ReturnType<typeof searchMetrics>;

export function searchMetrics(zoom: number) {
  const fit = (value: number) => Math.round(value * zoom);
  const row = fit(shellLayout.rowHeight);
  const matchHeight = row - 2 * shellLayout.panelInset;
  const slop = (Math.max(matchHeight, compactTargetSize) - matchHeight) / 2;
  return {
    row, header: row + 2 * shellLayout.panelInset,
    icon: fit(shellLayout.iconSize), label: Math.max(12, shellLayout.labelSize * zoom),
    input: fit(14), matchHeight, matchHitSlop: { top: slop, bottom: slop },
  };
}

const compactButtonSize = 20;
const compactTargetSize = 24;
const contentInset = space.group;
const iconSize = 14;
const itemGap = space.related;
const panelInset = space.inline;
const titleHeight = 36;
const searchBorderWidth = 1;
const iconColumnCenter = contentInset + iconSize / 2;
const hitSlop = (compactTargetSize - compactButtonSize) / 2;
const compactFace = { width: compactButtonSize, height: compactButtonSize };

export const shellLayout = {
  windowSize: { width: 1280, height: 800 },
  sidebarWidth: 208,
  titleHeight,
  titleTopInset: panelInset,
  titleButtonSize: titleHeight - 2 * panelInset,
  compactIconButton: { pressScale: false, style: compactFace, hitSlop },
  queryIconButton: { pressScale: false, style: { ...compactFace, marginHorizontal: hitSlop }, hitSlop },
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
