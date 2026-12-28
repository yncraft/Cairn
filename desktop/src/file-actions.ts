import type { Shell } from "cairn-native";
import type { ToastSink } from "../components/ui/toast";
import type { Label } from "./window-chrome";

export type FileCommands = Pick<typeof Shell, "open" | "reveal" | "properties" | "copyText">;

export const resultPath = (row: { path: string; name: string }) => row.path + (/[\\/]$/.test(row.path) ? "" : "\\") + row.name;

export function fileActionFailed(toasts: ToastSink, label: Label, error: unknown) {
  toasts.show({ id: "file-action", kind: "error", title: label("file_action_failed_title"),
    description: error instanceof Error ? error.message : String(error) });
}
