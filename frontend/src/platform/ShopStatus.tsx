/** The state of a shop in words, for the directory, the dossier and the protocol: open, paused, in the trash, or on its way to or from another installation. */
import { Badge, type Tone } from "../kit/ui";
import { useControlText } from "../shared/i18n/control-i18n";
import { usePlatformOperationsText } from "../shared/i18n/platform-operations-i18n";
import type { Shop } from "./platform-api";

const tones: Record<Shop["status"], Tone> = {
  active: "positive",
  paused: "warning",
  archived: "danger",
  leaving: "warning",
  moving: "warning",
  arriving: "warning",
  moved: "neutral",
};

/** Whether a move decides over the shop; the server then takes no other change of its state. */
export const movesNow = (status: Shop["status"]) =>
  !["active", "paused", "archived"].includes(status);

/** Names a state; one this version does not know keeps the word of the server. */
export function useShopStatusText() {
  const c = useControlText(),
    o = usePlatformOperationsText();
  return (status: string): string => {
    switch (status) {
      case "active":
      case "paused":
      case "archived":
        return c(status);
      case "leaving":
      case "moving":
      case "moved":
      case "arriving":
        return o(`status.${status}`);
      default:
        return status;
    }
  };
}

export function ShopStatusBadge({ status }: { status: Shop["status"] }) {
  const word = useShopStatusText();
  return <Badge tone={tones[status] ?? "neutral"}>{word(status)}</Badge>;
}
