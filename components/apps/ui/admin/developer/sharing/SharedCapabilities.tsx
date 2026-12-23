/** What shops of this installation share: offers of others, what this shop took over with its withdrawal notices, and what it offers itself. */
import { useState } from "react";
import {
  Badge,
  Button,
  Card,
  Field,
  Notice,
  Spinner,
  Stack,
  TextInput,
} from "../../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../../frontend/src/admin/shell/studio-types";
import {
  useInvalidateRead,
  useRead,
} from "../../../../../../frontend/src/admin/shell/useRead";
import ConfirmDialog from "../../../../../../frontend/src/shared/ui/ConfirmDialog";
import OfferVersion from "./OfferVersion";
import TakeOver from "./TakeOver";
import {
  words,
  type OwnOffer,
  type SharedEntry,
  type Sharing,
  type Taken,
} from "./sharing-model";
import { useSharingText } from "./sharing-i18n";

const LIST = "/api/shared-capabilities";

/** Offers of other shops as entries that open. */
export function SharedEntries({
  entries,
  onOpen,
}: {
  entries: SharedEntry[];
  onOpen: (id: string) => void;
}) {
  const { t, kind, locale } = useSharingText();
  return (
    <Stack as="ul" gap="4">
      {entries.map((entry) => (
        <li key={entry.id} data-offer={entry.id}>
          <Stack direction="row" align="center" gap="2" wrap>
            <strong>{words(entry.title, locale)}</strong>
            <Badge>{kind(entry.kind)}</Badge>
            <small>
              {t("by", { name: entry.publisher })} · {entry.license}
            </small>
            <Button
              type="button"
              size="sm"
              aria-label={`${t("open")}: ${words(entry.title, locale)}`}
              onClick={() => onOpen(entry.id)}
            >
              {t("open")}
            </Button>
          </Stack>
          {words(entry.description, locale) && (
            <p>{words(entry.description, locale)}</p>
          )}
        </li>
      ))}
    </Stack>
  );
}

function FromOthers({
  request,
  onOpen,
}: {
  request: RequestFn;
  onOpen: (id: string) => void;
}) {
  const { t } = useSharingText();
  const [text, setText] = useState(""),
    [need, setNeed] = useState("");
  const query = new URLSearchParams({
    availability: "shared",
    ...(need ? { need } : {}),
  });
  const read = useRead<{ shared: SharedEntry[] }>(
    request,
    `/api/apps/system-index?${query}`,
  );
  const entries = read.data?.shared;
  return (
    <Card title={t("offers")} level={2}>
      <Stack gap="4">
        <form
          role="search"
          onSubmit={(event) => {
            event.preventDefault();
            setNeed(text.trim());
          }}
        >
          <Field label={t("need")}>
            <TextInput
              value={text}
              maxLength={400}
              onChange={(event) => setText(event.target.value)}
            />
          </Field>
          <Stack direction="row" gap="2" wrap>
            <Button type="submit" disabled={!text.trim()}>
              {t("find")}
            </Button>
            {need && (
              <Button
                type="button"
                onClick={() => {
                  setText("");
                  setNeed("");
                }}
              >
                {t("showAll")}
              </Button>
            )}
          </Stack>
        </form>
        {!!read.error && (
          <Notice
            tone="danger"
            action={
              <Button type="button" onClick={() => void read.refetch()}>
                {t("retry")}
              </Button>
            }
          >
            {(read.error as Error).message}
          </Notice>
        )}
        {!entries && !read.error && <Spinner label={t("loading")} />}
        {entries && !entries.length && (
          <p>{t(need ? "noMatch" : "noOffers")}</p>
        )}
        {!!entries?.length && (
          <SharedEntries entries={entries} onOpen={onOpen} />
        )}
      </Stack>
    </Card>
  );
}

function TakenOver({
  taken,
  onBuild,
}: {
  taken: Taken[];
  onBuild: (build: string) => void;
}) {
  const { t, kind, locale } = useSharingText();
  return (
    <Card title={t("taken")} level={2}>
      {taken.length ? (
        <Stack as="ul" gap="4">
          {taken.map((one) => (
            <Stack as="li" key={one.id} gap="2">
              <Stack direction="row" align="center" gap="2" wrap>
                <strong>{words(one.title, locale)}</strong>
                <Badge>{kind(one.kind)}</Badge>
                <code>{one.name}</code>
                {one.kind === "app" && (
                  <Button
                    type="button"
                    size="sm"
                    onClick={() => onBuild(one.targetId)}
                  >
                    {t("openBuild")}
                  </Button>
                )}
              </Stack>
              <small>
                {t("origin", {
                  publisher: one.publisher,
                  version: one.version,
                  license: one.license,
                })}
              </small>
              {one.withdrawn && (
                <Notice tone="warning">{t("withdrawnNotice")}</Notice>
              )}
              {one.openInputs.length > 0 && (
                <small>
                  {t("openInputs", { names: one.openInputs.join(", ") })}
                </small>
              )}
            </Stack>
          ))}
        </Stack>
      ) : (
        <p>{t("noTaken")}</p>
      )}
    </Card>
  );
}

function OwnOffers({
  offers,
  request,
  mayManage,
  onChanged,
}: {
  offers: OwnOffer[];
  request: RequestFn;
  mayManage: boolean;
  onChanged: () => void;
}) {
  const { t, kind, locale } = useSharingText();
  const [ending, setEnding] = useState<OwnOffer>(),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  return (
    <Card title={t("own")} level={2}>
      {error && <Notice tone="danger">{error}</Notice>}
      {offers.length ? (
        <Stack as="ul" gap="4">
          {offers.map((offer) => (
            <Stack
              as="li"
              key={offer.id}
              direction="row"
              align="center"
              gap="2"
              wrap
              data-own-offer={offer.id}
            >
              <strong>{words(offer.title, locale)}</strong>
              <Badge>{kind(offer.kind)}</Badge>
              <Badge tone={offer.state === "shared" ? "positive" : "neutral"}>
                {t(`state_${offer.state}`)}
              </Badge>
              <small>
                {offer.version} · {offer.license} ·{" "}
                {t("by", { name: offer.publisher })}
              </small>
              {mayManage && offer.state === "shared" && (
                <Button
                  type="button"
                  size="sm"
                  onClick={() => setEnding(offer)}
                >
                  {t("withdraw")}
                </Button>
              )}
            </Stack>
          ))}
        </Stack>
      ) : (
        <p>{t("noOwn")}</p>
      )}
      {ending && (
        <ConfirmDialog
          title={t("withdrawTitle")}
          confirmLabel={t("withdraw")}
          disabled={busy}
          onCancel={() => setEnding(undefined)}
          onConfirm={async () => {
            setBusy(true);
            setError("");
            try {
              await request(
                `${LIST}/${encodeURIComponent(ending.id)}/withdraw`,
                { approve: true },
              );
              onChanged();
            } catch (e) {
              setError((e as Error).message);
            } finally {
              setBusy(false);
              setEnding(undefined);
            }
          }}
        >
          <p>
            {words(ending.title, locale)} ({ending.version})
          </p>
          <p>{t("withdrawHint")}</p>
        </ConfirmDialog>
      )}
    </Card>
  );
}

export default function SharedCapabilities({
  request,
  environments,
  sandboxRequest,
  may,
  selected,
  onSelect,
  onBuild,
}: {
  request: RequestFn;
  environments: { id: string; name: string }[];
  sandboxRequest: (environment: string) => RequestFn;
  may: (right: string) => boolean;
  /** The offer that is open. */
  selected: string;
  onSelect: (id: string) => void;
  onBuild: (build: string) => void;
}) {
  const { t } = useSharingText();
  const read = useRead<Sharing>(request, LIST);
  const invalidate = useInvalidateRead(request);
  const mayManage = may("apps.manage");
  const shop = useRead<{ data: { mainLocale?: string; locales?: string[] } }>(
    request,
    mayManage ? "/api/merchant/commerce" : null,
  );
  const mainLocale = shop.data?.data.mainLocale ?? "en-GB";
  const changed = () => {
    invalidate(LIST);
    invalidate("/api/developer");
  };
  return (
    <div className="studio-page api-console">
      <div className="page-intro">
        <h1>{t("title")}</h1>
        <p>{t("intro")}</p>
      </div>
      {!!read.error && (
        <Notice tone="danger">{(read.error as Error).message}</Notice>
      )}
      {selected ? (
        <TakeOver
          key={selected}
          id={selected}
          request={request}
          environments={environments}
          sandboxRequest={sandboxRequest}
          mayTake={may("developer.manage")}
          onClose={() => onSelect("")}
          onTaken={changed}
          onBuild={onBuild}
        />
      ) : (
        <FromOthers request={request} onOpen={onSelect} />
      )}
      {read.data && <TakenOver taken={read.data.taken} onBuild={onBuild} />}
      {read.data && (
        <OwnOffers
          offers={read.data.offers}
          request={request}
          mayManage={mayManage}
          onChanged={changed}
        />
      )}
      {mayManage && shop.data && (
        <Card title={t("offerTitle")} level={2}>
          <OfferVersion
            request={request}
            mainLocale={mainLocale}
            locales={shop.data.data.locales ?? [mainLocale]}
            onOffered={changed}
          />
        </Card>
      )}
    </div>
  );
}
