/** Saves the private draft shortly after the last edit; waits while a save runs, a conflict is open or agent changes await review. */
import { useEffect } from "react";
import type { Designer } from "./useDesigner";

export const autosaveDelay = 1500;
export default function useAutosave(d: Designer, enabled: boolean) {
  const ready =
    enabled &&
    !!d.draft &&
    d.unsavedCount > 0 &&
    d.dirty &&
    !d.busy &&
    !d.conflict &&
    !d.pendingChanges.length;
  useEffect(() => {
    if (!ready) return;
    const timer = setTimeout(() => void d.save(), autosaveDelay);
    return () => clearTimeout(timer);
  }, [ready, d.draft]);
}
