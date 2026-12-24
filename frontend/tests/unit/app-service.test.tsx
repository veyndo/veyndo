/** Service apps in the Studio: the operator's approval is visible per version, and only an approved sandbox service can be called with schema-shaped input. */
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import AppProposalTest from "../../../components/apps/ui/admin/developer/AppProposalTest";
import AppVersions from "../../../components/apps/ui/admin/developer/AppVersions";
import { importedManifest } from "../../../components/apps/ui/admin/developer/app-import";
import { compile } from "../../../components/apps/ui/admin/developer/app-model";
import {
  parsedInput,
  sampleInput,
} from "../../../components/apps/ui/admin/developer/service-input";
import {
  useAppStudio,
  type AppStudio,
  type Build,
  type ServiceReport,
} from "../../../components/apps/ui/admin/developer/useAppStudio";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import type { Manifest } from "../../src/shared/apps/native/types";
import integration from "../../../extensions/apps/assistant-examples/integration.json";

const manifest = integration as unknown as Manifest;
const report = (sandbox: Partial<ServiceReport["sandbox"]>): ServiceReport => ({
  digest: "f1".repeat(32),
  live: { configured: true, approved: false },
  sandbox: { configured: true, approved: true, ...sandbox },
});
const build = (over: Partial<Build>): Build => ({
  id: "b1",
  environment: "stage-1",
  app: manifest.id,
  version: manifest.version,
  digest: "d1",
  manifest,
  summary: {},
  state: "staged",
  provider: "external-agent",
  service: report({}),
  ...over,
});
const wrap = (ui: React.ReactNode) =>
  render(<LocaleProvider>{ui}</LocaleProvider>);

it("starts from the required members of the declared schema", () => {
  expect(
    sampleInput({
      type: "object",
      required: ["payload", "mode", "count"],
      properties: {
        payload: { type: "object" },
        mode: { type: "string", enum: ["full", "part"] },
        count: { type: "integer", minimum: 1 },
        optional: { type: "string" },
      },
    }),
  ).toEqual({ payload: {}, mode: "full", count: 1 });
  expect(parsedInput('{"a":1}')).toEqual({ value: { a: 1 } });
  expect(parsedInput("{")).toBeNull();
});

it("calls the chosen action of the staged version in its own sandbox and shows the answer", async () => {
  const live = vi.fn(async (path: string) => {
      if (path === "/api/developer")
        return { builds: [build({})], archivedBuilds: [], mainLocale: "en-GB" };
      return {};
    }),
    stage = vi.fn(async () => ({ answeredBy: "sandbox" })),
    sandboxRequest = vi.fn(() => stage);
  const Studio = () => {
    const studio = {
      builds: [
        build({ id: "b2", version: "0.2.0", digest: "d2", state: "draft" }),
        build({}),
      ],
      manifest,
      env: "stage-1",
      mainLocale: "en-GB",
      request: live,
      run: (f: () => Promise<void>) => f(),
    } as unknown as AppStudio;
    return (
      <AppVersions
        studio={studio}
        sandboxRequest={sandboxRequest}
        onEdit={() => {}}
      />
    );
  };
  wrap(<Studio />);
  // Only the installed version is callable; the newer draft shows its status without a call.
  expect(screen.getAllByText("App service")).toHaveLength(2);
  const calls = screen.getAllByRole("button", {
    name: "Call the sandbox service",
  });
  expect(calls).toHaveLength(1);
  const input = screen.getByRole("textbox", { name: "Input (JSON)" });
  expect(JSON.parse((input as HTMLTextAreaElement).value)).toEqual({
    payload: {},
  });
  await userEvent.clear(input);
  await userEvent.type(input, "{{");
  expect(calls[0]).toBeDisabled();
  expect(input).toHaveAccessibleDescription("This is not valid JSON.");
  await userEvent.clear(input);
  await userEvent.type(input, '{{"payload":{{"order":7}}');
  await userEvent.click(calls[0]);
  expect(sandboxRequest).toHaveBeenCalledWith("stage-1");
  expect(stage).toHaveBeenCalledWith(
    "/api/apps/example_integration/actions/synchronize",
    { payload: { order: 7 } },
  );
  expect(live).not.toHaveBeenCalledWith(
    expect.stringContaining("/actions/"),
    expect.anything(),
  );
  expect(await screen.findByRole("status")).toHaveTextContent(
    /"answeredBy": "sandbox"/,
  );
  // Another input is another question; the old answer goes away.
  await userEvent.type(input, " ");
  expect(screen.queryByRole("status")).toBeNull();
});

it("offers no call without an approved sandbox service and names the fingerprint to approve", () => {
  for (const [sandbox, text] of [
    [{ configured: false, approved: false }, "Not set up"],
    [{ configured: true, approved: false }, "This version is not approved"],
  ] as const) {
    const { unmount } = wrap(
      <AppProposalTest
        build={build({ service: report(sandbox) })}
        request={vi.fn()}
        sandboxRequest={() => vi.fn()}
        onRepair={() => {}}
        onStage={() => {}}
      />,
    );
    expect(screen.getAllByText(text).length).toBeGreaterThan(0);
    expect(screen.getByText("f1".repeat(32))).toBeInTheDocument();
    expect(screen.queryByRole("button")).toBeNull();
    unmount();
  }
});

it("installs an open service proposal in its sandbox without taking it over", async () => {
  const proposal = build({ id: "p1", state: "draft", digest: "dp" });
  const request = vi.fn(async (path: string) => {
    if (path === "/api/developer")
      return { builds: [], archivedBuilds: [], providers: { providers: [] } };
    if (path === "/api/developer/drafts") return { drafts: [] };
    if (path === "/api/developer/generate")
      return { outcome: "build", ...proposal };
    return {};
  });
  let studio!: AppStudio;
  const Host = () => {
    studio = useAppStudio(request as never, "stage-1", async () => {});
    return studio.proposal ? (
      <AppProposalTest
        build={studio.proposal.build}
        request={request}
        sandboxRequest={() => vi.fn(async () => ({ answeredBy: "sandbox" }))}
        onRepair={() => {}}
        onStage={() => void studio.run(studio.stageProposal)}
      />
    ) : null;
  };
  wrap(<Host />);
  await waitFor(() => expect(request).toHaveBeenCalledWith("/api/developer"));
  act(() => studio.dispatch(manifest));
  await act(() => studio.run(() => studio.generate("p", "x", "y")));
  const canvas = JSON.stringify(studio.manifest);
  await userEvent.click(
    await screen.findByRole("button", {
      name: "Install in the sandbox and try it",
    }),
  );
  expect(request).toHaveBeenCalledWith("/api/developer/builds/p1/stage", {
    approve: true,
    digest: "dp",
  });
  expect(
    await screen.findByRole("button", { name: "Call the sandbox service" }),
  ).toBeEnabled();
  expect(studio.proposal?.build.id).toBe("p1");
  expect(JSON.stringify(studio.manifest)).toBe(canvas);
});

it("sends an approved service package exactly as written, also as an update of the unedited app", async () => {
  // The operator approved this content; completed action schemas would be another package.
  expect(compile(manifest)).not.toEqual(manifest);
  expect(importedManifest(structuredClone(manifest))).toEqual(manifest);
  const stored = build({ state: "draft" }),
    update = { ...manifest, version: "9.0.0" };
  const request = vi.fn(async (path: string) => {
    if (path === "/api/developer")
      return { builds: [stored], archivedBuilds: [], providers: {} };
    if (path === "/api/developer/drafts") return { drafts: [] };
    if (path === "/api/developer/import")
      return build({ id: "u1", state: "draft", manifest: update });
    return {};
  });
  let studio!: AppStudio;
  const Host = () => {
    studio = useAppStudio(request as never, "stage-1", async () => {});
    return null;
  };
  wrap(<Host />);
  await waitFor(() => expect(request).toHaveBeenCalledWith("/api/developer"));
  const sent = () =>
    request.mock.calls
      .filter(([path]) => path === "/api/developer/import")
      .map((call) => (call as unknown[])[1] as Record<string, unknown>);
  act(() => studio.adopt(stored));
  await act(() => studio.run(() => studio.proposeImport(update)));
  expect(sent()[0]).toMatchObject({ parent: "d1", manifest: update });
  expect(sent()[0].current).toEqual(manifest);
  // An edit of a person makes the canvas the definition to merge with.
  act(() => {
    studio.discardProposal();
    studio.edit({ ...studio.manifest, category: "edited" } as Manifest);
  });
  await act(() => studio.run(() => studio.proposeImport(update)));
  expect(sent()[1].current).toMatchObject({ category: "edited" });
});
