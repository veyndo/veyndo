/** Merchant intent becomes a bounded, reviewed mission before any provider or native operation is used. */
import { render, screen, fireEvent } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { LocaleScope } from "../../src/shared/i18n/i18n";
import MissionBuilder from "../../../components/apps/ui/admin/developer/MissionBuilder";

const offers = [
  {
    id: "oak_220",
    title: "Oak 220",
    quantity: 1,
    scale: 2,
    currency: "EUR",
    grossMinor: 157900,
  },
  {
    id: "oak_180",
    title: "Oak 180",
    quantity: 1,
    scale: 2,
    currency: "EUR",
    grossMinor: 129900,
  },
];
function setup(withPreflight = false) {
  const request = vi.fn(async (_path: string, body: any) => {
    const { name, arguments: args } = body.params;
    const job = {
      taskId: "job_1",
      commerce: { digest: "bound", completed: 0, total: 6 },
    };
    if (name === "merchant.run.status")
      return {
        result: {
          structuredContent: { ...job, state: "running", revision: 4 },
        },
      };
    if (name === "merchant.run.cancel")
      return {
        result: {
          structuredContent: { ...job, state: "cancelled", revision: 5 },
        },
      };
    const m = args.program;
    return {
      result: {
        structuredContent: args.approve
          ? { ...job, state: "queued", revision: 3 }
          : {
              requestId: args.requestId,
              digest: "bound",
              queued: false,
              storageReady: true,
              preflight:
                args.preflight &&
                (m.tasks[0].tryRemaining
                  ? {
                      paths: 2,
                      passed: 2,
                      failed: 0,
                      requireAll: true,
                      admissible: true,
                      allPassed: true,
                    }
                  : {
                      paths: 2,
                      passed: 1,
                      failed: 1,
                      requireAll: true,
                      admissible: false,
                      allPassed: false,
                      counterexample: {
                        choices: { preferred: { choice: "option_1" } },
                        unmet: [["preferred"]],
                        tasks: [
                          {
                            agent: "buyer",
                            task: "preferred",
                            state: "checked",
                            passed: false,
                            attempts: [{ option: "option_1", passed: false }],
                          },
                        ],
                      },
                    }),
              calls: m.agents[0].maxCalls,
              scope: "stage",
              mission: {
                ...m,
                maxCalls: m.agents[0].maxCalls,
                maxDecisions: m.agents[0].maxDecisions,
              },
            },
      },
    };
  });
  render(
    <LocaleScope locale="de-DE">
      <MissionBuilder
        businessDraft={withPreflight ? '{"format":3,"id":"store"}' : undefined}
        request={request}
        scope="stage"
        offers={offers}
        provider="ollama"
        model="local"
      />
    </LocaleScope>,
  );
  fireEvent.click(screen.getByText("Ziel an Agenten übergeben"));
  fireEvent.change(screen.getByLabelText("Ziel und Auswahlkriterien"), {
    target: { value: "Tisch fürs Büro" },
  });
  fireEvent.change(screen.getByLabelText(/Warenkorblimit/), {
    target: { value: "145000" },
  });
  return request;
}
it("binds a fallback to a failed outcome and allows the merchant to stop the original run", async () => {
  const request = setup();
  fireEvent.click(screen.getByText("Auftrag für eine Stunde vorbereiten"));
  expect(request).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText("Auftrag prüfen"));
  const accept = await screen.findByText("Auftrag freigeben und starten");
  const source = request.mock.calls[0][1].params.arguments.program;
  expect(source.tasks[1].when).toEqual({ preferred: false });
  expect(source.agents[2].resources).toEqual(["oak_180"]);
  expect(source.tasks[0].options[0].action.limitMinor).toEqual(145000);
  fireEvent.click(accept);
  fireEvent.click(await screen.findByText("Auftrag stoppen"));
  expect(request.mock.calls[1][1].params.arguments).toMatchObject({
    approve: true,
    digest: "bound",
    program: source,
  });
  expect(request.mock.calls[2][1].params).toMatchObject({
    name: "merchant.run.cancel",
    arguments: { approve: true, id: "job_1", revision: 3 },
  });
  expect(await screen.findByText(/cancelled/)).toBeVisible();
});
it("requires opt in to a single provider choice and invalidates the preview after a limit edit", async () => {
  const request = setup();
  fireEvent.click(screen.getByLabelText(/genau ein Angebot/));
  fireEvent.click(screen.getByText("Auftrag für eine Stunde vorbereiten"));
  fireEvent.click(screen.getByText("Auftrag prüfen"));
  expect(await screen.findByText(/Modellaufrufe können Kosten/)).toBeVisible();
  const doc = request.mock.calls[0][1].params.arguments.program;
  expect(doc.tasks).toHaveLength(1);
  expect(doc.agents[1].inference).toEqual({
    provider: "ollama",
    model: "local",
  });
  fireEvent.change(screen.getByLabelText(/Warenkorblimit/), {
    target: { value: "130000" },
  });
  expect(screen.queryByText("Auftrag freigeben und starten")).toBeNull();
  expect(request).toHaveBeenCalledTimes(1);
});

it.each(["valid", "price", "model", "criteria", "omission", "duplicate"])(
  "checks the proposed team before private review (%s)",
  async (variant) => {
    const request = vi.fn();
    const parentRequest = vi.fn(async (_path: string, body: any) => ({
      queued: false,
      environment: "stage",
      admissionChecked: false,
      planner: body.inference,
      missionSource: {
        format: 5,
        scope: "stage",
        objective: body.prompt,
        expiresAt: body.mandate.expiresAt,
        agents: [
          {
            id: "owner",
            inference:
              variant === "model"
                ? { provider: "openai", model: "different" }
                : null,
            maxCalls: body.mandate.maxCalls,
            maxDecisions: body.mandate.maxDecisions,
          },
        ],
        tasks: [
          {
            id: "first",
            options:
              variant === "price"
                ? body.mandate.options.map((o: any) => ({
                    ...o,
                    action: { ...o.action, limitMinor: 999999 },
                  }))
                : variant === "omission"
                  ? body.mandate.options.slice(1)
                  : variant === "duplicate"
                    ? [...body.mandate.options, body.mandate.options[0]]
                    : body.mandate.options.map((o: any) => ({
                        action: o.action,
                        label: o.label,
                        id: o.id,
                      })),
          },
        ],
        success: variant === "criteria" ? [["first"], ["first"]] : [["first"]],
      },
    }));
    render(
      <LocaleScope locale="de-DE">
        <MissionBuilder
          scope="stage"
          offers={offers}
          request={request}
          parentRequest={parentRequest}
          provider="ollama"
          model="local"
        />
      </LocaleScope>,
    );
    fireEvent.click(screen.getByText("Ziel an Agenten übergeben"));
    fireEvent.change(screen.getByLabelText("Ziel und Auswahlkriterien"), {
      target: { value: "Tisch fürs Büro" },
    });
    fireEvent.change(screen.getByLabelText(/Warenkorblimit/), {
      target: { value: "145000" },
    });
    fireEvent.click(
      screen.getByText("Modell eine Aufgabenverteilung vorschlagen lassen"),
    );
    if (variant !== "valid") {
      expect(await screen.findByRole("alert")).toBeVisible();
      expect(screen.queryByText("Auftrag prüfen")).toBeNull();
      expect(request).not.toHaveBeenCalled();
      return;
    }
    expect(await screen.findByText("Auftrag prüfen")).toBeVisible();
    expect(request).not.toHaveBeenCalled();
    expect(parentRequest.mock.calls[0][1].mandate).toMatchObject({
      maxCalls: 6,
      maxDecisions: 0,
      outcomes: [["option_1", "option_2"]],
    });
    expect(
      parentRequest.mock.calls[0][1].mandate.options[1].action.limitMinor,
    ).toEqual(145000);
  },
);

it("blocks a failing reachable choice until the newly reserved fallback passes all paths", async () => {
  const request = setup(true);
  fireEvent.click(screen.getByLabelText(/genau ein Angebot/));
  fireEvent.click(screen.getByText("Auftrag für eine Stunde vorbereiten"));
  fireEvent.click(screen.getByText("Auftrag prüfen"));
  expect(await screen.findByText(/Erfolgreiche Abläufe 1 \/ 2/)).toBeVisible();
  expect(screen.getByText(/Freigabe gesperrt/)).toBeVisible();
  expect(screen.getByText("Auftrag freigeben und starten")).toBeDisabled();
  expect(request.mock.calls[0][1].params.arguments.preflight).toEqual({
    business: { format: 3, id: "store" },
    requireAll: true,
  });
  fireEvent.click(screen.getByLabelText(/übrigen erlaubten Angebote/));
  expect(screen.queryByText("Auftrag freigeben und starten")).toBeNull();
  fireEvent.click(screen.getByText("Auftrag für eine Stunde vorbereiten"));
  fireEvent.click(screen.getByText("Auftrag prüfen"));
  expect(await screen.findByText(/Erfolgreiche Abläufe 2 \/ 2/)).toBeVisible();
  const checked = request.mock.calls[1][1].params.arguments;
  expect(checked.program.agents[1].maxCalls).toBe(6);
  expect(checked.program.tasks[0].tryRemaining).toBe(true);
  fireEvent.click(screen.getByText("Auftrag freigeben und starten"));
  expect(await screen.findByText("Auftrag stoppen")).toBeVisible();
  expect(request.mock.calls[2][1].params.arguments).toMatchObject({
    ...checked,
    approve: true,
    digest: "bound",
  });
});
