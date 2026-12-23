/** Merchant import centre: staged catalogue imports with chunked upload and resume, validation progress, explicit publication, cancel and the rejected rows as a paged list and CSV download. */
import { useCallback, useEffect, useRef, useState } from "react";
import {
  Badge,
  Button,
  Card,
  Dialog,
  EmptyState,
  Field,
  Notice,
  Spinner,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useImportText, type ImportWord } from "./imports-i18n";
import {
  chunkOffsets,
  errorText,
  open,
  parseRows,
  progressOf,
  rejectedCsv,
  running,
  type ImportJob,
  type ImportList,
  type RejectedRow,
} from "./import-model";
import "../reports/reports.css";
import "./imports.css";

const tones = {
  uploading: "accent",
  validating: "accent",
  prepared: "warning",
  publishing: "accent",
  published: "positive",
  failed: "danger",
  cancelled: "neutral",
} as const;

async function readRows(file: File) {
  return parseRows(await file.text());
}

/** The selected job's row, on the surface tokens. */
const selectedRow = {
  background: "var(--vy-color-surface-2, var(--vy-color-surface))",
} as const;

export default function ImportsRoute() {
  const { request, liveRequest, workspace, access, auth } = useStudio();
  const m = useImportText(),
    { number, date } = useLocale();
  const write = access.includes("catalog.write");
  const [list, setList] = useState<ImportList>(),
    [error, setError] = useState(false),
    [attempt, setAttempt] = useState(0),
    [file, setFile] = useState<File>(),
    [resumeId, setResumeId] = useState<string>(),
    [progress, setProgress] = useState<{ done: number; total: number }>(),
    [failure, setFailure] = useState(""),
    [ask, setAsk] = useState<{
      job: ImportJob;
      action: "publish" | "cancel";
    }>(),
    [selected, setSelected] = useState<string>(),
    [rejected, setRejected] = useState<RejectedRow[]>([]),
    [cursor, setCursor] = useState<number | null>(null),
    [busy, setBusy] = useState(false);
  const fileInput = useRef<HTMLInputElement>(null);
  // Only who manages the team may read its names; everyone else still learns whether it was their own approval.
  const team = useRead<{ members: { id: string; name: string }[] }>(
    liveRequest,
    access.includes("team.manage") && list?.elements.some((j) => j.approvedBy)
      ? "/api/workspace/members"
      : null,
  );
  const approver = (id: string) => {
    if (id === auth.identity?.user.id) return m("approvedByYou");
    const name = team.data?.members.find((member) => member.id === id)?.name;
    return name ? m("approvedBy", { name }) : m("approvedByTeam");
  };
  const load = useCallback(
    () =>
      request("/api/merchant/catalog-imports")
        .then((v: ImportList) => {
          setList(v);
          setError(false);
        })
        .catch(() => setError(true)),
    [request],
  );
  useEffect(() => {
    void load();
  }, [load, workspace, attempt]);
  const active = list?.elements.some((j) => running.includes(j.state));
  useEffect(() => {
    if (!active) return;
    const timer = window.setInterval(() => void load(), 2000);
    return () => window.clearInterval(timer);
  }, [active, load]);
  const fail = (e: unknown) =>
    setFailure(m("actionFailed", { detail: (e as Error)?.message || "—" }));
  const upload = async () => {
    if (!file || !list) return;
    setFailure("");
    setBusy(true);
    try {
      const parsed = await readRows(file);
      if ("line" in parsed) {
        setFailure(m("parseFailed", { line: parsed.line }));
        return;
      }
      const rows = parsed.rows;
      if (rows.length > list.rowLimit) {
        setFailure(
          m("tooMany", {
            count: number(rows.length),
            limit: number(list.rowLimit),
          }),
        );
        return;
      }
      let job: ImportJob = resumeId
        ? list.elements.find((j) => j.id === resumeId)!
        : await request("/api/merchant/catalog-imports", {
            source: file.name.slice(0, 200),
          });
      const offsets = chunkOffsets(
        rows.length,
        job.rows.total,
        list.uploadChunk,
      );
      setProgress({ done: job.rows.total, total: rows.length });
      for (const offset of offsets) {
        job = await request(`/api/merchant/catalog-imports/${job.id}/rows`, {
          offset,
          rows: rows.slice(offset, offset + list.uploadChunk),
        });
        setProgress({ done: job.rows.total, total: rows.length });
      }
      await request(`/api/merchant/catalog-imports/${job.id}/validate`, {});
      setFile(undefined);
      setResumeId(undefined);
      if (fileInput.current) fileInput.current.value = "";
      setSelected(job.id);
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
      setProgress(undefined);
      void load();
    }
  };
  const act = async () => {
    if (!ask) return;
    setBusy(true);
    setFailure("");
    try {
      await request(
        `/api/merchant/catalog-imports/${ask.job.id}/${ask.action}`,
        ask.action === "publish" ? { approve: true } : {},
      );
      setAsk(undefined);
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
      void load();
    }
  };
  const page = async (id: string, after: number | null) => {
    const q = after === null ? "" : `?after=${after}`;
    return (await request(
      `/api/merchant/catalog-imports/${id}/errors${q}`,
    )) as {
      elements: RejectedRow[];
      nextCursor: number | null;
    };
  };
  // Rejected rows appear while validation runs: read them again when the job's state or count moves.
  const chosen = list?.elements.find((j) => j.id === selected);
  const rejectedVersion = chosen
    ? `${chosen.state}:${chosen.rows.invalid}`
    : "";
  useEffect(() => {
    if (!selected) return;
    let live = true;
    setRejected([]);
    setCursor(null);
    page(selected, null)
      .then((p) => {
        if (!live) return;
        setRejected(p.elements ?? []);
        setCursor(p.nextCursor ?? null);
      })
      .catch(() => live && setRejected([]));
    return () => {
      live = false;
    };
  }, [selected, rejectedVersion, request]);
  const download = async (job: ImportJob) => {
    setBusy(true);
    try {
      const all: RejectedRow[] = [];
      let after: number | null = null;
      do {
        const p = await page(job.id, after);
        all.push(...p.elements);
        after = p.nextCursor;
      } while (after !== null);
      const url = URL.createObjectURL(
        new Blob([rejectedCsv(all)], { type: "text/csv;charset=utf-8" }),
      );
      const a = document.createElement("a");
      a.href = url;
      a.download = `import-${job.id}-errors.csv`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  };
  const job = list?.elements.find((j) => j.id === selected);
  return (
    <Stack gap="4" className="studio-page" data-testid="import-centre">
      <div className="page-intro">
        <h1>{m("title")}</h1>
        <p>{m("hint")}</p>
      </div>
      {error && (
        <Notice
          tone="danger"
          action={
            <Button onClick={() => setAttempt((x) => x + 1)}>
              {m("retry")}
            </Button>
          }
        >
          {m("loadFailed")}
        </Notice>
      )}
      {failure && <Notice tone="danger">{failure}</Notice>}
      {!list && !error && <Spinner label={m("loading")} />}
      {list && (
        <>
          <Card title={resumeId ? m("resume") : m("newImport")}>
            <p className="muted">
              {m("limits", {
                limit: number(list.rowLimit),
                chunk: number(list.uploadChunk),
              })}
            </p>
            {!write ? (
              <p className="muted">{m("readOnly")}</p>
            ) : (
              <form
                className="workbench-row import-upload"
                onSubmit={(e) => {
                  e.preventDefault();
                  void upload();
                }}
              >
                <Field
                  label={m("file")}
                  hint={
                    resumeId
                      ? m("resumeHint", {
                          from: number(
                            list.elements.find((j) => j.id === resumeId)?.rows
                              .total ?? 0,
                          ),
                        })
                      : undefined
                  }
                >
                  <TextInput
                    ref={fileInput}
                    type="file"
                    accept=".json,.ndjson,.jsonl,application/json"
                    data-testid="import-file"
                    onChange={(e) => setFile(e.target.files?.[0])}
                  />
                </Field>
                <Button
                  tone="primary"
                  type="submit"
                  busy={busy}
                  disabled={!file || busy}
                >
                  {m("start")}
                </Button>
                {resumeId && (
                  <Button tone="ghost" onClick={() => setResumeId(undefined)}>
                    {m("back")}
                  </Button>
                )}
              </form>
            )}
            {progress && (
              <>
                <p>
                  {m("uploading", {
                    done: number(progress.done),
                    total: number(progress.total),
                  })}
                </p>
                <progress
                  style={{ width: "100%", minWidth: 120 }}
                  max={Math.max(1, progress.total)}
                  value={progress.done}
                />
              </>
            )}
          </Card>
          <Card title={m("jobs")}>
            {list.elements.length ? (
              <div className="report-table-wrap">
                <table
                  className="report-table import-table"
                  data-testid="import-table"
                >
                  <thead>
                    <tr>
                      <th>{m("source")}</th>
                      <th>{m("state")}</th>
                      <th>{m("progress")}</th>
                      <th>{m("created")}</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {list.elements.map((j) => (
                      <tr
                        key={j.id}
                        aria-selected={j.id === selected}
                        style={j.id === selected ? selectedRow : undefined}
                      >
                        <th scope="row">
                          <Button
                            tone="ghost"
                            size="sm"
                            onClick={() => setSelected(j.id)}
                          >
                            {j.source ?? j.id}
                          </Button>
                          {j.error && (
                            <small
                              className="muted"
                              style={{ display: "block" }}
                            >
                              {j.error}
                            </small>
                          )}
                        </th>
                        <td>
                          <Badge tone={tones[j.state]}>
                            {m(`state.${j.state}` as ImportWord)}
                          </Badge>
                          {j.approvedBy && (
                            <small
                              className="muted"
                              style={{ display: "block" }}
                            >
                              {approver(j.approvedBy)}
                            </small>
                          )}
                        </td>
                        <td>
                          <progress
                            style={{ width: "100%", minWidth: 120 }}
                            max={1}
                            value={progressOf(j)}
                          />
                          <small className="muted" style={{ display: "block" }}>
                            {m("rowsLine", {
                              total: number(j.rows.total),
                              valid: number(j.rows.valid),
                              invalid: number(j.rows.invalid),
                              published: number(j.rows.published),
                            })}
                          </small>
                        </td>
                        <td>{date(j.createdAt)}</td>
                        <td>
                          {write && (
                            <div className="workbench-row">
                              {j.state === "uploading" && (
                                <>
                                  <Button
                                    size="sm"
                                    onClick={() => setResumeId(j.id)}
                                  >
                                    {m("resume")}
                                  </Button>
                                  {j.rows.total > 0 && (
                                    <Button
                                      size="sm"
                                      onClick={() =>
                                        void request(
                                          `/api/merchant/catalog-imports/${j.id}/validate`,
                                          {},
                                        )
                                          .catch(fail)
                                          .finally(() => void load())
                                      }
                                    >
                                      {m("validate")}
                                    </Button>
                                  )}
                                </>
                              )}
                              {j.state === "prepared" && j.rows.valid > 0 && (
                                <Button
                                  size="sm"
                                  tone="primary"
                                  data-testid="import-publish"
                                  onClick={() =>
                                    setAsk({ job: j, action: "publish" })
                                  }
                                >
                                  {m("publish")}
                                </Button>
                              )}
                              {open.includes(j.state) && (
                                <Button
                                  size="sm"
                                  tone="ghost"
                                  onClick={() =>
                                    setAsk({ job: j, action: "cancel" })
                                  }
                                >
                                  {m("cancelImport")}
                                </Button>
                              )}
                            </div>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ) : (
              <EmptyState title={m("noJobs")}>{m("noJobsHint")}</EmptyState>
            )}
          </Card>
          {job && (
            <Card
              title={`${m("errors")}: ${job.source ?? job.id}`}
              actions={
                job.rows.invalid > 0 ? (
                  <Button
                    size="sm"
                    disabled={busy}
                    data-testid="import-download"
                    onClick={() => void download(job)}
                  >
                    {m("download")}
                  </Button>
                ) : undefined
              }
            >
              {rejected.length ? (
                <div className="report-table-wrap">
                  <table
                    className="report-table import-table"
                    data-testid="import-errors"
                  >
                    <thead>
                      <tr>
                        <th>{m("row")}</th>
                        <th>{m("productNumber")}</th>
                        <th>{m("messages")}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {rejected.map((r) => (
                        <tr key={r.row}>
                          <th scope="row">{r.row + 1}</th>
                          <td>{r.productNumber ?? "—"}</td>
                          <td>{errorText(r.errors)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              ) : (
                <p className="muted">{m("noErrors")}</p>
              )}
              {cursor !== null && (
                <Button
                  size="sm"
                  onClick={() =>
                    void page(job.id, cursor).then((p) => {
                      setRejected([...rejected, ...p.elements]);
                      setCursor(p.nextCursor);
                    })
                  }
                >
                  {m("moreErrors")}
                </Button>
              )}
            </Card>
          )}
        </>
      )}
      {ask && (
        <Dialog
          title={m(ask.action === "publish" ? "publish" : "cancelImport")}
          onClose={() => setAsk(undefined)}
          dismissible={!busy}
          footer={
            <>
              <Button
                tone="ghost"
                disabled={busy}
                onClick={() => setAsk(undefined)}
              >
                {m("back")}
              </Button>
              <Button
                tone={ask.action === "publish" ? "primary" : "danger"}
                busy={busy}
                data-testid="import-confirm"
                onClick={() => void act()}
              >
                {m("confirm")}
              </Button>
            </>
          }
        >
          <p>
            {ask.action === "publish"
              ? m("publishConfirm", { count: number(ask.job.rows.valid) })
              : m("cancelConfirm")}
          </p>
        </Dialog>
      )}
    </Stack>
  );
}
