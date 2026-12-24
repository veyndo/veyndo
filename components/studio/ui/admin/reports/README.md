# Merchant reports

`ReportBoard` and its chart/table/filter components render the same native report
snapshot in Shop today and each personal work area. `TodayReports` stores only
layout/filter preferences through the existing actor-private workspace revision,
CAS and history. Area reports are part of their existing workspace draft/save.

`ReportFilters.tsx` is the one filter bar of both places, `ReportCard.tsx` one chart with its table.
`model.ts` describes presentation contracts. `report-i18n.ts` owns four-language
controls. `export.ts` exports authorized aggregate data and escapes spreadsheet
formulas. `ReportChart` provides keyboard point values and a table alternative.
Request identity, filters and current rights fence late/stale data. The server
owns periods, numeric money aggregation, attribution and consent eligibility.

`BusinessFigures.tsx` puts the figures of the active business models above the
reports. `GET /api/merchant/reports/business` counts them and leaves out what the
member may not see; each figure opens the list it was counted from. `OpenUnits.tsx`
reads every unit of the open metered periods page by page when there are more than
the figure names.

## Studio registration

[`studio-extension.ts`](studio-extension.ts) declares this area's Studio routes and slot contributions for [the registry](../../../../../frontend/src/admin/shell/registry/README.md).
