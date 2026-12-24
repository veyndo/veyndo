/** Shared configurable reporting canvas; late data is fenced by request identity, filters and current rights. */
import { useDebouncedValue } from "../../../../../frontend/src/kit/query";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { Button, Field, Select } from "../../../../../frontend/src/kit/ui";
import { useEffect, useRef, useState } from "react";
import type { ApiRequestFn as RequestFn } from "../../../../../frontend/src/shared/api/types";
import Icon from "../../../../../frontend/src/shared/ui/Icon";
import { useReportText } from "./report-i18n";
import {
  kinds,
  moveWidget,
  trafficAllowed,
  type ReportLayout,
  type ReportData,
} from "./model";
import ReportFilters from "./ReportFilters";
import BusinessFigures from "./BusinessFigures";
import ReportCard from "./ReportCard";
import { downloadReport } from "./export";
import "./reports.css";
export default function ReportBoard({
  layout,
  onChange,
  request,
  rights,
  save,
  saving,
  saved,
}: {
  layout: ReportLayout;
  onChange: (v: ReportLayout) => void;
  request: RequestFn;
  rights: string[];
  save?: () => void;
  saving?: boolean;
  saved?: boolean;
}) {
  const t = useReportText(),
    [editing, setEditing] = useState(false),
    [adding, setAdding] = useState(false),
    [attempt, setAttempt] = useState(0),
    [drop, setDrop] = useState<string | null>(null);
  const drag = useRef<string | null>(null);
  const authority = JSON.stringify([...rights].sort());
  const allowed =
    rights.includes("overview.read") || rights.includes("orders.read");
  // Reads wait until the filters stop changing; the last answer for the same
  // rights stays as metadata while the next one loads.
  const query = useDebouncedValue(layout.query, 200);
  const report = useRead<ReportData>(request, "/api/merchant/reports", {
    body: query,
    version: [authority, attempt],
    enabled: allowed,
  });
  // Only an answer shaped like a report is shown.
  const answer =
    report.data?.filters && Array.isArray(report.data.totals)
      ? report.data
      : undefined;
  const error = report.status === "error";
  const [last, setLast] = useState<{ authority: string; data: ReportData }>();
  useEffect(() => {
    if (answer) setLast({ authority, data: answer });
  }, [answer]);
  const metadata = last?.authority === authority ? last.data : undefined;
  const data =
    report.fetching || JSON.stringify(query) !== JSON.stringify(layout.query)
      ? undefined
      : answer;
  if (!allowed) return null;
  const widgets = layout.widgets.filter(
    (w) =>
      trafficAllowed(w.kind, rights) &&
      (w.kind !== "products" || rights.includes("catalog.read")),
  );
  const changeWidgets = (items: ReportLayout["widgets"]) =>
    onChange({ ...layout, widgets: items });
  return (
    <section className="report-board" aria-label={t("title")}>
      <BusinessFigures request={request} version={authority} />
      <div className="report-actions">
        <div>
          <Button
            tone="primary"
            type="button"
            onClick={() => setAdding(!adding)}
            aria-expanded={adding}
          >
            <Icon name="plus" size={17} />
            {t("add")}
          </Button>
          <Button
            type="button"
            onClick={() => setEditing(!editing)}
            aria-pressed={editing}
          >
            <Icon name="settings" size={16} />
            {t(editing ? "done" : "customize")}
          </Button>
        </div>
        <div>
          <Button
            type="button"
            disabled={!data}
            onClick={() => data && downloadReport(data)}
          >
            {t("export")}
          </Button>
          {save && (
            <Button
              tone="primary"
              type="button"
              disabled={saving}
              onClick={save}
            >
              <Icon name="check" size={17} />
              {t("save")}
            </Button>
          )}
        </div>
      </div>
      {saved && (
        <p role="status" className="report-note">
          {t("saved")}
        </p>
      )}
      {adding && (
        <fieldset className="report-library">
          <legend>{t("add")}</legend>
          {kinds.map((kind) => {
            const checked = layout.widgets.some((w) => w.kind === kind);
            const disabled =
              !trafficAllowed(kind, rights) ||
              (kind === "products" && !rights.includes("catalog.read"));
            return (
              <label key={kind}>
                <input
                  type="checkbox"
                  checked={checked}
                  disabled={
                    disabled || (!checked && layout.widgets.length >= 12)
                  }
                  onChange={() =>
                    changeWidgets(
                      checked
                        ? layout.widgets.filter((w) => w.kind !== kind)
                        : [
                            ...layout.widgets,
                            {
                              id: `report_${crypto.randomUUID().slice(0, 8)}`,
                              kind,
                              view:
                                kind === "products" || kind === "funnel"
                                  ? "table"
                                  : kind === "channels"
                                    ? "bar"
                                    : "line",
                              width: "half",
                            },
                          ],
                    )
                  }
                />
                <Icon
                  name={
                    kind === "channels"
                      ? "layers"
                      : kind === "products"
                        ? "box"
                        : kind === "traffic"
                          ? "people"
                          : kind === "conversion"
                            ? "percent"
                            : "chart"
                  }
                />
                <span>{t(kind)}</span>
                {disabled && <small>{t("permission")}</small>}
              </label>
            );
          })}
        </fieldset>
      )}
      <ReportFilters
        value={layout.query}
        onChange={(query) => {
          if (query.period === "custom" && layout.query.period !== "custom") {
            query = {
              ...query,
              from: data?.filters.from ?? new Date().toISOString().slice(0, 10),
              to: data
                ? new Date(
                    new Date(data.filters.toExclusive).getTime() - 86400000,
                  )
                    .toISOString()
                    .slice(0, 10)
                : new Date().toISOString().slice(0, 10),
            };
          }
          onChange({ ...layout, query });
        }}
        data={metadata}
      />
      {data && (
        <p className="report-range">
          {data.filters.from} —{" "}
          {new Date(new Date(data.filters.toExclusive).getTime() - 86400000)
            .toISOString()
            .slice(0, 10)}{" "}
          · {data.filters.currency} · {data.filters.timezone}
          {data.sandbox && <span>{t("sandbox")}</span>}
        </p>
      )}
      {error ? (
        <div role="alert" className="report-error">
          <p>{t("error")}</p>
          <Button type="button" onClick={() => setAttempt((v) => v + 1)}>
            {t("reload")}
          </Button>
        </div>
      ) : !data ? (
        <div className="report-skeleton" role="status">
          {t("loading")}
        </div>
      ) : (
        <>
          {!widgets.length && <p className="report-note">{t("noReports")}</p>}
          <div className="report-grid">
            {widgets.map((w) => {
              const index = layout.widgets.findIndex((v) => v.id === w.id);
              return (
                <article
                  key={w.id}
                  className={`report-panel report-width-${w.width} ${drop === w.id ? "report-drop" : ""}`}
                  draggable={editing}
                  onDragStart={(e) => {
                    drag.current = w.id;
                    e.dataTransfer.setData("text/plain", w.id);
                  }}
                  onDragEnd={() => {
                    drag.current = null;
                    setDrop(null);
                  }}
                  onDragOver={(e) => {
                    if (editing && drag.current && drag.current !== w.id) {
                      e.preventDefault();
                      setDrop(w.id);
                    }
                  }}
                  onDrop={(e) => {
                    e.preventDefault();
                    const from = layout.widgets.findIndex(
                      (v) => v.id === drag.current,
                    );
                    changeWidgets(moveWidget(layout.widgets, from, index));
                    drag.current = null;
                    setDrop(null);
                  }}
                >
                  {drop === w.id && (
                    <p className="report-drop-label">{t("drop")}</p>
                  )}
                  <header>
                    <h2>{t(w.kind)}</h2>
                    {editing && (
                      <div className="report-order">
                        <button
                          type="button"
                          className="studio-icon-button"
                          disabled={!index}
                          aria-label={`${t("up")}: ${t(w.kind)}`}
                          onClick={() =>
                            changeWidgets(
                              moveWidget(layout.widgets, index, index - 1),
                            )
                          }
                        >
                          <Icon name="chevron-left" />
                        </button>
                        <button
                          type="button"
                          className="studio-icon-button"
                          disabled={index === layout.widgets.length - 1}
                          aria-label={`${t("down")}: ${t(w.kind)}`}
                          onClick={() =>
                            changeWidgets(
                              moveWidget(layout.widgets, index, index + 1),
                            )
                          }
                        >
                          <Icon name="chevron-left" />
                        </button>
                        <button
                          type="button"
                          className="studio-icon-button"
                          aria-label={`${t("remove")}: ${t(w.kind)}`}
                          onClick={() =>
                            changeWidgets(
                              layout.widgets.filter((v) => v.id !== w.id),
                            )
                          }
                        >
                          <Icon name="close" />
                        </button>
                      </div>
                    )}
                  </header>
                  {editing && (
                    <div className="report-widget-options">
                      <Field label={t("view")}>
                        <Select
                          value={w.view}
                          onChange={(e) =>
                            changeWidgets(
                              layout.widgets.map((v) =>
                                v.id === w.id
                                  ? {
                                      ...v,
                                      view: e.target.value as typeof w.view,
                                    }
                                  : v,
                              ),
                            )
                          }
                        >
                          {(w.kind === "funnel"
                            ? (["bar", "table"] as const)
                            : w.kind === "products" || w.kind === "channels"
                              ? (["bar", "table"] as const)
                              : (["line", "bar", "table"] as const)
                          ).map((v) => (
                            <option key={v} value={v}>
                              {t(v)}
                            </option>
                          ))}
                        </Select>
                      </Field>
                      <Field label={t("size")}>
                        <Select
                          value={w.width}
                          onChange={(e) =>
                            changeWidgets(
                              layout.widgets.map((v) =>
                                v.id === w.id
                                  ? {
                                      ...v,
                                      width: e.target.value as typeof w.width,
                                    }
                                  : v,
                              ),
                            )
                          }
                        >
                          <option value="half">{t("half")}</option>
                          <option value="full">{t("full")}</option>
                        </Select>
                      </Field>
                    </div>
                  )}
                  <ReportCard
                    widget={w}
                    data={data}
                    compare={layout.query.compare}
                  />
                </article>
              );
            })}
          </div>
          {!!data.totals.find((v) => v.period === "current")?.simulated && (
            <p className="report-note">
              {t("simulation")}:{" "}
              {data.totals.find((v) => v.period === "current")?.simulated}
            </p>
          )}
        </>
      )}
    </section>
  );
}
