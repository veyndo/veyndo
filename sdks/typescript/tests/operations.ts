/** A task result must match the generated contract before clients advance their state. */
import { invokeOperation, isOperation } from "../src/operations.ts";

if (!isOperation("commerce.offers.list") || isOperation("__proto__") || isOperation("missing.operation")) {
  throw new Error("Unbound operation admitted");
}

const get = (reply: unknown) =>
  invokeOperation(async () => reply, "commerce.offers.list", { profileId: "example" });
const ok = await get({ status: "ok", data: { offers: [] }, nextState: "listed" });
if (ok.status !== "ok" || ok.data.offers.length !== 0) throw new Error("Typed response lost");
for (const status of ["needsInput", "requiresApproval", "awaitingExternal", "conflict", "rejected"]) {
  const outcome = await get({ status, code: "example" });
  if (outcome.status !== status) throw new Error("Outcome changed");
}
for (const invalid of [{ status: "other" }, { status: "ok", data: {}, nextState: "listed" }, { status: "conflict" }]) {
  const rejected = await get(invalid).then(() => false, (err) => err instanceof TypeError);
  if (!rejected) throw new Error("Malformed result accepted");
}
console.log("PASS task transport contracts");
