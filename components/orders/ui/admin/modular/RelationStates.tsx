/** What this shop does with the relations between the parts of a model. The server answers with the rule it publishes by, so nothing here decides it. */
import { Badge, Notice, Stack } from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { ANY_PARTS, useRelationText } from "./relation-i18n";

export type StatedRelation = { kind: string; from: string; to: string };
type Judged = StatedRelation & { carriedOut: boolean };
type Judgement = {
  relations: Judged[];
  kinds: { kind: string; carriedOut: boolean }[];
};

const VALIDATE = "/api/merchant/commerce/models/relations/validate";

export default function RelationStates({
  request,
  relations,
  label,
}: {
  request: RequestFn;
  relations: StatedRelation[];
  /** The name of a part. */
  label: (part: string) => string;
}) {
  const { t, sentence } = useRelationText();
  const instances = [
    ...new Set(relations.flatMap(({ from, to }) => [from, to])),
  ];
  const chosen = useRead<Judgement>(request, VALIDATE, {
    body: { graph: { instances, relations } },
    enabled: relations.length > 0,
  });
  const known = useRead<Judgement>(request, VALIDATE, {
    body: { graph: { instances: [], relations: [] } },
    staleMs: 60_000,
  });
  const rows = (
    states: { kind: string; carriedOut: boolean }[],
    words: (index: number) => string,
  ) => (
    <Stack gap="2" role="list">
      {states.map(({ carriedOut }, index) => (
        <Stack key={index} direction="row" align="center" wrap role="listitem">
          <span>{words(index)}</span>
          <Badge tone={carriedOut ? "positive" : "warning"}>
            {t(carriedOut ? "carriedOut" : "notCarriedOut")}
          </Badge>
        </Stack>
      ))}
    </Stack>
  );
  const judged = relations.length ? chosen.data?.relations : undefined;
  const kinds = known.data?.kinds;
  const refused = relations.length
    ? (chosen.error as { status?: number; diagnostic?: string } | undefined)
    : undefined;
  return (
    <Stack>
      {refused?.status === 400 && (
        <Notice tone="danger" title={t("refused")}>
          {refused.diagnostic}
        </Notice>
      )}
      {!!judged?.length &&
        rows(judged, (index) => {
          const { kind, from, to } = judged[index]!;
          return sentence(kind, { from: label(from), to: label(to) });
        })}
      {known.status === "error" && <p>{t("unread")}</p>}
      {!!kinds?.length && (
        <details>
          <summary>{t("kinds")}</summary>
          {rows(kinds, (index) => sentence(kinds[index]!.kind, ANY_PARTS))}
        </details>
      )}
    </Stack>
  );
}
