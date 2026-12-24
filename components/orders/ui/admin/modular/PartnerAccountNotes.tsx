/** What became of a partner's share after its payout: what the partner still owes or gets again, what was set off, and every amount that came back with who recorded it. */
import { formatMinorUnits } from "../../../../../frontend/src/kit/api";
import { useActorName } from "../../../../../frontend/src/shared/history/actor-name";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useRecordText } from "./record-i18n";
import type { PartnerAccount, SplitShare } from "./record-lists";

export default function PartnerAccountNotes({
  account,
  state,
  currency,
}: {
  account: PartnerAccount;
  state: SplitShare["state"];
  currency: string;
}) {
  const { r } = useRecordText();
  const { locale, date } = useLocale();
  const actorName = useActorName();
  const money = (minor: number) => formatMinorUnits(minor, currency, locale);
  const { waitsMinor, owedBackMinor, repaidMinor, setOffMinor } = account;
  const repayments = account.repayments ?? [];
  return (
    <>
      {!!owedBackMinor && (
        <small className="grid-secondary">
          {r("owedBack", { amount: money(owedBackMinor) })}
        </small>
      )}
      {state === "open" && !!repaidMinor && !!waitsMinor && (
        <small className="grid-secondary">
          {r("paidAgain", { amount: money(waitsMinor) })}
        </small>
      )}
      {!!setOffMinor && (
        <small className="grid-secondary">
          {r("deducted", { amount: money(setOffMinor) })}
        </small>
      )}
      {!!repaidMinor && (
        <details>
          <summary>{r("cameBack", { amount: money(repaidMinor) })}</summary>
          <ul>
            {repayments.map((one, index) => (
              <li key={`${one.recordedAt}:${index}`}>
                <small>
                  {[
                    r("cameBackOn", {
                      amount: money(one.amountMinor),
                      date: date(new Date(one.recordedAt * 1000).toISOString()),
                      person: actorName(one.recordedBy, one.recordedByName),
                    }),
                    one.setOffAgainst &&
                      r("cameBackBySetOff", {
                        order: one.setOffNumber ?? one.setOffAgainst,
                      }),
                    one.reference &&
                      r("cameBackReference", { reference: one.reference }),
                  ]
                    .filter(Boolean)
                    .join(" ")}
                </small>
              </li>
            ))}
          </ul>
        </details>
      )}
    </>
  );
}
