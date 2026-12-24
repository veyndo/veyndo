/** What this shop does with the relations between the parts of a model. The server answers with the rule it publishes by, so nothing here decides it. */
import { Badge, Notice, Stack } from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { ModelRelation } from "./model-relation";
import { useRelationText, type RelationRefusal } from "./relation-i18n";

/** `carriedOut` is null for a part the shop does not sell. */
type Judged = { carriedOut: boolean | null };
type Implied = { part: string; from: string; effect: string };
export type Judgement = {
  relations?: Judged[];
  reasons?: RelationRefusal[];
  implied?: Implied[];
};

const VALIDATE = "/api/merchant/commerce/models/relations/validate";

/** The reasons a refused request carries about relations; none for any other error. */
export function relationReasons(error: unknown): RelationRefusal[] {
  const stated = (error as { reasons?: unknown } | undefined)?.reasons;
  return Array.isArray(stated)
    ? stated.filter(
        (one): one is RelationRefusal =>
          typeof one?.code === "string" &&
          typeof one.from === "string" &&
          typeof one.to === "string",
      )
    : [];
}

/** Asks the shop about relations: between the parts of a composition as it would be published, or between models by name. */
export function useJudgement(
  request: RequestFn,
  relations: ModelRelation[],
  composeProfiles: { id: string }[] = [],
) {
  const instances = [
    ...new Set(relations.flatMap(({ from, to }) => [from, to])),
  ];
  const read = useRead<Judgement>(request, VALIDATE, {
    body: {
      graph: { instances, relations },
      ...(composeProfiles.length ? { composeProfiles } : {}),
    },
    enabled: relations.length > 0,
  });
  const reasons = relationReasons(read.error);
  const judgement: Judgement | undefined =
    read.status !== "error"
      ? read.data
      : reasons.length
        ? { reasons }
        : undefined;
  return {
    judgement,
    /** Why the shop gave no judgement at all. */
    failure:
      read.status === "error" && !reasons.length
        ? ((read.error as { diagnostic?: string }).diagnostic ??
          String((read.error as Error).message))
        : undefined,
  };
}

export function RelationState({
  judged,
  reasons,
  checking,
}: {
  judged?: Judged;
  reasons: string[];
  checking: boolean;
}) {
  const { t } = useRelationText();
  if (checking) return <Badge>{t("checking")}</Badge>;
  if (reasons.length)
    return (
      <Stack direction="row" align="center" wrap>
        <Badge tone="danger">{t("refused")}</Badge>
        <span>{reasons.join(". ")}</span>
      </Stack>
    );
  // While another relation cannot hold at all, the shop does not say what it does with this one.
  if (!judged) return null;
  return judged.carriedOut === null ? (
    <Badge tone="warning">{t("unknown")}</Badge>
  ) : (
    <Badge tone="positive">{t("carriedOut")}</Badge>
  );
}

/** What nobody stated but follows from the relations. */
export function ImpliedEnds({
  implied = [],
  label,
}: {
  implied?: Implied[];
  label: (part: string) => string;
}) {
  const { t } = useRelationText();
  const known = implied.filter(
    ({ effect }) => effect === "withdrawn" || effect === "stays",
  );
  if (!known.length) return null;
  return (
    <div>
      <p>
        <strong>{t("follows")}</strong>
      </p>
      <ul>
        {known.map(({ part, from, effect }) => (
          <li key={`${part}:${from}:${effect}`}>
            {t(effect as "withdrawn" | "stays", {
              part: label(part),
              from: label(from),
            })}
          </li>
        ))}
      </ul>
    </div>
  );
}

/** The relations of a published model, read only. */
export default function RelationStates({
  request,
  relations,
  label,
}: {
  request: RequestFn;
  relations: ModelRelation[];
  /** The name of a part. */
  label: (part: string) => string;
}) {
  const { t, sentence, refusal } = useRelationText();
  const { judgement, failure } = useJudgement(request, relations);
  const general = (judgement?.reasons ?? []).filter(
    ({ index }) => index === undefined,
  );
  return (
    <Stack>
      <Stack gap="2" role="list">
        {relations.map((relation, index) => (
          <Stack
            key={index}
            direction="row"
            align="center"
            wrap
            role="listitem"
          >
            <span>{sentence(relation, label)}</span>
            <RelationState
              judged={judgement?.relations?.[index]}
              reasons={(judgement?.reasons ?? [])
                .filter((reason) => reason.index === index)
                .map((reason) => refusal(reason, label, relation.resourceKey))}
              checking={!judgement && !failure}
            />
          </Stack>
        ))}
      </Stack>
      {general.length > 0 && (
        <Notice tone="danger">
          {general.map((reason) => refusal(reason, label)).join(". ")}
        </Notice>
      )}
      {failure && (
        <Notice tone="danger">{t("unread", { reason: failure })}</Notice>
      )}
      <ImpliedEnds implied={judgement?.implied} label={label} />
    </Stack>
  );
}
