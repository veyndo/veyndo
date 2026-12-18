/** Accessible controlled task forms and readouts, driven by installed modules' operation schemas. */
import { useState, type FormEvent } from "react";
import {
  text,
  useTask,
  type Action,
  type Outcome,
  type Schema,
  type Task,
  type View,
} from "@veyndo/ui-headless";

const labels = {
  ok: ["Done", "Erledigt", "Listo", "Terminé"],
  awaitingExternal: ["Pending", "Ausstehend", "Pendiente", "En attente"],
  requiresApproval: [
    "Approval required",
    "Freigabe erforderlich",
    "Se requiere aprobación",
    "Approbation requise",
  ],
  needsInput: [
    "Check your entries",
    "Eingaben prüfen",
    "Comprueba los datos",
    "Vérifiez les données",
  ],
  conflict: [
    "Refresh before retrying",
    "Vor erneutem Versuch aktualisieren",
    "Actualiza antes de reintentar",
    "Actualisez avant de réessayer",
  ],
  rejected: [
    "Action unavailable",
    "Aktion nicht verfügbar",
    "Acción no disponible",
    "Action indisponible",
  ],
  invalid: [
    "Invalid JSON",
    "Ungültiges JSON",
    "JSON no válido",
    "JSON invalide",
  ],
  working: ["Working…", "In Bearbeitung…", "Procesando…", "Traitement…"],
  empty: ["No entries", "Keine Einträge", "Sin entradas", "Aucune entrée"],
} satisfies Record<
  Outcome["status"] | "invalid" | "working" | "empty",
  [string, string, string, string]
>;

function label(key: keyof typeof labels, locale: string) {
  return labels[key][
    Math.max(0, ["en", "de", "es", "fr"].indexOf(locale.split("-")[0]))
  ];
}

function fieldValue(raw: string, schema: Schema) {
  switch (schema.type) {
    case "number":
    case "integer":
      return Number(raw);
    case "boolean":
      return raw === "true";
    case "object":
    case "array":
      return JSON.parse(raw);
    default:
      return raw;
  }
}

function Fields({
  task,
  action,
  locale,
  pending,
  submit,
}: {
  task: Task;
  action: Action;
  locale: string;
  pending: boolean;
  submit: ReturnType<typeof useTask>["submit"];
}) {
  const [invalid, setInvalid] = useState(false);
  const schema = action.contract.inputSchema;
  const fields = Object.entries(schema.properties ?? {});
  const title = text(task, locale, action.labelKey);
  function send(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const values = new FormData(event.currentTarget);
    const args: Record<string, unknown> = Object.create(null);
    try {
      for (const [name, field] of fields) {
        const raw = values.get(name);
        if (typeof raw === "string" && raw !== "")
          args[name] = fieldValue(raw, field);
        else if (field.type === "boolean" && schema.required?.includes(name))
          args[name] = false;
      }
      setInvalid(false);
      void submit(action, args);
    } catch {
      setInvalid(true);
    }
  }
  return (
    <form onSubmit={send} aria-label={title}>
      {fields.map(([name, field]) => {
        const required = schema.required?.includes(name);
        const numeric = field.type === "number" || field.type === "integer";
        return (
          <label key={name}>
            {text(task, locale, name)}
            {field.enum ? (
              <select name={name} required={required}>
                <option value="" />
                {field.enum.map((v) => (
                  <option key={v}>{v}</option>
                ))}
              </select>
            ) : field.type === "boolean" ? (
              <input type="checkbox" name={name} value="true" />
            ) : field.type === "object" || field.type === "array" ? (
              <textarea
                name={name}
                required={required}
                placeholder={field.type === "array" ? "[]" : "{}"}
              />
            ) : (
              <input
                name={name}
                required={required}
                type={numeric ? "number" : "text"}
                min={field.minimum}
                max={field.maximum}
                step={field.type === "number" ? "any" : undefined}
              />
            )}
          </label>
        );
      })}
      {invalid && <p role="alert">{label("invalid", locale)}</p>}
      <button disabled={pending} type="submit">
        {title}
      </button>
    </form>
  );
}

export function Result({
  data,
  locale,
  depth = 0,
}: {
  data: unknown;
  locale: string;
  depth?: number;
}) {
  if (data === null || data === undefined || depth > 5) return null;
  if (typeof data !== "object") return <span>{String(data)}</span>;
  if (Array.isArray(data))
    return data.length ? (
      <ol>
        {data.slice(0, 50).map((value, index) => (
          <li key={index}>
            <Result data={value} locale={locale} depth={depth + 1} />
          </li>
        ))}
      </ol>
    ) : (
      <span>{label("empty", locale)}</span>
    );
  return (
    <dl>
      {Object.entries(data)
        .slice(0, 50)
        .map(([field, value]) => (
          <div key={field}>
            <dt>{field}</dt>
            <dd>
              <Result data={value} locale={locale} depth={depth + 1} />
            </dd>
          </div>
        ))}
    </dl>
  );
}

export function TaskPanel({
  task,
  locale,
  dispatch,
}: Pick<View, "dispatch" | "locale"> & { task: Task }) {
  const { result, pending, actions, submit } = useTask(task, dispatch);
  return (
    <article data-pattern={task.pattern} aria-busy={pending}>
      <h2>{text(task, locale, task.goalKey)}</h2>
      {actions.map((action) => (
        <Fields
          key={action.id}
          {...{ action, task, locale, pending, submit }}
        />
      ))}
      <div role="status">
        {pending
          ? label("working", locale)
          : result && label(result.status, locale)}
      </div>
      {!pending && result?.status === "ok" && (
        <>
          {result.receiptId && <output>{result.receiptId}</output>}
          <Result data={result.data} locale={locale} />
        </>
      )}
    </article>
  );
}

export function TaskCollection({ surface, locale, dispatch }: View) {
  return (
    <section>
      {surface.tasks.map((task) => (
        <TaskPanel
          key={JSON.stringify([task.instanceId, task.id])}
          {...{ task, locale, dispatch }}
        />
      ))}
    </section>
  );
}
