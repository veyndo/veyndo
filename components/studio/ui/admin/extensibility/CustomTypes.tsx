/** Custom types: define validated, translatable fields for native objects (one selected content language for every label), list app-defined object extensions and delete unused types. */
import {
  Badge,
  Button,
  Card,
  Checkbox,
  Field,
  Notice,
  Select,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useContext, useState } from "react";
import { StudioContext } from "../../../../../frontend/src/admin/shell/StudioContext";
import {
  useRead,
  useSetRead,
} from "../../../../../frontend/src/admin/shell/useRead";
import { ContentLanguage } from "../../../../../frontend/src/shared/i18n/ContentLanguage";
import ContentLanguagePicker from "../../../../../frontend/src/shared/i18n/ContentLanguagePicker";
import LocalizedField from "../../../../../frontend/src/shared/i18n/LocalizedField";
import {
  contentText,
  type LocalizedText,
} from "../../../../../frontend/src/shared/i18n/content-language";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import {
  useExtensibilityText,
  type ExtensibilityWord,
} from "./extensibility-i18n";

const RESOURCES = [
  "product",
  "variant",
  "category",
  "customer",
  "cart",
  "line-item",
  "order",
] as const;
const KINDS = [
  "string",
  "text",
  "integer",
  "number",
  "boolean",
  "date",
  "dateTime",
  "enum",
] as const;
type Kind = (typeof KINDS)[number];
type FieldDraft = {
  name: string;
  kind: Kind;
  label: LocalizedText;
  required: boolean;
  indexed: boolean;
  public: boolean;
  values: string;
};
type Stored = {
  id: string;
  revision: number;
  resources: string[];
  definition: { label: LocalizedText; fields: { name: string }[] };
};
type Types = {
  types: Stored[];
  appTypes: (Stored & { source: string })[];
  mainLocale: string;
  locales: string[];
};
const PATH = "/api/merchant/custom-types";
const blank = (): FieldDraft => ({
  name: "",
  kind: "string",
  label: {},
  required: false,
  indexed: false,
  public: false,
  values: "",
});

export default function CustomTypes() {
  const t = useExtensibilityText();
  const { locale } = useLocale();
  const studio = useContext(StudioContext);
  const request = studio?.request;
  const manage = (studio?.access ?? []).includes("developer.manage");
  const list = useRead<Types>(request, request ? PATH : null);
  const setRead = useSetRead(request!);
  const [id, setId] = useState(""),
    [label, setLabel] = useState<LocalizedText>({}),
    [resources, setResources] = useState<string[]>(["order"]),
    [fields, setFields] = useState<FieldDraft[]>([blank()]),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  if (!request || !list.data) return null;
  const { mainLocale, locales } = list.data;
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
  const patch = (i: number, next: Partial<FieldDraft>) =>
    setFields(fields.map((f, n) => (n === i ? { ...f, ...next } : f)));
  const definition = () => ({
    id,
    resources,
    label,
    fields: fields.map((f) => ({
      name: f.name,
      kind: f.kind,
      label: f.label,
      required: f.required,
      localized: f.kind === "text",
      indexed: f.indexed,
      public: f.public,
      ...(f.kind === "enum"
        ? {
            values: f.values
              .split(",")
              .map((v) => v.trim())
              .filter(Boolean),
          }
        : {}),
    })),
  });
  return (
    <Card className="api-key-panel">
      <h2>{t("types")}</h2>
      <p>{t("typesIntro")}</p>
      {!manage && <p>{t("manageHint")}</p>}
      <ContentLanguage locales={locales} mainLocale={mainLocale}>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void run(async () => {
              await request(
                PATH,
                { definition: definition(), source: "studio" },
                "POST",
              );
              setId("");
              setLabel({});
              setFields([blank()]);
            });
          }}
        >
          <fieldset disabled={!manage || busy}>
            <ContentLanguagePicker />
            <div className="api-key-fields">
              <Field label={t("typeId")}>
                <TextInput
                  required
                  pattern="[a-z][a-z0-9-]{0,62}"
                  value={id}
                  onChange={(e) => setId(e.target.value)}
                />
              </Field>
              <LocalizedField
                label={t("typeLabel")}
                value={label}
                onChange={setLabel}
                maxLength={100}
                required
              />
            </div>
            <fieldset>
              <legend>{t("appliesTo")}</legend>
              {RESOURCES.map((r) => (
                <Checkbox
                  key={r}
                  label={t(r)}
                  checked={resources.includes(r)}
                  onChange={(e) =>
                    setResources(
                      e.target.checked
                        ? [...resources, r]
                        : resources.filter((x) => x !== r),
                    )
                  }
                />
              ))}
            </fieldset>
            {fields.map((f, i) => (
              <div className="api-key-fields" key={i}>
                <Field label={t("fieldName")}>
                  <TextInput
                    required
                    pattern="[a-z][a-zA-Z0-9_]{0,62}"
                    value={f.name}
                    onChange={(e) => patch(i, { name: e.target.value })}
                  />
                </Field>
                <LocalizedField
                  label={t("fieldLabel")}
                  value={f.label}
                  onChange={(v) => patch(i, { label: v })}
                  maxLength={100}
                  required
                />
                <Field label={t("kind")}>
                  <Select
                    value={f.kind}
                    onChange={(e) =>
                      patch(i, {
                        kind: e.target.value as Kind,
                        indexed: false,
                        public: false,
                      })
                    }
                  >
                    {KINDS.map((k) => (
                      <option key={k} value={k}>
                        {t(k as ExtensibilityWord)}
                      </option>
                    ))}
                  </Select>
                </Field>
                {f.kind === "enum" && (
                  <Field label={t("choices")}>
                    <TextInput
                      value={f.values}
                      onChange={(e) => patch(i, { values: e.target.value })}
                    />
                  </Field>
                )}
                <Checkbox
                  label={t("required")}
                  checked={f.required}
                  onChange={(e) => patch(i, { required: e.target.checked })}
                />
                {f.kind !== "text" && (
                  <Checkbox
                    label={t("indexed")}
                    checked={f.indexed}
                    onChange={(e) =>
                      patch(i, {
                        indexed: e.target.checked,
                        public: e.target.checked && f.public,
                      })
                    }
                  />
                )}
                {f.indexed && (
                  <Checkbox
                    label={t("public")}
                    checked={f.public}
                    onChange={(e) => patch(i, { public: e.target.checked })}
                  />
                )}
                {fields.length > 1 && (
                  <Button
                    onClick={() => setFields(fields.filter((_, n) => n !== i))}
                  >
                    {t("removeField")}
                  </Button>
                )}
              </div>
            ))}
            <Button onClick={() => setFields([...fields, blank()])}>
              {t("addField")}
            </Button>
            <Button
              tone="primary"
              type="submit"
              disabled={!id || !resources.length}
            >
              {t("save")}
            </Button>
          </fieldset>
        </form>
      </ContentLanguage>
      {list.data.types.map((ty) => (
        <article className="api-key-row" key={ty.id}>
          <div>
            <strong>
              {contentText(ty.definition.label, locale, mainLocale) || ty.id}
            </strong>{" "}
            <code>{ty.id}</code>
            <p>
              {ty.resources.map((r) => t(r as ExtensibilityWord)).join(", ")} ·{" "}
              {ty.definition.fields.length} {t("fields")}
            </p>
          </div>
          {manage && (
            <Button
              tone="danger"
              disabled={busy}
              onClick={() =>
                void run(() =>
                  request(
                    `${PATH}/${encodeURIComponent(ty.id)}?revision=${ty.revision}`,
                    undefined,
                    "DELETE",
                  ),
                )
              }
            >
              {t("remove")}
            </Button>
          )}
        </article>
      ))}
      {list.data.appTypes.length > 0 && (
        <>
          <h3>{t("appTypes")}</h3>
          <ul>
            {list.data.appTypes.map((a) => (
              <li key={a.id}>
                <Badge>{a.source}</Badge> <code>{a.id}</code> ·{" "}
                {a.resources.map((r) => t(r as ExtensibilityWord)).join(", ")}
              </li>
            ))}
          </ul>
        </>
      )}
      {error && <Notice tone="danger">{error}</Notice>}
    </Card>
  );
}
