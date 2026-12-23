/** What the move routes tell the owner of a shop. */
import type { LockedCopy } from "../../../../../frontend/src/shared/i18n/move-i18n";

export type Step = {
  kind: string;
  ref: string;
  label: string;
  /** Nothing when the installation cannot tell whether it is needed again. */
  done: boolean | null;
};
export type ShopMove = {
  id: string;
  state: string;
  digest: string | null;
  error: string | null;
  owed: Record<string, number> | null;
  openingCode: string | null;
} & LockedCopy;
export type Moves = {
  status: string;
  owner: boolean;
  moves: ShopMove[];
  arrival: { id: string; steps: Step[]; pages: boolean } | null;
};
