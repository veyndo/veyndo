/** Default distribution and development use every descriptor. A project build supplies its verified selection here. */
import type { StudioExtension } from "./types";
export default Object.values(
  import.meta.glob<StudioExtension>(
    "../../../../../components/*/ui/*/*/studio-extension.ts",
    { eager: true, import: "default" },
  ),
);
