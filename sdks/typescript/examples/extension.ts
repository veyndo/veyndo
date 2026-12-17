/** Review VEYNDO_SOURCE (JSON text) without exporting a ticket or installing. */
import { Auth, VeyndoClient } from "../src/index.ts";

declare const process: { env: Record<string, string | undefined> };
function required(name: string) {
  const value = process.env[name];
  if (!value) throw new Error("Missing " + name);
  return value;
}
const tenant = required("VEYNDO_SANDBOX");
const client = new VeyndoClient({
  baseUrl: required("VEYNDO_URL"),
  tenant,
  auth: Auth.personalSession(required("VEYNDO_SESSION")),
});
const report = await client.mcp.call("merchant.operations.package", {
  source: JSON.parse(required("VEYNDO_SOURCE")),
}) as unknown as {format: number; target: {scope: string}; gaps: unknown; lock: unknown; ready: boolean; reviewDigest: string};
if (report.format !== 4 || report.target.scope !== tenant) throw new Error("Unexpected package or shop");
const { gaps, lock, ready, reviewDigest } = report;
console.log(JSON.stringify({ gaps, lock, ready, reviewDigest }));
