import { split } from "nsh";
import { Input, type InputProps } from "nsh/base";
import { alpha, colors } from "../lib/ui/theme";

export const toolbarSecondaryInk = () => alpha(colors.foreground, 0.64);

export function ToolbarInput(props: InputProps) {
  const [own, input] = split(props, ["style", "class"]);
  return <Input {...input} autoCorrect={false} class="flex-1 min-w-0 bg-transparent text-foreground"
    style={[{ height: 28, minHeight: 0, paddingHorizontal: 0, paddingVertical: 0, borderWidth: 0,
      fontFamily: "Segoe UI", fontSize: 14, caretColor: colors.foreground, placeholderColor: toolbarSecondaryInk() }, own.style ?? null]} />;
}
