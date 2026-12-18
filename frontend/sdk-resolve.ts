/** Resolve host SDK sources and their React peers in every build, including the standalone kit. */
export const sdkAlias = {
  "@veyndo/commerce-client/operations": new URL(
    "../sdks/typescript/src/operations.ts",
    import.meta.url,
  ).pathname,
};
export const sdkPeers = [
  "react",
  "react-dom",
  "@veyndo/ui-headless",
  "@veyndo/ui-patterns",
];
