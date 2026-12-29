import type { Confirmation } from "../components/panel";
import type { ToastSink } from "../components/ui/toast";
import type { CommandMenuItem as MenuItem } from "../components/command-menu";
import { Locale, type SearchRow } from "cairn-native";
import type { ResultTargets, SearchTab } from "./search-tab";
import type { Label } from "./window-chrome";
import type { RecycleSelection } from "./recycle-selection";
import { resultPath, fileActionFailed, type FileCommands } from "./file-actions";

const MAX_REVEAL_TARGETS = 8;

/** The first selected row in each parent folder (case-insensitive), in selection order. */
export function revealTargets(rows: SearchRow[]): SearchRow[] {
  const seen = new Set<string>();
  const targets: SearchRow[] = [];
  for (const row of rows) {
    const path = resultPath(row);
    const parent = path.slice(0, Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"))).toLowerCase();
    if (!seen.has(parent)) { seen.add(parent); targets.push(row); }
  }
  return targets;
}

export type ResultActions = {
  files: FileCommands;
  toasts: ToastSink;
  trash: RecycleSelection;
  rename: (row: SearchRow) => void;
  confirm: (request: Confirmation) => void;
  language: string;
  blocked: () => boolean;
  revealLimit: (count: number, limit: number) => string;
};

export function resultCommands(targets: ResultTargets, tab: SearchTab, label: Label, actions: ResultActions) {
  const { target: row, rows, renameTarget } = targets;
  const path = resultPath(row);
  const bin = row.binKey != null;
  const identities = () => rows.flatMap(item => item.binKey != null ? [item.binKey] : []);
  const binOperation = async (action: "restore" | "delete" | "empty" | "restoreAll") => {
    const id = "bin-" + action;
    const title = label(action === "delete" ? "recycle_bin_delete_failed" :
      action === "empty" ? "recycle_bin_empty_failed" : "recycle_bin_restore_failed");
    const report = (description: string) => actions.toasts.show({ id, kind: "error", title, description });
    try {
      const outcome = action === "restore" || action === "delete"
        ? await tab.binAction(actions.language, action, identities())
        : await tab.binAction(actions.language, action);
      if (outcome?.failure) report(outcome.failure);
      else if (outcome) actions.toasts.dismiss(id);
    } catch (error) {
      if (action !== "restore") throw error;
      report(error instanceof Error ? error.message : String(error));
    }
  };
  const copy = async (value: (item: SearchRow) => string) => {
    const result = await actions.files.writeText(rows.map(value).join("\r\n")).catch(error => {
      console.error("Clipboard write failed", error);
      return "failed" as const;
    });
    if (result === "written") actions.toasts.show({ id: "copy", kind: "info", title: label("copied") });
    else if (result === "failed") actions.toasts.show({ id: "copy", kind: "error",
      title: label("file_action_failed_title"), description: label("clipboard_write_failed") });
    else actions.toasts.dismiss("copy");
  };
  const remove = () => {
    const first = rows[0];
    const title = Locale.deleteTitle(actions.language, bin, first.name, rows.length);
    if (bin) {
      actions.confirm({
        title, destructive: true,
        item: rows.length === 1 ? { name: first.name, location: first.path } : undefined,
        description: label(rows.length > 1 ? "recycle_bin_delete_confirm_description_many" : "recycle_bin_delete_confirm_description"),
        action: label("recycle_bin_delete_confirm_action"),
        apply: () => binOperation("delete"),
      });
      return;
    }
    return actions.trash.start({ targets, tab, title, label, language: actions.language });
  };
  const all = (operation: "restoreAll" | "empty") => {
    const empty = operation === "empty";
    actions.confirm({
      title: label(empty ? "recycle_bin_empty_confirm_title" : "recycle_bin_restore_all_confirm_title"),
      description: label(empty ? "recycle_bin_empty_confirm_description" : "recycle_bin_restore_all_confirm_description"),
      action: label(empty ? "recycle_bin_empty_confirm_action" : "recycle_bin_restore_all_confirm_action"),
      destructive: empty,
      apply: () => binOperation(operation),
    });
  };
  const reveal = async () => {
    const folders = revealTargets(rows);
    if (folders.length > MAX_REVEAL_TARGETS) {
      actions.toasts.show({ id: "reveal-limit", kind: "warning", title: label("reveal_limit_title"),
        description: actions.revealLimit(folders.length, MAX_REVEAL_TARGETS) });
      return;
    }
    actions.toasts.dismiss("reveal-limit");
    for (const folder of folders) await actions.files.reveal(resultPath(folder));
  };
  const searchHere = () => {
    const query = tab.location().text.replace(/(^|\s)parent:(?:"[^"]*(?:"|$)|[^\s]*)/i, " ").trim();
    tab.navigate({ text: ['parent:"' + (row.directory ? path : row.path) + '"', query].filter(Boolean).join(" ") });
  };
  function command(run?: () => unknown) {
    if (!run) return undefined;
    return () => {
      if (actions.blocked()) return;
      void Promise.resolve().then(run).catch(error => fileActionFailed(actions.toasts, label, error));
    };
  }
  return {
    open: command(row.payload === "" ? undefined : () => openResult(row, actions)),
    rename: command(!bin && renameTarget ? () => actions.rename(renameTarget) : undefined),
    reveal: command(bin ? undefined : reveal),
    searchHere: command(bin ? undefined : searchHere),
    properties: command(bin ? undefined : () => actions.files.properties(path)),
    copyPath: command(() => copy(bin ? item => item.path : resultPath)),
    copyName: command(() => copy(item => item.name)),
    get remove() { return command(targets.indices.length && !actions.trash.busy() ? remove : undefined); },
    restore: command(bin ? () => binOperation("restore") : undefined),
    restoreAll: command(bin ? () => all("restoreAll") : undefined),
    get empty() { return command(bin && !actions.trash.busy() ? () => all("empty") : undefined); },
  };
}

export type ResultCommand = keyof ReturnType<typeof resultCommands>;

export type ResultCommandBinding = {
  readonly keys: readonly string[];
  readonly hint?: string;
};

/** Key bindings and context-menu hints per result command; activation-only hints are not bound globally. */
export const resultCommandBindings: Record<ResultCommand, ResultCommandBinding> = {
  open: { keys: [], hint: "enter" },
  rename: { keys: ["f2"] },
  reveal: { keys: ["ctrl+enter"] },
  searchHere: { keys: [] },
  properties: { keys: ["alt+enter"] },
  copyPath: { keys: ["ctrl+c", "ctrl+insert", "ctrl+shift+c"] },
  copyName: { keys: ["ctrl+shift+n"] },
  remove: { keys: ["delete"] },
  restore: { keys: [] },
  restoreAll: { keys: [] },
  empty: { keys: [] },
};

export function openResult(row: SearchRow, { files, language }: Pick<ResultActions, "files" | "language">): Promise<void> | undefined {
  if (row.payload === "") return undefined;
  return files.open(row.payload ?? resultPath(row), language);
}

export function resultMenu(targets: ResultTargets, tab: SearchTab, label: Label, actions: ResultActions): MenuItem[] {
  const commands = resultCommands(targets, tab, label, actions);
  const bin = targets.target.binKey != null;
  const item = (key: string, command: ResultCommand): MenuItem => {
    const binding = resultCommandBindings[command];
    const shortcut = binding.hint ?? binding.keys[0];
    const destructive = command === "remove" || command === "empty";
    return {
      label: label(key),
      get disabled() { return !commands[command]; },
      get disabledReason() { return destructive && actions.trash.busy() ? label("trash_busy") : undefined; },
      get onSelect() { return commands[command]; },
      destructive,
      shortcut,
    };
  };
  const items = [item("ctx_open", "open")];
  if (bin) {
    items.push(item("ctx_restore", "restore"), item("ctx_restore_all", "restoreAll"));
  } else {
    items.push(item("ctx_rename", "rename"), item("ctx_open_path", "reveal"),
      item("ctx_search_in_dir", "searchHere"));
  }
  items.push(item(bin ? "ctx_copy_original_location" : "ctx_copy_path", "copyPath"),
    item("ctx_copy_name", "copyName"), { type: "separator" },
    item(bin ? "ctx_delete_permanently" : "ctx_delete", "remove"), { type: "separator" },
    bin ? item("ctx_empty_recycle_bin", "empty") : item("ctx_properties", "properties"));
  return items;
}
