/** Bounded upload and explicit digest-bound publication of attachments and paid files. */
import {
  Button,
  Card,
  Field,
  Notice,
  Select,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useCallback, useEffect, useState } from "react";
import LocalizedField from "../../../../../frontend/src/shared/i18n/LocalizedField";
import type { LocalizedText } from "../../../../../frontend/src/shared/i18n/content-language";
import { useMeasures } from "../../../../../frontend/src/shared/i18n/measures";
import { useOperationsText } from "../../../../../frontend/src/shared/i18n/operations-i18n";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
export default function ProductAssets({
  id,
  request,
}: {
  id: string;
  request: RequestFn;
}) {
  const { o } = useOperationsText();
  const { fileSize } = useMeasures();
  const [title, setTitle] = useState<LocalizedText>({});
  const [rows, setRows] = useState<any[]>([]),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const load = useCallback(
    async () =>
      setRows((await request(`/api/merchant/products/${id}/assets`)).elements),
    [id, request],
  );
  useEffect(() => {
    void load().catch((e) => setError(e.message));
  }, [load]);
  const run = async (fn: () => Promise<unknown>) => {
    setBusy(true);
    setError("");
    try {
      await fn();
      await load();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Card>
      <h2>{o("assets")}</h2>
      <p>{o("digitalHint")}</p>
      <form
        className="catalog-form-grid product-assets-form"
        onSubmit={(e) => {
          e.preventDefault();
          const data = new FormData(e.currentTarget);
          data.set("title", JSON.stringify(title));
          void run(() => request(`/api/merchant/products/${id}/assets`, data));
        }}
      >
        <div className="catalog-span">
          <LocalizedField
            label={o("name")}
            value={title}
            onChange={setTitle}
            required
            maxLength={200}
          />
        </div>
        <Field label={o("assetFile")}>
          <TextInput
            name="file"
            type="file"
            required
            accept=".pdf,.txt,.png,.jpg,.jpeg,.webp,.zip,.mp4"
          />
        </Field>
        <Field label={o("assetKind")}>
          <Select name="kind">
            <option value="attachment">{o("attachment")}</option>
            <option value="download">{o("download")}</option>
          </Select>
        </Field>
        <Button tone="primary" type="submit" disabled={busy}>
          {o("upload")}
        </Button>
      </form>
      <div className="shared-columns">
        {rows.map((r) => (
          <div className="operation-row" key={r.id}>
            <strong>{r.filename}</strong>
            <span>
              {o(r.kind)} · {fileSize(r.bytes)}
            </span>
            <Button
              type="submit"
              disabled={busy}
              onClick={() =>
                run(() =>
                  request(
                    `/api/merchant/assets/${r.id}`,
                    { digest: r.digest, public: !r.public },
                    "PUT",
                  ),
                )
              }
            >
              {o(r.public ? "unpublish" : "publish")}
            </Button>
          </div>
        ))}
      </div>
      {error && <Notice tone="danger">{error}</Notice>}
    </Card>
  );
}
