// Derived from NSH examples/nsh-gallery-ui (Apache-2.0, © Longbridge); modified. See NOTICE.

import { signal } from "nsh";

export type ChangeSource =
  | "mouse"
  | "touch"
  | "pen"
  | "pointer"
  | "keyboard"
  | "virtual"
  | "programmatic"
  | "agent";

export type ChangeDetails<Reason extends string = string> = {
  reason: Reason | "none";
  source?: ChangeSource;
  event?: Event;
  cancel: () => void;
};

export type ChangeReport<Reason extends string = string> = Partial<
  Pick<ChangeDetails<Reason>, "reason" | "source" | "event">
>;

const noCancel = () => {};

export function changeDetails<Reason extends string = string>(
  report: ChangeReport<Reason> = {},
  cancel: () => void = noCancel,
): ChangeDetails<Reason> {
  const reason = report.reason ?? "programmatic";
  const source = report.source ?? (reason === "none" ? undefined : "programmatic");
  return {
    reason: reason as Reason | "none",
    ...(source ? { source } : {}),
    ...(report.event ? { event: report.event } : {}),
    cancel,
  };
}

export function baseChange(event?: Event): ChangeDetails<never> {
  return changeDetails<never>({ reason: "none", ...(event ? { event } : {}) });
}

export type ControllableState<T, Reason extends string = string> = {
  value: () => T;
  setValue: (next: T, details?: ChangeReport<Reason>) => boolean;
};

export function createControllable<T, Reason extends string = string>(options: {
  value?: T;
  defaultValue?: T;
  onValueChange?: (value: T, details: ChangeDetails<Reason>) => void;
}): ControllableState<T, Reason> {
  const own = signal<T>(options.defaultValue as T);
  return {
    value: () => (options.value !== undefined ? options.value : own()),
    setValue: (next, details = {}) => {
      let cancelled = false;
      const reported = changeDetails(details, () => {
        cancelled = true;
      });
      options.onValueChange?.(next, reported);
      const applied = options.value === undefined && !cancelled;
      if (applied) own.set(next);
      return applied;
    },
  };
}
