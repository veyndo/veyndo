/** A brief that starts no build shows the entry that already does it or the reason; a rule can be written again for frozen examples, and only a built program replaces the component. */
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import AppBriefAnswer from "../../../components/apps/ui/admin/developer/AppBriefAnswer";
import AppHookProgram from "../../../components/apps/ui/admin/developer/AppHookProgram";
import { template } from "../../../components/apps/ui/admin/developer/app-model";
import {
  useAppProposal,
  type Mode,
} from "../../../components/apps/ui/admin/developer/useAppProposal";
import type { AppStudio } from "../../../components/apps/ui/admin/developer/useAppStudio";
import type { RequestFn } from "../../src/admin/shell/studio-types";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

const manifest = template();
const entry = {
  id: "app.returns",
  module: "app.returns",
  kind: "app",
  availability: "inactive",
  title: "Returns desk",
};
function Panel({ request, mode }: { request: RequestFn; mode?: Mode }) {
  const epoch = { current: 0 };
  const proposals = useAppProposal({
    request,
    manifest,
    env: "stage",
    epoch,
    adopt: () => {},
  });
  return (
    <LocaleProvider>
      <button
        onClick={() => void proposals.generate("Returns", "p", "m", mode)}
      >
        ask
      </button>
      <AppBriefAnswer
        studio={
          {
            ...proposals,
            busy: false,
            run: (work: () => Promise<void>) => work(),
          } as unknown as AppStudio
        }
      />
      <output>{proposals.proposal?.build.id}</output>
    </LocaleProvider>
  );
}

it("names the entry that already does it and builds only when the person insists", async () => {
  const request = vi.fn(
    async (_path: string, body: { regardless?: boolean }) =>
      body.regardless
        ? {
            outcome: "build",
            id: "built",
            app: manifest.id,
            environment: "stage",
            manifest,
          }
        : { outcome: "exists", entry },
  );
  render(<Panel request={request as unknown as RequestFn} />);
  fireEvent.click(screen.getByText("ask"));
  await screen.findByText("Your shop can already do this");
  expect(
    screen.getByText("Returns desk covers the request. Nothing was built."),
  ).toBeTruthy();
  expect(screen.getByText(/installed but switched off/)).toBeTruthy();
  fireEvent.click(screen.getByText("Build an own app anyway"));
  await screen.findByText("built");
  expect(screen.queryByText("Your shop can already do this")).toBeNull();
  expect(request.mock.calls[1][1]).toMatchObject({
    prompt: "Returns",
    regardless: true,
  });
});

it("gives the reason when nothing can be built and goes away on request", async () => {
  const request = vi.fn(async () => ({
    outcome: "not_possible",
    reason: "A rule cannot send messages",
  }));
  render(<Panel request={request as unknown as RequestFn} />);
  fireEvent.click(screen.getByText("ask"));
  await screen.findByText("A rule cannot send messages");
  fireEvent.click(screen.getByText("Close"));
  expect(screen.queryByText("A rule cannot send messages")).toBeNull();
});

it("asks for a program alone with the examples kept", async () => {
  const request = vi.fn(async () => ({ outcome: "not_possible", reason: "x" }));
  render(<Panel request={request as unknown as RequestFn} mode="program" />);
  fireEvent.click(screen.getByText("ask"));
  await waitFor(() => expect(request).toHaveBeenCalled());
  expect(request).toHaveBeenCalledWith(
    "/api/developer/generate",
    expect.objectContaining({ mode: "hook", examples: "keep" }),
  );
});

it("replaces the component only by the build of the program a person wrote", async () => {
  const hooks = {
    source: "(component old)",
    hooks: ["discount" as const],
    program: { language: "typescript" as const, source: "old" },
  };
  const onBuilt = vi.fn();
  const request = vi
    .fn()
    .mockResolvedValueOnce({
      component: null,
      problem: { detail: "line 1: no" },
    })
    .mockResolvedValueOnce({ component: "(component new)", problem: null });
  render(
    <LocaleProvider>
      <AppHookProgram
        hooks={hooks}
        onBuilt={onBuilt}
        request={request as RequestFn}
      />
    </LocaleProvider>,
  );
  const build = () => screen.getByRole("button", { name: "Build the program" });
  expect((build() as HTMLButtonElement).disabled).toBe(true);
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "new" } });
  expect(screen.getByText(/Build it before you save/)).toBeTruthy();
  fireEvent.click(build());
  await screen.findByText("line 1: no");
  expect(onBuilt).not.toHaveBeenCalled();
  fireEvent.click(build());
  await waitFor(() =>
    expect(onBuilt).toHaveBeenCalledWith({
      ...hooks,
      source: "(component new)",
      program: { language: "typescript", source: "new" },
    }),
  );
  expect(request).toHaveBeenLastCalledWith("/api/developer/hooks/build", {
    language: "typescript",
    source: "new",
  });
});
