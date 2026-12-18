/** Example (Team B external integration): discover permitted tools, compose a recursive rental + metered model, execute capacity/usage primitives, and inspect persisted overview via `@veyndo/commerce-client`. */
import { Auth, VeyndoClient, VeyndoError } from "../src/index.ts";

declare const process: { env: Record<string, string | undefined> };

const client = new VeyndoClient({
  baseUrl: process.env.VEYNDO_URL ?? "http://127.0.0.1:8789",
  tenant: process.env.VEYNDO_SHOP ?? "nordmess",
  auth: process.env.VEYNDO_TOKEN ? Auth.personalSession(process.env.VEYNDO_TOKEN) : undefined,
});

try {
  // 1. Discover only goal-relevant permitted tools without loading all schemas
  const discovered = await client.mcp.call("commerce.tools.discover", { q: "metering" });
  console.log("Discovered tools:", JSON.stringify(discovered));

  // 2. Plan deterministic TaskSpecs for an arbitrary profile + channel
  const plan = await client.mcp.call("commerce.tasks.plan", {
    profileId: "combined-messdienst",
    channel: "embed",
  });
  console.log("Embed TaskSpec plan:", JSON.stringify(plan));

  // 3. Compile a recursive sub-model bundle
  const compiled = await client.mcp.call("commerce.models.compile", {
    rootId: "team-b-equipment-cloud",
    versionReq: "^1.0.0",
    definitions: [
      {
        id: "team-b-usage",
        version: "1.0.0",
        parameters: {},
        entries: [{ kind: "capability", entryId: "meter", capability: "pricing.metering", version: "^1.0.0" }],
        exports: ["meter"],
      },
      {
        id: "team-b-equipment-cloud",
        version: "1.0.0",
        parameters: {},
        entries: [
          { kind: "capability", entryId: "fulfil", capability: "orders.fulfilment", version: "^1.0.0" },
          { kind: "sub_model", instanceId: "telemetry", modelId: "team-b-usage", version: "^1.0.0", bindings: {} },
        ],
        exports: ["fulfil", "telemetry.meter"],
      },
    ],
  });
  console.log("Compiled model:", JSON.stringify(compiled));

  // 4. Read persisted overview & live release gates over HTTP SDK
  const overview = await client.shop.getMerchantCommerceOverview();
  const status = await client.orders.getMerchantCommerceReleaseStatus();
  console.log("Live overview & status:", JSON.stringify({ overview, status }));
} catch (error) {
  if (error instanceof VeyndoError) {
    console.error(error.status, error.kind, error.message);
  } else {
    throw error;
  }
}
