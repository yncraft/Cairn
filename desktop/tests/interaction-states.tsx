import { host, mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Button, IconButton } from "../components/ui/button";
import { MatchToggle } from "../src/match-toggle";
import { searchMetrics } from "../lib/shell-layout";
import { RefreshCw } from "../lib/icons";

function Fixture() {
  const pending = signal(false);
  const failed = signal(false);
  const selected = signal(false);
  const saves = signal(0);
  const disabledPresses = signal(0);
  const save = async () => {
    saves.update(n => n + 1);
    await new Promise<void>(resolve => setTimeout(resolve, 800));
  };
  host.on("finish", () => pending.set(false));
  return (
    <Window id="main">
      <Button
        testID="async-action"
        pending={pending()}
        pendingFailed={failed()}
        acknowledge
        onPress={() => {
          pending.set(true);
          failed.set(false);
          setTimeout(() => pending.set(false), 40);
        }}
      >
        保存
      </Button>
      <Button testID="async-fail" pending={pending()} pendingFailed={failed()} acknowledge onPress={() => {
        pending.set(true);
        failed.set(false);
        setTimeout(() => {
          failed.set(true);
          pending.set(false);
        }, 40);
      }}>
        失败
      </Button>
      <Button
        testID="async-slow"
        pending={pending()}
        pendingFailed={failed()}
        acknowledge
        onPress={() => {
          pending.set(true);
          failed.set(false);
        }}
      >
        慢保存
      </Button>
      <Button
        testID="async-plain"
        pending={pending()}
        pendingFailed={failed()}
        onPress={() => {
          pending.set(true);
          failed.set(false);
          setTimeout(() => pending.set(false), 40);
        }}
      >
        普通
      </Button>
      <IconButton testID="busy-icon" icon={RefreshCw} accessibilityLabel="刷新" pending={pending()} />
      <IconButton testID="disabled-icon" icon={RefreshCw} accessibilityLabel="不可用" disabled onPress={() => disabledPresses.update(n => n + 1)} />
      <Text testID="disabled-presses">{String(disabledPresses())}</Text>
      <MatchToggle
        testID="match-case"
        selected={selected()}
        label="区分大小写"
        text="Aa"
        metrics={searchMetrics(1)} tabId="search"
        onPress={() => selected.set(!selected())}
      />
      <View class="flex-row">
        <Button testID="apply" acknowledge onPress={save}>保存工作区设置</Button>
        <Button testID="other" variant="ghost" onPress={() => {}}>取消</Button>
        <Text testID="count">{String(saves())}</Text>
      </View>
    </Window>
  );
}

mount(() => <Fixture />);
