/** Native modules show their contract test, a coding task and handed-in descriptors that stay "not installed" until the running server has their source. */
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import NativeModules from "../../../components/apps/ui/admin/developer/NativeModules";
import { handedIn } from "../../../components/apps/ui/admin/developer/native-modules-model";
import type { RequestFn } from "../../src/admin/shell/studio-types";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

afterEach(() => localStorage.setItem("rac-locale", "en-GB"));
const shipping = {
  name: "shipping",
  version: "1.0.0",
  contractHash: "c".repeat(64),
  sourceHash: "a".repeat(64),
  title: { en: "Split a delivery", de: "Lieferung aufteilen" },
  operations: 1,
};
function show(request: unknown, mayManage = true) {
  return render(
    <LocaleProvider>
      <NativeModules request={request as RequestFn} mayManage={mayManage} />
    </LocaleProvider>,
  );
}

it("tests the contract, names what differs and hands out a task", async () => {
  let descriptors: object[] = [];
  const request = vi.fn(async (path: string, body?: unknown) => {
    if (path.endsWith("/test"))
      return {
        passed: false,
        notObserved: ["GET /store-api/countries"],
        observed: [
          {
            check: "route",
            subject: "GET /api/delivery-days",
            passed: true,
            detail: "",
          },
          {
            check: "table",
            subject: "shipping_methods",
            passed: false,
            detail: "missing in the database",
          },
        ],
      };
    if (path.endsWith("/task"))
      return { task: "Change the native Rust module" };
    if (body) {
      descriptors = [
        {
          module: "shipping",
          state: "not_installed",
          sourceHash: "b".repeat(64),
          createdAt: "",
        },
      ];
      return descriptors[0];
    }
    return { modules: [shipping], descriptors };
  });
  localStorage.setItem("rac-locale", "de-DE");
  show(request);
  await screen.findByText("Lieferung aufteilen");
  fireEvent.click(screen.getByText("Vertrag testen"));
  await screen.findByText(/1 Punkte weichen/);
  expect(screen.getByText(/1 öffentliche Adressen/)).toBeTruthy();
  expect(screen.getByText("shipping_methods").closest("li")!.textContent).toBe(
    "Tabelle shipping_methods missing in the database",
  );
  fireEvent.change(
    screen.getByLabelText("Was soll sich an diesem Modul ändern?"),
    {
      target: { value: "Teillieferungen ab zwei Kartons" },
    },
  );
  fireEvent.click(screen.getByText("Coding-Aufgabe erstellen"));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/developer/modules/shipping/task",
      {
        prompt: "Teillieferungen ab zwei Kartons",
      },
    ),
  );
  const result = await screen.findByRole("textbox", { name: /Ergebnis|JSON/i });
  fireEvent.change(result, { target: { value: '{"id":"shipping.delivery"}' } });
  fireEvent.click(
    within(result.closest("section")!).getAllByRole("button").at(-1)!,
  );
  await screen.findByText("Nicht installiert");
  expect(request).toHaveBeenCalledWith("/api/developer/modules", {
    module: "shipping",
    descriptor: { id: "shipping.delivery" },
  });
});

it("offers no task without the right to develop", async () => {
  show(async () => ({ modules: [shipping], descriptors: [] }), false);
  await screen.findByText("Split a delivery");
  expect(screen.queryByText("Create a coding task")).toBeNull();
  expect(screen.getByText("Test the contract")).toBeTruthy();
});

it("reads an entry alone or inside the request the task names", () => {
  expect(handedIn("shipping", { id: "x" })).toEqual({
    module: "shipping",
    descriptor: { id: "x" },
  });
  expect(
    handedIn("shipping", { module: "pos", descriptor: { id: "x" } }),
  ).toEqual({
    module: "pos",
    descriptor: { id: "x" },
  });
});
