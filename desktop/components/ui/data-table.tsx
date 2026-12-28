// Derived from NSH examples/nsh-gallery-ui (Apache-2.0, © Longbridge); modified. See NOTICE.

import { Scroll, signal, split, View, type ScrollRef } from "nsh";
import {
  DataTable as BaseDataTable,
  type DataTableClasses,
  type DataTableProps as BaseDataTableProps,
  type DataTableRef,
  type DataTableSelection,
} from "nsh/base";

import { joinClass, mergeClasses } from "../../lib/ui/look";
import { tabularNumerals } from "../../lib/ui/numerals";
import { baseChange, type ChangeDetails } from "../../lib/ui/state";
import { dataTableClasses, tableFrame } from "../../lib/ui/table-look";
import { scrollbarHeight } from "./scrollbar";

export type { DataTableColumn } from "nsh/base";

export type { DataTableSort } from "nsh/base";

export type { DataTableSelection } from "nsh/base";

export type { DataTablePress } from "nsh/base";

export type { DataTableColumnPress } from "nsh/base";

export type { DataTableRef } from "nsh/base";

export type DataTableProps<T = unknown> = Omit<BaseDataTableProps<T>, "onSelectionChange"> & {
  onSelectionChange?: (selection: DataTableSelection | null, details: ChangeDetails) => void;
};

export type { DataTableClasses };

export function createColumnScrollbar(table: () => DataTableRef | undefined) {
  type Source = "table" | "scrollbar";
  const width = signal(0);
  let strip: ScrollRef | undefined;
  let rowOffset = 0;
  let column: { x: number; pendingFrom?: Source } = { x: 0 };

  function move(source: Source, x: number) {
    if (column.pendingFrom && column.pendingFrom !== source) {
      if (x === column.x) column = { x };
      return;
    }
    if (x === column.x) return;
    column = { x, pendingFrom: source };
    if (source === "table") strip?.scrollTo({ x, animated: false });
    else table()?.scrollToOffset({ x, y: rowOffset });
  }

  const sync: NonNullable<BaseDataTableProps["onScroll"]> = ({ contentSize, size, offset }) => {
    if (contentSize.width <= size.width) {
      if (!width()) return;
      strip = undefined;
      column = { x: 0 };
      width.set(0);
      return;
    }
    rowOffset = offset.y;
    width.set(contentSize.width);
    move("table", offset.x);
  };

  function ColumnScrollbar() {
    return <If when={width() > 0}>
      <Scroll horizontal scrollbar bounces={false} testID="data-table-scrollbar"
        ref={node => { strip = node; }} contentOffset={{ x: column.x }}
        style={{ height: scrollbarHeight, flexGrow: 0, flexShrink: 0 }}
        onScroll={({ offset }) => move("scrollbar", offset.x)}>
        <View style={{ width: width(), height: scrollbarHeight }} />
      </Scroll>
    </If>;
  }
  return { sync, ColumnScrollbar };
}

function withTabularNumericColumns<T>(columns: DataTableProps<T>["columns"]) {
  if (!columns) return columns;
  return columns.map((column) =>
    column.align === "end"
      ? {
          ...column,
          cellClass: joinClass(tabularNumerals, column.cellClass),
          headerClass: joinClass(tabularNumerals, column.headerClass),
        }
      : column,
  );
}

export function DataTable<T>(props: DataTableProps<T>) {
  const [, rest] = split(props, ["classes", "class", "classList", "style", "onSelectionChange"]);
  return (
    <BaseDataTable
      {...rest}
      columns={withTabularNumericColumns(props.columns)}
      onSelectionChange={(event) => props.onSelectionChange?.(event.selection, baseChange())}
      classes={mergeClasses(dataTableClasses, props.classes)}
      class={props.class}
      classList={props.classList}
      style={[tableFrame().style, props.style ?? null]}
    />
  );
}
