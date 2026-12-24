/** A business as signed files on both sides of an installation: what this shop took over, packing its own and taking one over. */
import {
  Card,
  Notice,
  Spinner,
  Stack,
  Tabs,
} from "../../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../../frontend/src/admin/shell/useRead";
import BroughtPages from "./BroughtPages";
import PackBusiness from "./PackBusiness";
import TakeBusiness from "./TakeBusiness";
import type { Packages } from "./package-model";
import { usePackageText } from "./package-i18n";

export default function BusinessPackages({
  request,
  sandboxRequest,
  environments,
  manage,
  onRefresh,
  onShow,
}: {
  request: RequestFn;
  sandboxRequest: (environment: string) => RequestFn;
  environments: { id: string; name: string }[];
  manage: boolean;
  /** Reads the sandboxes again after one was made. */
  onRefresh: () => Promise<void>;
  /** Opens the changes of a sandbox. */
  onShow: (environment: string) => void;
}) {
  const { p } = usePackageText();
  const read = useRead<Packages>(request, "/api/business-packages");
  const packages = read.data;
  return (
    <Card title={p("title")} level={2}>
      <Stack gap="4">
        <p>{p("intro")}</p>
        {!!read.error && (
          <Notice tone="danger">{(read.error as Error).message}</Notice>
        )}
        {!packages && !read.error && <Spinner label={p("title")} />}
        {packages?.businesses.map(({ publisher, name, version }) => (
          <p key={`${publisher}/${name}`}>
            {p("known", { publisher, name, version })}
          </p>
        ))}
        {!!packages?.businesses.length && (
          <BroughtPages
            request={request}
            manage={manage}
            mainLocale={packages.mainLocale}
          />
        )}
        {!manage && <Notice tone="warning">{p("denied")}</Notice>}
        {packages && manage && (
          <Tabs
            label={p("title")}
            items={[
              {
                id: "pack",
                label: p("pack"),
                panel: <PackBusiness request={request} packages={packages} />,
              },
              {
                id: "take",
                label: p("take"),
                panel: (
                  <TakeBusiness
                    request={request}
                    sandboxRequest={sandboxRequest}
                    environments={environments}
                    packages={packages}
                    onRefresh={onRefresh}
                    onShow={onShow}
                  />
                ),
              },
            ]}
          />
        )}
      </Stack>
    </Card>
  );
}
