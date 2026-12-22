/** Proposal review: every member of an app definition appears with both values, a person's work wins until the reviewer decides, and an overtaken proposal is merged again. */
import { readFileSync } from "node:fs";
import {
  act,
  render,
  renderHook,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import {
  memberGroups,
  proposalChanges,
  sourceDiff,
  type ManifestMember,
} from "../../../components/apps/ui/admin/developer/app-proposal";
import AppProposalReview from "../../../components/apps/ui/admin/developer/AppProposalReview";
import { compile } from "../../../components/apps/ui/admin/developer/app-model";
import { appRecipe } from "../../../components/apps/ui/admin/developer/app-recipes";
import {
  useAppStudio,
  type AppStudio,
  type Build,
} from "../../../components/apps/ui/admin/developer/useAppStudio";
import { overtaken } from "../../../components/apps/ui/admin/developer/useAppProposal";
import { describePointer } from "../../src/shared/merge/merge";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { manifestWords } from "../../src/shared/i18n/app-review-i18n";
import type { Manifest } from "../../src/shared/apps/native/types";
import advisor from "../../../extensions/apps/product-advisor/manifest.json";

const declared = () => {
  const source = readFileSync(
    "../extensions/services/app-storage/model/src/manifest.rs",
    "utf8",
  );
  const body = source.slice(
    source.indexOf("pub struct Manifest {"),
    source.indexOf("impl Manifest"),
  );
  return [...body.matchAll(/^ {4}pub (\w+):/gm)].map((match) =>
    match[1].replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase()),
  );
};
it("places and names every member the server knows", () => {
  const members = declared();
  expect(members.length).toBeGreaterThan(25);
  expect(Object.keys(memberGroups).sort()).toEqual([...members].sort());
  for (const member of members) expect(manifestWords).toHaveProperty(member);
});
/** One realistic change for each member; a new member fails to compile here until it has one. */
const changed: Record<ManifestMember, unknown> = {
  id: "renamed",
  version: "9.9.9",
  coreApi: "2",
  runtime: "service",
  name: { en: "Other" },
  category: "marketing",
  license: "MIT",
  origin: { publisher: "own", name: "App", version: "1.0.0", digest: "ab" },
  presentation: { icon: "spark" },
  distribution: { channel: "beta", dependencies: [{ app: "base" }] },
  settings: [{ key: "region", label: {}, kind: "string", required: true }],
  capability: { version: 1, intent: { en: "Goal" }, assumptions: [] },
  entities: [{ name: "extra", label: {}, fields: [] }],
  schemaMigrations: [{ fromVersion: "0.1.0", steps: [{ op: "remove" }] }],
  views: [{ id: "extra", layout: "stack", blocks: [] }],
  surfaces: [{ id: "extra", location: "admin.navigation" }],
  slots: [{ location: "home", component: "extra", label: {} }],
  lifecycles: [{ object: "order", states: [], transitions: [] }],
  events: ["order.placed"],
  eventFilters: [{ event: "order.placed", equals: { state: "open" } }],
  eventDelivery: { batchSize: 10 },
  schedules: [{ id: "nightly", cron: "0 2 * * *", enabled: false }],
  webhooks: [{ id: "inbound", action: "save_entries" }],
  commerceHooks: { source: "(module)", hooks: ["price"] },
  configuration: { entity: "entries", wasmSource: "(module)" },
  priceRules: [{ name: "tier", version: "1.0.0", source: "(component)" }],
  permissions: ["data.read"],
  actions: [{ name: "extra", handler: "list", public: true }],
  apiRoutes: [{ method: "GET", path: "extra", action: "extra" }],
  intelligence: { description: { en: "Text" }, tools: ["extra"] },
  paymentProvider: { apiVersion: "1", methods: [{ id: "card" }] },
};
it.each(Object.keys(changed) as ManifestMember[])(
  "shows a change of %s in its group with the new value",
  (member) => {
    const before = advisor as unknown as Manifest;
    const after = { ...before, [member]: changed[member] } as Manifest;
    const rows = proposalChanges(before, after);
    expect(rows.length).toBeGreaterThan(0);
    for (const row of rows) {
      expect(row.pointer.split("/")[1]).toBe(member);
      expect(row.before).not.toEqual(row.after);
    }
    expect(rows.some((row) => row.group === memberGroups[member])).toBe(true);
    expect(proposalChanges(after, after)).toEqual([]);
  },
);
it("compares by identity, reports order and ignores defaults the server fills in", () => {
  const before = appRecipe("returns", "returns"),
    after = structuredClone(before);
  const filled = JSON.parse(JSON.stringify(before)) as Manifest;
  filled.settings = [];
  filled.entities[0].fields[0].unique = false;
  filled.views![0].blocks[0].tooltip = {};
  expect(proposalChanges(before, filled)).toEqual([]);
  // `enabled: false` is a statement, not an omission.
  filled.views![0].blocks[0].enabled = false;
  expect(proposalChanges(before, filled)).toHaveLength(1);
  const view = after.views![0];
  const moved = view.blocks.shift()!;
  view.blocks.push(moved);
  view.blocks[0].title = { ...view.blocks[0].title, de: "Neu" };
  after.entities[0].publicRead = true;
  const rows = proposalChanges(before, after);
  expect(rows).toContainEqual(
    expect.objectContaining({
      kind: "moved",
      pointer: `/views/${view.id}/blocks`,
      group: "surfaces",
    }),
  );
  expect(rows).toContainEqual(
    expect.objectContaining({
      pointer: `/views/${view.id}/blocks/${view.blocks[0].id}/title/de`,
      after: "Neu",
    }),
  );
  expect(rows).toContainEqual({
    group: "access",
    kind: "added",
    pointer: `/entities/${after.entities[0].name}/publicRead`,
    before: false,
    after: true,
  });
  expect(rows).toHaveLength(3);
});
it("reads pointers as members and identities and shows only the changed source lines", () => {
  expect(describePointer("app", "/views/main/blocks/title/title/de")).toEqual([
    { text: "views", element: false },
    { text: "main", element: true },
    { text: "blocks", element: false },
    { text: "title", element: true },
    { text: "title", element: false },
    { text: "de", element: false },
  ]);
  expect(sourceDiff("a\nb\nc\nd", "a\nx\nc\nd\ne")).toEqual([
    { kind: "same", text: "a" },
    { kind: "removed", text: "b" },
    { kind: "added", text: "x" },
    { kind: "same", text: "c" },
    { kind: "same", text: "d" },
    { kind: "added", text: "e" },
  ]);
  expect(sourceDiff("same\ntext", "same\ntext").map((l) => l.kind)).toEqual([
    "same",
    "same",
  ]);
});

const build = (manifest: Manifest, digest: string, more = {}): Build => ({
  id: `build-${digest}`,
  app: manifest.id,
  version: manifest.version,
  digest,
  environment: "sandbox",
  manifest,
  summary: manifest.name,
  state: "draft",
  provider: "ollama",
  ...more,
});
const conflict = {
  pointer: "/views/workspace/blocks/intro/title/de",
  kind: "changed" as const,
  human: "Von Hand",
  ai: "Vom Modell",
  accepted: false,
};
/** The Studio hook against a server double that records every request. */
function studio(answer: (path: string, body: any) => unknown) {
  const calls: { path: string; body: any }[] = [];
  const request = vi.fn(async (path: string, body?: any) => {
    if (path === "/api/developer/drafts") return { drafts: [] };
    if (path === "/api/developer")
      return { builds: [], archivedBuilds: [], providers: { providers: [] } };
    calls.push({ path, body });
    if (path.startsWith("/api/developer/drafts/")) return { revision: 1 };
    return answer(path, body);
  });
  const hook = renderHook(
    () => useAppStudio(request as never, "sandbox", async () => {}),
    { wrapper: LocaleProvider },
  );
  return {
    ...hook,
    calls,
    stale: () =>
      overtaken(
        hook.result.current.proposal,
        hook.result.current.manifest,
        hook.result.current.env,
      ),
    sent: (path: RegExp) => calls.filter((c) => path.test(c.path)),
  };
}
it("names the origin of a draft and keeps a person's value unless the reviewer decides", async () => {
  const merged: Manifest[] = [];
  const hook = studio((path, body) => {
    const next = { ...body.manifest, version: `0.1.${merged.length + 1}` };
    if (path.endsWith("/generate"))
      return {
        outcome: "build",
        ...build({ ...next, name: { en: "Proposed" } }, "one", {
          conflicts: [conflict],
        }),
      };
    if (path.endsWith("/merge")) {
      merged.push(body.manifest);
      return build({ ...next, name: { en: "Merged" } }, "two", {
        conflicts: [{ ...conflict, accepted: body.accept.length > 0 }],
      });
    }
    return build(next, "saved");
  });
  const pattern = appRecipe("returns", "returns");
  act(() => hook.result.current.startDraft(pattern));
  await act(() =>
    hook.result.current.generate("Improve it", "ollama", "synthetic"),
  );
  const [generated] = hook.sent(/generate$/);
  // The pattern is nobody's work, the typed name is a person's.
  expect(generated.body.start).toEqual({ ...compile(pattern), name: {} });
  expect(generated.body.parent).toBeUndefined();
  expect(hook.result.current.proposal?.build.conflicts).toEqual([conflict]);
  expect(hook.stale()).toBe(false);
  expect(hook.result.current.manifest.name).toEqual(pattern.name);

  act(() => hook.result.current.chooseConflicts([conflict.pointer], true));
  await act(() => hook.result.current.acceptProposal());
  expect(hook.sent(/merge$/)[0]).toMatchObject({
    path: "/api/developer/builds/build-one/merge",
    body: { environment: "sandbox", accept: [conflict.pointer] },
  });
  expect(hook.result.current.manifest.name).toEqual({ en: "Merged" });
  expect(hook.result.current.proposal).toBeNull();
  // The next save descends from the version the reviewer accepted.
  await act(() => hook.result.current.importVersion());
  expect(hook.sent(/import$/)[0].body).toMatchObject({
    origin: "person",
    parent: "two",
  });
});
it("merges an answer with edits made while the AI worked and again after later edits", async () => {
  let release: (value: Build) => void = () => {};
  let version = 1;
  const hook = studio((path, body) => {
    if (path.endsWith("/generate"))
      return new Promise<Build>((resolve) => (release = resolve)).then(
        (value) => ({ outcome: "build", ...value }),
      );
    return build(
      { ...body.manifest, version: `0.1.${++version}` },
      `merge-${version}`,
      { conflicts: [] },
    );
  });
  const pattern = appRecipe("returns", "returns");
  act(() => hook.result.current.startDraft(pattern));
  let working = Promise.resolve();
  act(() => {
    working = hook.result.current.generate("Improve", "ollama", "synthetic");
  });
  const typed = { ...pattern, name: { en: "Typed meanwhile" } };
  act(() => hook.result.current.edit(typed));
  await act(async () => {
    release(build(pattern, "one"));
    await working;
  });
  // Nothing is discarded: the server merges the answer with what the person has now.
  expect(hook.sent(/merge$/)).toHaveLength(1);
  expect(hook.sent(/merge$/)[0]).toMatchObject({
    path: "/api/developer/builds/build-one/merge",
    body: { manifest: { name: { en: "Typed meanwhile" } }, accept: [] },
  });
  expect(hook.stale()).toBe(false);
  expect(hook.result.current.manifest.name).toEqual(typed.name);
  act(() =>
    hook.result.current.edit({ ...typed, name: { en: "Typed later" } }),
  );
  expect(hook.stale()).toBe(true);
  await act(() => hook.result.current.acceptProposal());
  expect(hook.result.current.manifest.name).toEqual({ en: "Typed later" });
  await act(() => hook.result.current.mergeProposal());
  expect(hook.sent(/merge$/)[1]).toMatchObject({
    path: "/api/developer/builds/build-merge-2/merge",
    body: { manifest: { name: { en: "Typed later" } } },
  });
  expect(hook.stale()).toBe(false);
});
it("saves the origin with the private draft", async () => {
  const hook = studio(() => ({}));
  const pattern = appRecipe("returns", "returns");
  act(() => hook.result.current.startDraft(pattern));
  await waitFor(() => expect(hook.sent(/drafts\/returns$/)).toHaveLength(1), {
    timeout: 2000,
  });
  expect(hook.sent(/drafts/)[0].body.lineage).toEqual({
    start: { ...compile(pattern), name: {} },
  });
});
it("offers each conflict as a choice with both values", async () => {
  const before = appRecipe("returns", "returns");
  const after = structuredClone(before);
  after.commerceHooks = { source: "(module)\n(new)", hooks: ["price"] };
  before.commerceHooks = { source: "(module)\n(old)", hooks: ["price"] };
  const removed = {
    pointer: "/views/by_hand",
    kind: "removed" as const,
    human: { id: "by_hand", layout: "stack", blocks: [] },
    ai: null,
    accepted: false,
  };
  const view = {
    manifest: before,
    mainLocale: "en-GB",
    busy: false,
    proposal: {
      base: JSON.stringify(before),
      build: {
        manifest: after,
        summary: { en: "New rule" },
        conflicts: [conflict, removed],
      },
      accept: [removed.pointer],
    },
    run: (task: () => Promise<void>) => task(),
    chooseConflicts: vi.fn(),
    acceptProposal: vi.fn(),
    discardProposal: vi.fn(),
  } as unknown as AppStudio;
  render(<AppProposalReview studio={view} />, { wrapper: LocaleProvider });
  const choices = screen.getAllByRole("group");
  const first = within(choices[0]);
  expect(first.getByText("Title")).toBeVisible();
  expect(first.getByRole("radio", { name: /Your version/ })).toBeChecked();
  expect(first.getByText("Von Hand")).toBeVisible();
  await userEvent.click(first.getByRole("radio", { name: /Vom Modell/ }));
  expect(view.chooseConflicts).toHaveBeenCalledWith([conflict.pointer], true);
  const second = within(choices[1]);
  expect(second.getByText(/left out something you wrote/)).toBeVisible();
  expect(second.getByRole("radio", { name: /AI version/ })).toBeChecked();
  await userEvent.click(
    screen.getByRole("button", { name: "Keep all of mine" }),
  );
  expect(view.chooseConflicts).toHaveBeenLastCalledWith(
    [conflict.pointer, removed.pointer],
    false,
  );
  await userEvent.click(screen.getByText("Changed source lines"));
  const diff = screen.getByLabelText("Changed source lines");
  expect(diff.querySelector("del")).toHaveTextContent("(old)");
  expect(diff.querySelector("ins")).toHaveTextContent("(new)");
});
