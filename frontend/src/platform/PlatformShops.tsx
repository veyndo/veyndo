/** Searchable shop directory and server-validated provisioning form. */
import { storefrontURL } from "../shared/api/shop-scope";
import { useControlText } from "../shared/i18n/control-i18n";
import { useState } from "react";
import { useLocale } from "../shared/i18n/i18n";
import { usePlatformText } from "../shared/i18n/platform-i18n";
import { usePlatformAIText } from "../shared/i18n/platform-ai-i18n";
import {
  Badge,
  Button,
  Card,
  Checkbox,
  EmptyState,
  Field,
  LinkButton,
  TextInput,
  type Tone,
} from "../kit/ui";
import Icon from "../shared/ui/Icon";
import type { Shop, ShopPage } from "./platform-api";
export type NewShop = {
  id: string;
  name: string;
  ownerEmail: string;
  seedCatalog: boolean;
};
/** Lifecycle status tones shared by the directory and the dossier. */
export const statusTone: Record<Shop["status"], Tone> = {
  active: "positive",
  paused: "warning",
  archived: "danger",
};
export function CreateShop({
  busy,
  onCreate,
  onCancel,
}: {
  busy: boolean;
  onCreate: (body: NewShop) => void;
  onCancel: () => void;
}) {
  const t = usePlatformText();
  const [form, setForm] = useState<NewShop>({
    id: "",
    name: "",
    ownerEmail: "",
    seedCatalog: false,
  });
  return (
    <Card className="platform-create">
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!busy) onCreate(form);
        }}
      >
        <div className="platform-form-grid">
          <Field label={t("name")} required>
            <TextInput
              autoFocus
              required
              maxLength={100}
              value={form.name}
              onChange={(e) => setForm({ ...form, name: e.target.value })}
            />
          </Field>
          <Field label={t("id")} required>
            <TextInput
              required
              pattern="[a-z0-9][a-z0-9-]{0,46}[a-z0-9]"
              minLength={2}
              maxLength={48}
              placeholder={t("shopSlugExample")}
              value={form.id}
              onChange={(e) => setForm({ ...form, id: e.target.value })}
            />
          </Field>
          <Field label={t("owner")} hint={t("ownerHint")}>
            <TextInput
              type="email"
              maxLength={254}
              value={form.ownerEmail}
              onChange={(e) => setForm({ ...form, ownerEmail: e.target.value })}
            />
          </Field>
        </div>
        <Checkbox
          label={t("catalog")}
          checked={form.seedCatalog}
          onChange={(e) => setForm({ ...form, seedCatalog: e.target.checked })}
        />
        <p className="platform-muted">{t("emptyHint")}</p>
        <div className="platform-form-actions">
          <Button disabled={busy} onClick={onCancel}>
            {t("cancel")}
          </Button>
          <Button tone="primary" type="submit" busy={busy}>
            {t("save")}
          </Button>
        </div>
      </form>
    </Card>
  );
}
export default function PlatformShops({
  page,
  busy,
  onSearch,
  onCreate,
  onMore,
  onDetail,
}: {
  page: ShopPage;
  busy: boolean;
  onSearch: (value: string) => void;
  onCreate?: () => void;
  onMore: () => void;
  onDetail: (shop: Shop) => void;
}) {
  const t = usePlatformText(),
    a = usePlatformAIText(),
    { number } = useLocale();
  const c = useControlText();
  const [search, setSearch] = useState("");
  return (
    <>
      <form
        className="platform-search"
        role="search"
        onSubmit={(e) => {
          e.preventDefault();
          onSearch(search);
        }}
      >
        <span className="platform-search-field">
          <Icon name="search" size={16} />
          <TextInput
            type="search"
            aria-label={t("search")}
            placeholder={t("search")}
            maxLength={100}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </span>
        <Button type="submit" disabled={busy}>
          {t("search")}
        </Button>
      </form>
      {page.elements.length ? (
        <div className="platform-shop-list">
          {page.elements.map((s) => (
            <article key={s.id} className="platform-shop">
              <div className="platform-shop-heading">
                <span className="platform-shop-icon" aria-hidden="true">
                  {s.name.slice(0, 1).toUpperCase()}
                </span>
                <div>
                  <h2>{s.name}</h2>
                  <code>{s.id}</code>
                </div>
                <Badge tone={statusTone[s.status]}>{c(s.status)}</Badge>
              </div>
              <dl className="platform-shop-stats">
                {(
                  [
                    ["products", s.products],
                    ["customers", s.customers],
                    ["orders", s.orders],
                    ["team", s.members],
                    ["apps", s.apps],
                    ["channels", s.salesChannels],
                    ["sources", s.knowledgeSources],
                  ] as const
                ).map(([key, value]) => (
                  <div key={key}>
                    <dt>{t(key)}</dt>
                    <dd>{number(Number(value))}</dd>
                  </div>
                ))}
              </dl>
              <div className="platform-shop-actions">
                <Button
                  size="sm"
                  tone="primary"
                  onClick={() => onDetail(s)}
                  disabled={busy}
                >
                  {t("detail")}
                </Button>
                <LinkButton
                  size="sm"
                  tone="ghost"
                  href={s.urls?.storefrontUrl ?? storefrontURL(s.id)}
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  {t("open")}
                  <Icon name="arrow" size={14} />
                </LinkButton>
                <LinkButton
                  size="sm"
                  tone="ghost"
                  href={s.urls?.studioUrl ?? storefrontURL(s.id, true)}
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  {t("studio")}
                  <Icon name="arrow" size={14} />
                </LinkButton>
              </div>
            </article>
          ))}
        </div>
      ) : (
        <EmptyState
          title={a("noShopsTitle")}
          action={
            onCreate && (
              <Button tone="primary" onClick={onCreate}>
                {t("create")}
              </Button>
            )
          }
        >
          {a("noShopsHint")}
        </EmptyState>
      )}
      {page.hasMore && (
        <div>
          <Button busy={busy} onClick={onMore}>
            {t("next")}
          </Button>
        </div>
      )}
      <p className="platform-muted">{t("operatorScope")}</p>
    </>
  );
}
