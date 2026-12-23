/** The next steps of the workspace: a product is named by the step or by the catalog, in the language of the reader, and keeps its ID where the catalog has no answer. */
import { fireEvent, render, screen, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import WorkSuggestions from "../../../components/studio/ui/admin/workspace/WorkSuggestions";
import { StudioContext } from "../../src/admin/shell/StudioContext";
import type { StudioController } from "../../src/admin/shell/useStudioController";
import { QueryProvider } from "../../src/kit/query";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

const stock = (entity: string, productName?: string) => ({
  id: `stock:${entity}`,
  kind: "stock",
  entity,
  ...(productName ? { productName } : {}),
  tab: "productData",
});

it("names a sold-out product and opens it, and keeps the ID of one it cannot read", async () => {
  const openEntity = vi.fn();
  const request = vi.fn(async (path: string) => {
    if (path === "/api/studio/work")
      return {
        items: [
          stock("scarf"),
          stock("mug"),
          stock("gone"),
          stock("lamp", "Desk lamp"),
        ],
      };
    if (path === "/api/merchant/products/scarf")
      return {
        mainLocale: "de-DE",
        translations: {
          de: { name: "Weicher Schal" },
          en: { name: "Soft scarf" },
        },
      };
    // A product without a name in this language shows the one of the main language.
    if (path === "/api/merchant/products/mug")
      return { mainLocale: "de-DE", translations: { de: { name: "Becher" } } };
    throw new Error("Product not found");
  });
  render(
    <LocaleProvider>
      <QueryProvider scope="next-steps">
        <StudioContext.Provider
          value={{ request, openEntity } as unknown as StudioController}
        >
          <WorkSuggestions />
        </StudioContext.Provider>
      </QueryProvider>
    </LocaleProvider>,
  );
  const step = (name: string) =>
    screen.findByRole("button", { name: `Check sold-out product ${name}` });
  expect(within(await step("Soft scarf")).queryByText("scarf")).toBeNull();
  await step("Becher");
  await step("gone");
  // A step that carries the name of its product needs no second read.
  await step("Desk lamp");
  expect(
    request.mock.calls.some(([path]) => path.endsWith("/products/lamp")),
  ).toBe(false);
  fireEvent.click(await step("Soft scarf"));
  expect(openEntity).toHaveBeenCalledWith("productData", "scarf");
});
