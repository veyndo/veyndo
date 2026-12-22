/** Presentation admission from the rights each Studio extension declares. API/domain checks remain authoritative. */
import type { Tab } from "./navigation";
import { studioRegistry } from "./registry/first-party";

/** Whether the rights open a Studio area, or the named business view of it. */
export function canOpenStudio(tab: Tab, rights: string[], view?: string) {
  return studioRegistry.canOpen(tab, rights, view);
}
/** Where a member lands who may not open the requested area: the same derivation the sidebar shows. */
export function firstStudioEntry(
  rights: string[],
  commitments?: readonly string[],
) {
  return studioRegistry.firstEntry(rights, commitments);
}
