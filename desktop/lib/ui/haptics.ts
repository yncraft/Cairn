// Derived from NSH examples/nsh-gallery-ui (Apache-2.0, © Longbridge); modified. See NOTICE.

import { Haptics, isAvailable } from "nsh/mobile";

export function selectionHaptic(): void {
  if (!isAvailable) return;
  Haptics.selection();
}
