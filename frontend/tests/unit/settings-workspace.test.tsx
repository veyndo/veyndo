/** Settings regressions cover real scoped saves, locale draft retention, navigation guards and read-only access. */
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import SettingsWorkspace from "../../../components/shop/ui/admin/settings/SettingsWorkspace";
import MasterDataSettings from "../../../components/shop/ui/admin/settings/MasterDataSettings";
const initial = {
  revision: 3,
  data: {
    name: "Unit shop",
    address: "Synthetic street",
    taxId: "FIXTURE",
    email: "",
    phoneNumber: "",
    website: "",
    registrationNumber: "",
    bankName: "",
    iban: "",
    bic: "",
  },
};
function api() {
  let record = structuredClone(initial);
  return vi.fn(async (path: string, body?: any, method?: string) => {
    if (path === "/store-api/countries")
      return {
        countries: [],
        enabled: ["DE"],
        mainLocale: "en-GB",
        locales: ["en-GB", "de-DE", "fr-FR", "es-ES"],
        revision: 2,
      };
    if (path === "/api/merchant/commerce")
      return {
        revision: 2,
        data: {
          countries: ["DE"],
          taxes: [{ id: "standard", rates: { DE: 19 } }],
          shipping: [],
          payments: [],
        },
      };
    if (method === "PUT") {
      record = { ...body, revision: body.revision + 1 };
      return { saved: true, revision: record.revision };
    }
    return structuredClone(record);
  });
}
const props = {
  rights: ["settings.write"],
  onConnections: vi.fn(),
  onTeam: vi.fn(),
  onAutomation: vi.fn(),
};
it("saves one complete master record, then uses the returned revision for the next edit", async () => {
  const request = api(),
    user = userEvent.setup();
  render(<SettingsWorkspace {...props} request={request} />, {
    wrapper: LocaleProvider,
  });
  expect(await screen.findByDisplayValue("Unit shop")).toBeVisible();
  expect(screen.getByRole("button", { name: "Save changes" })).toBeDisabled();
  await user.type(
    screen.getByLabelText("Email", { exact: true }),
    "support@example.test",
  );
  await user.click(screen.getByRole("button", { name: "Save changes" }));
  await waitFor(() =>
    expect(screen.getByRole("status")).toHaveTextContent("Changes saved"),
  );
  expect(request).toHaveBeenCalledWith(
    "/api/settings/master-data",
    expect.objectContaining({
      revision: 3,
      data: expect.objectContaining({
        email: "support@example.test",
        taxId: "FIXTURE",
      }),
    }),
    "PUT",
  );
  await user.type(screen.getByLabelText("Phone number"), "123");
  await user.click(screen.getByRole("button", { name: "Save changes" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/settings/master-data",
      expect.objectContaining({ revision: 4 }),
      "PUT",
    ),
  );
});
it("requires explicit discard before switching settings with a dirty draft", async () => {
  const user = userEvent.setup(),
    request = api();
  render(<SettingsWorkspace {...props} request={request} />, {
    wrapper: LocaleProvider,
  });
  await screen.findByDisplayValue("Unit shop");
  await user.type(screen.getByLabelText("Name", { exact: true }), " edited");
  await user.click(screen.getByRole("button", { name: /Countries/ }));
  expect(screen.getByRole("alert")).toHaveTextContent("unsaved changes");
  expect(screen.getByLabelText("Name", { exact: true })).toHaveValue(
    "Unit shop edited",
  );
  await user.click(screen.getByRole("button", { name: "Keep editing" }));
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: /Countries/ }));
  await user.click(
    screen.getByRole("button", { name: "Discard and continue" }),
  );
  expect(
    await screen.findByRole("heading", { name: "Countries & regions" }),
  ).toBeVisible();
  expect(
    screen.queryByLabelText("Name", { exact: true }),
  ).not.toBeInTheDocument();
});
it("keeps an edited draft when the locale transport changes and reports revision conflicts without erasing it", async () => {
  const request = api(),
    current = vi.fn(async () => {
      throw Error("Receipt settings changed");
    }),
    user = userEvent.setup();
  const view = (r: any) => (
    <LocaleProvider>
      <MasterDataSettings request={r} canWrite={true} />
    </LocaleProvider>
  );
  const { rerender } = render(view(request));
  await screen.findByDisplayValue("Unit shop");
  await user.type(screen.getByLabelText("Name", { exact: true }), " edited");
  rerender(view(current));
  expect(screen.getByLabelText("Name", { exact: true })).toHaveValue(
    "Unit shop edited",
  );
  expect(current).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "Save changes" }));
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Receipt settings changed",
  );
  expect(screen.getByLabelText("Name", { exact: true })).toHaveValue(
    "Unit shop edited",
  );
});
it("shows master data without offering writes to a read-only teammate", async () => {
  render(<MasterDataSettings request={api()} canWrite={false} />, {
    wrapper: LocaleProvider,
  });
  expect(await screen.findByDisplayValue("Unit shop")).toBeDisabled();
  expect(
    screen.queryByRole("button", { name: "Save changes" }),
  ).not.toBeInTheDocument();
  expect(screen.getByRole("status")).toHaveTextContent("Read-only access");
});
it.each([
  ["de-DE", "Länder"],
  ["en-GB", "Countries"],
  ["fr-FR", "Pays"],
  ["es-ES", "Países"],
])(
  "translates the countries navigation and panel in %s",
  async (locale, label) => {
    localStorage.setItem("rac-locale", locale);
    render(<SettingsWorkspace {...props} request={api()} />, {
      wrapper: LocaleProvider,
    });
    await screen.findByDisplayValue("Unit shop");
    await userEvent
      .setup()
      .click(screen.getByRole("button", { name: new RegExp(label) }));
    expect(
      await screen.findByRole("heading", { name: new RegExp(label), level: 2 }),
    ).toBeVisible();
    expect(
      screen.queryByText("countries", { exact: true }),
    ).not.toBeInTheDocument();
  },
);

it("orders settings by setup task, searches navigation and hides ungranted connected areas", async () => {
  const user = userEvent.setup();
  render(
    <SettingsWorkspace
      {...props}
      rights={["settings.read"]}
      request={api()}
      onChannels={vi.fn()}
      onApps={vi.fn()}
    />,
    { wrapper: LocaleProvider },
  );
  await screen.findByDisplayValue("Unit shop");
  const navigation = screen.getByRole("navigation", { name: "Settings" });
  const labels = Array.from(navigation.querySelectorAll("button strong")).map(
    (n) => n.textContent,
  );
  expect(labels).toEqual([
    "Company details",
    "Legal & privacy",
    "Languages",
    "Countries",
    "Currencies",
    "Tax management",
    "Shipping method",
    "Payment method",
    "Customer groups",
    "Company purchasing",
  ]);
  expect(labels).not.toContain("Apps");
  await user.type(
    screen.getByRole("searchbox", { name: "Find a setting" }),
    "currenc",
  );
  expect(navigation.querySelectorAll("button")).toHaveLength(1);
  expect(navigation).toHaveTextContent("Currencies");
  await user.clear(screen.getByRole("searchbox", { name: "Find a setting" }));
  await user.type(
    screen.getByRole("searchbox", { name: "Find a setting" }),
    "not-a-setting",
  );
  expect(navigation).toHaveTextContent("No matching settings");
});

it("hides uninstalled purchasing for a direct settings link without loading its configuration", async () => {
  const full = api();
  const request = vi.fn(async (path: string) =>
    path === "/api/auth/access" ? { disabledModules: ["b2b"] } : full(path),
  );
  const url = window.location.href;
  history.replaceState(null, "", "?settings=b2b");
  try {
    render(<SettingsWorkspace {...props} request={request} />, {
      wrapper: LocaleProvider,
    });
    expect(await screen.findByDisplayValue("Unit shop")).toBeVisible();
    expect(screen.queryByText("Company purchasing")).toBeNull();
    expect(request.mock.calls.some(([p]) => p.startsWith("/api/b2b/"))).toBe(
      false,
    );
  } finally {
    history.replaceState(null, "", url);
  }
});

it("loads company purchasing for an installed project on a direct settings link", async () => {
  const request = api();
  const url = window.location.href;
  history.replaceState(null, "", "?settings=b2b");
  try {
    render(<SettingsWorkspace {...props} request={request} />, {
      wrapper: LocaleProvider,
    });
    expect(
      await screen.findByRole("heading", { name: "Company purchasing" }),
    ).toBeVisible();
    expect(screen.getAllByRole("checkbox")).toHaveLength(7);
  } finally {
    history.replaceState(null, "", url);
  }
});
