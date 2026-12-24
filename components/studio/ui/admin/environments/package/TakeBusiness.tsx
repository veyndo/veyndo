/** Takes a signed package over: files from an archive or a folder, the check against a sandbox, the choices where the shop changed something itself, the approvals and values of this shop, and the import. */
import { useMemo, useRef, useState } from "react";
import {
  Button,
  Field,
  Notice,
  Select,
  Stack,
  TextInput,
} from "../../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../../frontend/src/admin/shell/studio-types";
import InputValues from "../../../../../apps/ui/admin/developer/sharing/InputValues";
import {
  decisions,
  given,
  type Accepted,
} from "../../../../../../frontend/src/shared/merge/merge";
import { useTakeBackText } from "../take-back-i18n";
import { useUnitNames } from "../useUnitNames";
import ArrivingParts from "./ArrivingParts";
import PackageReview from "./PackageReview";
import { chosenFiles, packageFiles, type Unreadable } from "./package-files";
import {
  ASKS,
  decided,
  meets,
  type AskKind,
  type Choices,
  type Imported,
  type Packages,
  type Review,
} from "./package-model";
import { usePackageText } from "./package-i18n";
import { unzip } from "./zip";

/** What the files call the business; a sandbox made for them carries that name. */
function headName(files: Record<string, string> | undefined) {
  try {
    const { name } = JSON.parse(files?.["business.json"] ?? "");
    return typeof name === "string" ? name.trim().slice(0, 64) || null : null;
  } catch {
    return null;
  }
}

/** The answer for a sandbox, and the choices it was asked with. */
type Found = { environment: string; review: Review; asked: Choices };
const NOTHING: Choices = { decisions: {}, keep: [] };
/** The chosen side of every place, without the revisions. */
const sides = (choices: Choices) =>
  JSON.stringify(
    Object.entries(choices.decisions).map(([key, one]) => [key, one.decisions]),
  );

export default function TakeBusiness({
  request,
  sandboxRequest,
  environments,
  packages,
  onRefresh,
  onShow,
}: {
  request: RequestFn;
  sandboxRequest: (environment: string) => RequestFn;
  environments: { id: string; name: string }[];
  packages: Packages;
  onRefresh: () => Promise<void>;
  onShow: (environment: string) => void;
}) {
  const { p } = usePackageText();
  const t = useTakeBackText();
  const [files, setFiles] = useState<Record<string, string>>(),
    [unreadable, setUnreadable] = useState<Unreadable>(),
    [environment, setEnvironment] = useState(""),
    [found, setFound] = useState<Found>(),
    /** The places a person gives to the origin; every other one stays as the shop has it. */
    [accepted, setAccepted] = useState<Accepted>({}),
    [approved, setApproved] = useState<AskKind[]>([]),
    [values, setValues] = useState<Record<string, string>>({}),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [imported, setImported] = useState<Imported>();
  const zipped = useRef<HTMLInputElement>(null),
    folder = useRef<HTMLInputElement>(null);
  const inside = useMemo(
    () => sandboxRequest(found?.environment ?? ""),
    [sandboxRequest, found?.environment],
  );
  const units = useUnitNames(found?.review.mainLocale ?? "");
  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    setError("");
    try {
      await work();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const forget = () => {
    setFound(undefined);
    setAccepted({});
    setApproved([]);
    setValues({});
    setImported(undefined);
  };
  const choose = (list: FileList | null, archive: boolean) =>
    run(async () => {
      // The other field shows nothing that is not what was chosen last.
      const other = (archive ? folder : zipped).current;
      if (other) other.value = "";
      forget();
      setFiles(undefined);
      setUnreadable(undefined);
      if (!list?.length) return;
      const entries = archive ? await unzip(list[0]!) : chosenFiles(list);
      const read = await packageFiles(entries ?? []);
      if (typeof read === "string") setUnreadable(read);
      else setFiles(read);
    });
  const look = async (place: string, asked: Choices) => {
    const review: Review = await request(
      `/api/environments/${place}/package/review`,
      { files, ...asked },
    );
    setFound({ environment: place, review, asked });
    return review;
  };
  const check = () =>
    run(async () => {
      forget();
      let place = environment;
      if (!place) {
        const made: { id: string } = await request("/api/environments", {
          name: headName(files) ?? p("title"),
        });
        place = made.id;
        setEnvironment(place);
        await onRefresh();
      }
      const { inputs } = await look(place, NOTHING);
      const suggested = inputs.flatMap(({ name, suggested, settled }) =>
        suggested && !settled ? [[name, suggested]] : [],
      );
      setValues(Object.fromEntries(suggested));
    });
  /** The same package after other choices; what was approved stays so where nothing came to it. */
  const again = (place: string, asked: Choices) =>
    run(async () => {
      const known = new Set(found?.review.asks.map(({ id }) => id));
      const { asks } = await look(place, asked);
      setApproved((all) =>
        all.filter((kind) =>
          asks.every((ask) => ask.kind !== kind || known.has(ask.id)),
        ),
      );
    });
  const review = found?.review;
  const chosen: Choices = {
    decisions: decisions(decided(review?.units ?? []), accepted),
    keep: found?.asked.keep ?? [],
  };
  const waits = !!review?.units.some(({ state }) => state === "waits");
  const undecided = !!found && sides(chosen) !== sides(found.asked);
  const keep = (key: string, stays: boolean) => {
    if (!found) return;
    const { [key]: _, ...others } = found.asked.decisions;
    const kept = found.asked.keep.filter((one) => one !== key);
    void again(found.environment, {
      decisions: others,
      keep: stays ? [...kept, key] : kept,
    });
  };
  const settled = review?.inputs.filter((input) => input.settled) ?? [];
  const inputs = review?.inputs.filter((input) => !input.settled) ?? [];
  const open =
    review &&
    ASKS.some(
      (kind) =>
        !approved.includes(kind) &&
        review.asks.some((ask) => ask.kind === kind),
    );
  const take = () =>
    run(async () => {
      if (!found) return;
      const { environment, asked, review } = found;
      try {
        setImported(
          await request(`/api/environments/${environment}/package`, {
            files,
            digest: review.digest,
            approve: true,
            approved: review.asks.map(({ id }) => id),
            inputs: values,
            upgrade: review.upgrade.digest,
            ...asked,
          }),
        );
      } catch (e) {
        // What was refused is shown as it stands now.
        await look(environment, asked).catch(() => {});
        throw e;
      }
    });
  const titles = new Map(review?.units.map((unit) => [unit.key, unit.title]));
  return (
    <Stack gap="4">
      <p>{p("takeHint")}</p>
      {packages.publishers.length ? (
        <p>{p("publishers", { names: packages.publishers.join(", ") })}</p>
      ) : (
        <Notice tone="warning">{p("noPublishers")}</Notice>
      )}
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void check();
        }}
      >
        <Stack gap="4">
          <Field label={p("archive")}>
            <TextInput
              ref={zipped}
              type="file"
              accept=".zip,application/zip"
              disabled={busy}
              onChange={(event) => void choose(event.target.files, true)}
            />
          </Field>
          <Field label={p("folder")}>
            <TextInput
              type="file"
              multiple
              disabled={busy}
              ref={(input) => {
                input?.setAttribute("webkitdirectory", "");
                folder.current = input;
              }}
              onChange={(event) => void choose(event.target.files, false)}
            />
          </Field>
          {unreadable && <Notice tone="danger">{p(unreadable)}</Notice>}
          {files && (
            <p role="status">
              {p("chosen", { count: Object.keys(files).length })}
            </p>
          )}
          <Field label={p("sandbox")}>
            <Select
              value={environment}
              disabled={busy}
              onChange={(event) => {
                setEnvironment(event.target.value);
                forget();
              }}
            >
              <option value="">{p("newSandbox")}</option>
              {environments.map(({ id, name }) => (
                <option key={id} value={id}>
                  {name}
                </option>
              ))}
            </Select>
          </Field>
          <Stack direction="row">
            <Button type="submit" tone="primary" disabled={busy || !files}>
              {p("check")}
            </Button>
          </Stack>
        </Stack>
      </form>
      {review && (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void take();
          }}
        >
          <Stack gap="4">
            <PackageReview
              review={review}
              approved={approved}
              disabled={busy || !!imported}
              onApprove={(kind, on) =>
                setApproved(
                  on
                    ? [...approved, kind]
                    : approved.filter((other) => other !== kind),
                )
              }
            >
              {meets(review) && !review.replayed && (
                <ArrivingParts
                  review={review}
                  names={units}
                  kept={found.asked.keep}
                  accepted={accepted}
                  disabled={busy || !!imported}
                  onKeep={keep}
                  onChoose={(key, pointers, origin) =>
                    setAccepted((all) => given(all, key, pointers, origin))
                  }
                />
              )}
            </PackageReview>
            {review.replayed ? (
              <Notice tone="positive">{p("replayed")}</Notice>
            ) : (
              !imported && (
                <>
                  {settled.length > 0 && (
                    <p>
                      {p("settled", {
                        names: settled.map(({ name }) => name).join(", "),
                      })}
                    </p>
                  )}
                  {inputs.length > 0 && (
                    <InputValues
                      inputs={Object.fromEntries(
                        inputs.map(({ name, kind }) => [name, kind]),
                      )}
                      shares={review.shares}
                      values={values}
                      request={inside}
                      onChange={setValues}
                    />
                  )}
                  <Stack direction="row">
                    {undecided ? (
                      <Button
                        type="button"
                        tone="primary"
                        disabled={busy}
                        onClick={() => void again(found.environment, chosen)}
                      >
                        {t("check")}
                      </Button>
                    ) : (
                      <Button
                        type="submit"
                        tone="primary"
                        disabled={
                          busy || waits || open || review.against.length > 0
                        }
                      >
                        {p("import")}
                      </Button>
                    )}
                  </Stack>
                </>
              )
            )}
          </Stack>
        </form>
      )}
      {error && <Notice tone="danger">{error}</Notice>}
      {imported && found && (
        <Notice tone="positive">
          <p>{p(imported.replayed ? "replayed" : "imported")}</p>
          {imported.off.length > 0 && (
            <p>
              {p("off", {
                names: imported.off
                  .map((key) => units.name(key, { name: titles.get(key) }))
                  .join(", "),
              })}
            </p>
          )}
          {imported.unchecked.length > 0 && (
            <p>{p("unchecked", { names: imported.unchecked.join(", ") })}</p>
          )}
          {imported.pages.length > 0 && (
            <p>
              {p("builtLater", {
                names: imported.pages
                  .map(({ key }) => units.name(key, null))
                  .join(", "),
              })}
            </p>
          )}
          {review?.units.some(
            ({ key, state }) => state === "new" && key.startsWith("product:"),
          ) && <p>{p("stock")}</p>}
          <Button type="button" onClick={() => onShow(found.environment)}>
            {p("show")}
          </Button>
        </Notice>
      )}
    </Stack>
  );
}
