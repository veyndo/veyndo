/** Extensibility console: bulk exports start, cancel and download through the shop's credentials; custom types are defined with one content language, listed beside app types and deleted. */
import { QueryProvider } from "../../src/kit/query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { StudioContext } from "../../src/admin/shell/StudioContext";
import type { StudioController } from "../../src/admin/shell/useStudioController";
import { LocaleScope } from "../../src/shared/i18n/i18n";
import BulkExports from "../../../components/studio/ui/admin/extensibility/BulkExports";
import CustomTypes from "../../../components/studio/ui/admin/extensibility/CustomTypes";
import extension from "../../../components/studio/ui/admin/extensibility/studio-extension";

const download = vi.hoisted(() => vi.fn(async () => undefined));
vi.mock("../../src/shared/api/download", () => ({ downloadFile: download }));

beforeEach(() => download.mockClear());

function view(
  children: React.ReactNode,
  request: (...args: any[]) => Promise<any>,
  access: string[],
) {
  const context = {
    request,
    workspace: "shop",
    environment: "",
    token: "session-token",
    access,
  } as unknown as StudioController;
  return render(
    <QueryProvider scope="extensibility-test">
      <LocaleScope locale="en-GB">
        <StudioContext.Provider value={context}>
          {children}
        </StudioContext.Provider>
      </LocaleScope>
    </QueryProvider>,
  );
}

it("registers both console sections in the developer console", () => {
  expect((extension.contributions ?? []).map((c) => c.id)).toEqual([
    "extensibility.exports",
    "extensibility.custom-types",
  ]);
});

it("starts a CSV customer export, cancels a running one and downloads a completed file", async () => {
  const user = userEvent.setup();
  const request = vi.fn(async (path: string, _body?: any, method?: string) => {
    if (path === "/api/merchant/exports" && method === "POST") return {};
    if (path === "/api/merchant/exports")
      return {
        elements: [
          {
            id: "run-1",
            resource: "orders",
            format: "ndjson",
            state: "running",
            rowsWritten: 40,
            error: null,
            createdAt: "2026-12-01T10:00:00Z",
            download: null,
          },
          {
            id: "done-1",
            resource: "products",
            format: "csv",
            state: "completed",
            rowsWritten: 12,
            error: "2 rows skipped",
            createdAt: "2026-12-01T09:00:00Z",
            download: "/api/merchant/exports/done-1/file",
          },
        ],
      };
    if (path === "/api/merchant/exports/run-1/cancel")
      throw new Error("already finished");
    throw new Error(`unexpected ${path}`);
  });
  view(<BulkExports />, request, ["developer.read"]);
  expect(await screen.findByText("2 rows skipped")).toBeTruthy();
  expect(screen.getByText(/40 rows/)).toBeTruthy();

  await user.selectOptions(screen.getByLabelText("Data"), "customers");
  await user.selectOptions(screen.getByLabelText("Format"), "csv");
  await user.click(screen.getByRole("button", { name: "Start export" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/exports",
      { resource: "customers", format: "csv" },
      "POST",
    ),
  );

  await user.click(screen.getByRole("button", { name: "Cancel" }));
  expect(await screen.findByText("already finished")).toBeTruthy();

  await user.click(screen.getByRole("button", { name: "Download" }));
  await waitFor(() =>
    expect(download).toHaveBeenCalledWith("/api/merchant/exports/done-1/file", {
      Authorization: "Bearer session-token",
      "x-tenant": "shop",
    }),
  );
});

const types = {
  mainLocale: "en-GB",
  locales: ["en-GB", "de-DE"],
  types: [
    {
      id: "warranty",
      revision: 4,
      resources: ["product", "order"],
      definition: {
        label: { "en-GB": "Warranty" },
        fields: [{ name: "years" }],
      },
    },
    {
      id: "unnamed",
      revision: 1,
      resources: ["customer"],
      definition: { label: {}, fields: [] },
    },
  ],
  appTypes: [
    {
      id: "engraving",
      source: "engraving-app",
      revision: 1,
      resources: ["line-item"],
      definition: { label: {}, fields: [] },
    },
  ],
};

it("defines a custom type with an indexed choice field and a translatable text, then deletes a type", async () => {
  const user = userEvent.setup();
  const request = vi.fn(async (path: string, _body?: any, method?: string) => {
    if (path === "/api/merchant/custom-types" && method === "POST") return {};
    if (path === "/api/merchant/custom-types") return types;
    if (method === "DELETE") throw new Error("type in use");
    throw new Error(`unexpected ${path}`);
  });
  view(<CustomTypes />, request, ["developer.read", "developer.manage"]);
  expect(await screen.findByText("Warranty")).toBeTruthy();
  expect(screen.getAllByText("unnamed").length).toBeGreaterThan(0);
  expect(screen.getByText("Defined by apps")).toBeTruthy();
  expect(screen.getByText("engraving-app")).toBeTruthy();

  await user.type(screen.getByLabelText("Type ID"), "care");
  await user.type(screen.getByLabelText("Type name"), "Care");
  await user.click(screen.getByRole("checkbox", { name: "Order" }));
  await user.click(screen.getByRole("checkbox", { name: "Product" }));

  await user.type(screen.getByLabelText("Field key"), "level");
  await user.type(screen.getByLabelText("Field label"), "Level");
  await user.selectOptions(screen.getByLabelText("Kind"), "enum");
  await user.type(
    screen.getByLabelText("Choices (comma separated)"),
    "low, high,",
  );
  await user.click(screen.getByRole("checkbox", { name: "Required" }));
  await user.click(
    screen.getByRole("checkbox", { name: "Searchable and filterable" }),
  );
  await user.click(screen.getByRole("checkbox", { name: "Storefront filter" }));

  await user.click(screen.getByRole("button", { name: "Add field" }));
  const keys = screen.getAllByLabelText("Field key");
  await user.type(keys[1], "notes");
  await user.type(screen.getAllByLabelText("Field label")[1], "Notes");
  await user.selectOptions(screen.getAllByLabelText("Kind")[1], "text");
  await user.click(screen.getByRole("button", { name: "Add field" }));
  await user.click(screen.getAllByRole("button", { name: "Remove field" })[2]);
  expect(screen.getAllByLabelText("Field key")).toHaveLength(2);

  await user.click(screen.getByRole("button", { name: "Save type" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/custom-types",
      {
        source: "studio",
        definition: {
          id: "care",
          resources: ["product"],
          label: { "en-GB": "Care" },
          fields: [
            {
              name: "level",
              kind: "enum",
              label: { "en-GB": "Level" },
              required: true,
              localized: false,
              indexed: true,
              public: true,
              values: ["low", "high"],
            },
            {
              name: "notes",
              kind: "text",
              label: { "en-GB": "Notes" },
              required: false,
              localized: true,
              indexed: false,
              public: false,
            },
          ],
        },
      },
      "POST",
    ),
  );

  await user.click(screen.getAllByRole("button", { name: "Delete type" })[0]);
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/custom-types/warranty?revision=4",
      undefined,
      "DELETE",
    ),
  );
  expect(await screen.findByText("type in use")).toBeTruthy();
});

it("shows custom types read-only without developer.manage", async () => {
  const request = vi.fn(async () => types);
  view(<CustomTypes />, request, ["developer.read"]);
  expect(
    await screen.findByText("Defining types requires developer.manage."),
  ).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Delete type" })).toBeNull();
});
