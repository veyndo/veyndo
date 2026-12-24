/** The Studio look around one app view, without sidebar, session or shop data; the interface review measures the view in it. */
import type { ReactNode } from "react";
import "../../shared/styles/workbench.css";
import "../styles/operations.css";
import "../styles/studio.css";
import "../styles/forms.css";
import "../styles/workspace-polish.css";
export default function AppReviewFrame({ children }: { children: ReactNode }) {
  return (
    <div className="studio" data-theme="light" style={{ display: "block" }}>
      <div className="studio-shell">
        <div className="studio-body">
          <main className="studio-main view-app is-workspace">
            <div className="studio-content">{children}</div>
          </main>
        </div>
      </div>
    </div>
  );
}
