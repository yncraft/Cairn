import { signal } from "nsh";
import { Shell, type IndexedTarget, type RecycleTarget } from "cairn-native";
import type { DeferredToastSink } from "../components/ui/toast";
import type { ResultTargets, SearchTab } from "./search-tab";
import type { Label } from "./window-chrome";
import { resultPath, fileActionFailed } from "./file-actions";

type Request = {
  targets: ResultTargets;
  tab: SearchTab;
  title: string;
  label: Label;
  language: string;
};

type State =
  | { kind: "preparing" }
  | { kind: "undoable"; batch: RecycleTarget[] }
  | { kind: "submitting" };

export function createRecycleSelection(toasts: DeferredToastSink, tabs: () => readonly SearchTab[], shell: Pick<typeof Shell, "trashTargets" | "trash"> = Shell) {
  const active = signal<State | undefined>();

  async function start({ targets, tab, title, label, language }: Request) {
    if (active()) return;
    const items: IndexedTarget[] = targets.rows.map(row => {
      if (!row.indexedIdentity) throw new Error(label("trash_changed"));
      return { path: resultPath(row), indexed: row.indexedIdentity };
    });
    const selection = tab.hideSelection(targets);
    if (!selection) return;
    const preparing: State = { kind: "preparing" };
    active.set(preparing);
    const report = (error: unknown) => fileActionFailed(toasts, label, error);
    const cancel = () => {
      if (active()?.kind === "submitting") return;
      active.set(undefined);
      selection.undo();
    };
    const submit = async () => {
      const request = active();
      if (request?.kind !== "undoable") return;
      active.set({ kind: "submitting" });
      try {
        await shell.trash(request.batch, language);
      } catch (error) {
        report(error);
      } finally {
        // Explorer may already have moved part of a cancelled or failed batch.
        selection.reconcile();
        for (const open of tabs()) if (open.isBin()) open.reload();
        active.set(undefined);
      }
    };
    toasts.show({
      id: "trash", kind: "info", title, description: items.length === 1 ? targets.rows[0].name : undefined,
      action: {
        label: label("toast_undo"),
        ready: () => active()?.kind === "undoable", onCancel: cancel, onTimeout: submit,
      },
    });
    try {
      const batch = await shell.trashTargets(items, language);
      if (active() === preparing) active.set({ kind: "undoable", batch });
    } catch (error) {
      if (active() !== preparing) return;
      toasts.cancel("trash");
      report(error);
    }
  }
  return { busy: () => active() != null, start };
}

export type RecycleSelection = ReturnType<typeof createRecycleSelection>;
