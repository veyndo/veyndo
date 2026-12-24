/** What becomes of each part of a package in a shop that has some of it already: what waits for a person first, then what is taken over and what stays. */
import {
  Badge,
  Button,
  Notice,
  Stack,
} from "../../../../../../frontend/src/kit/ui";
import type { Accepted } from "../../../../../../frontend/src/shared/merge/merge";
import { useReleaseText } from "../release-units-i18n";
import { useTakeBackText } from "../take-back-i18n";
import UnitPlaces from "../UnitPlaces";
import UnitValues, { UnitStates } from "../UnitValues";
import type { useUnitNames } from "../useUnitNames";
import {
  STATES,
  type Part,
  type Review,
  type Sold,
  type State,
} from "./package-model";
import { usePackageText } from "./package-i18n";

/** What a person can leave as it is in the shop. */
const ARRIVES = new Set<State>(["waits", "taken", "merged"]);
/** More parts that need nobody than this open on request. */
const LISTED = 5;

/** What both sides sell as one model: the versions to choose from, then every term that differs. */
function Sale({ part, shop }: { part: Part; shop: Review["shop"] }) {
  const [own, origin] = [part.merge?.conflicts[0]].flatMap((place) => [
    place?.human as Sold | null | undefined,
    place?.ai as Sold | null | undefined,
  ]);
  return (
    <>
      <UnitValues
        unit={`offer:${part.key}`}
        before={own?.offers?.[0]}
        after={origin?.offers?.[0]}
        shop={shop}
      />
      <UnitStates unit={part.key} before={own} after={origin} />
    </>
  );
}

function Places({
  part,
  shop,
  accept,
  disabled,
  onChoose,
}: {
  part: Part;
  shop: Review["shop"];
  accept: string[];
  disabled: boolean;
  onChoose: (pointers: string[], origin: boolean) => void;
}) {
  const { r } = useReleaseText();
  const { merge } = part;
  if (!merge) return null;
  const sells = part.key.startsWith("sells:");
  const version = (side: unknown) =>
    side ? r("version", { version: (side as Sold).version }) : null;
  const met = {
    ...merge,
    conflicts: merge.conflicts.map((place) =>
      sells
        ? { ...place, human: version(place.human), ai: version(place.ai) }
        : place,
    ),
  };
  return (
    <>
      {!part.reason && (
        <UnitPlaces
          met={met}
          unit={part.before}
          accept={accept}
          sides="origin"
          shop={shop}
          disabled={disabled}
          onChoose={onChoose}
        />
      )}
      {sells && <Sale part={part} shop={shop} />}
    </>
  );
}

export default function ArrivingParts({
  review,
  names,
  kept,
  accepted,
  disabled,
  onKeep,
  onChoose,
}: {
  review: Review;
  names: ReturnType<typeof useUnitNames>;
  /** The parts a person left as they are. */
  kept: string[];
  /** The places given to the origin. */
  accepted: Accepted;
  disabled: boolean;
  onKeep: (key: string, stays: boolean) => void;
  onChoose: (key: string, pointers: string[], origin: boolean) => void;
}) {
  const { p, becomes } = usePackageText();
  const t = useTakeBackText();
  const { number } = useReleaseText();
  const { units, upgrade, shop } = review;
  const count = (...states: State[]) =>
    number(states.reduce((sum, one) => sum + (upgrade.counts[one] ?? 0), 0));
  const nameOf = (part: Part) =>
    names.name(part.key, part.after ?? { name: part.title });
  const versionOf = ({ key, merge }: Part) =>
    (merge?.conflicts[0]?.ai as Sold | null | undefined)?.version ??
    key.slice(key.lastIndexOf("@") + 1);
  const card = (part: Part) => {
    const { key, state, reason, mentions = [] } = part;
    const [name, kind] = [nameOf(part), names.kind(key)];
    const change = (label: string, stays: boolean) => (
      <Button
        type="button"
        size="sm"
        disabled={disabled}
        aria-label={`${label}: ${name}`}
        onClick={() => onKeep(key, stays)}
      >
        {label}
      </Button>
    );
    return (
      <Stack
        as="article"
        gap="2"
        className="release-change"
        key={key}
        data-unit={key}
      >
        <Stack direction="row" align="center" gap="2" wrap>
          <strong>{name}</strong>
          {kind !== name && <Badge>{kind}</Badge>}
          {ARRIVES.has(state) && change(t("leaveIt"), true)}
          {state === "kept" && kept.includes(key) && change(p("takeIt"), false)}
        </Stack>
        {part.hidden && <p>{t("hidden")}</p>}
        {reason === "sameNumber" && (
          <p>{p(reason, { version: versionOf(part) })}</p>
        )}
        {mentions.length > 0 && (
          <p>
            {p("mentions", {
              names: units
                .filter((one) => mentions.includes(one.key))
                .map(nameOf)
                .join(", "),
            })}
          </p>
        )}
        <Places
          part={part}
          shop={shop}
          accept={accepted[key] ?? []}
          disabled={disabled}
          onChoose={(pointers, origin) => onChoose(key, pointers, origin)}
        />
        {!!part.before && !!part.after && (
          <>
            <UnitValues
              unit={key}
              before={part.before}
              after={part.after}
              shop={shop}
            />
            <UnitStates unit={key} before={part.before} after={part.after} />
          </>
        )}
      </Stack>
    );
  };
  return (
    <Stack gap="4">
      {upgrade.from ? (
        <h4>
          {p("upgradeTitle", {
            name: review.name,
            from: upgrade.from,
            to: upgrade.to,
          })}
        </h4>
      ) : (
        <Notice tone="warning">{p("noEarlier")}</Notice>
      )}
      <p role="status">
        {p("upgradeCounts", {
          taken: count("taken", "merged", "new"),
          kept: count("kept", "gone"),
          waits: count("waits"),
        })}
      </p>
      {STATES.map((state) => {
        const of = units.filter((part) => part.state === state);
        if (!of.length) return null;
        const title = `${becomes(state)} · ${number(of.length)}`;
        const list = <Stack gap="4">{of.map(card)}</Stack>;
        return !ARRIVES.has(state) && of.length > LISTED ? (
          <details key={state} data-state={state}>
            <summary>{title}</summary>
            {list}
          </details>
        ) : (
          <section key={state} data-state={state} aria-label={becomes(state)}>
            <h5>{title}</h5>
            {list}
          </section>
        );
      })}
    </Stack>
  );
}
