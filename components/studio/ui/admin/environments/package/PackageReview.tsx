/** What a package brings: who signed it, what becomes of its parts, and every permission, statement of a contract, source of a page, price and address of others a person agrees to, group by group. */
import type { ReactNode } from "react";
import {
  Badge,
  Checkbox,
  Notice,
  Stack,
} from "../../../../../../frontend/src/kit/ui";
import { packageReason } from "../../../../../../frontend/src/shared/i18n/package-errors-i18n";
import { useAppAccessText } from "../../../../../../frontend/src/shared/i18n/app-access-i18n";
import {
  shown,
  words,
} from "../../../../../apps/ui/admin/developer/sharing/sharing-model";
import { usePermissionText } from "../../../../../identity/ui/admin/team/permission-i18n";
import { useUnitNames } from "../useUnitNames";
import ContractFields from "./ContractFields";
import {
  ASKS,
  asksOf,
  fields,
  place,
  type Ask,
  type AskKind,
  type Review,
} from "./package-model";
import { usePackageText } from "./package-i18n";

/** Longer values, such as the program of a price rule, open on request. */
const LINE = 160;

function Value({ ask }: { ask: Ask }) {
  const { place: named } = usePackageText();
  const right = usePermissionText();
  const access = useAppAccessText();
  const text = shown(ask.value);
  if (ask.kind === "permission") {
    // A right of the team, or one only apps have.
    const known = [right(text), access(text as Parameters<typeof access>[0])];
    const words = known.find((name) => name !== text);
    return (
      <>
        {words} <code>{text}</code>
      </>
    );
  }
  const at = named(place(ask.pointer));
  if (ask.kind === "code")
    return (
      <details>
        <summary>{at}</summary>
        <pre className="api-response" tabIndex={0}>
          {text}
        </pre>
      </details>
    );
  if (ask.kind === "contract")
    return (
      <details>
        <summary>{at}</summary>
        <ContractFields label={at} values={fields(ask.value)} />
      </details>
    );
  if (text.length <= LINE)
    return (
      <>
        <small>{at}</small> <strong>{text}</strong>
      </>
    );
  return (
    <details>
      <summary>{at}</summary>
      <pre className="api-response" tabIndex={0}>
        {text}
      </pre>
    </details>
  );
}

export default function PackageReview({
  review,
  approved,
  disabled,
  onApprove,
  children,
}: {
  review: Review;
  approved: AskKind[];
  disabled: boolean;
  onApprove: (kind: AskKind, on: boolean) => void;
  /** What becomes of the parts in a shop that has some of them already, instead of their plain list. */
  children?: ReactNode;
}) {
  const { p, approval, locale, column } = usePackageText();
  const units = useUnitNames(review.mainLocale);
  const titles = new Map(review.units.map((unit) => [unit.key, unit.title]));
  const nameOf = (key: string) => units.full(key, { name: titles.get(key) });
  /** Pages nobody can build on this installation yet. */
  const waiting = review.units.filter(({ reason }) => reason === "buildHost");
  const facts = [
    [p("version"), review.version],
    [p("key"), `${review.publisher}/${review.keyId}`],
    [p("license"), review.card.license],
    [p("digest"), review.digest.slice(0, 12)],
  ];
  return (
    <Stack gap="4">
      <h3>{words(review.card.title, locale)}</h3>
      {words(review.card.description ?? {}, locale) && (
        <p>{words(review.card.description ?? {}, locale)}</p>
      )}
      <Notice tone="positive">
        {p("authentic", { name: review.publisher })}
      </Notice>
      <dl>
        {facts.map(([label, value]) => (
          <div key={label}>
            <dt>
              <small>{label}</small>
            </dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      {children || (
        <details>
          <summary>{p("brings", { count: review.units.length })}</summary>
          <Stack as="ul" gap="2">
            {review.units.map((unit) => (
              <li key={unit.key}>
                {nameOf(unit.key)}{" "}
                {unit.state === "same" && <Badge>{p("there")}</Badge>}
              </li>
            ))}
          </Stack>
        </details>
      )}
      {waiting.length > 0 && (
        <Notice tone="warning">
          <p>{waiting.map(({ key }) => nameOf(key)).join(", ")}</p>
          <p>{p("buildHost")}</p>
        </Notice>
      )}
      {review.against.length > 0 && (
        <Notice tone="danger">
          <p>{p("against")}</p>
          <Stack as="ul" gap="2">
            {review.against.map(({ reason, name, detail }) => (
              <li key={`${reason}/${name}`}>
                {packageReason(reason, name, column) ?? detail}
              </li>
            ))}
          </Stack>
        </Notice>
      )}
      {ASKS.map((kind) => {
        const asks = asksOf(review, kind);
        const count = asks.reduce((sum, [, of]) => sum + of.length, 0);
        if (!count)
          return kind === "address" && <p key={kind}>{p("noAddress")}</p>;
        return (
          <Stack key={kind} gap="3" data-asks={kind}>
            {kind === "contract" && <p>{p("contractHint")}</p>}
            {kind === "code" && <p>{p("codeHint")}</p>}
            <Stack as="ul" gap="2">
              {asks.map(([unit, of]) => (
                <li key={unit}>
                  {nameOf(unit)}
                  <Stack as="ul" gap="1">
                    {of.map((ask) => (
                      <li key={ask.id}>
                        <Value ask={ask} />
                      </li>
                    ))}
                  </Stack>
                </li>
              ))}
            </Stack>
            {kind === "price" && (
              <p>{p("pricesIn", { currency: review.currency })}</p>
            )}
            <Checkbox
              label={approval(kind, count)}
              checked={approved.includes(kind)}
              disabled={disabled}
              onChange={(event) => onApprove(kind, event.target.checked)}
            />
          </Stack>
        );
      })}
    </Stack>
  );
}
