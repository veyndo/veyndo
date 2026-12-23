/** The owner packs the business: names it, looks at every part and every place that needs a decision, and downloads exactly the files that were shown. */
import { useState } from "react";
import {
  Button,
  Checkbox,
  Field,
  Notice,
  Select,
  Stack,
  TextInput,
} from "../../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../../frontend/src/admin/shell/studio-types";
import { ContentLanguage } from "../../../../../../frontend/src/shared/i18n/ContentLanguage";
import ContentLanguagePicker from "../../../../../../frontend/src/shared/i18n/ContentLanguagePicker";
import LocalizedField from "../../../../../../frontend/src/shared/i18n/LocalizedField";
import type { LocalizedText } from "../../../../../../frontend/src/shared/i18n/content-language";
import {
  LICENSES,
  type Decision,
} from "../../../../../apps/ui/admin/developer/sharing/sharing-model";
import PackedUnits from "./PackedUnits";
import type {
  Exported,
  Packages,
  Packing,
  Preview,
  Texts,
  Together,
} from "./package-model";
import { usePackageText } from "./package-i18n";
import { zip } from "./zip";

type Draft = {
  publisher: string;
  name: string;
  version: string;
  title: LocalizedText;
  description: LocalizedText;
  license: string;
};
const EMPTY: Draft = {
  publisher: "",
  name: "",
  version: "1.0.0",
  title: {},
  description: {},
  license: "",
};
/** What was decided about the parts of the business. */
type Choices = Pick<Packing, "with" | "without" | "together" | "decisions">;
const UNDECIDED: Choices = {
  with: [],
  without: [],
  together: [],
  decisions: {},
};
/** The texts somebody wrote; a language without one is left out. */
const written = (texts: LocalizedText): Texts =>
  Object.fromEntries(
    Object.entries(texts).flatMap(([locale, text]) =>
      text?.trim() ? [[locale, text]] : [],
    ),
  );

function save(archive: Blob, name: string) {
  const url = URL.createObjectURL(archive);
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 10000);
}

export default function PackBusiness({
  request,
  packages,
}: {
  request: RequestFn;
  packages: Packages;
}) {
  const { p } = usePackageText();
  const [draft, setDraft] = useState<Draft>(EMPTY),
    [known, setKnown] = useState(""),
    [main, setMain] = useState(packages.mainLocale),
    [language, setLanguage] = useState(packages.mainLocale),
    [choices, setChoices] = useState<Choices>(UNDECIDED),
    [preview, setPreview] = useState<Preview>(),
    [seen, setSeen] = useState(false),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [done, setDone] = useState<{ file: string; exported: Exported }>();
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
  const asked = (next: Choices): Packing => ({
    publisher: draft.publisher,
    name: draft.name,
    version: draft.version,
    ...next,
    card: {
      title: written(draft.title),
      description: written(draft.description),
      license: draft.license,
    },
  });
  /** Every decision is looked at again, so what is shown is always what would leave. */
  const look = (next: Choices) =>
    run(async () => {
      setSeen(false);
      setDone(undefined);
      setChoices(next);
      setPreview(await request("/api/business-packages/preview", asked(next)));
    });
  const write = (next: Partial<Draft>) => {
    setDraft({ ...draft, ...next });
    setPreview(undefined);
    setSeen(false);
    setDone(undefined);
  };
  /** The title is asked for in the main language first, because every shop falls back to it. */
  const speak = (locale: string) => {
    setMain(locale);
    setLanguage(locale);
  };
  /** A business that came from elsewhere keeps its name, and says about itself what its package said. */
  const choose = (key: string) =>
    run(async () => {
      setKnown(key);
      setChoices(UNDECIDED);
      setPreview(undefined);
      setSeen(false);
      setDone(undefined);
      const found = packages.businesses.find(
        ({ publisher, name }) => `${publisher}/${name}` === key,
      );
      if (!found) {
        speak(packages.mainLocale);
        return setDraft(EMPTY);
      }
      const { publisher, name } = found;
      const answer: Preview = await request("/api/business-packages/preview", {
        publisher,
        name,
      });
      speak(answer.mainLocale);
      setDraft({
        publisher,
        name,
        version: answer.version,
        title: answer.card.title,
        description: answer.card.description ?? {},
        license: answer.card.license,
      });
      setPreview(answer);
    });
  const together = (reason: Together, on: boolean) =>
    void look({
      ...choices,
      together: on
        ? [...choices.together, reason]
        : choices.together.filter((other) => other !== reason),
    });
  const download = () =>
    run(async () => {
      if (!preview) return;
      const exported: Exported = await request(
        "/api/business-packages/export",
        { business: asked(choices), digest: preview.digest, approve: true },
      );
      const file = `${exported.publisher}-${exported.name}-${exported.version}.zip`;
      save(zip(exported.files), file);
      setDone({ file, exported });
    });
  return (
    <Stack gap="4">
      {packages.businesses.length > 0 && (
        <Field label={p("which")}>
          <Select
            value={known}
            disabled={busy}
            onChange={(event) => void choose(event.target.value)}
          >
            <option value="">{p("fresh")}</option>
            {packages.businesses.map(({ publisher, name }) => (
              <option key={`${publisher}/${name}`}>
                {`${publisher}/${name}`}
              </option>
            ))}
          </Select>
        </Field>
      )}
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void look(choices);
        }}
      >
        <Stack gap="4">
          {(["publisher", "name"] as const).map((field) => (
            <Field
              key={field}
              label={p(field)}
              hint={p(field === "name" ? "nameHint" : "publisherHint")}
            >
              <TextInput
                required
                maxLength={64}
                pattern="[a-z0-9][a-z0-9_\-]*"
                disabled={busy || !!known}
                value={draft[field]}
                onChange={(event) => write({ [field]: event.target.value })}
              />
            </Field>
          ))}
          <Field label={p("version")}>
            <TextInput
              required
              maxLength={64}
              pattern="\d+\.\d+\.\d+.*"
              disabled={busy}
              value={draft.version}
              onChange={(event) => write({ version: event.target.value })}
            />
          </Field>
          <ContentLanguage
            locales={[...new Set([main, ...packages.locales])]}
            mainLocale={main}
            language={language}
            onLanguageChange={setLanguage}
          >
            <ContentLanguagePicker />
            <LocalizedField
              label={p("cardTitle")}
              required
              maxLength={160}
              disabled={busy}
              value={draft.title}
              onChange={(title) => write({ title })}
            />
            <LocalizedField
              label={p("cardDescription")}
              multiline
              maxLength={600}
              disabled={busy}
              value={draft.description}
              onChange={(description) => write({ description })}
            />
          </ContentLanguage>
          <Field label={p("license")}>
            <TextInput
              required
              list="package-licenses"
              maxLength={60}
              disabled={busy}
              value={draft.license}
              onChange={(event) => write({ license: event.target.value })}
            />
          </Field>
          <datalist id="package-licenses">
            {LICENSES.map((license) => (
              <option key={license} value={license} />
            ))}
          </datalist>
          <Stack direction="row">
            <Button type="submit" tone="primary" disabled={busy}>
              {p("look")}
            </Button>
          </Stack>
        </Stack>
      </form>
      {error && <Notice tone="danger">{error}</Notice>}
      {preview && (
        <>
          <PackedUnits
            preview={preview}
            decisions={choices.decisions}
            disabled={busy}
            onDecisions={(unit: string, decisions: Decision[]) =>
              void look({
                ...choices,
                decisions: { ...choices.decisions, [unit]: decisions },
              })
            }
            onLeaveOut={(key) =>
              void look({
                ...choices,
                with: choices.with.filter((other) => other !== key),
                without: [...choices.without, key],
              })
            }
            onTakeAlong={(key) =>
              void look({
                ...choices,
                with: [...choices.with, key],
                without: choices.without.filter((other) => other !== key),
              })
            }
          />
          <Checkbox
            label={p("allTerms")}
            checked={choices.together.includes("terms")}
            disabled={busy}
            onChange={(event) => together("terms", event.target.checked)}
          />
          <Checkbox
            label={p("allTexts")}
            checked={choices.together.includes("freeText")}
            disabled={busy}
            onChange={(event) => together("freeText", event.target.checked)}
          />
          <Notice tone={preview.open ? "warning" : "positive"}>
            {preview.open ? p("open", { count: preview.open }) : p("decided")}
          </Notice>
          <Checkbox
            label={p("approve")}
            checked={seen}
            disabled={busy || preview.open > 0}
            onChange={(event) => setSeen(event.target.checked)}
          />
          <Stack direction="row">
            <Button
              type="button"
              tone="primary"
              disabled={busy || !seen || preview.open > 0}
              onClick={() => void download()}
            >
              {p("download")}
            </Button>
          </Stack>
        </>
      )}
      {done && (
        <Notice tone="positive">
          {p(done.exported.signed ? "packedSigned" : "packed", {
            file: done.file,
            count: Object.keys(done.exported.files).length,
            command: "veyndo --sign-package",
          })}
        </Notice>
      )}
    </Stack>
  );
}
