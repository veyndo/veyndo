/** Named inputs of flows and rules: `input:<kind>:<name>` stands for the value a shop keeps under that name. */
export type ShopInput = {
  id: string;
  revision: number;
  data: { kind: string; value?: string | null };
};
const written = /^input:([A-Za-z]+):([a-z][a-z0-9_]{0,31})$/;
/** The input a text stands for. */
export const parseInput = (value: unknown) => {
  const match = typeof value === "string" ? written.exec(value) : null;
  return match ? { kind: match[1], name: match[2] } : undefined;
};
/** The inputs a definition names, by name. */
export function namedInputs(definition: unknown): Map<string, string> {
  const found = new Map<string, string>();
  const visit = (value: unknown) => {
    const input = parseInput(value);
    if (input) found.set(input.name, input.kind);
    else if (value && typeof value === "object")
      Object.values(value).forEach(visit);
  };
  visit(definition);
  return new Map([...found].sort(([a], [b]) => a.localeCompare(b)));
}
