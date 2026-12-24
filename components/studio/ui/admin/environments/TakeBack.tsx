/** Takes a release back: what returns, what somebody changed since, what is switched off and what stays, with one approval for exactly that. */
import { useEffect, useId, useRef, useState } from "react";
import {
  Badge,
  Button,
  Notice,
  Spinner,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import type { ApiPath } from "../../../../../frontend/src/kit/api";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { responseError } from "../../../../../frontend/src/shared/i18n/errors-i18n";
import {
  decisions,
  given,
  type Accepted,
} from "../../../../../frontend/src/shared/merge/merge";
import { useReleaseText } from "./release-units-i18n";
import { useTakeBackText, type TakeBackWord } from "./take-back-i18n";
import {
  appOf,
  STATES,
  type Ask,
  type Looked,
  type Returning,
  type State,
  type Way,
} from "./take-back-model";
import UnitPlaces from "./UnitPlaces";
import UnitValues, { UnitStates } from "./UnitValues";
import { useUnitNames } from "./useUnitNames";

const REASONS: Record<NonNullable<Returning["reason"]>, TakeBackWord> = {
  added: "reasonAdded",
  published: "reasonPublished",
  value: "reasonValue",
  records: "reasonRecords",
  values: "reasonValues",
  app: "reasonApp",
};
/** Refusals that speak of a model while another part of the release is in its way. */
const OF_MODEL: Record<string, TakeBackWord> = {
  app: "againstApp",
  sale: "againstSale",
  model: "againstModel",
  offer: "againstModel",
  binding: "againstModel",
  product: "againstModel",
};
/** What a person can leave as it is. */
const RETURNS = new Set<State>(["waits", "back", "merged", "off", "sells"]);

function AppChoice({
  unit,
  way,
  disabled,
  onWay,
}: {
  unit: Returning;
  way?: Way;
  disabled: boolean;
  onWay: (way: Way) => void;
}) {
  const t = useTakeBackText();
  const { number } = useReleaseText();
  const group = useId();
  const losses = unit.facts?.losses ?? [];
  if (!losses.length) return null;
  return (
    <fieldset disabled={disabled}>
      <legend>{t("appChoice")}</legend>
      {losses.map(({ entity, field, records }) => (
        <p key={`${entity}.${field}`}>
          {t("appLoses", {
            count: number(records),
            field: `${entity} › ${field}`,
          })}
        </p>
      ))}
      {(["back", "stay"] as const).map((one) => (
        <Stack as="label" direction="row" key={one}>
          <input
            type="radio"
            name={group}
            checked={way === one}
            onChange={() => onWay(one)}
          />
          {t(one === "back" ? "appBack" : "appStays")}
        </Stack>
      ))}
    </fieldset>
  );
}

/** What the way back of one unit means for buyers, flows and bookings. */
function UnitFacts({ unit }: { unit: Returning }) {
  const t = useTakeBackText();
  const { r, number } = useReleaseText();
  const names = useUnitNames("");
  const { carts, runs, booked, agreements = [] } = unit.facts ?? {};
  const total = (unit.after as { totalCapacity?: number } | null | undefined)
    ?.totalCapacity;
  return (
    <>
      {!!carts && (
        <p>
          {t(unit.key.startsWith("offer:") ? "cartsOffer" : "cartsPrice", {
            count: number(carts),
          })}
        </p>
      )}
      {runs && (
        <p>
          {t("flowRuns", {
            done: number(runs.done),
            waiting: number(runs.waiting),
          })}
        </p>
      )}
      {booked !== undefined && (
        <p>
          {t("overbooked", {
            booked: number(booked),
            total: number(total ?? 0),
          })}
        </p>
      )}
      {agreements.map(({ model, version, open }) => (
        <p key={`${model}@${version}`}>
          {r(open === 0 ? "openNone" : open === 1 ? "openOne" : "openMany", {
            count: number(open),
            name: names.modelName(model),
            version,
          })}
        </p>
      ))}
    </>
  );
}

export default function TakeBack({
  release,
  request,
  onDone,
  onClose,
}: {
  release: { id: string; createdAt: string };
  request: RequestFn;
  onDone: () => void | Promise<void>;
  onClose: () => void;
}) {
  const t = useTakeBackText();
  const { r, date, number } = useReleaseText();
  const [looked, setLooked] = useState<Looked>();
  /** What the shown answer was asked with. */
  const [asked, setAsked] = useState<Ask>({
    decisions: {},
    keep: [],
    apps: {},
  });
  const [accepted, setAccepted] = useState<Accepted>({});
  const [apps, setApps] = useState<Record<string, Way>>({});
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState("");
  const latest = useRef(0);
  const names = useUnitNames(looked?.mainLocale ?? "");
  const path: ApiPath = `/api/releases/${encodeURIComponent(release.id)}/take-back`;

  const look = async (ask: Ask) => {
    const turn = ++latest.current;
    setBusy(true);
    try {
      const review: ApiPath = `${path}/review`;
      const answer: Looked = await request(review, ask);
      if (turn !== latest.current) return;
      setLooked(answer);
      setAsked(ask);
    } catch (e) {
      if (turn === latest.current) setError((e as Error).message);
    } finally {
      if (turn === latest.current) setBusy(false);
    }
  };
  useEffect(() => {
    void look(asked);
    return () => void ++latest.current;
    // A new release mounts a new view.
  }, []);

  const units = looked?.units ?? [];
  const merges = units.flatMap((unit) =>
    unit.merge?.conflicts.length ? [{ ...unit.merge, key: unit.key }] : [],
  );
  const chosen = (): Ask => ({
    decisions: decisions(merges, accepted),
    keep: asked.keep,
    apps,
  });
  const places = (ask: Ask) =>
    JSON.stringify([
      Object.entries(ask.decisions).map(([key, one]) => [key, one.decisions]),
      ask.apps,
    ]);
  const undecided = units.some(
    (unit) =>
      unit.state === "waits" &&
      unit.reason === "values" &&
      !apps[appOf(unit.key)],
  );
  const open = !!looked?.open || places(chosen()) !== places(asked);
  const ask = (next: Ask) => {
    setError("");
    void look(next);
  };
  const keep = (key: string, stays: boolean) => {
    const others = asked.keep.filter((one) => one !== key);
    const { [key]: _, ...kept } = asked.decisions;
    ask({
      ...asked,
      decisions: stays ? kept : asked.decisions,
      keep: stays ? [...others, key] : others,
    });
  };
  const approve = async () => {
    setBusy(true);
    setError("");
    try {
      await request(path, { approve: true, digest: looked?.digest, ...asked });
    } catch (e) {
      setError((e as Error).message);
      // What was refused is shown as it stands now.
      await look(asked);
      return;
    }
    await onDone();
  };
  const nameOf = (unit: Returning) =>
    names.name(unit.key, unit.after ?? unit.before);
  const blocked = looked?.blocked;
  const concerned = units.find((unit) => unit.key === blocked?.unit);
  const [, reason, model, version] =
    /^\/release\/([a-z]+)\/([^/]+)@([^@]+)$/.exec(blocked?.pointer ?? "") ?? [];
  const ofModel = OF_MODEL[reason ?? ""];
  const refusal =
    blocked &&
    (ofModel
      ? t(ofModel, { name: names.model({ id: model, version }) })
      : responseError(blocked.detail, blocked.status, {
          kind: "conflict",
          pointer: blocked.pointer,
        }).message.replaceAll(
          blocked.unit ?? "\u0000",
          concerned ? nameOf(concerned) : (blocked.unit ?? ""),
        ));
  // A sentence about a model or another app does not say which part of the release stays.
  const stays =
    concerned && !refusal?.includes(nameOf(concerned))
      ? `${t("leaveIt")}: ${nameOf(concerned)}`
      : t("leaveIt");
  return (
    <section aria-label={t("title", { date: date(release.createdAt) })}>
      <Stack gap="4">
        <div>
          <h3>{t("title", { date: date(release.createdAt) })}</h3>
          <p>{t("hint")}</p>
        </div>
        {busy && <Spinner label={t("looking")} />}
        {error && <Notice tone="danger">{error}</Notice>}
        {looked?.state === "notRecorded" && (
          <Notice tone="warning">{r("notRecorded")}</Notice>
        )}
        {looked?.takenBack && (
          <Notice>
            {t("takenBack", {
              date: date(looked.takenBack.at),
              name: looked.takenBack.by,
            })}
          </Notice>
        )}
        {looked?.state === "possible" && (
          <>
            {looked.sells.map(({ model, to }) => (
              <p key={model}>
                <strong>
                  {t(to ? "sellsAgain" : "sellsNoMore", {
                    name: names.modelName(model),
                    version: to ?? "",
                  })}
                </strong>
              </p>
            ))}
            {STATES.map((state) => {
              const of = units.filter((unit) => unit.state === state);
              if (!of.length) return null;
              const quiet = !RETURNS.has(state) && of.length > 5;
              const list = (
                <Stack gap="4">
                  {of.map((unit) => {
                    const name = nameOf(unit);
                    const kind = names.kind(unit.key);
                    const deleted = unit.merge?.conflicts.some(
                      (one) => !one.pointer && one.human == null,
                    );
                    return (
                      <Stack
                        as="article"
                        gap="2"
                        className="release-change"
                        key={unit.key}
                        data-unit={unit.key}
                      >
                        <Stack direction="row" align="center" gap="2" wrap>
                          <strong>{name}</strong>
                          {kind !== name && <Badge>{kind}</Badge>}
                          {RETURNS.has(state) && (
                            <Button
                              type="button"
                              size="sm"
                              disabled={busy}
                              aria-label={`${t("leaveIt")}: ${name}`}
                              onClick={() => keep(unit.key, true)}
                            >
                              {t("leaveIt")}
                            </Button>
                          )}
                          {state === "left" &&
                            asked.keep.includes(unit.key) && (
                              <Button
                                type="button"
                                size="sm"
                                disabled={busy}
                                aria-label={`${t("takeToo")}: ${name}`}
                                onClick={() => keep(unit.key, false)}
                              >
                                {t("takeToo")}
                              </Button>
                            )}
                        </Stack>
                        {unit.hidden && <p>{t("hidden")}</p>}
                        {unit.reason && <p>{t(REASONS[unit.reason])}</p>}
                        {unit.merge && unit.merge.conflicts.length > 0 && (
                          <p>{t(deleted ? "deleted" : "changedSince")}</p>
                        )}
                        {unit.merge && unit.merge.conflicts.length > 0 && (
                          <UnitPlaces
                            met={unit.merge}
                            accept={accepted[unit.key] ?? []}
                            sides="release"
                            shop={looked}
                            disabled={busy}
                            onChoose={(pointers, before) =>
                              setAccepted((all) =>
                                given(all, unit.key, pointers, before),
                              )
                            }
                          />
                        )}
                        <AppChoice
                          unit={unit}
                          way={apps[appOf(unit.key)]}
                          disabled={busy}
                          onWay={(way) =>
                            setApps({ ...apps, [appOf(unit.key)]: way })
                          }
                        />
                        <UnitFacts unit={unit} />
                        {RETURNS.has(state) && !unit.hidden && (
                          <>
                            <UnitValues
                              unit={unit.key}
                              before={unit.before}
                              after={unit.after}
                              shop={looked}
                            />
                            <UnitStates
                              unit={unit.key}
                              before={unit.before}
                              after={unit.after}
                            />
                          </>
                        )}
                      </Stack>
                    );
                  })}
                </Stack>
              );
              const title = `${t(state)} · ${number(of.length)}`;
              return quiet ? (
                <details key={state} data-state={state}>
                  <summary>{title}</summary>
                  {list}
                </details>
              ) : (
                <section key={state} data-state={state} aria-label={t(state)}>
                  <h4>{title}</h4>
                  {list}
                </section>
              );
            })}
            {looked.inputs.map((key) => (
              <p key={key}>
                {t("inputKeeps", { name: names.name(key, null) })}
              </p>
            ))}
            {refusal && (
              <Notice
                tone="danger"
                action={
                  concerned && (
                    <Button
                      type="button"
                      disabled={busy}
                      onClick={() => keep(concerned.key, true)}
                    >
                      {stays}
                    </Button>
                  )
                }
              >
                {refusal}
              </Notice>
            )}
            {!looked.open && !looked.written && <p>{t("nothing")}</p>}
          </>
        )}
        <Stack direction="row" gap="2" wrap>
          {looked?.state === "possible" &&
            (open ? (
              <Button
                type="button"
                tone="primary"
                disabled={busy || undecided}
                onClick={() => ask(chosen())}
              >
                {t("check")}
              </Button>
            ) : (
              <Button
                type="button"
                tone="primary"
                disabled={busy || !!blocked || !looked.written}
                onClick={() => void approve()}
              >
                {t("approve", { count: number(looked.written) })}
              </Button>
            ))}
          <Button type="button" onClick={onClose}>
            {t("cancel")}
          </Button>
        </Stack>
      </Stack>
    </section>
  );
}
