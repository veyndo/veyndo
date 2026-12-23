/** Offering a version shows every field before anything is sent, sends exactly what was decided, and taking one over ends in the sandbox; the vocabulary covers every reason of the server. */
import { readFileSync } from "node:fs";
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import AppSharedOrigin from "../../../components/apps/ui/admin/apps/AppSharedOrigin";
import AppBriefAnswer from "../../../components/apps/ui/admin/developer/AppBriefAnswer";
import { OfferNavigation } from "../../../components/apps/ui/admin/developer/sharing/OfferNavigation";
import SharedCapabilities from "../../../components/apps/ui/admin/developer/sharing/SharedCapabilities";
import {
  decide,
  inputName,
  type Finding,
  type Preview,
  type Taken,
} from "../../../components/apps/ui/admin/developer/sharing/sharing-model";
import { knownReasons } from "../../../components/apps/ui/admin/developer/sharing/sharing-i18n";
import type { AppStudio } from "../../../components/apps/ui/admin/developer/useAppStudio";
import type { RequestFn } from "../../src/admin/shell/studio-types";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

afterEach(() => localStorage.setItem("rac-locale", "en-GB"));

const DIGEST = "d".repeat(64);
const areas = [
  "architecture",
  "security",
  "behaviour",
  "interface",
  "economics",
] as const;
const reviews = (state: "missing" | "passed") => ({
  digest: "a".repeat(64),
  releasable: state === "passed",
  reviews: areas.map((role) => ({ role, state, review: null })),
});
const text: Finding = {
  pointer: "/pipeline/nodes/1/config/instruction/de-DE",
  reason: "freeText",
  excerpt: "Bestellung prüfen",
  releasable: true,
};
const group: Finding = {
  pointer: "/pipeline/nodes/0/condition/values/0",
  reason: "shopValue",
  excerpt: "trade_tier_2",
  releasable: false,
  input: "customerGroup",
};
const entry = {
  name: "shared.offer1",
  id: "offer1",
  version: "1",
  kind: "flow",
  availability: "shared",
  title: { "de-DE": "Hinweis", "en-GB": "Order note" },
  description: { "en-GB": "Tells the team about trade orders" },
  publisher: "Workshop North",
  license: "MIT",
  digest: DIGEST,
};
const taken: Taken = {
  id: "use1",
  capability: "offer0",
  kind: "app",
  name: "gift_station",
  version: "1.0.0",
  publisher: "Workshop North",
  license: "MIT",
  title: { "en-GB": "Gift station" },
  environment: "stage-1",
  targetId: "build-7",
  openInputs: [],
  takenAt: "",
  withdrawn: true,
};

/** Answers like the server: a preview keeps every decision it was sent and counts what is left. */
function server(found: Finding[], state: "missing" | "passed" = "passed") {
  let stored = state;
  const calls: { path: string; body: any }[] = [];
  const request = vi.fn(async (path: string, body?: any) => {
    calls.push({ path, body });
    if (path === "/api/shared-capabilities" && body) return { id: "mine" };
    if (path === "/api/shared-capabilities")
      return { offers: [], taken: [taken] };
    if (path === "/api/shared-capabilities/sources")
      return {
        sources: [
          {
            kind: "flow",
            id: "trade_note",
            version: "3",
            name: "trade_note",
            title: { "en-GB": "Trade note" },
          },
        ],
      };
    if (path === "/api/shared-capabilities/reviews") {
      stored = "passed";
      return reviews(stored);
    }
    if (path === "/api/shared-capabilities/preview") {
      const findings = found.map((finding) => ({
        ...finding,
        choice: body.decisions.find(
          (d: Finding) =>
            d.pointer === finding.pointer && d.reason === finding.reason,
        )?.choice,
      }));
      const inputs = Object.fromEntries(
        findings.flatMap((f) =>
          f.choice?.as === "input" ? [[f.choice.name, f.input]] : [],
        ),
      );
      const answer: Preview = {
        offer: {
          kind: "flow",
          source: "trade_note",
          version: "3",
          digest: DIGEST,
          offerDigest: `seen-${findings.filter((f) => f.choice).length}`,
          leaving: [
            { pointer: "/card/publisher", class: "text", value: "North" },
            { pointer: "/event", class: "fixed", value: "order.placed" },
          ],
          stays: ["/active", "/actor"],
          findings,
          inputs,
          languages: ["en-GB", "de-DE"],
          open: findings.filter((f) => !f.choice).length,
        },
        reviews: reviews(stored),
      };
      return answer;
    }
    if (path.startsWith("/api/apps/system-index")) return { shared: [entry] };
    if (path === "/api/shared-capabilities/offer1")
      return {
        offer: {
          ...entry,
          inputs: { trade_group: "customerGroup" },
          languages: ["en-GB"],
          offeredAt: "",
        },
        document: { event: "order.placed" },
      };
    if (path === "/api/shared-capabilities/offer1/take")
      return {
        taken: { ...taken, kind: "flow", openInputs: ["template"] },
        replayed: false,
      };
    if (path === "/api/merchant/commerce")
      return {
        data: {
          mainLocale: "en-GB",
          locales: ["en-GB", "de-DE"],
          customerGroups: [{ id: "resellers", name: "Resellers" }],
        },
      };
    throw new Error(path);
  });
  return { request: request as unknown as RequestFn, calls };
}
const show = (
  request: RequestFn,
  { rights, selected = "" }: { rights: string[]; selected?: string },
) => {
  const onSelect = vi.fn(),
    onBuild = vi.fn();
  render(
    <LocaleProvider>
      <SharedCapabilities
        request={request}
        environments={[{ id: "stage-1", name: "Private" }]}
        sandboxRequest={() => request}
        may={(right) => rights.includes(right)}
        selected={selected}
        onSelect={onSelect}
        onBuild={onBuild}
      />
    </LocaleProvider>,
  );
  return { onSelect, onBuild };
};
const describe = () => {
  fireEvent.change(screen.getByLabelText(/Name other shops see/), {
    target: { value: "Workshop North" },
  });
  fireEvent.change(screen.getByLabelText(/Licence/), {
    target: { value: "MIT" },
  });
};
const click = (name: string | RegExp) =>
  fireEvent.click(screen.getByRole("button", { name }));

it("offers a version only after every place is decided, the reviews passed and the owner approved what was shown", async () => {
  const { request, calls } = server([text, group], "missing");
  show(request, { rights: ["apps.manage", "apps.read", "developer.manage"] });
  fireEvent.change(await screen.findByLabelText("Version to offer"), {
    target: { value: "flow trade_note 3" },
  });
  expect(screen.getByLabelText<HTMLInputElement>("Title").value).toBe(
    "Trade note",
  );
  describe();
  click("Show what would leave the shop");
  expect(await screen.findByText(/Places without a decision: 2/)).toBeTruthy();
  expect(screen.getByText("Bestellung prüfen")).toBeTruthy();
  const leaving = screen.getByLabelText("Fields that leave the shop (2)");
  expect(leaving.textContent).toContain("/event");
  expect(leaving.textContent).toContain("order.placed");
  expect(screen.getByText("Stays in the shop: /active, /actor")).toBeTruthy();
  const approve = () =>
    screen.getByLabelText<HTMLInputElement>(/I looked at every field/);
  const offer = () =>
    screen.getByRole<HTMLButtonElement>("button", {
      name: "Offer to the other shops",
    });
  expect(approve().disabled && offer().disabled).toBe(true);

  // A value of the shop cannot leave; it can only become an input of the other shop.
  const place = screen.getByLabelText<HTMLSelectElement>(
    `Decision for ${group.pointer}`,
  );
  expect([...place.options].map((option) => option.value)).toEqual([
    "",
    "input",
  ]);
  fireEvent.change(place, { target: { value: "input" } });
  await screen.findByText(/Places without a decision: 1/);
  fireEvent.change(screen.getByLabelText(`Decision for ${text.pointer}`), {
    target: { value: "release" },
  });
  await screen.findByText("Every place has a decision.");
  expect(
    screen.getByText("The other shop states its own: customer_group"),
  ).toBeTruthy();
  fireEvent.click(approve());
  expect(offer().disabled).toBe(true);
  click("Run the reviews");
  await screen.findByText("All five reviews allow the release.");
  await waitFor(() => expect(offer().disabled).toBe(false));
  fireEvent.click(offer());
  await screen.findByText(/The version is offered/);
  const sent = calls.find(
    (c) => c.path === "/api/shared-capabilities" && c.body,
  )!.body;
  expect(sent).toEqual({
    kind: "flow",
    id: "trade_note",
    version: "3",
    card: {
      title: { "en-GB": "Trade note" },
      description: {},
      publisher: "Workshop North",
      license: "MIT",
    },
    decisions: [
      {
        pointer: group.pointer,
        reason: "shopValue",
        choice: { as: "input", name: "customer_group" },
      },
      {
        pointer: text.pointer,
        reason: "freeText",
        choice: { as: "release" },
      },
    ],
    offerDigest: "seen-2",
    approve: true,
  });
});

it("has no way to let a place leave that must change first", async () => {
  const unknown: Finding = {
    pointer: "/pipeline/nodes/1/config/ticket",
    reason: "unknownField",
    releasable: false,
  };
  const { request } = server([unknown]);
  show(request, { rights: ["apps.manage", "apps.read"] });
  fireEvent.change(await screen.findByLabelText("Version to offer"), {
    target: { value: "flow trade_note 3" },
  });
  describe();
  click("Show what would leave the shop");
  expect(
    await screen.findByText("Field nobody listed as shareable"),
  ).toBeTruthy();
  expect(screen.queryByLabelText(`Decision for ${unknown.pointer}`)).toBeNull();
  expect(screen.getByText(/Cannot leave. Change the version/)).toBeTruthy();
});

it("takes an offer over with values of the own sandbox and says what is left to do", async () => {
  const { request, calls } = server([]);
  show(request, {
    rights: ["apps.read", "developer.manage"],
    selected: "offer1",
  });
  expect(await screen.findByText("Order note")).toBeTruthy();
  expect(screen.getByText("by Workshop North")).toBeTruthy();
  const value = await screen.findByLabelText<HTMLSelectElement>(
    /Customer group \(trade_group\)/,
  );
  await waitFor(() => expect(value.options.length).toBe(2));
  fireEvent.change(value, { target: { value: "resellers" } });
  click("Take over");
  expect(
    await screen.findByText("Still to set or check: template"),
  ).toBeTruthy();
  expect(calls.find((c) => c.path.endsWith("/take"))!.body).toEqual({
    environment: "stage-1",
    digest: DIGEST,
    inputs: { trade_group: "resellers" },
  });
  // Without the right nobody offers a version of this shop here.
  expect(screen.queryByText("Offer a version")).toBeNull();
});

it("shows a person without the right an offer but no way to take it", async () => {
  const { request } = server([]);
  show(request, { rights: ["apps.read"], selected: "offer1" });
  expect(await screen.findByText(/may look at offers/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Take over" })).toBeNull();
});

it("tells whoever uses a withdrawn version, in the shared tab and on the installed app", async () => {
  const { request } = server([]);
  const { onBuild, onSelect } = show(request, { rights: ["apps.read"] });
  const own = (await screen.findByText("Gift station")).closest("li")!;
  expect(own.textContent).toContain("withdrew it. Yours keeps working");
  fireEvent.click(within(own).getByText("Open the version"));
  expect(onBuild).toHaveBeenCalledWith("build-7");
  fireEvent.click(await screen.findByLabelText("Look at it: Order note"));
  expect(onSelect).toHaveBeenCalledWith("offer1");
  const { container } = render(
    <LocaleProvider>
      <AppSharedOrigin app="gift_station" version="1.0.0" request={request} />
      <AppSharedOrigin app="gift_station" version="2.0.0" request={request} />
      <AppSharedOrigin app="own_app" version="1.0.0" request={request} />
    </LocaleProvider>,
  );
  await waitFor(() => expect(container.textContent).toContain("withdrew it"));
  expect(container.textContent!.match(/Taken over from/g)).toHaveLength(1);
});

it("leads from the answer to a brief to the offer that meets it", () => {
  const open = vi.fn();
  const studio = {
    busy: false,
    briefAnswer: {
      outcome: "exists",
      entry: {
        id: "shared.offer1",
        module: "shared.offer1",
        kind: "app",
        availability: "shared",
        title: "Order note",
      },
      again: vi.fn(),
    },
  } as unknown as AppStudio;
  render(
    <LocaleProvider>
      <OfferNavigation.Provider value={open}>
        <AppBriefAnswer studio={studio} />
      </OfferNavigation.Provider>
    </LocaleProvider>,
  );
  click("Look at the offer");
  expect(open).toHaveBeenCalledWith("offer1");
});

it("names inputs without a clash and replaces a decision about the same place", () => {
  expect(inputName(group, ["customer_group"])).toBe("customer_group_2");
  const first = decide([], group, { as: "input", name: "a" });
  const second = decide(first, group, { as: "input", name: "b" });
  expect(second).toEqual([
    {
      pointer: group.pointer,
      reason: "shopValue",
      choice: { as: "input", name: "b" },
    },
  ]);
  expect(decide(second, group)).toEqual([]);
});

it("has a sentence for every reason of the server", () => {
  const source = readFileSync("../components/core/src/document_release.rs", {
    encoding: "utf8",
  });
  const body = source.slice(
    source.indexOf("pub enum Reason {"),
    source.indexOf("impl Reason {"),
  );
  const names = [...body.matchAll(/^ {4}([A-Z]\w+),$/gm)].map(
    ([, name]) => name[0].toLowerCase() + name.slice(1),
  );
  expect(names.length).toBeGreaterThan(10);
  expect([...knownReasons].sort()).toEqual(names.sort());
});
