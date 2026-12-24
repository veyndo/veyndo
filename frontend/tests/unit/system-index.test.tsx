/** The developer's system index names modules, owned operations, service states and overlaps from the server's exported answer, in all interface languages. */
import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import capabilities from "../../../fixtures/app-capabilities.json";
import DeveloperWorkspace from "../../../components/apps/ui/admin/developer/DeveloperWorkspace";
import SystemIndex from "../../../components/apps/ui/admin/developer/SystemIndex";
import { useSystemIndexText } from "../../../components/apps/ui/admin/developer/system-index-i18n";
import type {
  Availability,
  ModuleKind,
  OverlapReason,
  ServiceState,
} from "../../../components/apps/ui/admin/developer/system-index-model";
import type { RequestFn } from "../../src/admin/shell/studio-types";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

afterEach(() => localStorage.setItem("rac-locale", "en-GB"));

function show(request: RequestFn) {
  return render(
    <LocaleProvider>
      <SystemIndex request={request} />
    </LocaleProvider>,
  );
}
const answering = () => vi.fn(async (_path: string) => capabilities.index);

it("lists owners with their operations, the caller's access, services and overlaps", async () => {
  const request = answering();
  show(request as RequestFn);
  const engraving = (await screen.findByText("app.engraving")).closest(
    "details",
  )!;
  expect(request).toHaveBeenCalledWith("/api/apps/system-index");
  expect(screen.getByText("Fingerprint aaaaaaaaaaaa")).toBeTruthy();
  const row = (name: string) =>
    screen.getByText(name).closest("li")!.textContent;
  // The server says who may call what; the view adds no rule of its own.
  expect(row("app.engraving.save_rules")).toBe(
    "app.engraving.save_rulesAvailable to youRights: catalog",
  );
  expect(row("app.engraving.rules")).toBe(
    "app.engraving.rulesNot available to you",
  );
  expect(row("checkout.complete")).toContain("Needs approval");
  expect(within(engraving).getByText("Operations: 3")).toBeTruthy();
  const services = screen
    .getByRole("heading", { name: "Services" })
    .closest("section")!;
  expect(
    within(services)
      .getAllByRole("listitem")
      .map((item) => item.textContent),
  ).toEqual(["connectorsSet up", "app.erp_handoffNot set up"]);
  expect(screen.getByRole("heading", { name: "Overlaps (3)" })).toBeTruthy();
  expect(
    screen.getByText("Same app address: GET admin list_entries"),
  ).toBeTruthy();

  fireEvent.change(screen.getByLabelText("Search module or operation"), {
    target: { value: "save_rules" },
  });
  expect(screen.queryByText("checkout.complete")).toBeNull();
  expect(screen.getByText("app.engraving.save_rules")).toBeTruthy();
  fireEvent.change(screen.getByLabelText("Type"), {
    target: { value: "native" },
  });
  expect(screen.getByText("No module matches this search.")).toBeTruthy();
});

it("shows what exists for a need, how far it is from being used and who vouches for it", async () => {
  const slack = capabilities.index.modules.find((m) => m.name === "app.slack")!;
  const stated = {
    ...slack,
    name: "app.own_alerts",
    title: { en: "Own alerts" },
    availability: "inactive",
    license: "MIT",
    origin: { ...slack.origin!, publisher: "own_shop", verified: false },
  };
  const request = vi.fn(async (path: string) =>
    path.includes("need=")
      ? {
          ...capabilities.index,
          modules: path.includes("Slack") ? [slack, stated] : [],
        }
      : capabilities.index,
  );
  show(request as RequestFn);
  await screen.findByText("app.engraving");
  const field = screen.getByLabelText("What should the shop be able to do?");
  const ask = (need: string) => {
    fireEvent.change(field, { target: { value: need } });
    fireEvent.click(screen.getByRole("button", { name: "Find what exists" }));
  };
  ask("Tell the team in Slack");
  expect(
    await screen.findByRole("heading", {
      name: "Entries that meet this need, best match first (2)",
    }),
  ).toBeTruthy();
  expect(request).toHaveBeenLastCalledWith(
    "/api/apps/system-index?need=Tell+the+team+in+Slack",
  );
  const entry = (name: string) => screen.getByText(name).closest("details")!;
  expect(within(entry("app.slack")).getByText("Installable")).toBeTruthy();
  expect(entry("app.slack").textContent).toContain(
    "Notify the team in a Slack channel",
  );
  expect(entry("app.slack").textContent).toMatch(
    /veyndo · Slack Notifications \d+\.\d+\.\d+ · proven/,
  );
  expect(within(entry("app.own_alerts")).getByText("Inactive")).toBeTruthy();
  expect(entry("app.own_alerts").textContent).toMatch(
    /LicenceMIT.*own_shop .* stated by the package, not proven/,
  );
  fireEvent.change(screen.getByLabelText("Availability"), {
    target: { value: "installable" },
  });
  expect(screen.queryByText("app.own_alerts")).toBeNull();

  ask("Wash my car");
  expect(
    await screen.findByText(
      "Neither this shop nor the app catalogue has an entry for this.",
    ),
  ).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Show everything" }));
  fireEvent.change(screen.getByLabelText("Availability"), {
    target: { value: "" },
  });
  expect(await screen.findByText("app.engraving")).toBeTruthy();
});

it("names what another shop offers for a need and opens that offer in its own tab", async () => {
  const offer = {
    name: "shared.offer1",
    id: "offer1",
    version: "1.0.0",
    kind: "app",
    availability: "shared",
    title: { "en-GB": "Gift checklist" },
    description: {},
    publisher: "Workshop North",
    license: "MIT",
    digest: "d".repeat(64),
  };
  const request = vi.fn(async (path: string) => {
    if (path.startsWith("/api/apps/system-index"))
      return path.includes("need=")
        ? { ...capabilities.index, modules: [], shared: [offer] }
        : capabilities.index;
    if (path === "/api/shared-capabilities") return { offers: [], taken: [] };
    if (path === "/api/shared-capabilities/offer1")
      return {
        offer: { ...offer, inputs: {}, languages: null, offeredAt: "" },
        document: {},
      };
    return {};
  }) as RequestFn;
  render(
    <LocaleProvider>
      <DeveloperWorkspace
        workspace="demo"
        request={request}
        environments={[]}
        role="editor"
        rights={["apps.read"]}
        sandboxRequest={() => request}
        onRefresh={async () => {}}
        onFlows={() => {}}
      />
    </LocaleProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "System" }));
  fireEvent.change(
    await screen.findByLabelText("What should the shop be able to do?"),
    { target: { value: "Pack gifts" } },
  );
  fireEvent.click(screen.getByRole("button", { name: "Find what exists" }));
  expect(
    await screen.findByRole("heading", { name: "Offered by other shops (1)" }),
  ).toBeTruthy();
  expect(screen.getByText(/Nothing in this shop meets the need/)).toBeTruthy();
  fireEvent.click(
    screen.getByRole("button", { name: "Look at it: Gift checklist" }),
  );
  expect(
    await screen.findByRole("heading", { name: "Gift checklist" }),
  ).toBeTruthy();
  expect(
    screen.getByRole("button", { name: "Shared" }).getAttribute("aria-pressed"),
  ).toBe("true");
});

it("opens the offer a verdict named in the address and forgets the address", async () => {
  history.replaceState(null, "", "?capability=offer1#merchant");
  const request = vi.fn(async (path: string) =>
    path === "/api/shared-capabilities"
      ? { offers: [], taken: [] }
      : Promise.reject(new Error("This capability is not offered")),
  ) as RequestFn;
  render(
    <LocaleProvider>
      <DeveloperWorkspace
        workspace="demo"
        request={request}
        environments={[]}
        role="editor"
        rights={["apps.read"]}
        sandboxRequest={() => request}
        onRefresh={async () => {}}
        onFlows={() => {}}
      />
    </LocaleProvider>,
  );
  expect(
    await screen.findByText("This capability is not offered"),
  ).toBeTruthy();
  expect(location.search).toBe("");
  history.replaceState(null, "", "/");
});

it("opens from the developer area for whoever may read apps", async () => {
  const request = vi.fn(async (path: string) =>
    path === "/api/apps/system-index" ? capabilities.index : {},
  ) as RequestFn;
  const workspace = (rights: string[]) => (
    <LocaleProvider>
      <DeveloperWorkspace
        workspace="demo"
        request={request}
        environments={[]}
        role="editor"
        rights={rights}
        sandboxRequest={() => request}
        onRefresh={async () => {}}
        onFlows={() => {}}
      />
    </LocaleProvider>
  );
  const view = render(workspace(["catalog"]));
  expect(screen.queryByRole("button", { name: "System" })).toBeNull();
  view.rerender(workspace(["apps.read"]));
  fireEvent.click(screen.getByRole("button", { name: "System" }));
  expect(await screen.findByText("app.engraving")).toBeTruthy();
});

it("names a failed read and reads again on request", async () => {
  let fail = true;
  const request = vi.fn(async () => {
    if (fail) throw new Error("No access to this shop");
    return capabilities.index;
  });
  show(request as RequestFn);
  expect((await screen.findByRole("alert")).textContent).toContain(
    "No access to this shop",
  );
  fail = false;
  fireEvent.click(screen.getByRole("button", { name: "Try again" }));
  expect(await screen.findByText("app.engraving")).toBeTruthy();
});

it("has its own words for every value the server can send, in all four languages", () => {
  const { reasons, kinds, states, availabilities } = capabilities.vocabulary;
  const gaps = capabilities.inventory.apps.flatMap((app) => app.unmappedGaps);
  const seen: string[][] = [];
  function Words() {
    const text = useSystemIndexText();
    seen.push([
      ...reasons.map((r) => text.reason(r as OverlapReason, "x")),
      ...kinds.map((k) => text.kind(k as ModuleKind)),
      ...states.map((s) => text.state(s as ServiceState)),
      ...availabilities.map((a) => text.availability(a as Availability)),
      ...text.gapLines(gaps),
    ]);
    return null;
  }
  for (const locale of ["en-GB", "de-DE", "fr-FR", "es-ES"]) {
    localStorage.setItem("rac-locale", locale);
    render(
      <LocaleProvider>
        <Words />
      </LocaleProvider>,
    ).unmount();
  }
  expect(seen).toHaveLength(4);
  for (const words of seen) {
    expect(new Set(words).size).toBe(words.length);
    expect(words.join(" ")).not.toMatch(
      /undefined|[a-z]_[a-z]+:|[a-z]_[a-z]+$/,
    );
  }
  // The languages differ wherever a sentence is shown.
  expect(new Set(seen.map((words) => words[5])).size).toBe(4);
});
