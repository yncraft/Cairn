import { host, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { Locale, ScrollbarSettings } from "cairn-native";
import { Button } from "../components/ui/button";
import { useScrollbars } from "../components/ui/scrollbar";
import { ManagementPanel } from "../src/management-dialog";
import type { Management } from "../src/window-chrome";

const root = "C:\\工作资料\\" + "工程归档\\".repeat(12) + "设计稿";
const empty = host.params.empty === true;
const directories = ["设计稿", "手册", "摄影", "合同", "音效", "字体", "模型", "素材", "剪辑", "报告", "原型", "存档"];
const count = host.params.sourceCount;
const roots = empty ? [] : typeof count === "number" ? Array.from({ length: count },
  (_, i) => "D:\\工作资料\\" + (directories[i] ?? "项目" + (i + 1))) : [root];
const sources = roots.map((root, index) => ({ id: index + 1, kind: "folder", root, state: "synced", count: "12,438", watching: true }));
const record = { source: 1, timestamp: "2026.12.11 18:30", path: root + "\\成品.pdf" };
const entries = empty ? [] : typeof count === "number" ? sources.map(source => ({
  ...record, seq: String(sources.length + 1 - source.id), source: source.id, kind: "created", path: source.root + "\\目录.md",
})) : [
  ...(host.params.history ? [
    { ...record, seq: "7", kind: "modified", path: "C:\\周报.md", timestamp: "2026.12.12 08:15" },
    { ...record, seq: "6", kind: "deleted", path: "D:\\月报.md", timestamp: "2026.12.11 20:34" },
  ] : []),
  { ...record, seq: "5", kind: "renamed", oldPath: root + "\\C", path: root + "\\稿" },
  { ...record, seq: "4", kind: "renamed", oldPath: root + "\\缓存.txt", path: root + "\\缓存.txt" },
  { ...record, seq: "3", kind: "renamed", oldPath: root + "\\待整理\\手册.pdf", path: root + "\\归档\\手册.pdf" },
  { ...record, seq: "2", kind: "renamed", oldPath: root + "\\初稿.pdf", timestamp: "2025.09.01 12:45" },
  { ...record, seq: "1", kind: "created", timestamp: "2025.09.01 12:40" },
];
const status = { newest: entries[0]?.seq ?? "0", count: String(entries.length), size: empty ? "0 B" : "256 B", enabled: host.params.off !== true };
const readOnly = () => { throw new Error("Unexpected write in the dialog layout test"); };
const pause = async () => {
  const wait = host.params.wait;
  if (typeof wait === "number" && wait > 0) await new Promise(resolve => setTimeout(resolve, wait));
};
const client = {
  sources: async () => {
    await pause();
    if (host.params.fail) throw new Error("无法读取文件夹源");
    return sources;
  },
  journal: async () => {
    await pause();
    if (host.params.journalError) throw new Error("无法读取索引日志");
    return { status, entries };
  },
  addFolder: async (path: string) => {
    if (host.params.add !== true) return readOnly();
    await pause();
    return [...sources, { id: sources.length + 1, kind: "folder", root: path, state: "synced", count: "0", watching: true }];
  },
  removeFolder: async (path: string) => {
    if (!host.params.removable || path !== sources[0].root) return readOnly();
    return sources.slice(1);
  },
  setJournalEnabled: readOnly,
  rescan: async (id: number) => {
    if (typeof host.params.rescan !== "boolean" || id !== sources[0].id) return readOnly();
    return host.params.rescan;
  },
};

mount(() => <Window id="main" title="Cairn">{() => {
  useScrollbars(ScrollbarSettings.autoHide);
  const panel = signal<Management | null>(null);
  const listed = signal(sources);
  return <>
    <Button testID="folders" onPress={() => panel.set("folders")}>文件夹源</Button>
    <Button testID="journal" onPress={() => panel.set("journal")}>索引日志</Button>
    <If when={panel()}>{which => <ManagementPanel which={which()} language="zh-CN"
      label={key => Locale.text("zh-CN", key)} client={client} sources={listed()}
      updateSources={value => listed.set(value)} close={() => panel.set(null)} />}</If>
  </>;
}}</Window>);
