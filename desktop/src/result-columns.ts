import { signal } from "nsh";
import { baseColumns, defaultSort, defaultWeights, propertyColumns, type BaseColumn, type Column, type WindowPreferences } from "./preferences";

const dateWidth = 132;
const minimumBaseScale = 0.8;
const textProperties = { author: 120, tags: 120 };
const preferredTextWidth = 144;

export function isTextProperty(key: string): key is keyof typeof textProperties {
  return Object.hasOwn(textProperties, key);
}

export const minimumWidths: Record<Column, number> = {
  name: 168, path: 112, size: 84, modified: dateWidth,
  created: dateWidth, length: 88, ...textProperties,
  dimensions: 112, framerate: 96,
};

function isBase(column: Column): column is BaseColumn {
  return Object.hasOwn(defaultWeights, column);
}

function fitProperties(viewport: number, base: BaseColumn[], properties: Column[], widths: Record<Column, number>) {
  if (!properties.length) return viewport;
  const readingWidth = base.reduce((sum, key) =>
    sum + Math.max(minimumWidths[key], defaultWeights[key] * minimumBaseScale), 0);
  let room = viewport - properties.reduce((sum, key) => sum + widths[key], 0);
  if (room <= readingWidth) return readingWidth;
  const text = properties.filter(isTextProperty);
  if (text.length) {
    const share = (room - readingWidth) / text.length;
    for (const key of text) {
      const growth = Math.min(share, preferredTextWidth - widths[key]);
      widths[key] += growth;
      room -= growth;
    }
  }
  return room;
}

export class ResultColumns {
  readonly order = signal<Column[]>([]);
  readonly hidden = signal<Column[]>([]);
  private readonly weights = signal(defaultWeights);

  constructor(includeProperties = false, private preferences?: WindowPreferences) {
    this.order.set(includeProperties ? [...baseColumns, ...propertyColumns] : [...baseColumns]);
    const table = preferences?.table();
    this.hidden.set(table?.hidden ?? (includeProperties ? [...propertyColumns] : []));
    this.weights.set(table?.weights ?? defaultWeights);
  }

  toggle(key: Column) {
    if (key === "name") return;
    const hidden = this.hidden().includes(key) ? this.hidden().filter(item => item !== key) : [...this.hidden(), key];
    this.hidden.set(hidden);
    if (this.preferences) {
      const sort = this.preferences.table().sort.filter(item => item.column !== key);
      this.preferences.updateTable({ hidden, sort: sort.length ? sort : defaultSort });
    }
  }

  commitWidths() {
    this.preferences?.updateTable({ weights: this.weights() });
  }

  private visible() {
    return this.order().filter(key => !this.hidden().includes(key));
  }

  neighbor(key: Column): BaseColumn | undefined {
    const visible = this.visible();
    const index = visible.indexOf(key);
    const next = visible[index + 1];
    return isBase(key) && index >= 0 && next && isBase(next) ? next : undefined;
  }

  fit(viewport: number) {
    const widths = { ...minimumWidths };
    const visible = this.visible();
    const flexible = visible.filter(isBase);
    let room = fitProperties(viewport, flexible, visible.filter(key => !isBase(key)), widths);
    const weight = this.weights();
    let total = flexible.reduce((sum, key) => sum + weight[key], 0);
    while (flexible.length) {
      const scale = room / total;
      const limited = flexible.findIndex(key => weight[key] * scale < minimumWidths[key]);
      if (limited < 0) {
        for (const key of flexible) widths[key] = weight[key] * scale;
        return { widths, scale };
      }
      const [key] = flexible.splice(limited, 1);
      room -= minimumWidths[key];
      total -= weight[key];
    }
    return { widths, scale: 0 };
  }

  resize(key: Column, requested: number, viewport: number) {
    const right = this.neighbor(key);
    if (!isBase(key) || !right) return;
    const { widths, scale } = this.fit(viewport);
    if (!scale) return;
    const pair = widths[key] + widths[right];
    const leftWidth = Math.min(pair - minimumWidths[right], Math.max(minimumWidths[key], requested));
    this.weights.set({ ...this.weights(), [key]: leftWidth / scale, [right]: (pair - leftWidth) / scale });
  }
}
