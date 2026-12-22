/** A first input for a service action, derived from its declared schema; the server checks what is really sent. */
type Schema = {
  type?: string;
  enum?: unknown[];
  minimum?: number;
  required?: string[];
  properties?: Record<string, Schema>;
};
/** The smallest value a schema describes: its required members only. */
export function sampleInput(schema: Schema | undefined): unknown {
  if (schema?.enum?.length) return schema.enum[0];
  switch (schema?.type) {
    case "string":
      return "";
    case "integer":
    case "number":
      return schema.minimum ?? 0;
    case "boolean":
      return false;
    case "array":
      return [];
    default:
      return Object.fromEntries(
        (schema?.required ?? []).map((name) => [
          name,
          sampleInput(schema?.properties?.[name]),
        ]),
      );
  }
}
/** The typed text as JSON, or nothing when it is not JSON. */
export function parsedInput(text: string): { value: unknown } | null {
  try {
    return { value: JSON.parse(text) };
  } catch {
    return null;
  }
}
