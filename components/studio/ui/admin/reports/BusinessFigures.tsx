/** The figures of the shop's active business models: what comes back, what is not billed, who has access, what partners still get and what they owe back. The server counts them and leaves out what the member may not see. */
import { useContext, useState, type ReactNode } from "react";
import {
  Button,
  Card,
  Notice,
  Spinner,
} from "../../../../../frontend/src/kit/ui";
import { formatMinorUnits } from "../../../../../frontend/src/kit/api";
import { StudioContext } from "../../../../../frontend/src/admin/shell/StudioContext";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { ApiRequestFn } from "../../../../../frontend/src/shared/api/types";
import type { GridCriteria } from "../../../../../frontend/src/shared/grid/types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useMeteredAmount } from "../../../../../frontend/src/shared/i18n/meter-units-i18n";
import type { RecordKind } from "../../../../orders/ui/admin/modular/record-lists";
import { openRecords } from "../../../../orders/ui/admin/modular/record-view";
import OpenUnits from "./OpenUnits";
import { useReportText, type ReportWord } from "./report-i18n";

export type BusinessFigureData = {
  returnsDue?: {
    due: number;
    overdue: number;
    out: number;
    /** Seconds since 1970. */
    dueBefore: number;
    elsewhere: number;
  };
  openUsage?: {
    periods: number;
    units: { meterUnit: string; units: number }[];
    /** The periods count more units than the figure names. */
    moreUnits?: boolean;
    elsewhere: number;
  };
  activeAccess?: { count: number; elsewhere: number };
  duePayouts?: {
    shares: number;
    amounts: { currency: string; shares: number; amountMinor: number }[];
    payoutProvider: boolean;
    elsewhere: number;
  };
  /** What partners owe because a refund came after their payout. */
  owedBack?: {
    shares: number;
    amounts: { currency: string; shares: number; amountMinor: number }[];
    elsewhere: number;
  };
  /** The figures the member's rights leave out. */
  withheld: FigureName[];
};
type FigureName =
  "returnsDue" | "openUsage" | "activeAccess" | "duePayouts" | "owedBack";

function Figure({
  name,
  value,
  notes,
  elsewhere,
  onOpen,
  children,
}: {
  name: FigureName;
  value: ReactNode;
  notes: (string | false)[];
  elsewhere: number;
  onOpen?: () => void;
  children?: ReactNode;
}) {
  const t = useReportText();
  const { number } = useLocale();
  return (
    <Card
      level={2}
      title={t(name)}
      aria-label={t(name)}
      actions={
        onOpen && (
          <Button
            type="button"
            size="sm"
            aria-label={`${t("openList")}: ${t(name)}`}
            onClick={onOpen}
          >
            {t("openList")}
          </Button>
        )
      }
    >
      <div className="report-total">
        <strong>{value}</strong>
      </div>
      {[
        ...notes,
        elsewhere > 0 && t("elsewhere").replace("{count}", number(elsewhere)),
      ].map(
        (note) =>
          note && (
            <p key={note} className="report-note">
              {note}
            </p>
          ),
      )}
      {children}
    </Card>
  );
}

export default function BusinessFigures({
  request,
  version,
}: {
  request: ApiRequestFn;
  /** The member's rights and the reload count: another value reads again. */
  version: unknown;
}) {
  const t = useReportText();
  const { locale, number, date } = useLocale();
  const metered = useMeteredAmount();
  const selectTab = useContext(StudioContext)?.selectTab;
  const [allUnits, setAllUnits] = useState(false);
  const read = useRead<BusinessFigureData>(
    request,
    "/api/merchant/reports/business",
    { version },
  );
  const say = (word: ReportWord, values: Record<string, string>) =>
    Object.entries(values).reduce<string>(
      (text, [name, value]) => text.replace(`{${name}}`, value),
      t(word),
    );
  const open = (kind: RecordKind, criteria: GridCriteria) =>
    selectTab &&
    (() => openRecords(selectTab, kind, { model: "active", ...criteria }));
  if (read.status === "error")
    return (
      <Notice
        tone="danger"
        title={t("figuresError")}
        action={
          <Button type="button" onClick={() => void read.refetch()}>
            {t("reload")}
          </Button>
        }
      >
        {read.error instanceof Error ? read.error.message : String(read.error)}
      </Notice>
    );
  const figures = read.data;
  if (!figures) return <Spinner label={t("loading")} />;
  const { returnsDue, openUsage, activeAccess, duePayouts, owedBack } = figures;
  const sums = (amounts: { currency: string; amountMinor: number }[]) =>
    amounts.length
      ? amounts
          .map(({ currency, amountMinor }) =>
            formatMinorUnits(amountMinor, currency, locale),
          )
          .join(" · ")
      : number(0);
  const withheld = figures.withheld ?? [];
  if (
    !returnsDue &&
    !openUsage &&
    !activeAccess &&
    !duePayouts &&
    !owedBack &&
    !withheld.length
  )
    return null;
  return (
    <section aria-label={t("figures")}>
      <div className="report-grid">
        {returnsDue && (
          <Figure
            name="returnsDue"
            value={number(returnsDue.due)}
            notes={[
              say("returnsUntil", {
                date: date(new Date(returnsDue.dueBefore * 1000).toISOString()),
              }),
              returnsDue.overdue > 0 &&
                say("returnsOverdue", { count: number(returnsDue.overdue) }),
              say("returnsOut", { count: number(returnsDue.out) }),
            ]}
            elsewhere={returnsDue.elsewhere}
            onOpen={open("rentals", {
              state: "handed_over",
              endsBefore: String(returnsDue.dueBefore),
            })}
          />
        )}
        {openUsage && (
          <Figure
            name="openUsage"
            value={
              openUsage.units.length
                ? openUsage.units
                    .map(({ meterUnit, units }) => metered(units, meterUnit))
                    .join(" · ")
                : number(0)
            }
            notes={[say("usagePeriods", { count: number(openUsage.periods) })]}
            elsewhere={openUsage.elsewhere}
            onOpen={open("usage", { state: "open" })}
          >
            {openUsage.moreUnits && (
              <Button type="button" size="sm" onClick={() => setAllUnits(true)}>
                {t("allUnits")}
              </Button>
            )}
          </Figure>
        )}
        {activeAccess && (
          <Figure
            name="activeAccess"
            value={number(activeAccess.count)}
            notes={[]}
            elsewhere={activeAccess.elsewhere}
            onOpen={open("entitlements", { state: "active" })}
          />
        )}
        {duePayouts && (
          <Figure
            name="duePayouts"
            value={sums(duePayouts.amounts)}
            notes={[
              say("payoutShares", { count: number(duePayouts.shares) }),
              duePayouts.shares > 0 &&
                !duePayouts.payoutProvider &&
                t("payoutBlocked"),
            ]}
            elsewhere={duePayouts.elsewhere}
            onOpen={open("splits", { state: "open" })}
          />
        )}
        {owedBack && (
          <Figure
            name="owedBack"
            value={sums(owedBack.amounts)}
            notes={[say("payoutShares", { count: number(owedBack.shares) })]}
            elsewhere={owedBack.elsewhere}
            onOpen={open("splits", { state: "to_recover" })}
          />
        )}
      </div>
      {allUnits && (
        <OpenUnits request={request} onClose={() => setAllUnits(false)} />
      )}
      {withheld.length > 0 && (
        <p className="report-note">
          {say("figuresWithheld", { names: withheld.map(t).join(", ") })}
        </p>
      )}
    </section>
  );
}
