/** One offer of another shop with its complete released definition, and the step that brings a private copy of exactly this version into a sandbox. */
import { useMemo, useState } from "react";
import {
  Badge,
  Button,
  Card,
  Field,
  Notice,
  Select,
  Spinner,
  Stack,
} from "../../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../../frontend/src/admin/shell/useRead";
import InputValues from "./InputValues";
import { words, type Offer, type Share, type Taken } from "./sharing-model";
import { useSharingText } from "./sharing-i18n";

export default function TakeOver({
  id,
  request,
  environments,
  sandboxRequest,
  mayTake,
  onClose,
  onTaken,
  onBuild,
}: {
  id: string;
  request: RequestFn;
  environments: { id: string; name: string }[];
  sandboxRequest: (environment: string) => RequestFn;
  mayTake: boolean;
  onClose: () => void;
  onTaken: () => void;
  /** Opens a version in App Studio. */
  onBuild: (build: string) => void;
}) {
  const { t, kind, locale } = useSharingText();
  const read = useRead<{ offer: Offer; shares: Share[]; document: unknown }>(
    request,
    `/api/shared-capabilities/${encodeURIComponent(id)}`,
  );
  const [environment, setEnvironment] = useState(environments[0]?.id ?? ""),
    [values, setValues] = useState<Record<string, string>>({}),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [arrived, setArrived] = useState<Taken>();
  const inside = useMemo(
    () => sandboxRequest(environment),
    [sandboxRequest, environment],
  );
  const offer = read.data?.offer;
  const language = (code: string) =>
    new Intl.DisplayNames([locale], { type: "language" }).of(code) ?? code;
  const back = (
    <Button type="button" onClick={onClose}>
      {t("back")}
    </Button>
  );
  if (read.error)
    return (
      <Notice tone="danger" action={back}>
        {(read.error as Error).message}
      </Notice>
    );
  if (!offer) return <Spinner label={t("loading")} />;
  const facts = [
    [t("version"), offer.version],
    [t("license"), offer.license],
    [t("languages"), (offer.languages ?? []).map(language).join(", ")],
    [t("digest"), offer.digest.slice(0, 12)],
  ].filter(([, value]) => value);
  const take = async () => {
    setBusy(true);
    setError("");
    try {
      const answer: { taken: Taken } = await request(
        `/api/shared-capabilities/${encodeURIComponent(id)}/take`,
        { environment, digest: offer.digest, inputs: values },
      );
      setArrived(answer.taken);
      onTaken();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Card title={words(offer.title, locale)} level={2} actions={back}>
      <Stack gap="4">
        <Stack direction="row" align="center" gap="2" wrap>
          <Badge>{kind(offer.kind)}</Badge>
          <span>{t("by", { name: offer.publisher })}</span>
        </Stack>
        {words(offer.description, locale) && (
          <p>{words(offer.description, locale)}</p>
        )}
        <dl className="app-facts">
          {facts.map(([label, value]) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
        <details>
          <summary>{t("definition")}</summary>
          <pre className="api-response">
            {JSON.stringify(read.data?.document, null, 2)}
          </pre>
        </details>
        {arrived ? (
          <Notice
            tone="positive"
            action={
              arrived.kind === "app" && (
                <Button type="button" onClick={() => onBuild(arrived.targetId)}>
                  {t("openBuild")}
                </Button>
              )
            }
          >
            <p>{t(`arrived_${arrived.kind}`)}</p>
            {arrived.openInputs.length > 0 && (
              <p>{t("openInputs", { names: arrived.openInputs.join(", ") })}</p>
            )}
          </Notice>
        ) : !mayTake ? (
          <Notice tone="warning">{t("takeDenied")}</Notice>
        ) : !environments.length ? (
          <Notice tone="warning">{t("noSandbox")}</Notice>
        ) : (
          <form
            onSubmit={(event) => {
              event.preventDefault();
              void take();
            }}
          >
            <Stack gap="4">
              <p>{t("takeHint")}</p>
              <Field label={t("sandbox")}>
                <Select
                  value={environment}
                  disabled={busy}
                  onChange={(event) => {
                    setEnvironment(event.target.value);
                    setValues({});
                  }}
                >
                  {environments.map((e) => (
                    <option key={e.id} value={e.id}>
                      {e.name}
                    </option>
                  ))}
                </Select>
              </Field>
              {Object.keys(offer.inputs).length > 0 && (
                <InputValues
                  inputs={offer.inputs}
                  shares={read.data?.shares}
                  values={values}
                  request={inside}
                  onChange={setValues}
                />
              )}
              {error && <Notice tone="danger">{error}</Notice>}
              <Stack direction="row">
                <Button type="submit" tone="primary" disabled={busy}>
                  {t("take")}
                </Button>
              </Stack>
            </Stack>
          </form>
        )}
      </Stack>
    </Card>
  );
}
