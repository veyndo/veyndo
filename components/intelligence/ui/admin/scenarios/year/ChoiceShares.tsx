/** How buyers choose where an offer leaves them a choice: of every choice, how many of a hundred take each part. */
import { Notice, Stack } from "../../../../../../frontend/src/kit/ui";
import AssumptionSheet, { complete } from "./AssumptionSheet";
import { useYearText } from "./year-i18n";
import type { Share, YearOffer } from "./year-types";

/** Everybody. */
const ALL = 100;

const groups = (offer: YearOffer, shares: Share[]) =>
  (offer.choices ?? []).map((choice) =>
    choice.flatMap(({ part }) => shares.filter((share) => share.part === part)),
  );
const together = (shares: Share[]) =>
  shares.reduce((all, share) => all + share.value, 0);
/** A share as a line of the sheet: its part stands for its name. */
const asLines = (shares: Share[]) =>
  shares.map(({ part, ...line }) => ({ ...line, name: part, unit: "percent" }));
const bounds = (shares: Share[]) =>
  shares.map(({ part }) => ({ name: part, min: 0, max: ALL }));

/** Whether the shares of every choice can be run as they stand. */
export const shared = (offer: YearOffer, shares: Share[]) =>
  complete(asLines(shares), bounds(shares)) &&
  groups(offer, shares).every((group) => together(group) === ALL);

export default function ChoiceShares({
  offer,
  shares,
  onChange,
}: {
  offer: YearOffer;
  shares: Share[];
  /** Without it the shares can only be read. */
  onChange?: (shares: Share[]) => void;
}) {
  const t = useYearText();
  return (
    <Stack gap="3">
      <p>{t("sharesHint")}</p>
      {groups(offer, shares).map((group) => (
        <Stack key={group.map(({ part }) => part).join()} gap="2">
          <AssumptionSheet
            lines={asLines(group)}
            bounds={bounds(group)}
            offer={offer}
            named={(part) => part}
            onChange={
              onChange &&
              ((lines) =>
                onChange(
                  shares.map((share) => {
                    const line = lines.find(({ name }) => name === share.part);
                    if (!line) return share;
                    const { value, low, high, source } = line;
                    return { part: share.part, value, low, high, source };
                  }),
                ))
            }
          />
          {together(group) !== ALL && (
            <Notice tone="danger">
              {t("sharesSum", {
                parts: group.map(({ part }) => part).join(", "),
                sum: together(group),
              })}
            </Notice>
          )}
        </Stack>
      ))}
    </Stack>
  );
}
