/** Dynamic Admin navigation derived from declared `offerPlan` commitments and caller RBAC rights (V5 P4). */
import { describe, expect, it } from "vitest";
import { deriveModelNavTabs, type Tab } from "../../src/admin/shell/navigation";

const allTabs: Tab[] = [
  "overview",
  "design",
  "assistant",
  "productData",
  "imports",
  "orders",
  "payments",
  "modularCommerce",
  "customers",
  "b2b",
  "b2bQuotes",
  "channels",
  "apps",
  "developers",
  "users",
];

describe("deriveModelNavTabs", () => {
  it("preserves default order when no commitments are supplied", () => {
    expect(deriveModelNavTabs(allTabs, [])).toEqual(allTabs);
  });

  it("prioritizes distinct workspaces for retail, rental, usage and B2B commitments", () => {
    const retail = deriveModelNavTabs(allTabs, ["deliver"]);
    expect(retail.slice(0, 4)).toEqual([
      "productData",
      "orders",
      "imports",
      "channels",
    ]);

    const usage = deriveModelNavTabs(allTabs, ["meter_usage"]);
    expect(usage.slice(0, 2)).toEqual(["modularCommerce", "payments"]);

    const b2b = deriveModelNavTabs(allTabs, ["quote_agreement"]);
    expect(b2b.slice(0, 3)).toEqual(["b2b", "b2bQuotes", "modularCommerce"]);
  });

  it("filters out unauthorized tabs when RBAC rights are restricted", () => {
    const restricted = deriveModelNavTabs(
      allTabs,
      ["meter_usage", "deliver"],
      ["orders.read"],
    );
    expect(restricted).toContain("orders");
    expect(restricted).toContain("modularCommerce");
    expect(restricted).not.toContain("payments");
    expect(restricted).not.toContain("productData");
    expect(restricted).not.toContain("apps");
  });
});
