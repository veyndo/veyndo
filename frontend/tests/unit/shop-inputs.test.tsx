/** Named inputs in the real Rule Builder, flow steps and value panel: a name instead of a raw reference, a warning without a value, and a revision-bound save. */
import { useState } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import AutomationView from "../../../components/marketing/ui/admin/automation/AutomationView";
import FlowActionFields from "../../../components/marketing/ui/admin/automation/FlowActionFields";
import RuleBuilder, {
  type AutomationCatalog,
  type Rule,
} from "../../../components/marketing/ui/admin/automation/RuleBuilder";
import ShopInputs from "../../../components/marketing/ui/admin/automation/ShopInputs";
import { namedInputs } from "../../../components/marketing/ui/admin/automation/shop-inputs";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

const catalog: AutomationCatalog = {
  conditions: ["andContainer", "customerGroup", "contextField"],
  events: ["order.placed"],
  fields: ["customer.email"],
  apps: [],
};
const run = (fn: () => Promise<void>) => fn();

it("finds the inputs of a definition by name and leaves every other text alone", () => {
  expect([
    ...namedInputs({
      condition: { values: ["input:customerGroup:group_b2b", "b2b"] },
      steps: [{ to: "input:mail:desk" }, { to: "input:mail:Desk" }, null],
      note: "Send input:mail:desk",
    }),
  ]).toEqual([
    ["desk", "mail"],
    ["group_b2b", "customerGroup"],
  ]);
});

it.each([
  ["en-GB", "Email address", "does not run"],
  ["de-DE", "E-Mail-Adresse", "läuft das in diesem Shop nicht"],
  ["fr-FR", "Adresse e-mail", "ne s’exécute pas"],
  ["es-ES", "Correo", "no se ejecuta"],
])("says in %s which input has no value here", (locale, kind, warning) => {
  localStorage.setItem("rac-locale", locale);
  render(
    <ShopInputs
      request={vi.fn()}
      definition={{ a: "input:mail:desk", b: "input:customerGroup:buyers" }}
      inputs={[
        { id: "desk", revision: 1, data: { kind: "mail" } },
        {
          id: "buyers",
          revision: 4,
          data: { kind: "customerGroup", value: "b2b" },
        },
      ]}
      disabled={false}
      run={run}
    />,
    { wrapper: LocaleProvider },
  );
  expect(screen.getByLabelText(`desk · ${kind}`)).toHaveValue("");
  expect(screen.getAllByText(new RegExp(warning))).toHaveLength(1);
});

it("saves one value with its revision and kind, and waits for the definition before a new name", async () => {
  localStorage.setItem("rac-locale", "en-GB");
  const request = vi.fn(async () => ({ saved: true, revision: 8 }));
  render(
    <ShopInputs
      request={request}
      definition={{ to: "input:mail:desk", hook: "input:webhook:erp" }}
      inputs={[
        { id: "desk", revision: 7, data: { kind: "mail", value: "a@b.test" } },
      ]}
      disabled={false}
      run={run}
    />,
    { wrapper: LocaleProvider },
  );
  expect(screen.getByLabelText("erp · Web address")).toBeDisabled();
  const save = screen.getByRole("button", { name: "Save value of desk" });
  expect(save).toBeDisabled();
  fireEvent.change(screen.getByLabelText("desk · Email address"), {
    target: { value: " c@d.test " },
  });
  fireEvent.click(save);
  await waitFor(() => expect(request).toHaveBeenCalledTimes(1));
  expect(request).toHaveBeenCalledWith(
    "/api/automation/inputs/desk",
    { revision: 7, data: { kind: "mail", value: "c@d.test" } },
    "PUT",
  );
});

it("a condition and a step show the name of an input and replace it as a whole", () => {
  localStorage.setItem("rac-locale", "en-GB");
  let rule: Rule = {};
  let config: Rule = {};
  function Editor() {
    const [value, setValue] = useState<Rule>({
      type: "andContainer",
      children: [
        {
          type: "customerGroup",
          operator: "=",
          values: ["input:customerGroup:buyers"],
        },
        {
          type: "contextField",
          field: "customer.email",
          operator: "=",
          value: "input:mail:desk",
        },
      ],
    });
    rule = value;
    return <RuleBuilder value={value} onChange={setValue} catalog={catalog} />;
  }
  render(<Editor />, { wrapper: LocaleProvider });
  expect(screen.getByRole("button", { name: /buyers/ })).toBeVisible();
  expect(document.body.textContent).not.toContain("input:");
  fireEvent.click(screen.getByRole("button", { name: /desk · Email address/ }));
  expect(rule.children[1].value).toBe("");

  render(
    <FlowActionFields
      action="action.change.customer.group"
      config={{ groupId: "input:customerGroup:buyers" }}
      onChange={(next) => (config = next)}
    />,
    { wrapper: LocaleProvider },
  );
  fireEvent.click(
    screen.getByRole("button", { name: /buyers · Customer group/ }),
  );
  expect(config.groupId).toBe("");
});

it("after a save the editor shows the names the server gave and the value of this shop", async () => {
  localStorage.setItem("rac-locale", "en-GB");
  const rule = (value: string) => ({
    name: { "en-GB": "Buyers" },
    active: true,
    condition: { type: "customerGroup", operator: "=", values: [value] },
  });
  let saved = false;
  const request = vi.fn(async (path: string, _body?: unknown, method = "") => {
    if (path === "/api/automation/catalog") return catalog;
    if (path === "/api/automation/rules/buyers" && method === "PUT") {
      saved = true;
      return {
        saved: true,
        revision: 2,
        data: rule("input:customerGroup:group_b2b"),
        inputs: [],
      };
    }
    if (path === "/api/automation")
      return {
        rules: [
          {
            id: "buyers",
            revision: saved ? 2 : 1,
            data: rule(saved ? "input:customerGroup:group_b2b" : "b2b"),
          },
        ],
        promotions: [],
        flows: [],
        channels: [],
        jobs: [],
        inputs: saved
          ? [
              {
                id: "group_b2b",
                revision: 1,
                data: { kind: "customerGroup", value: "b2b" },
              },
            ]
          : [],
      };
    if (path === "/store-api/context")
      return { mainLocale: "en-GB", availableLocales: ["en-GB"] };
    if (path === "/api/auth/access")
      return { permissions: ["automation.read", "automation.manage"] };
    return { elements: [], jobs: [] };
  });
  render(<AutomationView request={request as never} role="owner" />, {
    wrapper: LocaleProvider,
  });
  await screen.findByRole("button", { name: "b2b ×" });
  expect(screen.queryByText("Values in this shop")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Save configuration" }));
  expect(
    await screen.findByLabelText("group_b2b · Customer group"),
  ).toHaveValue("b2b");
  expect(screen.getByRole("button", { name: "group_b2b ×" })).toBeVisible();
  expect(screen.queryByRole("button", { name: "b2b ×" })).toBeNull();
});
