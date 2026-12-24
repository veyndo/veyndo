/** A proposal from the generated page survives opening a private sandbox and lands on its section in the real designer route. */
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Suspense, useCallback, useState } from "react";
import { expect, it, vi } from "vitest";
import DesignRoute from "../../../components/studio/ui/admin/workspace/DesignRoute";
// The route loads its designer lazily; loading it here keeps module transforms out of the waits.
import "../../../extensions/apps/site-builder/studio/ShopDesigner";
import { newPage } from "../../../extensions/apps/site-builder/model";
import { StudioContext, useStudio } from "../../src/admin/shell/StudioContext";
import { useDesignHandoff } from "../../src/admin/shell/useDesignHandoff";
import { LocaleScope } from "../../src/shared/i18n/i18n";

const base = newPage("default", "en-GB", "Shop");
const home = {
  ...base,
  revision: 3,
  slug: "home",
  content: {
    blocks: [{ ...base.content.blocks[0], id: "opening", kind: "hero" }],
  },
};
const context = (tenant: string) => ({
  channels: [{ id: "default", data: { name: { "en-GB": "Main" } } }],
  mainLocale: "en-GB",
  locales: ["en-GB"],
  // Only the private workspace has the app; the live shop is read-only for the designer.
  installed: tenant === "stage" ? ["site_builder", "site_forms"] : [],
  catalogue: { elements: [], hasMore: false, nextCursor: null },
  elements: [],
});

function Studio({ calls }: { calls: [string, string, unknown?][] }) {
  const [environment, setEnvironment] = useState(""),
    [opened, setOpened] = useState(false);
  const handoff = useDesignHandoff("shop", "token");
  const scoped = (tenant: string) => async (path: string, body?: unknown) => {
    calls.push([tenant, path, body]);
    if (path === "/api/environments")
      return body ? { id: "stage" } : { environments: [] };
    if (path.includes("/site/context")) return context(tenant);
    if (path.includes("/glass/active"))
      return { activeDigest: tenant === "shop" ? "art-1" : "copy" };
    return { elements: tenant === "stage" ? [home] : [] };
  };
  const liveRequest = useCallback(scoped("shop"), []);
  const request = useCallback(scoped(environment || "shop"), [environment]);
  const value = {
    request,
    liveRequest,
    environment,
    workspace: "shop",
    workspaceName: "Shop",
    access: [
      "channels.read",
      "channels.manage",
      "assistant.use",
      "environments.read",
      "environments.manage",
    ],
    activeOfferPlanLines: [],
    selectTab: vi.fn(),
    refreshEnvironments: async () => {},
    setEnvironment,
    ...handoff,
  } as unknown as ReturnType<typeof useStudio>;
  return (
    <StudioContext.Provider value={value}>
      <button
        onClick={() => {
          handoff.setDesignProposal({
            workspace: "shop",
            region: "headline",
            instruction: "Make the opening calmer",
            activeDigest: "art-1",
            surface: "admin",
          });
          setOpened(true);
        }}
      >
        propose
      </button>
      <Suspense fallback="loading">{opened && <DesignRoute />}</Suspense>
    </StudioContext.Provider>
  );
}

it("keeps the instruction when the live shop opens a new private workspace", async () => {
  const calls: [string, string, unknown?][] = [];
  render(
    <LocaleScope locale="en-GB">
      <Studio calls={calls} />
    </LocaleScope>,
  );
  fireEvent.click(await screen.findByRole("button", { name: "propose" }));
  expect(
    await screen.findByText(/Your request is kept .*Make the opening calmer/),
  ).toBeInTheDocument();
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Create private draft and continue",
    }),
  );
  const notice = await screen.findByRole("region", {
    name: "Request from the generated page",
  });
  expect(notice).toHaveAttribute("data-target", "section");
  await waitFor(() =>
    expect(
      screen.getByRole("textbox", { name: "What would you like to change?" }),
    ).toHaveValue("Make the opening calmer"),
  );
  expect(screen.getByRole("combobox", { name: "Work on" })).toHaveValue(
    "selected",
  );
  // The digest is compared in the shop the proposal was written in, not in the sandbox copy.
  await waitFor(() =>
    expect(calls).toContainEqual([
      "shop",
      "/api/merchant/commerce/glass/active?surface=admin",
      undefined,
    ]),
  );
  expect(
    screen.queryByText(/The generated page has changed since/),
  ).not.toBeInTheDocument();
});
