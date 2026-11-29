/** First-run guidance in four short steps, dismissible and reopenable from the command palette; remembered per browser. */
import { useState } from "react";
import Icon from "../../../../frontend/src/shared/ui/Icon";
import { useWysiwygText } from "./wysiwyg-i18n";

const key = "veyndo.designer.coach.v1";
export const coachSeen = () => {
  try {
    return localStorage.getItem(key) === "done";
  } catch {
    return true;
  }
};
const steps = [
  ["coachTitle1", "coachBody1"],
  ["coachTitle2", "coachBody2"],
  ["coachTitle3", "coachBody3"],
  ["coachTitle4", "coachBody4"],
] as const;

export default function DesignerCoach({ onClose }: { onClose: () => void }) {
  const w = useWysiwygText();
  const [step, setStep] = useState(0);
  const close = () => {
    try {
      localStorage.setItem(key, "done");
    } catch {
      // Private browsing: the tour simply shows again next time.
    }
    onClose();
  };
  const [title, body] = steps[step];
  return (
    <aside className="designer-coach" aria-labelledby="designer-coach-title">
      <span className="designer-coach-step">
        {w("step", { step: step + 1, total: steps.length })}
      </span>
      <h2 id="designer-coach-title">
        <Icon name="spark" size={16} />
        {w(title)}
      </h2>
      <p>{w(body)}</p>
      <div className="designer-toolbar-actions">
        <button type="button" onClick={close}>
          {w("skip")}
        </button>
        <button
          type="button"
          className="is-primary"
          autoFocus
          onClick={() =>
            step + 1 < steps.length ? setStep(step + 1) : close()
          }
        >
          {step + 1 < steps.length ? w("next") : w("done")}
        </button>
      </div>
    </aside>
  );
}
