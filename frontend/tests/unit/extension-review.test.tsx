/** A server-bound review must survive the UI journey without implicit approval. */
import ExtensionReview from "../../../components/apps/ui/admin/developer/ExtensionReview";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { LocaleScope } from "../../src/shared/i18n/i18n";

it("requires a fresh independent review after every edit", async () => {
  const source = { format: 4, modules: [], checks: [] };
  const report = {
    format: 4,
    goal: "Equipment loans",
    ready: true,
    reviewDigest: "receipt",
    permissions: ["data.write"],
    target: { scope: "sandbox", locale: "en-GB" },
    lock: { bindings: [], order: ["loans"] },
    modules: [],
    gaps: [],
    independentReviewer: false,
    ticket: "sealed",
  };
  const parent = vi.fn(async () => ({
    environment: "sandbox",
    extensionSource: source,
  }));
  const request = vi.fn(async (_path: string, body: any) => ({
    result: {
      structuredContent:
        body.params.name === "merchant.operations.package"
          ? structuredClone(report)
          : {
              published: false,
              scope: "sandbox",
              digest: "receipt",
              installations: [{ app: "loans" }],
            },
    },
  }));
  render(
    <LocaleScope locale="en-GB">
      <ExtensionReview
        environment="sandbox"
        request={request}
        parentRequest={parent}
        provider="local"
        model="model"
      />
    </LocaleScope>,
  );
  fireEvent.click(screen.getByText("Build connected extensions"));
  fireEvent.change(screen.getAllByRole("textbox")[0], {
    target: { value: "Manage loans" },
  });
  fireEvent.click(screen.getByRole("button", { name: /Draft modules/ }));
  const review = screen.getByRole("button", { name: /Check dependencies/ });
  await waitFor(() => expect(review).toBeEnabled());
  expect(request).not.toHaveBeenCalled();
  fireEvent.click(review);
  await screen.findByText("Equipment loans");
  const boxes = screen.getAllByRole("textbox") as HTMLTextAreaElement[];
  expect(JSON.parse(boxes[2].value).ticket).toBe("sealed");
  const install = () =>
    screen.queryByRole("button", { name: /Approve and install/ });
  expect(install()).toBeNull();
  fireEvent.change(boxes[1], { target: { value: boxes[2].value } });
  Object.assign(report, { independentReviewer: true, ticket: undefined });
  fireEvent.click(review);
  await waitFor(() => expect(install()).toBeEnabled());
  fireEvent.change(boxes[1], { target: { value: boxes[1].value + " " } });
  expect(install()).toBeNull();
  fireEvent.click(review);
  await waitFor(() => expect(install()).toBeEnabled());
  fireEvent.click(install()!);
  expect(await screen.findByRole("status")).toHaveTextContent(
    "Installed in the private sandbox only.",
  );
  expect(request.mock.calls.at(-1)?.[1].params.arguments).toEqual({
    source: { ...source, ticket: "sealed" },
    approve: true,
    digest: "receipt",
    permissions: ["data.write"],
  });
});
