/** The owner's way to an offer: choose a version, write its card, look at every field that leaves, decide each held place, pass the five reviews and offer exactly what was shown. */
import { useState } from "react";
import {
  Button,
  Card,
  Checkbox,
  Field,
  Notice,
  Select,
  Stack,
  TextInput,
} from "../../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../../frontend/src/admin/shell/useRead";
import { ContentLanguage } from "../../../../../../frontend/src/shared/i18n/ContentLanguage";
import ContentLanguagePicker from "../../../../../../frontend/src/shared/i18n/ContentLanguagePicker";
import LocalizedField from "../../../../../../frontend/src/shared/i18n/LocalizedField";
import type { LocalizedText } from "../../../../../../frontend/src/shared/i18n/content-language";
import AppReleaseReviews, { ReviewArea } from "../AppReleaseReviews";
import { useReleaseReviewsText } from "../release-reviews-i18n";
import LeavingFields from "./LeavingFields";
import {
  filled,
  LICENSES,
  words,
  type Card as CardOf,
  type Decision,
  type Preview,
  type Reviews,
  type Source,
} from "./sharing-model";
import { useSharingText } from "./sharing-i18n";

const key = (source: Source) =>
  [source.kind, source.id, source.version].join(" ");
/** What the owner wrote; a language without text is left out before it is sent. */
type Draft = Omit<CardOf, "title" | "description"> & {
  title: LocalizedText;
  description: LocalizedText;
};
const EMPTY: Draft = { title: {}, description: {}, publisher: "", license: "" };

/** The five reviews of a flow or a business model, run together over the stored version. */
function VersionReviews({
  reviews,
  busy,
  onRun,
}: {
  reviews: Reviews;
  busy: boolean;
  onRun: () => void;
}) {
  const { t } = useReleaseReviewsText();
  return (
    <Card title={t("title")} level={3}>
      <Stack gap="4">
        <Notice tone={reviews.releasable ? "positive" : "warning"}>
          {t(reviews.releasable ? "releasable" : "held")}
        </Notice>
        <Stack as="ul" gap="4">
          {reviews.reviews.map((area) => (
            <ReviewArea key={area.role} standpoint={area} disabled={busy} />
          ))}
        </Stack>
        <Stack direction="row">
          <Button type="button" tone="primary" disabled={busy} onClick={onRun}>
            {t(busy ? "running" : "run")}
          </Button>
        </Stack>
      </Stack>
    </Card>
  );
}

export default function OfferVersion({
  request,
  locales,
  mainLocale,
  onOffered,
}: {
  request: RequestFn;
  locales: string[];
  mainLocale: string;
  onOffered: () => void;
}) {
  const { t, kind, locale } = useSharingText();
  const read = useRead<{ sources: Source[] }>(
    request,
    "/api/shared-capabilities/sources",
  );
  const [source, setSource] = useState<Source>(),
    [card, setCard] = useState<Draft>(EMPTY),
    [decisions, setDecisions] = useState<Decision[]>([]),
    [preview, setPreview] = useState<Preview>(),
    [releasable, setReleasable] = useState(false),
    [seen, setSeen] = useState(false),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [done, setDone] = useState(false);
  const sources = read.data?.sources ?? [];
  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    setError("");
    try {
      await work();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const asked = (next: Decision[]) => ({
    kind: source!.kind,
    id: source!.id,
    version: source!.version,
    card: filled(card as CardOf),
    decisions: next,
  });
  const look = (next: Decision[]) =>
    run(async () => {
      setSeen(false);
      const answer: Preview = await request(
        "/api/shared-capabilities/preview",
        asked(next),
      );
      setDecisions(next);
      setPreview(answer);
      setReleasable(answer.reviews.releasable);
    });
  /** Another version or card needs another look; decisions hold for places, so they stay. */
  const write = (next: Partial<Draft>) => {
    setCard({ ...card, ...next });
    setPreview(undefined);
    setSeen(false);
    setDone(false);
  };
  const choose = (next?: Source) => {
    setSource(next);
    setDecisions([]);
    setPreview(undefined);
    setSeen(false);
    setDone(false);
    setCard({ ...EMPTY, publisher: card.publisher, title: next?.title ?? {} });
  };
  if (read.data && !sources.length) return <p>{t("noSources")}</p>;
  return (
    <Stack gap="4">
      <p>{t("offerHint")}</p>
      {(error || !!read.error) && (
        <Notice tone="danger">{error || (read.error as Error).message}</Notice>
      )}
      <Field label={t("source")}>
        <Select
          value={source ? key(source) : ""}
          disabled={busy}
          onChange={(event) =>
            choose(sources.find((s) => key(s) === event.target.value))
          }
        >
          <option value="">{t("choose")}</option>
          {sources.map((s) => (
            <option key={key(s)} value={key(s)}>
              {`${kind(s.kind)}: ${words(s.title ?? {}, locale) || s.name} (${s.name} ${s.version})`}
            </option>
          ))}
        </Select>
      </Field>
      {source && (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void look(decisions);
          }}
        >
          <Stack gap="4">
            <ContentLanguage locales={locales} mainLocale={mainLocale}>
              <ContentLanguagePicker />
              <LocalizedField
                label={t("cardTitle")}
                required
                maxLength={80}
                disabled={busy}
                value={card.title}
                onChange={(title) => write({ title })}
              />
              <LocalizedField
                label={t("cardDescription")}
                multiline
                maxLength={600}
                disabled={busy}
                value={card.description}
                onChange={(description) => write({ description })}
              />
            </ContentLanguage>
            <Field label={t("publisher")} hint={t("publisherHint")}>
              <TextInput
                required
                minLength={2}
                maxLength={60}
                disabled={busy}
                value={card.publisher}
                onChange={(event) => write({ publisher: event.target.value })}
              />
            </Field>
            <Field label={t("license")} hint={t("licenseHint")}>
              <TextInput
                required
                list="shared-licenses"
                maxLength={200}
                disabled={busy}
                value={card.license}
                onChange={(event) => write({ license: event.target.value })}
              />
            </Field>
            <datalist id="shared-licenses">
              {LICENSES.map((license) => (
                <option key={license} value={license} />
              ))}
            </datalist>
            <Stack direction="row">
              <Button type="submit" tone="primary" disabled={busy}>
                {t("look")}
              </Button>
            </Stack>
          </Stack>
        </form>
      )}
      {source && preview && (
        <>
          <LeavingFields
            offer={preview.offer}
            decisions={decisions}
            disabled={busy}
            onDecisions={(next) => void look(next)}
          />
          {source.kind === "app" ? (
            <AppReleaseReviews
              build={{ id: source.id, digest: preview.reviews.digest }}
              request={request}
              disabled={busy}
              onRead={(overview) => setReleasable(overview.releasable)}
            />
          ) : (
            <VersionReviews
              reviews={preview.reviews}
              busy={busy}
              onRun={() =>
                void run(async () => {
                  const { kind, id, version } = source;
                  const reviews: Reviews = await request(
                    "/api/shared-capabilities/reviews",
                    { kind, id, version },
                  );
                  setPreview({ ...preview, reviews });
                  setReleasable(reviews.releasable);
                })
              }
            />
          )}
          <Checkbox
            label={t("approve")}
            checked={seen}
            disabled={busy || preview.offer.open > 0}
            onChange={(event) => setSeen(event.target.checked)}
          />
          <Stack direction="row">
            <Button
              type="button"
              tone="primary"
              disabled={
                busy || done || !seen || !releasable || preview.offer.open > 0
              }
              onClick={() =>
                void run(async () => {
                  await request("/api/shared-capabilities", {
                    ...asked(decisions),
                    offerDigest: preview.offer.offerDigest,
                    approve: true,
                  });
                  setDone(true);
                  onOffered();
                })
              }
            >
              {t("offer")}
            </Button>
          </Stack>
          {done && <Notice tone="positive">{t("offered")}</Notice>}
        </>
      )}
    </Stack>
  );
}
