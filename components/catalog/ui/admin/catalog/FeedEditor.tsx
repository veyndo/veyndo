/** One feed's settings: surface, channel, target country/currency/language, storefront address, rules, mapping, shipping, seller policies, defaults and cadence; save, delete, signed URL rotation and manual publication. */
import { useState } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import {
  Button,
  Checkbox,
  Field,
  Notice,
  Select,
  Stack,
  Switch,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useFeedText, isFeedWord } from "./feeds-i18n";
import {
  channelName,
  cleaned,
  type Feed,
  type FeedConfig,
  type FeedSummary,
  type Shop,
} from "./feeds-model";
import type { Category } from "./catalog-model";

export default function FeedEditor({
  request,
  summary,
  shop,
  categories,
  canWrite,
  onSaved,
  onDeleted,
}: {
  request: RequestFn;
  summary: FeedSummary;
  shop: Shop;
  categories: Category[];
  canWrite: boolean;
  onSaved: (id: string) => void;
  onDeleted: () => void;
}) {
  const t = useFeedText();
  const { locale } = useLocale();
  const [feed, setFeed] = useState<Feed>(summary.feed);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [copied, setCopied] = useState(false);
  const config = feed.config;
  const set = (patch: Partial<FeedConfig>) =>
    setFeed({ ...feed, config: { ...config, ...patch } });
  const path = feed.id
    ? (`/api/merchant/feeds/${feed.id}` as const)
    : ("/api/merchant/feeds" as const);
  async function act(work: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await work();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }
  const save = () =>
    act(async () => {
      const saved = await request(
        path,
        {
          revision: feed.id ? feed.revision : null,
          channelId: feed.channelId,
          surface: feed.surface,
          name: feed.name,
          enabled: feed.enabled,
          config: cleaned(config),
        },
        feed.id ? "PUT" : "POST",
      );
      setFeed(saved.feed);
      onSaved(saved.feed.id);
    });
  const categoryName = (c: Category) => {
    const texts = c.data.translations;
    return (
      texts[locale]?.name ||
      texts[locale.split("-")[0]]?.name ||
      Object.values(texts).find((v) => v.name)?.name ||
      c.id
    );
  };
  const multi = (values: string[], key: "categories" | "excludeCategories") => (
    <Select
      multiple
      value={values}
      disabled={!canWrite}
      onChange={(e) =>
        set({
          rules: {
            ...config.rules,
            [key]: Array.from(e.target.selectedOptions).map((o) => o.value),
          },
        })
      }
    >
      {categories.map((c) => (
        <option key={c.id} value={c.id}>
          {categoryName(c)}
        </option>
      ))}
    </Select>
  );
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      {error && <Notice tone="danger">{error}</Notice>}
      {feed.lastError && <Notice tone="warning">{feed.lastError}</Notice>}
      <fieldset disabled={!canWrite || busy}>
        <Stack direction="row" wrap gap="3">
          <Field label={t("name")}>
            <TextInput
              value={feed.name}
              maxLength={100}
              required
              onChange={(e) => setFeed({ ...feed, name: e.target.value })}
            />
          </Field>
          <Field label={t("surface")}>
            <Select
              value={feed.surface}
              onChange={(e) => setFeed({ ...feed, surface: e.target.value })}
            >
              {shop.surfaces.map((s) => (
                <option key={s} value={s}>
                  {isFeedWord(s) ? t(s) : s}
                </option>
              ))}
            </Select>
          </Field>
          <Field label={t("channel")}>
            <Select
              value={feed.channelId}
              onChange={(e) => setFeed({ ...feed, channelId: e.target.value })}
            >
              {shop.channels.map((c) => (
                <option key={c.id} value={c.id}>
                  {channelName(c.name, c.id, locale)}
                </option>
              ))}
            </Select>
          </Field>
          <Field label={t("country")}>
            <TextInput
              value={config.country}
              maxLength={2}
              required
              pattern="[A-Za-z]{2}"
              onChange={(e) => set({ country: e.target.value.toUpperCase() })}
            />
          </Field>
          <Field label={t("currency")}>
            <Select
              value={config.currency}
              onChange={(e) => set({ currency: e.target.value })}
            >
              {shop.currencies.map((c) => (
                <option key={c} value={c}>
                  {c}
                </option>
              ))}
            </Select>
          </Field>
          <Field label={t("language")} hint={t("languageHint")}>
            <Select
              value={config.language}
              onChange={(e) => set({ language: e.target.value })}
            >
              {shop.locales.map((l) => (
                <option key={l} value={l}>
                  {l}
                </option>
              ))}
            </Select>
          </Field>
          <Field label={t("shopUrl")}>
            <TextInput
              type="url"
              value={config.shopUrl}
              required
              onChange={(e) => set({ shopUrl: e.target.value })}
            />
          </Field>
        </Stack>
        <Switch
          label={t("enabled")}
          checked={feed.enabled}
          onChange={(enabled) => setFeed({ ...feed, enabled })}
        />
        <h3>{t("rules")}</h3>
        <Stack direction="row" wrap gap="3">
          <Field label={t("categories")}>
            {multi(config.rules.categories, "categories")}
          </Field>
          <Field label={t("excluded")}>
            {multi(config.rules.excludeCategories, "excludeCategories")}
          </Field>
        </Stack>
        <Checkbox
          label={t("onlyAvailable")}
          checked={config.rules.onlyAvailable}
          onChange={(e) =>
            set({ rules: { ...config.rules, onlyAvailable: e.target.checked } })
          }
        />
        <h3>{t("mapping")}</h3>
        <Stack direction="row" wrap gap="3">
          <Field label={t("condition")}>
            <Select
              value={config.mapping.condition}
              onChange={(e) =>
                set({
                  mapping: { ...config.mapping, condition: e.target.value },
                })
              }
            >
              {(["new", "used", "refurbished"] as const).map((c) => (
                <option key={c} value={c}>
                  {t(c)}
                </option>
              ))}
            </Select>
          </Field>
          <Field label={t("defaultBrand")}>
            <TextInput
              value={config.mapping.defaultBrand ?? ""}
              maxLength={70}
              onChange={(e) =>
                set({
                  mapping: { ...config.mapping, defaultBrand: e.target.value },
                })
              }
            />
          </Field>
          <Field label={t("defaultCategory")}>
            <TextInput
              value={config.mapping.defaultGoogleCategory ?? ""}
              maxLength={500}
              onChange={(e) =>
                set({
                  mapping: {
                    ...config.mapping,
                    defaultGoogleCategory: e.target.value,
                  },
                })
              }
            />
          </Field>
        </Stack>
        <h3>{t("shipping")}</h3>
        {config.shipping.map((rate, index) => (
          <Stack direction="row" wrap gap="2" align="end" key={index}>
            <Field label={t("service")}>
              <TextInput
                value={rate.service}
                maxLength={100}
                required
                onChange={(e) =>
                  set({
                    shipping: config.shipping.map((r, i) =>
                      i === index ? { ...r, service: e.target.value } : r,
                    ),
                  })
                }
              />
            </Field>
            <Field label={t("price")}>
              <TextInput
                inputMode="decimal"
                value={rate.price}
                required
                pattern="[0-9]+([.][0-9]+)?"
                onChange={(e) =>
                  set({
                    shipping: config.shipping.map((r, i) =>
                      i === index ? { ...r, price: e.target.value } : r,
                    ),
                  })
                }
              />
            </Field>
            <Button
              type="button"
              tone="ghost"
              onClick={() =>
                set({ shipping: config.shipping.filter((_, i) => i !== index) })
              }
            >
              {t("remove")}
            </Button>
          </Stack>
        ))}
        {config.shipping.length < 10 && (
          <Button
            type="button"
            tone="secondary"
            onClick={() =>
              set({
                shipping: [...config.shipping, { service: "", price: "" }],
              })
            }
          >
            + {t("addRate")}
          </Button>
        )}
        <h3>{t("seller")}</h3>
        <Stack direction="row" wrap gap="3">
          <Field label={t("sellerName")}>
            <TextInput
              value={config.seller.name}
              maxLength={100}
              onChange={(e) =>
                set({ seller: { ...config.seller, name: e.target.value } })
              }
            />
          </Field>
          {(
            [
              ["privacyPolicy", "privacy"],
              ["termsOfService", "terms"],
              ["returnPolicy", "returns"],
            ] as const
          ).map(([key, label]) => (
            <Field key={key} label={t(label)}>
              <TextInput
                type="url"
                value={config.seller[key] ?? ""}
                onChange={(e) =>
                  set({ seller: { ...config.seller, [key]: e.target.value } })
                }
              />
            </Field>
          ))}
        </Stack>
        <h3>{t("defaults")}</h3>
        <Switch
          label={t("enableSearch")}
          checked={config.enableSearch}
          onChange={(enableSearch) => set({ enableSearch })}
        />
        <Switch
          label={t("enableCheckout")}
          checked={config.enableCheckout}
          onChange={(enableCheckout) => set({ enableCheckout })}
        />
        <p>{t("checkoutHint")}</p>
        <h3>{t("schedule")}</h3>
        {feed.surface !== "openai_feed" && (
          <Switch
            label={t("push")}
            checked={config.schedule.push}
            onChange={(push) => set({ schedule: { ...config.schedule, push } })}
          />
        )}
        <p>{t("pushHint")}</p>
        <Stack direction="row" wrap gap="3">
          <Field label={t("deltaMinutes")}>
            <TextInput
              type="number"
              min={5}
              max={1440}
              value={config.schedule.deltaMinutes}
              onChange={(e) =>
                set({
                  schedule: {
                    ...config.schedule,
                    deltaMinutes: Number(e.target.value),
                  },
                })
              }
            />
          </Field>
          <Field label={t("fullHours")}>
            <TextInput
              type="number"
              min={1}
              max={720}
              value={config.schedule.fullHours}
              onChange={(e) =>
                set({
                  schedule: {
                    ...config.schedule,
                    fullHours: Number(e.target.value),
                  },
                })
              }
            />
          </Field>
        </Stack>
        <Stack direction="row" wrap gap="2">
          <Button type="submit" tone="primary">
            {t("save")}
          </Button>
          {feed.id && (
            <>
              <Button
                type="button"
                tone="secondary"
                onClick={() =>
                  act(async () => {
                    await request(`/api/merchant/feeds/${feed.id}/sync`, {
                      full: false,
                    });
                  })
                }
              >
                {t("syncNow")}
              </Button>
              <Button
                type="button"
                tone="secondary"
                onClick={() =>
                  act(async () => {
                    await request(`/api/merchant/feeds/${feed.id}/sync`, {
                      full: true,
                    });
                  })
                }
              >
                {t("syncFull")}
              </Button>
              <Button
                type="button"
                tone="danger"
                onClick={() => {
                  if (!window.confirm(t("confirmDelete"))) return;
                  void act(async () => {
                    await request(
                      `/api/merchant/feeds/${feed.id}?revision=${feed.revision}`,
                      undefined,
                      "DELETE",
                    );
                    onDeleted();
                  });
                }}
              >
                {t("delete")}
              </Button>
            </>
          )}
        </Stack>
      </fieldset>
      {feed.id && summary.fileUrl && (
        <Stack gap="2">
          <Field label={t("fileUrl")} hint={t("fileHint")}>
            <TextInput readOnly value={summary.fileUrl} />
          </Field>
          <Stack direction="row" wrap gap="2">
            <Button
              type="button"
              tone="secondary"
              onClick={() => {
                void navigator.clipboard?.writeText(summary.fileUrl);
                setCopied(true);
              }}
            >
              {t(copied ? "copied" : "copy")}
            </Button>
            {canWrite && (
              <Button
                type="button"
                tone="ghost"
                disabled={busy}
                onClick={() =>
                  act(async () => {
                    await request(`/api/merchant/feeds/${feed.id}/rotate`, {});
                    onSaved(feed.id);
                  })
                }
              >
                {t("rotate")}
              </Button>
            )}
          </Stack>
          <p>{t("connect")}</p>
        </Stack>
      )}
    </form>
  );
}
