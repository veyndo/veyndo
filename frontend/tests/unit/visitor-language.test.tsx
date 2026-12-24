/** The language of a first visit, the choice that wins over it, and the shop name that is read again after a failure. */
import { act, render, renderHook, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
const shared = vi.hoisted(() => ({ api: vi.fn() }));
vi.mock("../../src/shared/api/shop-api", async (original) => ({
  ...(await original<object>()),
  shopApi: shared.api,
}));
import { getContentLocale } from "../../src/shared/api/shop-api";
import {
  askedLanguage,
  firstVisit,
  getLocale,
  LocaleProvider,
  useLocale,
} from "../../src/shared/i18n/i18n";
import VisitorLanguage from "../../src/storefront/shell/VisitorLanguage";
import { useCompanyIdentity } from "../../src/storefront/shell/useCompanyIdentity";

const browser = (...languages: string[]) =>
  vi.spyOn(navigator, "languages", "get").mockReturnValue(languages);
function Languages() {
  const { locale } = useLocale();
  return <output>{`${locale} ${getContentLocale()}`}</output>;
}
const visit = () =>
  render(
    <LocaleProvider>
      <VisitorLanguage>
        <Languages />
      </VisitorLanguage>
    </LocaleProvider>,
  );
beforeEach(() => {
  localStorage.removeItem("rac-locale");
  history.replaceState(null, "", "/?shop=s");
  shared.api.mockReset();
});
afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("the language of a first visit", () => {
  const spanish = {
    locales: ["es-ES", "en-GB", "fr-FR", "it-IT"],
    mainLocale: "es-ES",
  };
  it.each([
    [["en-US"], "en-GB", "en-GB"],
    [["de-DE"], "es-ES", "es-ES"],
    [["de-DE", "fr"], "fr-FR", "fr-FR"],
    [["it-IT"], "it-IT", "es-ES"],
    [["it-IT", "fr-CH"], "it-IT", "fr-FR"],
    [[], "es-ES", "es-ES"],
  ])("asked for %j, the shop answers in %s", (asked, content, locale) => {
    expect(firstVisit(spanish, asked)).toEqual({ content, locale });
  });
  it("never invents a language the shop does not sell in", () => {
    expect(
      firstVisit({ locales: ["nl-NL"], mainLocale: "nl-NL" }, ["de-DE"]),
    ).toEqual({ content: "nl-NL", locale: "en-GB" });
    expect(askedLanguage(["en-GB"], ["de-DE"])).toBeUndefined();
  });
  it("follows the browser where no shop has answered", () => {
    browser("fr-CA", "en-US");
    expect(getLocale()).toBe("fr-FR");
  });
  it("opens the shop once its languages are known and remembers nothing", async () => {
    browser("de-DE");
    let answer!: (shop: object) => void;
    shared.api.mockReturnValue(new Promise((done) => (answer = done)));
    visit();
    expect(screen.queryByText(/es-ES/)).toBeNull();
    await act(async () =>
      answer({ availableLocales: spanish.locales, mainLocale: "es-ES" }),
    );
    expect(screen.getByText("es-ES es-ES")).toBeInTheDocument();
    expect(localStorage.getItem("rac-locale")).toBeNull();
  });
  it("names a language without its own interface in the address", async () => {
    browser("it-IT");
    shared.api.mockResolvedValue({
      availableLocales: spanish.locales,
      mainLocale: "es-ES",
    });
    visit();
    expect(await screen.findByText("es-ES it-IT")).toBeInTheDocument();
    expect(new URLSearchParams(location.search).get("shop")).toBe("s");
  });
  it("keeps a stored choice and asks nobody", () => {
    localStorage.setItem("rac-locale", "fr-FR");
    browser("de-DE");
    visit();
    expect(screen.getByText("fr-FR fr-FR")).toBeInTheDocument();
    expect(shared.api).not.toHaveBeenCalled();
  });
  it("opens the shop even when it does not say its languages", async () => {
    vi.useFakeTimers();
    browser("fr-FR");
    shared.api.mockRejectedValueOnce(new Error("429"));
    const refused = visit();
    await act(async () => vi.advanceTimersByTimeAsync(0));
    expect(refused.container.querySelector("output")).not.toBeNull();
    refused.unmount();
    shared.api.mockReturnValue(new Promise(() => {}));
    const silent = visit();
    await act(async () => vi.advanceTimersByTimeAsync(2900));
    expect(silent.container.querySelector("output")).toBeNull();
    await act(async () => vi.advanceTimersByTimeAsync(200));
    expect(silent.container.querySelector("output")).not.toBeNull();
  });
});

describe("the name of the shop", () => {
  it("is read again after a failure", async () => {
    vi.useFakeTimers();
    shared.api
      .mockRejectedValueOnce(new Error("Too many requests"))
      .mockRejectedValueOnce(new Error("Too many requests"))
      .mockResolvedValue({ data: { name: "Nord Atelier" } });
    const { result } = renderHook(() =>
      useCompanyIdentity("s", "default", "en-GB"),
    );
    await act(async () => vi.advanceTimersByTimeAsync(400));
    expect(result.current).toEqual({});
    await act(async () => vi.advanceTimersByTimeAsync(3000));
    expect(result.current).toEqual({ name: "Nord Atelier" });
    expect(shared.api).toHaveBeenCalledTimes(3);
  });
  it("is not read any more after the shop is left", async () => {
    vi.useFakeTimers();
    shared.api.mockRejectedValue(new Error("offline"));
    const { unmount } = renderHook(() =>
      useCompanyIdentity("s", "default", "en-GB"),
    );
    await act(async () => vi.advanceTimersByTimeAsync(0));
    unmount();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(shared.api).toHaveBeenCalledTimes(1);
  });
});
