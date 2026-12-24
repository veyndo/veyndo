/** Triggers and conditions about agreements in the real Flow and Rule Builder, in every interface language. */
import { readFileSync } from "node:fs";
import { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import FlowBuilder from "../../../components/marketing/ui/admin/automation/FlowBuilder";
import RuleBuilder, {
  type AutomationCatalog,
  type Rule,
} from "../../../components/marketing/ui/admin/automation/RuleBuilder";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

const source = readFileSync("../crates/flow-graph/src/catalog.rs", "utf8");
const events = [
  ...source
    .slice(source.indexOf("pub const EVENTS"), source.indexOf("];"))
    .matchAll(/"([^"]+)"/g),
].map((match) => match[1]);
const catalog: AutomationCatalog = {
  conditions: ["alwaysValid", "contextField", "notContainer"],
  events,
  fields: ["order.state", "obligation.openSteps", "obligation.openCount"],
  fieldKinds: {
    "obligation.openSteps": {
      kind: "steps",
      operators: ["contains", "empty"],
    },
    "obligation.openCount": { kind: "number", operators: ["=", ">"] },
  },
  apps: [],
};

it.each(["en-GB", "de-DE", "fr-FR", "es-ES"])(
  "every built-in trigger has a name in %s",
  (locale) => {
    localStorage.setItem("rac-locale", locale);
    render(
      <FlowBuilder
        data={{ event: "obligation.overdue", condition: {}, action: "note" }}
        update={() => {}}
        catalog={catalog}
      />,
      { wrapper: LocaleProvider },
    );
    expect(events).toContain("payout.released");
    expect(events).toContain("payout.recovered");
    const options = [
      ...document.querySelectorAll<HTMLOptionElement>(
        ".flow-stage:first-child option",
      ),
    ];
    expect(options).toHaveLength(events.length);
    expect(
      options.filter((option) => option.textContent === option.value),
    ).toEqual([]);
  },
);

function Editor({ onRule }: { onRule: (rule: Rule) => void }) {
  const [rule, setRule] = useState<Rule>({
    type: "contextField",
    field: "order.state",
    operator: "=",
    value: "open",
  });
  return (
    <RuleBuilder
      value={rule}
      catalog={catalog}
      onChange={(next) => {
        setRule(next);
        onRule(next);
      }}
    />
  );
}

it("a condition on an obligation offers its operators and the obligations by name", () => {
  localStorage.setItem("rac-locale", "de-DE");
  let rule: Rule = {};
  render(<Editor onRule={(next) => (rule = next)} />, {
    wrapper: LocaleProvider,
  });
  const [, field] = screen.getAllByRole("combobox");
  fireEvent.change(field, { target: { value: "obligation.openSteps" } });
  const [, , operator, step] =
    screen.getAllByRole<HTMLSelectElement>("combobox");
  expect([...operator.options].map((option) => option.text)).toEqual([
    "ist",
    "gibt es nicht",
  ]);
  fireEvent.change(step, { target: { value: "veyndo:obligation:shipment" } });
  expect(step.selectedOptions[0].text).toBe("Pakete versenden");
  expect(rule).toEqual({
    type: "contextField",
    field: "obligation.openSteps",
    operator: "contains",
    value: "veyndo:obligation:shipment",
  });
  fireEvent.change(field, { target: { value: "obligation.openCount" } });
  fireEvent.change(screen.getByRole("spinbutton"), { target: { value: "2" } });
  expect(rule).toEqual({
    type: "contextField",
    field: "obligation.openCount",
    operator: "=",
    value: 2,
  });
  fireEvent.change(field, { target: { value: "order.state" } });
  expect(rule).toMatchObject({ operator: "=", value: "" });
});
