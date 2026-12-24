/** A change both shops made is released after its places were decided, and a past release goes back after a person read what that does and approved exactly it. */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import EnvironmentManager from "../../../components/studio/ui/admin/environments/EnvironmentManager";
import { responseError } from "../../src/shared/i18n/errors-i18n";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

const GERMAN = "019b1c7e-0000-7000-8000-000000000001";
const met = (key: string, pointers: string[]) => ({
  key,
  kind: "product",
  id: key.split(":")[1],
  revision: 0,
  started: 0,
  conflicts: pointers.map((pointer) => ({
    pointer,
    kind: "changed",
    human: "Helm",
    ai: "Schutzhelm",
    accepted: false,
    terms: pointer.includes("price"),
  })),
  protected: [],
  open: pointers.length > 0,
});
const name = `/translations/${GERMAN}/name`;
const shop = {
  mainLocale: "en-GB",
  currency: "EUR",
  languages: { [GERMAN]: "de-DE" },
};
const change = (key: string, merge?: object) => ({
  key,
  before: { name: "Helmet", price: 20 },
  after: { name: "Helmet", price: 25 },
  digest: `digest ${key}`,
  live: `live ${key}`,
  conflict: true,
  merge,
});
const priced = met("product:helmet", [name, "/price_decimal"]);
const changes = [
  change("product:helmet", {
    ...priced,
    document: { id: "helmet", price_decimal: 1249.5, tax_rate: 19 },
    conflicts: priced.conflicts.map((place) =>
      place.terms ? { ...place, human: 1249.5, ai: 1190 } : place,
    ),
  }),
  change("product:lock", met("product:lock", [])),
  // What a person may not see on both sides, they cannot decide.
  change("promotion:secret"),
];
const releases = [
  {
    id: "abc~1",
    environment: "draft",
    // The server says what the shop calls them today; it no longer has the rule.
    selections: ["product:safety_helmet", "rule:gone"],
    names: { "product:safety_helmet": "Schutzhelm Pro" },
    createdAt: "2026-12-21T10:00:00Z",
    recorded: true,
    takesBack: "abc",
    takenBack: null,
  },
  {
    id: "abc",
    environment: "draft",
    selections: ["product:bag"],
    createdAt: "2026-12-20T10:00:00Z",
    recorded: true,
    takesBack: null,
    takenBack: { id: "abc~1", at: "2026-12-21T10:00:00Z", by: "Mara" },
  },
];
const product = (price: number) => ({ name: "Bag", price });
const units = {
  waiting: {
    key: "product:helmet",
    state: "waits",
    reason: null,
    before: product(20),
    after: product(20),
    merge: met("product:helmet", ["/price_decimal"]),
    facts: null,
  },
  app: {
    key: "app:notes",
    state: "waits",
    reason: "values",
    before: { manifest: { name: "Notes" } },
    after: { manifest: { name: "Notes" } },
    merge: null,
    facts: { losses: [{ entity: "notes", field: "colour", records: 2 }] },
  },
  back: {
    key: "product:bag",
    state: "back",
    reason: null,
    before: product(12),
    after: product(10),
    merge: null,
    facts: { carts: 3 },
  },
  off: {
    key: "rule:new",
    state: "off",
    reason: null,
    before: { name: "New rule" },
    after: { name: "New rule", active: false },
    merge: null,
    facts: null,
  },
  model: {
    key: "model:fleet@2.0.0",
    state: "stays",
    reason: "published",
    before: {},
    after: {},
    merge: null,
    facts: null,
  },
};
const looked = (more: object) => ({
  ...shop,
  release: "abc~1",
  state: "possible",
  createdAt: "2026-12-21T10:00:00Z",
  digest: "seen",
  open: 0,
  units: [units.back, units.off, units.model],
  inputs: ["input:text:team"],
  sells: [{ model: "fleet", from: "2.0.0", to: "1.0.0" }],
  written: 2,
  ...more,
});

type Answer = (path: string, body: any) => unknown;
const open = (answer: Answer) => {
  const request = vi.fn(async (path: string, body?: unknown) => {
    const own = body ? answer(path, body) : undefined;
    if (own) return own;
    return path.endsWith("/diff") ? { ...shop, changes } : { releases };
  });
  render(
    <EnvironmentManager
      request={request}
      environments={[{ id: "draft", name: "Draft" }]}
      onRefresh={async () => {}}
      onSelect={() => {}}
      role="owner"
    />,
    { wrapper: LocaleProvider },
  );
  return request;
};
beforeEach(() => localStorage.setItem("rac-locale", "en-GB"));

describe("a change both shops made", () => {
  it("is released with the side a person chose at each place", async () => {
    const request = open(() => ({ id: "next" }));
    const box = await screen.findAllByRole("checkbox", { name: "Helmet" });
    expect(box).toHaveLength(3);
    // "Select all" leaves out what waits for a look.
    fireEvent.click(screen.getByRole("button", { name: "Select all" }));
    expect(box[0]).not.toBeChecked();
    expect(box[1]).toBeChecked();
    expect(box[2]).toBeDisabled();
    expect(
      screen.getByText(/live shop changed another part of it meanwhile/),
    ).toBeVisible();
    fireEvent.click(box[0]!);
    const places = within(
      screen.getByRole("region", {
        name: "The live shop and the sandbox differ here",
      }),
    );
    // The language is called by its name and the price says that a person has to choose.
    const text = places.getByRole("group", { name: /Texts.*German.*Name/ });
    expect(
      within(places.getByRole("group", { name: "Price" })).getByText(
        /never merged/,
      ),
    ).toBeVisible();
    // A price is written with its currency, a text as its author wrote it.
    const price = within(places.getByRole("group", { name: "Price" }));
    expect(price.getByText("€1,249.50")).toBeVisible();
    expect(price.getByText("€1,190.00")).toBeVisible();
    expect(within(text).getByText("Schutzhelm")).toBeVisible();
    const [live, sandbox] = within(text).getAllByRole("radio");
    expect(live).toBeChecked();
    fireEvent.click(sandbox!);
    fireEvent.click(screen.getByRole("button", { name: /· 2$/ }));
    expect(request).toHaveBeenCalledWith("/api/environments/draft/release", {
      approve: true,
      selections: [
        {
          key: "product:helmet",
          digest: "digest product:helmet",
          live: "live product:helmet",
          decisions: {
            revision: 0,
            decisions: { [name]: "ai", "/price_decimal": "mine" },
          },
        },
        {
          key: "product:lock",
          digest: "digest product:lock",
          live: "live product:lock",
          decisions: { revision: 0, decisions: {} },
        },
      ],
    });
  });
});

describe("a change that waits for another one", () => {
  it.each(["en-GB", "de-DE", "fr-FR", "es-ES"])(
    "says so in %s and not that the service failed",
    (locale) => {
      localStorage.setItem("rac-locale", locale);
      const text = (detail: string) => responseError(detail, 503).message;
      const waits = readFileSync(
        resolve("..", "components/core/src/conversions.rs"),
        "utf8",
      ).match(/"(Another change [^"]+)"/)![1]!;
      expect(text(waits)).not.toBe(text("Anything else"));
    },
  );
});

describe("the list of past releases", () => {
  it("names what a release changed as the shop calls it today", async () => {
    open(() => undefined);
    expect(
      await screen.findByText(/Product: Schutzhelm Pro; Rule: gone/),
    ).toBeVisible();
    expect(screen.queryByText(/safety_helmet/)).toBeNull();
  });
});

describe("taking a release back", () => {
  const start = async (answer: Answer) => {
    const request = open(answer);
    // Of a chain only the last release goes back.
    const button = await screen.findByRole("button", { name: "Take back" });
    expect(screen.getByText(/^Taken back on .* by Mara$/)).toBeVisible();
    expect(screen.getByText(/^Takes back the release of /)).toBeVisible();
    fireEvent.click(button);
    const region = within(
      await screen.findByRole("region", { name: /^Take back the release of/ }),
    );
    return { request, region };
  };

  it("shows what it does and approves exactly that", async () => {
    const { request, region } = await start((path) =>
      path.endsWith("/review") ? looked({}) : { id: "abc~2" },
    );
    const back = within(
      await region.findByRole("region", { name: "Comes back" }),
    );
    expect(back.getByText("Price").closest("div")).toHaveTextContent(
      "€12.00 €10.00",
    );
    expect(
      back.getByText("Open carts that get the earlier price: 3"),
    ).toBeVisible();
    expect(
      region.getByRole("region", { name: /^Is switched off/ }),
    ).toHaveTextContent("New rule");
    expect(
      region.getByRole("region", { name: "Stays as it is" }),
    ).toHaveTextContent("Agreements refer to this version");
    expect(
      region.getByText("fleet is sold in version 1.0.0 again"),
    ).toBeVisible();
    expect(region.getByText(/^team keeps its value/)).toBeVisible();
    fireEvent.click(
      region.getByRole("button", { name: "Approve and take back: 2" }),
    );
    expect(
      await screen.findByText(/^The release was taken back/),
    ).toBeVisible();
    expect(request).toHaveBeenCalledWith("/api/releases/abc~1/take-back", {
      approve: true,
      digest: "seen",
      decisions: {},
      keep: [],
      apps: {},
    });
  });

  it("offers to leave the settings that name an earlier version, and says that the model is not on sale then", async () => {
    const settings = { ...units.back, key: "settings", facts: null };
    const { request, region } = await start((path, ask) =>
      path.endsWith("/review")
        ? looked(
            ask.keep.length
              ? {
                  units: [{ ...settings, state: "left" }],
                  sells: [{ model: "fleet", from: "2.0.0", to: null }],
                }
              : { units: [{ ...settings, state: "sells" }] },
          )
        : undefined,
    );
    fireEvent.click(
      await region.findByRole("button", { name: /^Leave this as it is/ }),
    );
    expect(await region.findByText("fleet is no longer on sale")).toBeVisible();
    expect(request).toHaveBeenLastCalledWith(
      "/api/releases/abc~1/take-back/review",
      { decisions: {}, keep: ["settings"], apps: {} },
    );
  });

  it("asks again with every choice before it can be approved", async () => {
    const { request, region } = await start((path, ask) => {
      if (!path.endsWith("/review")) return undefined;
      const decided = ask.decisions["product:helmet"] && ask.apps.notes;
      return decided
        ? looked({ units: [{ ...units.waiting, state: "back" }], open: 0 })
        : looked({ units: [units.waiting, units.app, units.back], open: 2 });
    });
    const check = await region.findByRole("button", {
      name: "Check with these choices",
    });
    // Values of an app are deleted only when somebody says so.
    expect(check).toBeDisabled();
    expect(
      region.getByText(/^Records with a value in notes › colour,.*: 2\./),
    ).toBeVisible();
    fireEvent.click(
      region.getByRole("radio", { name: "Go back and delete the values" }),
    );
    fireEvent.click(region.getByRole("radio", { name: /^Before the release/ }));
    fireEvent.click(check);
    expect(
      await region.findByRole("button", { name: /^Approve and take back/ }),
    ).toBeEnabled();
    expect(request).toHaveBeenLastCalledWith(
      "/api/releases/abc~1/take-back/review",
      {
        decisions: {
          "product:helmet": {
            revision: 0,
            decisions: { "/price_decimal": "ai" },
          },
        },
        keep: [],
        apps: { notes: "back" },
      },
    );
    // Another choice has to be looked at again.
    fireEvent.click(region.getByRole("radio", { name: /^As it is now/ }));
    expect(
      region.getByRole("button", { name: "Check with these choices" }),
    ).toBeEnabled();
  });

  it("names what stands against it and leaves it as it is on request", async () => {
    const refused = {
      unit: "product:bag",
      pointer: "/release/number/product:bag",
      detail: "Server text",
      status: 409,
    };
    const { request, region } = await start((path, ask) =>
      path.endsWith("/review")
        ? looked(
            ask.keep.length
              ? { units: [{ ...units.back, state: "left" }, units.off] }
              : { blocked: refused },
          )
        : undefined,
    );
    const against = await region.findByRole("alert");
    expect(against).toHaveTextContent(/^The product number of Bag already/);
    expect(
      region.getByRole("button", { name: /^Approve and take back/ }),
    ).toBeDisabled();
    fireEvent.click(
      within(against).getByRole("button", { name: "Leave this as it is" }),
    );
    expect(
      await region.findByRole("button", { name: "Take this back too: Bag" }),
    ).toBeVisible();
    expect(request).toHaveBeenLastCalledWith(
      "/api/releases/abc~1/take-back/review",
      { decisions: {}, keep: ["product:bag"], apps: {} },
    );
  });

  const notes = { ...units.app, state: "back", reason: null, facts: null };
  it.each([
    {
      what: "a model on sale",
      pointer: "/release/app/fleet@2.0.0",
      says: /^fleet, version 2\.0\.0 is on sale and would no longer work/,
      unit: notes,
      leave: "Leave this as it is: Notes",
    },
    {
      what: "a port",
      pointer: "/contract/provides",
      says: /^Another active app depends on an interface/,
      unit: notes,
      leave: "Leave this as it is: Notes",
    },
    {
      what: "a version the settings sell",
      pointer: "/release/sale/fleet@2.0.0",
      says: /^The settings of the shop sell fleet, version 2\.0\.0/,
      unit: { ...units.back, key: "offer:offer:fleet", before: product(1) },
      leave: "Leave this as it is: Bag",
    },
  ])(
    "names the part to leave when the refusal speaks of $what",
    async ({ pointer, says, unit, leave }) => {
      const refused = { unit: unit.key, pointer, detail: "Text", status: 409 };
      const { request, region } = await start((path, ask) =>
        path.endsWith("/review")
          ? looked(
              ask.keep.length
                ? { units: [{ ...unit, state: "left" }] }
                : { units: [unit], blocked: refused },
            )
          : undefined,
      );
      const against = await region.findByRole("alert");
      expect(against).toHaveTextContent(says);
      fireEvent.click(within(against).getByRole("button", { name: leave }));
      expect(
        await region.findByRole("button", { name: /^Take this back too: / }),
      ).toBeVisible();
      expect(request).toHaveBeenLastCalledWith(
        "/api/releases/abc~1/take-back/review",
        { decisions: {}, keep: [unit.key], apps: {} },
      );
    },
  );

  it("offers no button where no part of the release can stay", async () => {
    const pointer = "/release/app/fleet@2.0.0";
    const refused = { unit: null, pointer, detail: "Text", status: 409 };
    const { region } = await start((path) =>
      path.endsWith("/review") ? looked({ blocked: refused }) : undefined,
    );
    const against = await region.findByRole("alert");
    expect(within(against).queryByRole("button")).toBeNull();
  });

  it("looks again when the shop changed in between", async () => {
    let reviews = 0;
    const { region } = await start((path) => {
      if (path.endsWith("/review")) return looked({ written: ++reviews });
      throw responseError("Server text", 409, {
        kind: "conflict",
        pointer: "/release/looked/abc~01",
      });
    });
    fireEvent.click(
      await region.findByRole("button", { name: "Approve and take back: 1" }),
    );
    expect(await region.findByRole("alert")).toHaveTextContent(
      "The shop changed since you looked. Look again.",
    );
    expect(
      await region.findByRole("button", { name: "Approve and take back: 2" }),
    ).toBeEnabled();
  });
});
