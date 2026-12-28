import { Storage } from "nsh";
import type { FileCommands } from "../src/file-actions";

export function recordFileCommands(): FileCommands {
  const requests: { name: keyof FileCommands; data: unknown }[] = [];
  const record = (name: keyof FileCommands, data: unknown) => {
    requests.push({ name, data });
    return Storage.setItem("fileCommands", JSON.stringify(requests));
  };
  return {
    open: (path, language) => record("open", { path, language }),
    reveal: path => record("reveal", path),
    properties: path => record("properties", path),
    async writeText(text) {
      await record("writeText", text);
      return "written";
    },
  };
}
