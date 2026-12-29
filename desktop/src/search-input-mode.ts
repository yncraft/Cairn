import { computed, signal } from "nsh";

export type SearchInputMode = "blurred" | "query" | "composing";

export function createSearchInputMode() {
  const mode = signal<SearchInputMode>("blurred");
  return {
    mode,
    composing: computed(() => mode() === "composing"),
    blurred: computed(() => mode() === "blurred"),
    query: computed(() => mode() === "query"),
    focus: () => mode.set("query"),
    blur: () => mode.set("blurred"),
    composition: (active: boolean) => mode.set(active ? "composing" : "query"),
  };
}
