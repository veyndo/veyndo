/** Register the package-owned WYSIWYG canvas cases; the browser frame is replaced by inline rendering for component tests. */
import { vi } from "vitest";
vi.mock(
  "../../../extensions/apps/site-builder/studio/StorefrontCanvas",
  () => ({
    default: ({ children }: { children?: React.ReactNode }) => (
      <div data-testid="actual-storefront">
        {children || "Native storefront"}
      </div>
    ),
  }),
);
vi.mock(
  "../../../components/catalog/ui/admin/catalog/CanvasCommerceEditor",
  () => ({
    default: ({ onBack }: { onBack: () => void }) => (
      <section>
        <h2>Native data editor</h2>
        <button onClick={onBack}>Back to canvas</button>
      </section>
    ),
  }),
);
import "../../../extensions/apps/site-builder/tests/wysiwyg-cases";
import "../../../extensions/apps/site-builder/tests/designer-pro-cases";
import "../../../extensions/apps/site-builder/tests/designer-structure-cases";
import "../../../extensions/apps/site-builder/tests/cinematic-cases";
