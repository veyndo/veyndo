/** Opens a saved view: the server reads it anew with the rights of the member, and a part it had to leave out is named. */
import { useEffect, useState } from "react";
import {
  Badge,
  Button,
  EmptyState,
  Spinner,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import { childPath } from "../../../../../frontend/src/kit/api";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useGridPage } from "../../../../../frontend/src/shared/grid/useGridPage";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import ViewGrid from "./ViewGrid";
import { useViewLists } from "./view-lists";
import {
  timeZone,
  viewTitle,
  type ViewPage as Page,
  type ViewSources,
} from "./view-model";
import { useViewText } from "./views-i18n";

/** The lists whose filters and columns name groups, categories or channels of the shop. */
const namedByShop = ["orders", "customers", "products"];

function Facts({
  page,
  mainLocale,
  offers,
  request,
}: {
  page: Page;
  mainLocale: string;
  offers?: ViewSources;
  request: RequestFn;
}) {
  const v = useViewText();
  const lists = useViewLists({
    source: page.source,
    mainLocale,
    request,
    fields: page.columns,
    offer: offers?.sources.find((source) => source.name === page.source),
  });
  const facts = lists.facts(page.works);
  return (
    <Stack direction="row" gap="2" wrap align="center">
      <Badge>{lists.listName(page.source)}</Badge>
      {facts.length
        ? facts.map((fact) => <Badge key={fact}>{fact}</Badge>)
        : v("everything")}
    </Stack>
  );
}

export default function ViewPage({
  id,
  request,
  mainLocale,
  onOpen,
  onEdit,
  onAll,
}: {
  id: string;
  request: RequestFn;
  mainLocale: string;
  onOpen: Parameters<typeof ViewGrid>[0]["onOpen"];
  onEdit: (page: Page) => void;
  onAll: () => void;
}) {
  const v = useViewText();
  const { locale } = useLocale();
  const reading = useGridPage(request, childPath("/api/studio/views", id), {
    zone: timeZone(),
  });
  // The heading stays while the page is read again; the entries never outlive their read.
  const [known, setKnown] = useState<Page>();
  const answer = reading.answer as Page | undefined;
  useEffect(() => {
    if (answer) setKnown(answer);
  }, [answer]);
  useEffect(() => {
    if (reading.error) setKnown(undefined);
  }, [reading.error]);
  const page = answer ?? (known && { ...known, elements: [] });
  const offers = useRead<ViewSources>(
    request,
    page && namedByShop.includes(page.source)
      ? "/api/studio/views/sources"
      : null,
  ).data;
  if (reading.error)
    return (
      <EmptyState
        title={v("unavailable")}
        action={
          <Stack direction="row" gap="2">
            <Button type="button" onClick={reading.onRefresh}>
              {v("retry")}
            </Button>
            <Button type="button" onClick={onAll}>
              {v("manage")}
            </Button>
          </Stack>
        }
      >
        {reading.error}
      </EmptyState>
    );
  if (!page?.view) return <Spinner label={v("loading")} />;
  const title = viewTitle(page.view.titles, locale, mainLocale);
  return (
    <>
      <div className="page-intro">
        <h1>{title}</h1>
        <Facts
          page={page}
          mainLocale={mainLocale}
          offers={offers}
          request={request}
        />
        {(page.view.mayChange || page.view.mayRemove) && (
          <Button type="button" onClick={() => onEdit(page)}>
            {v("edit")}
          </Button>
        )}
      </div>
      <ViewGrid
        id={id}
        title={title}
        page={page}
        paging={reading}
        mainLocale={mainLocale}
        offer={offers?.sources.find((source) => source.name === page.source)}
        request={request}
        onOpen={onOpen}
      />
    </>
  );
}
