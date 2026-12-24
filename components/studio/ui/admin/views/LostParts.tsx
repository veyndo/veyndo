/** Names every part of a view that is missing or changed, with its reason; what still works is shown next to it. */
import { Button, Notice, Stack } from "../../../../../frontend/src/kit/ui";
import type { LostPart } from "./view-model";
import type { ViewLists } from "./view-lists";
import { useViewText } from "./views-i18n";

export default function LostParts({
  lost,
  lists,
  onTakeOut,
}: {
  lost: LostPart[];
  lists: ViewLists;
  /** Takes a part out of the view; only the editor can. */
  onTakeOut?: (lost: LostPart) => void;
}) {
  const v = useViewText();
  if (!lost.length) return null;
  const missing = lost.some((one) => !one.kept);
  return (
    <Notice
      tone={missing ? "warning" : "neutral"}
      title={v(missing ? "lostTitle" : "changedTitle")}
    >
      <Stack as="ul" gap="2">
        {lost.map((one) => {
          const name = lists.lostName(one);
          return (
            <li key={`${one.part}:${one.name}:${one.about ?? ""}`}>
              {lists.lostText(one)}{" "}
              {one.part === "filter" && !one.kept && <>{v("wider")} </>}
              {onTakeOut &&
                ["filter", "column", "order", "action"].includes(one.part) && (
                  <Button
                    type="button"
                    size="sm"
                    onClick={() => onTakeOut(one)}
                  >
                    {v("takeOut", { name })}
                  </Button>
                )}
            </li>
          );
        })}
      </Stack>
    </Notice>
  );
}
