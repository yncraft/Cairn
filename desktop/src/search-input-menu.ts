import type { MenuItem, MenuRole } from "nsh/desktop";
import { exclusionChoices, type WindowPreferences } from "./preferences";
import type { SearchTab } from "./search-tab";

export type EditRole = Extract<MenuRole, "undo" | "redo" | "cut" | "copy" | "paste" | "selectAll">;

type Editor = {
  selected: () => boolean;
  canPaste: () => boolean;
  focus: () => void;
  perform: (role: EditRole) => void;
};

export function searchInputMenu(
  tab: Pick<SearchTab, "location" | "navigate">,
  preferences: Pick<WindowPreferences, "label" | "search" | "toggle">,
  field: Editor,
): MenuItem[] {
  const { label } = preferences;
  const { category, source, text } = tab.location();
  const edit = (role: EditRole, title: string, shortcut: string, disabled = false): MenuItem => ({
    label: title, shortcut, disabled, onSelect: () => { field.focus(); field.perform(role); },
  });
  const hasSelection = () => text.length > 0 && field.selected();
  const items: MenuItem[] = [
    edit("undo", label("query_undo"), "Ctrl+Z"), edit("redo", label("query_redo"), "Ctrl+Y"),
    { type: "separator" },
    { ...edit("cut", label("query_cut"), "Ctrl+X"), get disabled() { return !hasSelection(); } },
    { ...edit("copy", label("query_copy"), "Ctrl+C"), get disabled() { return !hasSelection(); } },
    { ...edit("paste", label("query_paste"), "Ctrl+V"), get disabled() { return !field.canPaste(); } },
    edit("selectAll", label("edit_select_all"), "Ctrl+A", !text),
    { type: "separator" },
  ];
  if (category !== "bin") {
    for (const [key, title] of exclusionChoices) items.push({
      label: label(title), checked: preferences.search()[key],
      onSelect: () => { preferences.toggle(key); field.focus(); },
    });
  }
  items.push({
    label: label("query_clear"), disabled: !text && source == null,
    onSelect: () => { tab.navigate({ text: "", source: null }); field.focus(); },
  });
  return items;
}
