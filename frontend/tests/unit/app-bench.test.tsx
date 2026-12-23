/** The test bench edits situations, shows what the real module answered and only claims a result for the draft it ran. */
import { useState } from "react";
import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { expect, it, vi } from "vitest";
import furniturePackage from "../../../extensions/apps/furniture-configurator/manifest.json";
import pricingPackage from "../../../extensions/apps/snapshot-pricing/manifest.json";
import AppConfigurationModule from "../../../components/apps/ui/admin/developer/AppConfigurationModule";
import AppConnections from "../../../components/apps/ui/admin/developer/AppConnections";
import AppExampleBench from "../../../components/apps/ui/admin/developer/AppExampleBench";
import { importedManifest } from "../../../components/apps/ui/admin/developer/app-import";
import {
  compile,
  removeEntity,
  renameEntity,
  template,
} from "../../../components/apps/ui/admin/developer/app-model";
import {
  valueOf,
  valueText,
  withCurrency,
} from "../../../components/apps/ui/admin/developer/app-examples";
import type { Manifest } from "../../src/shared/apps/native/types";
import { ContentLanguage } from "../../src/shared/i18n/ContentLanguage";
import { responseError } from "../../src/shared/i18n/errors-i18n";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
const locales = ["en-GB", "de-DE", "fr-FR", "es-ES"];
const pricing = () => importedManifest(structuredClone(pricingPackage))!;
const furniture = () => importedManifest(structuredClone(furniturePackage))!;
type Editor = (props: {
  manifest: Manifest;
  onChange: (m: Manifest) => void;
}) => React.ReactNode;
/** Renders an editor over live state and returns the current definition. */
function edit(start: Manifest, view: Editor) {
  const state = { current: start };
  function Harness() {
    const [m, set] = useState(start);
    state.current = m;
    return (
      <LocaleProvider>
        <ContentLanguage locales={locales} mainLocale="en-GB">
          {view({ manifest: m, onChange: set })}
        </ContentLanguage>
      </LocaleProvider>
    );
  }
  render(<Harness />);
  return state;
}
const card = (name: string) =>
  screen
    .getByRole("heading", { name, level: 4 })
    .closest("section") as HTMLElement;
const type = (label: string, value: string, scope: HTMLElement) =>
  fireEvent.change(within(scope).getByLabelText(label), { target: { value } });

it("imports the unchanged Wasm pricing package although it has no views", () => {
  const m = pricing();
  expect(m.commerceHooks).toEqual(pricingPackage.commerceHooks);
  expect(m.capability).toEqual(pricingPackage.capability);
  expect(m.views).toEqual([]);
  expect(importedManifest({ id: "no_runtime", entities: [] })).toBeUndefined();
});

it("runs edited situations and names expected and observed values next to each other", async () => {
  const request = vi.fn(async (_path: string, body?: unknown) => {
    const { manifest } = body as { manifest: Manifest };
    const examples = manifest.capability!.examples.map((e, index) => {
      const observed = {
        ...e.expected,
        adjustment: { ...e.expected.adjustment, minor: 24 },
      };
      return {
        kind: "commerce",
        id: e.id,
        pointer: `/capability/examples/${index}`,
        expected: e.expected,
        observed,
        error: null,
        passed: e.expected.adjustment.minor === 24,
      };
    });
    return { examples, passed: examples.every((e) => e.passed) };
  });
  const start = pricing();
  start.capability!.examples = [start.capability!.examples[1]];
  const state = edit(start, (props) => (
    <AppExampleBench {...props} request={request} />
  ));
  type("Cart total", "24.65", card("One percent"));
  type("Adjustment", "0.25", card("One percent"));
  expect(state.current.capability!.examples[0]).toMatchObject({
    snapshot: { subtotal: { minor: 2465, currency: "EUR", scale: 2 } },
    expected: { adjustment: { minor: 25 } },
  });
  fireEvent.click(
    screen.getByRole("button", { name: "Run the test situations" }),
  );
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "1 of 1 situations give another result",
  );
  expect(request).toHaveBeenCalledWith("/api/developer/examples", {
    manifest: compile(state.current),
  });
  const result = within(card("One percent")).getByLabelText("Result");
  expect(result).toHaveTextContent(
    "Expected€0.25 · accepted · snapshot_priceObserved€0.24 · accepted · snapshot_price",
  );
  // Adopting the observation changes the draft, so the old run no longer counts.
  fireEvent.click(
    screen.getByRole("button", {
      name: "Use the observed result as expected",
    }),
  );
  expect(state.current.capability!.examples[0].expected.adjustment.minor).toBe(
    24,
  );
  expect(screen.queryByLabelText("Result")).toBeNull();
  expect(screen.getByText(/The app changed since the last run/)).toBeVisible();
  fireEvent.click(
    screen.getByRole("button", { name: "Run the test situations" }),
  );
  expect(
    await screen.findByText("Every situation gives its expected result."),
  ).toBeVisible();
});

it("shows the compiler message of a broken module and the reason of a module without an answer", async () => {
  const request = vi
    .fn()
    .mockRejectedValueOnce(
      responseError("expected `)` --> <anon>:7:3", 400, {
        kind: "validation_error",
        pointer: "/commerceHooks/source",
      }),
    )
    .mockResolvedValueOnce({
      passed: false,
      examples: [
        {
          kind: "commerce",
          id: "one_percent",
          pointer: "/capability/examples/1",
          expected: pricingPackage.capability.examples[1].expected,
          observed: null,
          error: "all fuel consumed",
          passed: false,
        },
      ],
    });
  edit(pricing(), (props) => <AppExampleBench {...props} request={request} />);
  const run = screen.getByRole("button", { name: "Run the test situations" });
  fireEvent.click(run);
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "The module source cannot run:expected `)` --> <anon>:7:3",
  );
  fireEvent.click(run);
  await waitFor(() =>
    expect(screen.getByLabelText("Result")).toHaveTextContent(
      "No answer: all fuel consumed",
    ),
  );
});

it("adds, completes and removes situations of a pricing rule", () => {
  const start = pricing();
  start.capability = undefined;
  const state = edit(start, (props) => <AppExampleBench {...props} />);
  expect(
    screen.queryByRole("button", { name: "Run the test situations" }),
  ).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Add a test situation" }));
  const added = card("Test situation");
  type("Title", "Two mugs", added);
  type("Currency", "JPY", card("Two mugs"));
  const data = card("Two mugs");
  fireEvent.change(
    within(data).getByRole("textbox", {
      name: "Further data of the situation",
    }),
    {
      target: {
        value: JSON.stringify({
          items: [
            {
              id: "mug",
              quantity: 2,
              price: { minor: 1245, currency: "JPY", scale: 0 },
            },
          ],
          context: { country: "DE" },
        }),
      },
    },
  );
  expect(state.current.capability!.examples).toEqual([
    expect.objectContaining({
      id: "case_1",
      hook: "price",
      context: { country: "DE" },
      snapshot: {
        subtotal: { minor: 10000, currency: "JPY", scale: 0 },
        items: [
          {
            id: "mug",
            quantity: 2,
            price: { minor: 1245, currency: "JPY", scale: 0 },
          },
        ],
      },
    }),
  ]);
  // Unreadable data stays in the box and never replaces the last valid situation.
  const before = state.current;
  fireEvent.change(
    within(data).getByRole("textbox", {
      name: "Further data of the situation",
    }),
    { target: { value: "{" } },
  );
  expect(state.current).toBe(before);
  expect(
    within(data).getByText(/This is not a valid JSON object/),
  ).toBeInTheDocument();
  fireEvent.click(
    within(data).getByRole("button", { name: "Remove this situation" }),
  );
  expect(state.current.capability!.examples).toEqual([]);
});

it("edits the module, inputs and situations of the furniture configurator", async () => {
  const answer = Promise.resolve({
    passed: false,
    examples: [
      {
        kind: "configuration",
        id: "boundary",
        pointer: "/configuration/inputs/examples/1",
        expected: 4800,
        observed: 5800,
        error: null,
        passed: false,
      },
    ],
  });
  const request = vi.fn(() => answer);
  const state = edit(furniture(), (props) => (
    <AppConnections {...props} onFlows={() => {}} request={request} />
  ));
  // The page has hundreds of fields, and a query by role computes the name of each; these ask only the labels and buttons.
  const source = screen.getByText<HTMLLabelElement>("Module source", {
    selector: "label",
  }).control!;
  const press = (name: string) =>
    fireEvent.click(screen.getByText(name, { selector: "button" }));
  fireEvent.change(source, {
    target: {
      value: furniturePackage.configuration.wasmSource.replace(
        "i64.const 4800",
        "i64.const 5800",
      ),
    },
  });
  expect(state.current.configuration!.wasmSource).toContain("i64.const 5800");
  press("Run the test situations");
  // The page shows the answer as soon as it is there.
  expect(request).toHaveBeenCalledOnce();
  await act(() => answer);
  expect(document.querySelector('[aria-label="Result"]')).toHaveTextContent(
    "Expected€48.00Observed€58.00",
  );
  press("Use the observed result as expected");
  const { examples, ...inputs } = state.current.configuration!.inputs!;
  expect(examples![1].expectedFeeMinor).toBe(5800);
  // Nothing else of the package moves.
  const original = furniturePackage.configuration;
  expect({ ...state.current.configuration, inputs: undefined }).toEqual({
    ...original,
    inputs: undefined,
    wasmSource: original.wasmSource.replace("4800", "5800"),
  });
  const { examples: cases, ...declared } = original.inputs;
  expect(inputs).toEqual(declared);
  expect(examples!.filter((_, i) => i !== 1)).toEqual(
    cases.filter((_, i) => i !== 1),
  );
});

it("carries a renamed input into the module arguments and every situation", () => {
  const state = edit(furniture(), (props) => (
    <AppConfigurationModule {...props} />
  ));
  const width = card("Width in cm");
  const name = within(width).getByLabelText("Technical ID");
  fireEvent.change(name, { target: { value: "depth_cm" } });
  fireEvent.blur(name);
  expect(name).toHaveAccessibleDescription(/Every input needs its own name/);
  expect(state.current.configuration!.inputs!.arguments).toEqual([
    "width_cm",
    "depth_cm",
  ]);
  fireEvent.change(name, { target: { value: "width_mm" } });
  fireEvent.blur(name);
  const { inputs, inputField } = state.current.configuration!;
  expect(inputs!.arguments).toEqual(["width_mm", "depth_cm"]);
  expect(inputField).toBe("material");
  expect(inputs!.examples![1].fields).toEqual({
    material: "oak",
    width_mm: 241,
    depth_cm: 80,
  });
  fireEvent.click(
    within(card("Depth in cm")).getByLabelText(
      "Passed to the module as number 2",
    ),
  );
  expect(state.current.configuration!.inputs!.arguments).toEqual(["width_mm"]);
  fireEvent.click(
    within(card("Depth in cm")).getByRole("button", {
      name: "Remove this input",
    }),
  );
  expect(state.current.configuration!.inputs!.examples![1].fields).toEqual({
    material: "oak",
    width_mm: 241,
  });
});

it("enables a configuration only with a surcharge field and keeps it consistent with its model", () => {
  const plain = template();
  plain.entities[0].fields = plain.entities[0].fields.filter(
    (f) => f.kind !== "integer",
  );
  const { unmount } = render(
    <LocaleProvider>
      <ContentLanguage locales={locales} mainLocale="en-GB">
        <AppConfigurationModule manifest={plain} onChange={vi.fn()} />
      </ContentLanguage>
    </LocaleProvider>,
  );
  expect(
    screen.getByLabelText("Shoppers can configure products with this app"),
  ).toBeDisabled();
  unmount();
  const start = template();
  const library = start.entities[0].name;
  start.entities[0].fields.push({
    name: "fee_minor",
    label: { en: "Surcharge" },
    kind: "integer",
    required: true,
  });
  const state = edit(start, (props) => <AppConfigurationModule {...props} />);
  fireEvent.click(
    screen.getByLabelText("Shoppers can configure products with this app"),
  );
  const made = state.current;
  expect(made.configuration).toMatchObject({
    entity: library,
    priceField: "fee_minor",
    inputField: "input_1",
    inputs: { arguments: ["input_1"] },
  });
  expect(made.slots.map((s) => s.component)).toContain("product-configuration");
  expect(made.permissions).toContain("storefront.slot");
  expect(renameEntity(made, library, "surcharges").configuration!.entity).toBe(
    "surcharges",
  );
  expect(removeEntity(made, library).configuration).toBeUndefined();
});

it("keeps wrong types visible in situations and moves all amounts to another currency", () => {
  expect(valueText("260", "integer")).toBe('"260"');
  expect(valueOf('"260"', "integer")).toBe("260");
  expect(valueOf("260", "integer")).toBe(260);
  expect(valueOf("260", "string")).toBe("260");
  expect(valueOf("", "integer")).toBeUndefined();
  const [example] = pricing().capability!.examples;
  const price = { minor: 500, currency: "EUR", scale: 2 };
  const yen = withCurrency(
    {
      ...example,
      snapshot: {
        ...example.snapshot,
        products: [{ id: "mug", stock: 1, price }],
      },
    },
    "JPY",
  );
  expect(yen.snapshot.products).toEqual([
    { id: "mug", stock: 1, price: { minor: 500, currency: "JPY", scale: 0 } },
  ]);
  expect(yen.expected.adjustment).toEqual({
    minor: 0,
    currency: "JPY",
    scale: 0,
  });
});
