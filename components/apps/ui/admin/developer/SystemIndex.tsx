/** Developer view of one shop's system: modules with their owned operations and data, service binding states and overlaps, read from the server's index. */
import { Fragment, useState } from "react";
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
import CapabilityOverlaps from "./CapabilityOverlaps";
import type {
  IndexedModule,
  ModuleKind,
  ServiceState,
  SystemIndexPage,
} from "./system-index-model";
import { useSystemIndexText } from "./system-index-i18n";

const KINDS: ModuleKind[] = ["native", "app", "local"];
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
  const { t, kind } = useSystemIndexText();
  const owned = [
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
        <small>{module.version}</small>
        <Badge>{kind(module.kind)}</Badge>
        <Badge tone={module.active ? "positive" : "neutral"}>
          {t(module.active ? "active" : "inactive")}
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
      <Operations operations={module.operations} admitted={admitted} />
      <dl>
        {owned
          .filter(([, items]) => items.length)
          .map(([label, items]) => (
            <div key={label}>
              <dt>
                <small>{label}</small>
              </dt>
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

export default function SystemIndex({ request }: { request: RequestFn }) {
  const { t, kind } = useSystemIndexText();
  const [search, setSearch] = useState("");
  const [only, setOnly] = useState<ModuleKind | "">("");
  const read = useRead<SystemIndexPage>(request, "/api/apps/system-index");
  const index = read.data;
  const wanted = search.trim().toLowerCase();
  const modules = (index?.modules ?? []).filter(
    (module) =>
      (!only || module.kind === only) &&
      [module.name, ...module.operations.map((o) => o.name)].some((name) =>
        name.toLowerCase().includes(wanted),
      ),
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
      {!index && !read.error && <Spinner label={t("loading")} />}
      {index && (
        <>
          <Card title={t("modules", { count: index.modules.length })} level={2}>
            <div>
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
            </div>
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
              <p>{t("noModules")}</p>
            )}
          </Card>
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
