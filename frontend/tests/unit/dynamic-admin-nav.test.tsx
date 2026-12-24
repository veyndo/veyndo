/** The visible Studio sidebar follows the shop's active business models and the member's rights, through the registry alone. */
import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { StudioContext } from "../../src/admin/shell/StudioContext";
import StudioHeader from "../../src/admin/shell/StudioHeader";
import StudioSidebar from "../../src/admin/shell/StudioSidebar";
import {
  useStudioNavigation,
  type Tab,
} from "../../src/admin/shell/navigation";
import { useEntityNavigation } from "../../src/admin/shell/useEntityNavigation";
import { firstStudioEntry } from "../../src/admin/shell/permissions";
import { studioRegistry } from "../../src/admin/shell/registry/first-party";

const owner = [
  ...new Set(
    studioRegistry.routes.flatMap((route) => [
      ...route.rights.any,
      ...(route.rights.all ?? []),
    ]),
  ),
];
// The read rights a viewer holds without explicit grants (components/identity/src/domain/permissions.rs).
const viewer = [
  "catalog.read",
  "orders.read",
  "payments.read",
  "settings.read",
  "knowledge.read",
  "overview.read",
  "assistant.use",
  "automation.read",
  "channels.read",
  "environments.read",
  "apps.read",
];
const withoutPayments = [
  "catalog.read",
  "orders.read",
  "customers.read",
  "customers.pii",
];

const selectTab = vi.fn();
function Sidebar(props: {
  access: string[];
  commitments: string[];
  tab?: Tab;
  view?: string;
  ready?: boolean;
  version?: string;
}) {
  const { tabLabel } = useStudioNavigation();
  const studio = {
    access: props.access,
    activeCommitments: props.commitments,
    navigationReady: props.ready ?? true,
    tab: props.tab ?? "workspace",
    view: props.view,
    tabLabel,
    selectTab,
    setMenu: () => {},
    setAppSurface: () => {},
    t: (key: string) => (key === "studio" ? "Veyndo Studio" : key),
    workspaceName: "Shop",
    conversations: [],
    serverVersion: props.version ?? "",
  } as never;
  return (
    <StudioContext.Provider value={studio}>
      <StudioSidebar />
    </StudioContext.Provider>
  );
}
function show(props: Parameters<typeof Sidebar>[0]) {
  const view = render(
    <LocaleProvider>
      <Sidebar {...props} />
    </LocaleProvider>,
  );
  const nav = within(view.container).getByRole("navigation", {
    name: "Veyndo Studio",
  });
  const groups = [...nav.querySelectorAll(".sidebar-nav-group")].map(
    (group) => [
      group.querySelector(".sidebar-group-label")!.textContent,
      [...group.querySelectorAll("button")].map((b) => b.textContent),
    ],
  );
  view.unmount();
  return groups as [string, string[]][];
}
const first = (access: string[], commitments: string[]) => {
  const [label, entries] = show({ access, commitments })[0]!;
  expect(label).toBe("Your business");
  return entries;
};

beforeEach(() => {
  selectTab.mockClear();
  localStorage.setItem("rac-locale", "en-GB");
});

describe("StudioHeader", () => {
  it("keeps the full name of the chosen sandbox within reach", () => {
    const names = ["Live shop", "Home page test before Christmas"];
    const studio = {
      access: ["environments.read"],
      auth: { active: true },
      copilot: {},
      environment: "e1",
      environments: names.map((name, i) => ({ id: `e${i}`, name })),
      t: String,
      w: String,
      x: String,
      tabLabel: () => "Shop today",
    } as never;
    render(
      <LocaleProvider>
        <StudioContext.Provider value={studio}>
          <StudioHeader />
        </StudioContext.Provider>
      </LocaleProvider>,
    );
    expect(
      screen.getByRole("combobox", { name: "environments" }),
    ).toHaveAttribute("title", names[1]);
  });
});

describe("StudioSidebar", () => {
  it("states the version the server runs next to its source", () => {
    const source = (version?: string) => {
      const view = render(
        <LocaleProvider>
          <Sidebar access={owner} commitments={[]} version={version} />
        </LocaleProvider>,
      );
      const text = within(view.container).getByRole("link", {
        name: /^source/,
      }).textContent;
      view.unmount();
      return text;
    };
    expect(source("0.6.1")).toBe("sourcev0.6.1");
    expect(source()).toBe("source");
  });

  it("shows the four fixed groups and no business group while no model is active", () => {
    expect(show({ access: owner, commitments: [] })).toEqual([
      [
        "Intelligence",
        [
          "My workspace",
          "Set up your shop",
          "Assistant",
          "Shop today",
          "Shop intelligence",
          "Agent commerce",
        ],
      ],
      [
        "Commerce",
        [
          "Products",
          "Import centre",
          "Orders",
          "Agent payments",
          "Business Models",
          "Customers",
          "Personal agents",
          "Point of sale",
          "Payments",
        ],
      ],
      [
        "Experiences",
        [
          "Shop design",
          "Storyfronts",
          "Sales channels",
          "Rules & flows",
          "Apps",
        ],
      ],
      [
        "Workspace",
        [
          "Developers",
          "Staging & releases",
          "Shop health",
          "Team & access",
          "Mandates & budgets",
          "Settings",
        ],
      ],
    ]);
  });

  it("puts the objects of each business first, in one stable order for a hybrid", () => {
    expect(first(owner, ["deliver"])).toEqual([
      "Products",
      "Orders",
      "Customers",
      "Import centre",
      "Sales channels",
    ]);
    expect(first(owner, ["loan_and_return"])).toEqual([
      "Machines & reservations",
      "Staff tasks",
      "Orders",
      "Customers",
    ]);
    expect(first(owner, ["meter_usage"])).toEqual([
      "Meters & usage",
      "Customers",
      "Payments",
    ]);
    expect(first(owner, ["split_settlement", "deliver"])).toEqual([
      "Products",
      "Traders & payouts",
      "Orders",
      "Customers",
      "Payments",
      "Import centre",
      "Sales channels",
    ]);
    const hybrid = [
      "Products",
      "Machines & reservations",
      "Meters & usage",
      "Staff tasks",
      "Orders",
      "Customers",
      "Payments",
      "Import centre",
      "Sales channels",
    ];
    expect(first(owner, ["meter_usage", "loan_and_return", "deliver"])).toEqual(
      hybrid,
    );
    expect(first(owner, ["deliver", "loan_and_return", "meter_usage"])).toEqual(
      hybrid,
    );
  });

  it("leaves out what the member's rights do not open", () => {
    expect(first(viewer, ["meter_usage"])).toEqual([
      "Meters & usage",
      "Payments",
    ]);
    expect(first(withoutPayments, ["meter_usage"])).toEqual([
      "Meters & usage",
      "Customers",
    ]);
    expect(first(withoutPayments, ["deliver", "split_settlement"])).toEqual([
      "Products",
      "Orders",
      "Customers",
      "Import centre",
    ]);
    // A role with settings only may open the workspace, but no records of the business.
    expect(
      show({
        access: ["settings.read"],
        commitments: ["loan_and_return"],
      })[0]![0],
    ).not.toBe("Your business");
  });

  it("opens a view, marks the open one and waits for the shop's models before listing anything", () => {
    const { container, rerender } = render(
      <LocaleProvider>
        <Sidebar
          access={owner}
          commitments={["loan_and_return"]}
          tab="modularCommerce"
          view="reservations"
        />
      </LocaleProvider>,
    );
    const current = () =>
      [...container.querySelectorAll('[aria-current="page"]')].map(
        (entry) => entry.textContent,
      );
    expect(current()).toEqual(["Machines & reservations"]);
    fireEvent.click(
      screen.getByRole("button", { name: "Machines & reservations" }),
    );
    expect(selectTab).toHaveBeenLastCalledWith(
      "modularCommerce",
      "reservations",
    );
    fireEvent.click(screen.getByRole("button", { name: "Business Models" }));
    expect(selectTab).toHaveBeenLastCalledWith("modularCommerce", undefined);
    // A linked view that no active model lists belongs to the workspace entry.
    rerender(
      <LocaleProvider>
        <Sidebar
          access={owner}
          commitments={[]}
          tab="modularCommerce"
          view="reservations"
        />
      </LocaleProvider>,
    );
    expect(current()).toEqual(["Business Models"]);
    rerender(
      <LocaleProvider>
        <Sidebar access={owner} commitments={[]} ready={false} />
      </LocaleProvider>,
    );
    expect(container.querySelector(".sidebar-nav-group")).toBeNull();
  });
});

it("lands a member on the first entry of the business the rights open", () => {
  expect(firstStudioEntry(viewer, ["loan_and_return"])).toMatchObject({
    id: "modularCommerce",
    view: "reservations",
  });
  expect(firstStudioEntry(["settings.read"], ["loan_and_return"])?.id).toBe(
    firstStudioEntry(["settings.read"])?.id,
  );
});

it("keeps the open business view in the address and drops one the area does not have", () => {
  history.replaceState(null, "", "/?studio=modularCommerce&view=metering");
  const { result } = renderHook(() =>
    useEntityNavigation("live", ["workspace", "modularCommerce", "orders"]),
  );
  expect([result.current.tab, result.current.view]).toEqual([
    "modularCommerce",
    "metering",
  ]);
  act(() => result.current.openEntity("orders", "o-1"));
  expect(result.current.view).toBeUndefined();
  expect(new URL(location.href).searchParams.has("view")).toBe(false);
  act(() => result.current.entityBack());
  expect(new URL(location.href).searchParams.get("view")).toBe("metering");
  act(() => result.current.selectTab("orders", "metering"));
  expect(result.current.view).toBeUndefined();
  history.replaceState(null, "", "/?studio=modularCommerce&view=unknown");
  act(() => window.dispatchEvent(new PopStateEvent("popstate")));
  expect([result.current.tab, result.current.view]).toEqual([
    "modularCommerce",
    undefined,
  ]);
  history.replaceState(null, "", "/");
});
