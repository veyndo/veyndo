/** Reviewing an editor draft must target the active sandbox, not the first unrelated environment. */
import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { it, expect, vi } from "vitest";
import EnvironmentManager from "../../../components/studio/ui/admin/environments/EnvironmentManager";
it("opens release review for the active editor sandbox", async () => {
  const request = vi.fn(async (path: string) =>
    path.endsWith("/diff") ? { changes: [] } : { releases: [] },
  );
  render(
    <EnvironmentManager
      request={request}
      environments={[
        { id: "unrelated", name: "Other work" },
        { id: "design", name: "Shop design" },
      ]}
      initialId="design"
      onRefresh={async () => {}}
      onSelect={() => {}}
      role="owner"
    />,
  );
  expect(screen.getByRole("combobox")).toHaveValue("design");
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith("/api/environments/design/diff"),
  );
  expect(request).not.toHaveBeenCalledWith("/api/environments/unrelated/diff");
});

it("labels product releases in the shop main language when the interface translation is absent", async () => {
  const request = vi.fn(async (path: string) =>
    path.endsWith("/diff")
      ? {
          mainLocale: "it-IT",
          changes: [
            {
              key: "product:chair",
              before: null,
              after: {
                name: { "it-IT": "Poltrona", "en-GB": "Wrong fallback" },
              },
              digest: "reviewed",
              conflict: false,
            },
          ],
        }
      : { releases: [] },
  );
  render(
    <EnvironmentManager
      request={request}
      environments={[{ id: "draft", name: "Draft" }]}
      onRefresh={async () => {}}
      onSelect={() => {}}
      role="owner"
    />,
  );
  expect(
    await screen.findByRole("checkbox", { name: "Poltrona" }),
  ).toBeEnabled();
  expect(screen.queryByText("Wrong fallback")).not.toBeInTheDocument();
});

it("clears selected changes immediately when another sandbox is selected", async () => {
  let resolve!: (value: unknown) => void;
  const request = vi.fn(async (path: string) => {
    if (path.includes("/first/diff"))
      return {
        changes: [
          {
            key: "theme:first",
            before: {},
            after: {},
            digest: "first-revision",
            conflict: false,
          },
        ],
      };
    if (path.includes("/second/diff"))
      return new Promise((r) => {
        resolve = r;
      });
    return { releases: [] };
  });
  render(
    <EnvironmentManager
      request={request}
      environments={[
        { id: "first", name: "First" },
        { id: "second", name: "Second" },
      ]}
      onRefresh={async () => {}}
      onSelect={() => {}}
      role="owner"
    />,
  );
  const selected = await screen.findByRole("checkbox", { name: "theme:first" });
  fireEvent.click(selected);
  fireEvent.change(screen.getByRole("combobox"), {
    target: { value: "second" },
  });
  expect(screen.queryByRole("checkbox")).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: /· 0$/ })).toBeDisabled();
  await act(async () =>
    resolve({
      changes: [
        {
          key: "theme:second",
          before: {},
          after: {},
          digest: "second-revision",
          conflict: false,
        },
      ],
    }),
  );
  expect(
    await screen.findByRole("checkbox", { name: "theme:second" }),
  ).not.toBeChecked();
  expect(request.mock.calls.some(([path]) => path.endsWith("/release"))).toBe(
    false,
  );
});

it("shows concurrent edits and publishes only the explicitly reviewed reversal", async () => {
  const request = vi.fn(async (path: string, body?: unknown) => {
    if (path.endsWith("/release")) return { id: "r2", body };
    if (path.endsWith("/diff"))
      return {
        lock: { revision: "lock-123", units: {} },
        changes: [
          {
            key: "product:coffee",
            strategy: "merge",
            digest: "new",
            conflict: false,
            stagedParts: ["translations/en"],
            liveParts: ["definition"],
          },
          {
            key: "experience",
            strategy: "conflict",
            conflicts: ["headline"],
            conflict: true,
          },
        ],
        reverts: [
          {
            key: "product:coffee",
            strategy: "revert",
            revertId: "r1",
            digest: "inverse",
            conflict: false,
            stagedParts: ["translations/de"],
          },
        ],
      };
    return { releases: [] };
  });
  render(
    <EnvironmentManager
      request={request}
      environments={[{ id: "draft", name: "Draft" }]}
      onRefresh={async () => {}}
      onSelect={() => {}}
      role="owner"
    />,
  );
  expect(
    await screen.findByText("Mit dem aktuellen Shopstand zusammengeführt"),
  ).toBeInTheDocument();
  expect(screen.getByText("headline")).toBeInTheDocument();
  expect(screen.getByRole("checkbox", { name: "experience" })).toBeDisabled();
  fireEvent.click(screen.getByRole("checkbox", { name: "product:coffee" }));
  fireEvent.click(screen.getByRole("button", { name: /Rücknahmen prüfen/ }));
  const row = screen.getByRole("checkbox", { name: "product:coffee" });
  expect(row).not.toBeChecked();
  fireEvent.click(row);
  fireEvent.click(
    screen.getByRole("button", {
      name: /Ausgewählte Inhalte wiederherstellen/,
    }),
  );
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith("/api/environments/draft/release", {
      approve: true,
      revision: "lock-123",
      selections: [
        { key: "product:coffee", digest: "inverse", revertId: "r1" },
      ],
    }),
  );
});
