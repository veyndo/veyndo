/** Developer view of one shop's system: modules and apps by availability with their operations, data and origin, the entries that meet a need, service binding states and overlaps, read from the server's index. */
import { Fragment, useContext, useState } from "react";
import {
  Badge,
  Button,
  Card,
  Field,
  Notice,
  Select,
  Spinner,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import CapabilityOverlaps from "./CapabilityOverlaps";
import type {
  Availability,
  IndexedModule,
  ModuleKind,
  ServiceState,
  SystemIndexPage,
} from "./system-index-model";
import { useSystemIndexText } from "./system-index-i18n";
import { OfferNavigation } from "./sharing/OfferNavigation";
import { SharedEntries } from "./sharing/SharedCapabilities";

const KINDS: ModuleKind[] = ["native", "app", "local"];
/** In the order a need is searched. */
const AVAILABILITIES: Availability[] = [
  "native",
  "active",
  "inactive",
  "installable",
];
const AVAILABILITY_TONES = {
  native: "positive",
  active: "positive",
  inactive: "neutral",
  installable: "accent",
} as const satisfies Record<Availability, string>;
const TONES = {
  configured: "positive",
  unapproved: "warning",
  missing: "neutral",
} as const satisfies Record<ServiceState, string>;

/** Long dotted names may wrap after a dot on narrow screens. */
function Name({ children }: { children: string }) {
  return (
    <code>
      {children.split(".").map((part, i) => (
        <Fragment key={i}>
          {i > 0 && (
            <>
              .<wbr />
            </>
          )}
          {part}
        </Fragment>
      ))}
    </code>
  );
}

function Operations({
  operations,
  admitted,
}: {
  operations: IndexedModule["operations"];
  admitted: Set<string>;
}) {
  const { t } = useSystemIndexText();
  if (!operations.length) return <p>{t("noOperations")}</p>;
  return (
    <Stack as="ul" gap="2">
      {operations.map((operation) => {
        const callable = admitted.has(operation.name);
        return (
          <Stack
            as="li"
            key={operation.name}
            direction="row"
            align="center"
            gap="2"
            wrap
          >
            <Name>{operation.name}</Name>
            <Badge tone={callable ? "positive" : "neutral"}>
              {t(callable ? "callable" : "notCallable")}
            </Badge>
            {operation.requiresApproval && (
              <Badge tone="warning">{t("approvalNeeded")}</Badge>
            )}
            {operation.permissions.length > 0 && (
              <small>
                {t("rights", { rights: operation.permissions.join(", ") })}
              </small>
            )}
          </Stack>
        );
      })}
    </Stack>
  );
}

function ModuleDetails({
  module,
  admitted,
}: {
  module: IndexedModule;
  admitted: Set<string>;
}) {
  const { t, kind, availability, locale } = useSystemIndexText();
  const { origin } = module;
  const owned = [
    [t("license"), module.license ? [module.license] : []],
    [
      t("origin"),
      origin
        ? [
            t(origin.verified ? "originVerified" : "originStated", {
              publisher: origin.publisher,
              name: origin.name,
              version: origin.version,
              digest: origin.digest.slice(0, 12),
            }),
          ]
        : [],
    ],
    [t("dependsOn"), Object.keys(module.bindings)],
    [t("ports"), module.ports],
    [t("tables"), module.tables],
    [t("events"), module.events],
    [t("routes"), module.routes],
  ] as const;
  return (
    <details>
      <Stack as="summary" direction="row" align="center" gap="2" wrap>
        <Name>{module.name}</Name>
        <span>{contentText(module.title, locale, "en-GB")}</span>
        <small>{module.version}</small>
        <Badge>{kind(module.kind)}</Badge>
        <Badge tone={AVAILABILITY_TONES[module.availability]}>
          {availability(module.availability)}
        </Badge>
        <small>
          {t("operationCount", { count: module.operations.length })}
        </small>
      </Stack>
      {module.unresolved && (
        <Notice tone="warning">
          {t("unresolved", { reason: module.unresolved })}
        </Notice>
      )}
      {module.purpose && <p>{contentText(module.purpose, locale, "en-GB")}</p>}
      <Operations operations={module.operations} admitted={admitted} />
      <dl className="app-facts">
        {owned
          .filter(([, items]) => items.length)
          .map(([label, items]) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd>{items.join(", ")}</dd>
            </div>
          ))}
      </dl>
    </details>
  );
}

function Services({ services }: { services: SystemIndexPage["services"] }) {
  const { t, state } = useSystemIndexText();
  return (
    <Card title={t("services")} level={2}>
      <p>{t("servicesHint")}</p>
      {services.length ? (
        <Stack as="ul" gap="2">
          {services.map((service) => (
            <Stack
              as="li"
              key={service.id}
              direction="row"
              align="center"
              gap="2"
              wrap
            >
              <Name>{service.module}</Name>
              <Badge tone={TONES[service.state]}>{state(service.state)}</Badge>
              {service.digestPinned && <small>{t("pinned")}</small>}
            </Stack>
          ))}
        </Stack>
      ) : (
        <p>{t("noServices")}</p>
      )}
    </Card>
  );
}

/** Asks the server which entries meet a need. The answer is its ranking; nothing is matched here. */
function NeedSearch({
  need,
  onNeed,
}: {
  need: string;
  onNeed: (need: string) => void;
}) {
  const { t } = useSystemIndexText();
  const [text, setText] = useState(need);
  return (
    <Stack
      as="form"
      gap="3"
      role="search"
      onSubmit={(event) => {
        event.preventDefault();
        onNeed(text.trim());
      }}
    >
      <Field label={t("need")}>
        <TextInput
          value={text}
          maxLength={400}
          placeholder={t("needExample")}
          onChange={(event) => setText(event.target.value)}
        />
      </Field>
      <Stack direction="row" gap="2" wrap>
        <Button type="submit" disabled={!text.trim()}>
          {t("findNeed")}
        </Button>
        {need && (
          <Button
            type="button"
            onClick={() => {
              setText("");
              onNeed("");
            }}
          >
            {t("clearNeed")}
          </Button>
        )}
      </Stack>
    </Stack>
  );
}

export default function SystemIndex({ request }: { request: RequestFn }) {
  const { t, kind, availability, locale } = useSystemIndexText();
  const openOffer = useContext(OfferNavigation);
  const [need, setNeed] = useState("");
  const [search, setSearch] = useState("");
  const [only, setOnly] = useState<ModuleKind | "">("");
  const [state, setState] = useState<Availability | "">("");
  const read = useRead<SystemIndexPage>(
    request,
    need
      ? `/api/apps/system-index?${new URLSearchParams({ need })}`
      : "/api/apps/system-index",
  );
  const index = read.data;
  const wanted = search.trim().toLowerCase();
  const modules = (index?.modules ?? []).filter(
    (module) =>
      (!only || module.kind === only) &&
      (!state || module.availability === state) &&
      [
        module.name,
        contentText(module.title, locale, "en-GB"),
        ...module.operations.map((o) => o.name),
      ].some((name) => name.toLowerCase().includes(wanted)),
  );
  const admitted = new Set(index?.admitted);
  return (
    <div className="studio-page api-console">
      <div className="page-intro">
        <h1>{t("title")}</h1>
        <p>{t("intro")}</p>
        {index && (
          <small>{t("digest", { digest: index.digest.slice(0, 12) })}</small>
        )}
      </div>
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
      <NeedSearch need={need} onNeed={setNeed} />
      {!index && !read.error && <Spinner label={t("loading")} />}
      {index && (
        <>
          <Card
            title={t(need ? "needAnswers" : "modules", {
              count: index.modules.length,
            })}
            level={2}
          >
            <Stack gap="4">
              <Field label={t("search")}>
                <TextInput
                  type="search"
                  value={search}
                  onChange={(event) => setSearch(event.target.value)}
                />
              </Field>
              <Field label={t("kind")}>
                <Select
                  value={only}
                  onChange={(event) =>
                    setOnly(event.target.value as ModuleKind | "")
                  }
                >
                  <option value="">{t("allKinds")}</option>
                  {KINDS.map((value) => (
                    <option key={value} value={value}>
                      {kind(value)}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label={t("availability")}>
                <Select
                  value={state}
                  onChange={(event) =>
                    setState(event.target.value as Availability | "")
                  }
                >
                  <option value="">{t("allAvailabilities")}</option>
                  {AVAILABILITIES.map((value) => (
                    <option key={value} value={value}>
                      {availability(value)}
                    </option>
                  ))}
                </Select>
              </Field>
              {modules.length ? (
                <Stack gap="4">
                  {modules.map((module) => (
                    <ModuleDetails
                      key={module.name}
                      module={module}
                      admitted={admitted}
                    />
                  ))}
                </Stack>
              ) : (
                <p>
                  {t(
                    !need || index.modules.length
                      ? "noModules"
                      : index.shared.length
                        ? "needShared"
                        : "needUnmet",
                  )}
                </p>
              )}
            </Stack>
          </Card>
          {index.shared.length > 0 && (
            <Card title={t("shared", { count: index.shared.length })} level={2}>
              <p>{t("sharedHint")}</p>
              <SharedEntries entries={index.shared} onOpen={openOffer} />
            </Card>
          )}
          <Services services={index.services} />
          <Card
            title={t("overlaps", { count: index.duplicates.length })}
            level={2}
          >
            <p>{t(index.duplicates.length ? "overlapsHint" : "noOverlaps")}</p>
            <CapabilityOverlaps overlaps={index.duplicates} />
          </Card>
        </>
      )}
    </div>
  );
}
