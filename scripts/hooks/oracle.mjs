/**
 * Runs a hook program as plain JavaScript over frozen snapshots, to compare its answers with the ones of its component.
 * Used by the test suite only: reads {"source", "examples": [{hook, snapshot, context}]} and prints one answer per example.
 */
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";

const ts = createRequire(import.meta.url)("../../frontend/node_modules/typescript");
const { source, examples } = JSON.parse(readFileSync(0, "utf8"));
const { outputText } = ts.transpileModule(source, { compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS } });

function wrapRecord(fields) {
  const read = (field, type) => {
    if (typeof fields[field] !== type) throw new Error(`${field} is not a ${type}`);
    return fields[field];
  };
  return {
    has: (field) => fields[field] !== undefined && fields[field] !== null,
    text: (field) => read(field, "string"),
    whole: (field) => read(field, "number"),
    flag: (field) => read(field, "boolean"),
  };
}

const answers = examples.map(({ hook, snapshot, context }) => {
  const scale = 10 ** snapshot.subtotal.scale;
  const { items = [], products = [], records = [], subtotal } = snapshot;
  const host = {
    cart: () => ({ items, subtotal }),
    product: (id) => products.find((product) => product.id === id) ?? null,
    record: (entity, id) => {
      const found = records.find((candidate) => candidate.entity === entity && candidate.id === id);
      return found ? wrapRecord(found.fields) : null;
    },
  };
  const input = {
    taxStatus: context.taxStatus ?? "", salesChannel: context.salesChannel ?? "", customerGroup: context.customerGroup ?? "",
    shippingCosts: Math.round((context.shippingCosts?.totalPrice ?? 0) * scale),
  };
  const module = { exports: {} };
  new Function("module", "exports", ...Object.keys(host), outputText)(module, module.exports, ...Object.values(host));
  const { adjustment, accepted, reasonCode } = module.exports.evaluate(hook, input);
  return { adjustment: { ...subtotal, minor: adjustment + 0 }, accepted, reasonCode };
});
process.stdout.write(JSON.stringify(answers));
