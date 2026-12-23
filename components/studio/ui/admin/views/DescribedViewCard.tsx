/** What the assistant made of a sentence: the list, its filters, columns and steps in words, and the way into the editor. Nothing is saved yet. */
import { Badge, Button, Card, Stack } from "../../../../../frontend/src/kit/ui";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useViewLists } from "./view-lists";
import type { DescribedView, ViewSources } from "./view-model";
import { useViewText } from "./views-i18n";

export default function DescribedViewCard({
  described,
  request,
  busy,
  onOpen,
}: {
  described: DescribedView;
  request?: RequestFn;
  busy: boolean;
  onOpen?: (described: DescribedView) => void;
}) {
  const v = useViewText();
  const { locale } = useLocale();
  const { title, definition } = described;
  const offers = useRead<ViewSources>(
    request,
    "/api/studio/views/sources",
  ).data;
  const lists = useViewLists({
    source: definition.source,
    mainLocale: locale,
    request,
    offer: offers?.sources.find((one) => one.name === definition.source),
  });
  const heading = v("draft", { title });
  return (
    <Card title={heading} aria-label={heading}>
      <Stack gap="3">
        <Stack direction="row" gap="2" wrap>
          <Badge>{lists.listName(definition.source)}</Badge>
          {lists.facts(definition).map((fact) => (
            <Badge key={fact}>{fact}</Badge>
          ))}
        </Stack>
        <p>
          {v("columns")}: {definition.columns.map(lists.columnName).join(", ")}
        </p>
        {definition.actions.length > 0 && (
          <p>
            {v("steps")}: {definition.actions.map(lists.stepName).join(", ")}
          </p>
        )}
        {onOpen && (
          <Button
            type="button"
            tone="primary"
            disabled={busy}
            onClick={() => onOpen(described)}
          >
            {v("check")}
          </Button>
        )}
      </Stack>
    </Card>
  );
}
