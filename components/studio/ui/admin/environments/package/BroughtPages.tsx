/** The pages made with Glass that a business brought into this shop: the sources somebody wrote, the build on this installation, its measurement and the step that puts the page online. */
import { useState } from "react";
import {
  Badge,
  Button,
  Card,
  Checkbox,
  Field,
  Notice,
  Stack,
  TextInput,
} from "../../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../../frontend/src/admin/shell/studio-types";
import {
  useInvalidateRead,
  useRead,
} from "../../../../../../frontend/src/admin/shell/useRead";
import { useGlassText } from "../../../../../../frontend/src/shared/i18n/glass-i18n";
import { useUnitNames } from "../useUnitNames";
import type { BroughtPage, Pages } from "./package-model";
import { usePackageText } from "./package-i18n";

const PATH = "/api/business-packages/pages";
const GLASS = "/api/merchant/commerce/glass";
const POLL_MS = 5000;
/** The setting the server shares with the page verifier; an identifier, not interface text. */
const VERIFIER_SETTING = "GLASS_QA_SIGNING_KEY";
const measures = ({ run }: BroughtPage) =>
  run?.state === "queued" || run?.state === "running";

/** What somebody wrote for the page: whole files, or the protected areas of a generated one. */
function Sources({ page }: { page: BroughtPage }) {
  const { p, place } = usePackageText();
  const { files = {}, regions = {} } = page.definition;
  const written = [
    ...Object.entries(files).map(([name, text]) => [`files › ${name}`, text]),
    ...Object.entries(regions).map(([name, { content }]) => [
      `regions › ${name} › content`,
      content,
    ]),
  ] as [string, string][];
  if (!written.length) return <p>{p("pageGenerated")}</p>;
  return (
    <details>
      <summary>{p("pageSources", { count: written.length })}</summary>
      <Stack gap="2">
        {written.map(([name, text]) => (
          <div key={name}>
            <small>{place(name)}</small>
            <pre className="api-response" tabIndex={0}>
              {text}
            </pre>
          </div>
        ))}
      </Stack>
    </details>
  );
}

function Page({
  page,
  verifier,
  names,
  busy,
  manage,
  onBuild,
  onPromote,
}: {
  page: BroughtPage;
  verifier: Pages["verifier"];
  names: ReturnType<typeof useUnitNames>;
  busy: boolean;
  manage: boolean;
  onBuild: (brandName: string, replace: boolean) => void;
  onPromote: (replace: boolean) => void;
}) {
  const { p, locale } = usePackageText();
  const g = useGlassText();
  const { definition, run } = page;
  const [brand, setBrand] = useState(definition.brandName);
  const [replace, setReplace] = useState(false);
  // The word was given for the build that is online now, not for a later one.
  if (page.live && replace) setReplace(false);
  const surface = names.name(`surface:${definition.surface}`, null);
  const [id = "", version = ""] = definition.model.split("@");
  /** How the last build stands, and what keeps it from going online. */
  const said = () => {
    if (!run || page.live) return null;
    if (run.state === "failed")
      return (
        <Notice tone="danger">{run.error || g("qualityFailedText")}</Notice>
      );
    if (measures(page)) {
      const since = verifier.unansweredSince;
      return (
        <Notice tone={since ? "warning" : "neutral"}>
          {since
            ? g("verifierSilentText").replace(
                "{since}",
                new Date(since).toLocaleString(locale),
              )
            : g(
                run.state === "running"
                  ? "qualityRunningText"
                  : "qualityWaitingText",
              )}
        </Notice>
      );
    }
    return page.promotion?.allowed ? (
      <Notice tone="positive">{g("qualityPassedText")}</Notice>
    ) : (
      <Notice tone="danger">{g("qualityFailedText")}</Notice>
    );
  };
  return (
    <Stack as="article" gap="3" data-page={definition.surface}>
      <Stack direction="row" align="center" gap="2" wrap>
        <strong>{surface}</strong>
        <Badge>{names.model({ id, version })}</Badge>
        {page.live && <Badge tone="positive">{p("pageLive")}</Badge>}
      </Stack>
      <p>
        {p("known", {
          publisher: page.publisher,
          name: page.name,
          version: page.version,
        })}
      </p>
      <Sources page={page} />
      {!verifier.configured && (
        <Notice tone="warning">
          {g("verifierMissingText").replace("{setting}", VERIFIER_SETTING)}
        </Notice>
      )}
      {said()}
      {manage && !page.live && !measures(page) && (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            onBuild(brand.trim(), replace);
          }}
        >
          <Stack gap="3">
            <Field label={p("pageBrand")}>
              <TextInput
                required
                maxLength={120}
                disabled={busy}
                value={brand}
                onChange={(event) => setBrand(event.target.value)}
              />
            </Field>
            {page.activeDigest && (
              <Checkbox
                label={g("replaceLockedLabel")}
                checked={replace}
                disabled={busy}
                onChange={(event) => setReplace(event.target.checked)}
              />
            )}
            <Stack direction="row" gap="2" wrap>
              <Button
                type="submit"
                tone={page.promotion?.allowed ? "secondary" : "primary"}
                disabled={busy || !verifier.configured}
                aria-label={`${g("buildExperienceButton")}: ${surface}`}
              >
                {g("buildExperienceButton")}
              </Button>
              {page.promotion?.allowed && (
                <Button
                  type="button"
                  tone="primary"
                  disabled={busy}
                  aria-label={`${g("promoteButton")}: ${surface}`}
                  onClick={() => onPromote(replace)}
                >
                  {g("promoteButton")}
                </Button>
              )}
            </Stack>
          </Stack>
        </form>
      )}
    </Stack>
  );
}

export default function BroughtPages({
  request,
  manage,
  mainLocale,
}: {
  request: RequestFn;
  manage: boolean;
  mainLocale: string;
}) {
  const { p } = usePackageText();
  const names = useUnitNames(mainLocale);
  const [measuring, setMeasuring] = useState(false),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const read = useRead<Pages>(request, PATH, {
    refetchMs: measuring ? POLL_MS : undefined,
  });
  const again = useInvalidateRead(request);
  const pages = read.data?.pages ?? [];
  const waits = pages.some(measures);
  if (waits !== measuring) setMeasuring(waits);
  const run = async (path: Parameters<RequestFn>[0], body: unknown) => {
    setBusy(true);
    setError("");
    try {
      await request(path, body);
    } catch (e) {
      setError((e as Error).message);
    } finally {
      again(PATH);
      setBusy(false);
    }
  };
  if (read.error)
    return <Notice tone="danger">{(read.error as Error).message}</Notice>;
  if (!read.data || !pages.length) return null;
  return (
    <Card title={p("pages")} level={3}>
      <Stack gap="5">
        <p>{p("pagesHint")}</p>
        {error && <Notice tone="danger">{error}</Notice>}
        {pages.map((page) => (
          <Page
            key={`${page.publisher}/${page.name}/${page.definition.surface}/${page.digest}`}
            page={page}
            verifier={read.data!.verifier}
            names={names}
            busy={busy}
            manage={manage}
            onBuild={(brandName, replace) =>
              void run(PATH, {
                publisher: page.publisher,
                name: page.name,
                surface: page.definition.surface,
                digest: page.digest,
                approve: true,
                brandName,
                replace,
              })
            }
            onPromote={(replace) =>
              void run(`${GLASS}/promote`, {
                role: "operator",
                surface: page.definition.surface,
                expectedActiveDigest: page.activeDigest,
                candidateDigest: page.run?.candidateDigest,
                allowLockedOverride: replace,
              })
            }
          />
        ))}
      </Stack>
    </Card>
  );
}
