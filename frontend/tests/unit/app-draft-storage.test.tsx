/** The autosave of App Studio says "saving" only while something is left to save: also after an edit is taken back before the save starts. */
import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { useAppStudio } from "../../../components/apps/ui/admin/developer/useAppStudio";
import { template } from "../../../components/apps/ui/admin/developer/app-model";
import { requestScopes } from "../../src/admin/shell/requests";
import type { RequestFn } from "../../src/admin/shell/studio-types";

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

/** The studio with one stored draft; `save` answers each write. */
async function opened(save: () => Promise<{ revision: number }>) {
  const manifest = template();
  const writes: unknown[] = [];
  const request = vi.fn(async (path: string, body?: unknown) => {
    if (path === "/api/developer")
      return {
        builds: [],
        archivedBuilds: [],
        providers: { providers: [] },
        mainLocale: "en-GB",
        locales: ["en-GB"],
      };
    if (path === "/api/developer/drafts")
      return {
        drafts: [
          { id: manifest.id, manifest, environment: "stage", revision: 1 },
        ],
      };
    writes.push(body);
    return save();
  });
  requestScopes.set(request as RequestFn, "live");
  const { result, rerender } = renderHook(
    ({ send }) => useAppStudio(send, "stage", async () => {}),
    { initialProps: { send: request as RequestFn } },
  );
  /** Another interface language: a new request function to the same tenant. */
  const translate = async () => {
    const send: RequestFn = (...args) => (request as RequestFn)(...args);
    requestScopes.set(send, "live");
    await act(async () => rerender({ send }));
  };
  await act(() => vi.advanceTimersByTimeAsync(10));
  expect(result.current.draftStorage.restored).toBe(true);
  const rename = (name: string) =>
    act(async () =>
      result.current.edit({
        ...result.current.manifest,
        name: { ...result.current.manifest.name, en: name },
      }),
    );
  return { result, writes, rename, translate, stored: manifest.name.en };
}

it("ends the pending state when an edit is taken back before its save starts", async () => {
  const { result, writes, rename, stored } = await opened(async () => ({
    revision: 2,
  }));
  await rename("Half typed");
  expect(result.current.draftStorage.pending).toBe(true);
  await rename(stored);
  await act(() => vi.advanceTimersByTimeAsync(2000));
  expect(writes).toEqual([]);
  expect(result.current.draftStorage.pending).toBe(false);
});

it("stays pending while a save still runs and ends with it", async () => {
  let answer!: (value: { revision: number }) => void;
  const { result, writes, rename, stored } = await opened(
    () => new Promise((resolve) => (answer = resolve)),
  );
  await rename("Written");
  await act(() => vi.advanceTimersByTimeAsync(600));
  expect(writes).toHaveLength(1);
  await rename(stored);
  // The stored draft equals the editor again, but the running save will change it.
  expect(result.current.draftStorage.pending).toBe(true);
  await act(async () => answer({ revision: 2 }));
  expect(writes).toHaveLength(2);
  expect(result.current.draftStorage.pending).toBe(true);
  await act(async () => answer({ revision: 3 }));
  expect(result.current.draftStorage.pending).toBe(false);
});

it("goes on saving after the interface language changes", async () => {
  const { result, writes, rename, translate } = await opened(async () => ({
    revision: 2,
  }));
  await rename("Written");
  await act(() => vi.advanceTimersByTimeAsync(600));
  expect(writes).toHaveLength(1);
  await translate();
  await act(() => vi.advanceTimersByTimeAsync(600));
  expect(result.current.draftStorage.pending).toBe(false);
  await rename("Written after the change");
  expect(result.current.draftStorage.pending).toBe(true);
  await act(() => vi.advanceTimersByTimeAsync(600));
  expect(writes).toHaveLength(2);
  expect(writes[1]).toMatchObject({ revision: 2 });
  expect(result.current.draftStorage.pending).toBe(false);
});
