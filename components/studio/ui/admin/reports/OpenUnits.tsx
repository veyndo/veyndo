/** Every unit the open metered periods counted, read page by page; the figure itself names only the largest ones. */
import { useState } from "react";
import {
  Button,
  Dialog,
  Notice,
  Spinner,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import { withQuery } from "../../../../../frontend/src/kit/api";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { ApiRequestFn } from "../../../../../frontend/src/shared/api/types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useReportText } from "./report-i18n";

type Units = {
  elements: { meterUnit: string; units: number }[];
  nextCursor: string | null;
};

/** One page of units, and the way to the page after it. */
function UnitsPage({
  request,
  after,
}: {
  request: ApiRequestFn;
  after?: string;
}) {
  const t = useReportText();
  const { number } = useLocale();
  const [further, setFurther] = useState(false);
  const page = useRead<Units>(
    request,
    withQuery("/api/merchant/commerce/usage/units", { after }),
  );
  if (page.status === "error")
    return (
      <Notice
        tone="danger"
        title={t("figuresError")}
        action={
          <Button type="button" onClick={() => void page.refetch()}>
            {t("reload")}
          </Button>
        }
      >
        {page.error instanceof Error ? page.error.message : String(page.error)}
      </Notice>
    );
  if (!page.data) return <Spinner label={t("loading")} />;
  const { elements, nextCursor } = page.data;
  return (
    <>
      <ul>
        {elements.map(({ meterUnit, units }) => (
          <li key={meterUnit}>
            {number(units)} {meterUnit}
          </li>
        ))}
      </ul>
      {nextCursor &&
        (further ? (
          <UnitsPage request={request} after={nextCursor} />
        ) : (
          <Button type="button" onClick={() => setFurther(true)}>
            {t("moreUnits")}
          </Button>
        ))}
    </>
  );
}

export default function OpenUnits({
  request,
  onClose,
}: {
  request: ApiRequestFn;
  onClose: () => void;
}) {
  const t = useReportText();
  return (
    <Dialog title={t("allUnits")} onClose={onClose}>
      <Stack gap="2">
        <UnitsPage request={request} />
      </Stack>
    </Dialog>
  );
}
