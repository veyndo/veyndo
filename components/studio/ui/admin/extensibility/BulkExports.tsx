/** Bulk exports: start an NDJSON or CSV export of one resource, follow its progress, cancel it and download the completed file. */
import {
  Badge,
  Button,
  Card,
  Field,
  Notice,
  Select,
} from "../../../../../frontend/src/kit/ui";
import { useContext, useState } from "react";
import { StudioContext } from "../../../../../frontend/src/admin/shell/StudioContext";
import { downloadFile } from "../../../../../frontend/src/shared/api/download";
import {
  useRead,
  useSetRead,
} from "../../../../../frontend/src/admin/shell/useRead";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import {
  useExtensibilityText,
  type ExtensibilityWord,
} from "./extensibility-i18n";

type Export = {
  id: string;
  resource: ExtensibilityWord;
  format: string;
  state: ExtensibilityWord;
  rowsWritten: number;
  error: string | null;
  createdAt: string;
  download: string | null;
};
const PATH = "/api/merchant/exports";
const RESOURCES = [
  "products",
  "variants",
  "categories",
  "customers",
  "orders",
] as const;
const FORMATS = ["ndjson", "csv"] as const;

export default function BulkExports() {
  const t = useExtensibilityText();
  const { locale } = useLocale();
  const studio = useContext(StudioContext);
  const request = studio?.request;
  const list = useRead(request, request ? PATH : null, { refetchMs: 5000 });
  const setRead = useSetRead(request!);
  const jobs: Export[] = list.data?.elements ?? [];
  const [resource, setResource] =
      useState<(typeof RESOURCES)[number]>("orders"),
    [format, setFormat] = useState<(typeof FORMATS)[number]>("ndjson"),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  if (!request) return null;
  const run = async (work: () => Promise<unknown>) => {
    setBusy(true);
    setError("");
    try {
      await work();
      setRead(PATH, await request(PATH));
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const tenant = studio?.environment || studio?.workspace || "";
  const download = (job: Export) =>
    downloadFile(job.download!, {
      Authorization: `Bearer ${studio?.token}`,
      "x-tenant": tenant,
    });
  return (
    <Card className="api-key-panel">
      <h2>{t("exports")}</h2>
      <p>{t("exportsIntro")}</p>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void run(() => request(PATH, { resource, format }, "POST"));
        }}
      >
        <fieldset disabled={busy}>
          <div className="api-key-fields">
            <Field label={t("resource")}>
              <Select
                value={resource}
                onChange={(e) => setResource(e.target.value as typeof resource)}
              >
                {RESOURCES.map((r) => (
                  <option key={r} value={r}>
                    {t(r)}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label={t("format")}>
              <Select
                value={format}
                onChange={(e) => setFormat(e.target.value as typeof format)}
              >
                {FORMATS.map((f) => (
                  <option key={f} value={f}>
                    {f.toUpperCase()}
                  </option>
                ))}
              </Select>
            </Field>
          </div>
          <Button tone="primary" type="submit">
            {t("start")}
          </Button>
        </fieldset>
      </form>
      {jobs.map((job) => (
        <article className="api-key-row" key={job.id}>
          <div>
            <strong>{t(job.resource)}</strong> <Badge>{t(job.state)}</Badge>
            <p>
              {job.format.toUpperCase()} · {job.rowsWritten} {t("rows")} ·{" "}
              {new Date(job.createdAt).toLocaleString(locale)}
            </p>
            {job.error && <small>{job.error}</small>}
          </div>
          <div>
            {job.download && (
              <Button onClick={() => void run(() => download(job))}>
                {t("download")}
              </Button>
            )}
            {["queued", "running"].includes(job.state) && (
              <Button
                disabled={busy}
                onClick={() =>
                  void run(() =>
                    request(
                      `${PATH}/${encodeURIComponent(job.id)}/cancel`,
                      {},
                      "POST",
                    ),
                  )
                }
              >
                {t("cancel")}
              </Button>
            )}
          </div>
        </article>
      ))}
      {error && <Notice tone="danger">{error}</Notice>}
    </Card>
  );
}
