/** Package consent shows native upgrade admission and cannot activate a blocked proposal. */
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import AppConsent from "../../../components/apps/ui/admin/apps/AppConsent";
import { LocaleProvider, LocaleScope } from "../../src/shared/i18n/i18n";
import { responseError } from "../../src/shared/i18n/errors-i18n";
import AppUpgradeReport from "../../../components/apps/ui/admin/apps/AppUpgradeReport";
import AppUpgradeCheck from "../../../components/apps/ui/admin/developer/AppUpgradeCheck";
it("blocks installation when the native data migration preflight fails", async () => {
  const install = vi.fn();
  const request = vi.fn().mockResolvedValue({
    app: "test",
    name: { "en-GB": "Test" },
    version: "1.1.0",
    digest: "abc",
    permissions: ["data.read"],
    added: [],
    previousVersion: "1.0.0",
    upgrade: {
      ready: false,
      migrationRequired: true,
      migrationSteps: 0,
      models: [{ name: "entries", records: 2 }],
      issue: { detail: "Migration integer conversion failed" },
    },
  });
  render(
    <LocaleProvider>
      <AppConsent
        app="test"
        request={request}
        onCancel={() => {}}
        onInstall={install}
      />
    </LocaleProvider>,
  );
  expect(await screen.findByRole("button", { name: "Upgrade" })).toBeDisabled();
  expect(screen.getByRole("alert")).toHaveTextContent(
    "Migration integer conversion failed",
  );
  expect(install).not.toHaveBeenCalled();
});
it("hides a ready consent immediately when the current account request changes", async () => {
  const review = {
    app: "test",
    name: { "en-GB": "Test" },
    version: "1.1.0",
    digest: "abc",
    permissions: [],
    added: [],
    previousVersion: "1.0.0",
    upgrade: {
      ready: true,
      migrationRequired: false,
      migrationSteps: 0,
      models: [],
      issue: null,
    },
  };
  const first = vi.fn().mockResolvedValue(review),
    second = vi.fn().mockReturnValue(new Promise(() => {}));
  const view = (request: any) => (
    <LocaleProvider>
      <AppConsent
        app="test"
        request={request}
        onCancel={() => {}}
        onInstall={vi.fn()}
      />
    </LocaleProvider>
  );
  const ui = render(view(first));
  expect(await screen.findByText("Ready for installation")).toBeVisible();
  ui.rerender(view(second));
  expect(screen.queryByText("Ready for installation")).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Install" })).toBeDisabled();
});
it("inspects only the selected immutable build and fences a changed stage", async () => {
  const request = vi.fn().mockResolvedValue({
    upgrade: {
      ready: true,
      migrationRequired: false,
      migrationSteps: 0,
      models: [],
      issue: null,
    },
  });
  const build = {
    environment: "stage_a",
    digest: "abc",
    manifest: { id: "test" },
  } as any;
  const install = vi.fn();
  const view = (b: any) => (
    <LocaleProvider>
      <AppUpgradeCheck
        build={b}
        request={request}
        disabled={false}
        install={{ label: "Install checked build", run: install }}
      />
    </LocaleProvider>
  );
  const ui = render(view(build));
  expect(
    screen.queryByRole("button", { name: "Install checked build" }),
  ).not.toBeInTheDocument();
  fireEvent.click(
    screen.getByRole("button", { name: "Check before installing" }),
  );
  expect(await screen.findByText("Ready for installation")).toBeVisible();
  fireEvent.click(
    screen.getByRole("button", { name: "Install checked build" }),
  );
  expect(install).toHaveBeenCalledOnce();
  expect(request).toHaveBeenCalledWith("/api/apps/review", {
    manifest: build.manifest,
    environment: "stage_a",
  });
  ui.rerender(view({ ...build, environment: "stage_b" }));
  expect(screen.queryByText("Ready for installation")).not.toBeInTheDocument();
  expect(
    screen.queryByRole("button", { name: "Install checked build" }),
  ).not.toBeInTheDocument();
});
const swap = {
  capability: "fixture.rates",
  consumer: "rates_ui",
  kind: "type_changed",
  subject: "output.feeMinor",
  from: "integer",
  to: "string",
  reason: "'output.feeMinor' type changed: integer -> string",
  fromVersion: "1.2.0",
  toVersion: "1.3.0",
  announced: false,
};
const report = (breaks: (typeof swap)[], issue: object | null = null) => ({
  ready: !issue,
  migrationRequired: false,
  migrationSteps: 0,
  models: [],
  breaks,
  issue,
});
it("lists what an incompatible version breaks, for whom and between which versions", () => {
  render(
    <LocaleScope locale="de-DE">
      <AppUpgradeReport
        report={report(
          [
            swap,
            {
              ...swap,
              consumer: null as unknown as string,
              capability: "app.rates.import_rate",
              kind: "approval_removed",
              subject: "import_rate",
              announced: true,
            },
            {
              ...swap,
              kind: "future_rule",
              subject: "x",
              reason: "Server sentence",
            },
          ],
          {
            kind: "conflict",
            pointer: "/contract/provides",
            detail: "Incompatible changes need a new major version: …",
          },
        )}
      />
    </LocaleScope>,
  );
  const refused = screen.getByRole("list", {
    name: "Was nicht mehr funktionieren würde",
  });
  expect(refused).toHaveTextContent(
    "output.feeMinor ändert den Typ von integer zu string.",
  );
  expect(refused).toHaveTextContent(
    "fixture.rates 1.2.0 → 1.3.0 · genutzt von rates_ui",
  );
  // A rule this Studio does not know yet still explains itself.
  expect(refused).toHaveTextContent("Server sentence");
  expect(refused).not.toHaveTextContent("import_rate");
  const announced = screen.getByRole("list", {
    name: "Durch die neue Hauptversion geändert",
  });
  expect(announced).toHaveTextContent(
    "import_rate läuft ohne die bisher nötige Freigabe.",
  );
  expect(announced).not.toHaveTextContent("genutzt von");
});
it("shows the reasons in App Studio and withholds the installation of an incompatible build", async () => {
  const request = vi.fn().mockResolvedValue({
    upgrade: report([swap], {
      kind: "conflict",
      pointer: "/manifest/version",
      detail: swap.reason,
    }),
  });
  render(
    <LocaleScope locale="en-GB">
      <AppUpgradeCheck
        build={{ environment: "stage_a", digest: "abc", manifest: {} } as any}
        request={request}
        disabled={false}
        install={{ label: "Install checked build", run: vi.fn() }}
      />
    </LocaleScope>,
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Check before installing" }),
  );
  expect(
    await screen.findByRole("list", { name: "What would stop working" }),
  ).toHaveTextContent(
    "output.feeMinor changes its type from integer to string.",
  );
  expect(screen.getByRole("alert")).toHaveTextContent("new major version");
  expect(
    screen.queryByRole("button", { name: "Install checked build" }),
  ).not.toBeInTheDocument();
});
it("shows no compatibility section for a version without incompatible changes", () => {
  render(
    <LocaleScope locale="en-GB">
      <AppUpgradeReport report={report([])} />
    </LocaleScope>,
  );
  expect(screen.getByText("Ready for installation")).toBeVisible();
  expect(screen.queryByRole("list")).not.toBeInTheDocument();
});
it("explains a refused version or provider instead of asking for a refresh", () => {
  const detail = "Incompatible changes need a new major version: a: b";
  const text = (pointer: string, kind = "conflict") =>
    responseError(detail, 409, { pointer, kind }).message;
  expect(text("/manifest/version")).toContain("new major version");
  expect(text("/contract/provides")).toContain("Another active app depends");
  expect(text("/contract/consumes")).toContain("no active app provides");
  // The pointer alone does not decide: a revision conflict keeps its own guidance.
  expect(text("/manifest/version", "revision_conflict")).toBe(
    "The data has changed. Refresh and review before trying again.",
  );
});
