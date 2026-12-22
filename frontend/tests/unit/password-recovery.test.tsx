/** Password recovery by mail: the offered entry, the constant answer, the one-time link and a refused one. */
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import PasswordRecovery from "../../src/admin/shell/PasswordRecovery";
import RecoveryLink from "../../src/shared/auth/RecoveryLink";
import { shopApi } from "../../src/shared/api/shop-api";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
vi.mock("../../src/shared/api/shop-api", async (original) => ({
  ...(await original<typeof import("../../src/shared/api/shop-api")>()),
  shopApi: vi.fn(),
}));
const api = vi.mocked(shopApi);
beforeEach(() => {
  api.mockReset();
  localStorage.setItem("rac-locale", "de-DE");
  history.replaceState(null, "", "/#recover");
});
it.each([
  [{ available: true, url: null, mail: true }, "/#recover"],
  [
    { available: true, url: "https://id.example.test/recover", mail: false },
    "https://id.example.test/recover",
  ],
])("links to the entry the server names", async (entry, href) => {
  api.mockResolvedValue(entry);
  render(<RecoveryLink />, { wrapper: LocaleProvider });
  expect(
    await screen.findByRole("link", { name: "Passwort vergessen?" }),
  ).toHaveAttribute("href", href);
});
it.each([
  { available: false, url: null, mail: false },
  { available: true, url: "http://id.example.test/recover", mail: false },
])("offers nothing without a usable entry", async (entry) => {
  api.mockResolvedValue(entry);
  render(<RecoveryLink />, { wrapper: LocaleProvider });
  await vi.waitFor(() => expect(api).toHaveBeenCalled());
  expect(screen.queryByRole("link")).not.toBeInTheDocument();
});
it("asks for a link in the person's language and says when to expect one", async () => {
  api.mockResolvedValue({ accepted: true, minutes: 30 });
  render(<PasswordRecovery />, { wrapper: LocaleProvider });
  const user = userEvent.setup();
  await user.type(screen.getByLabelText("E-Mail-Adresse"), "a@example.test");
  await user.click(screen.getByRole("button", { name: "Link senden" }));
  expect(await screen.findByRole("status")).toHaveTextContent("30 Minuten");
  expect(api).toHaveBeenCalledWith("/api/auth/recovery", {
    email: "a@example.test",
    locale: "de-DE",
  });
});
it("takes the token out of the address and sets the password with it", async () => {
  history.replaceState(null, "", "/#recover/one-time.token");
  api.mockResolvedValue({ changed: true });
  render(<PasswordRecovery />, { wrapper: LocaleProvider });
  expect(location.hash).toBe("#recover");
  const user = userEvent.setup();
  await user.type(screen.getByLabelText("Neues Passwort"), "a new passphrase");
  await user.click(screen.getByRole("button", { name: "Passwort speichern" }));
  expect(await screen.findByRole("status")).toHaveTextContent("geändert");
  expect(api).toHaveBeenCalledWith("/api/auth/recovery/complete", {
    token: "one-time.token",
    password: "a new passphrase",
  });
  expect(screen.getByRole("link")).toHaveAttribute("href", "#login");
});
it("takes a link that is opened in the tab that asked for it", async () => {
  api.mockResolvedValue({ accepted: true, minutes: 30 });
  render(<PasswordRecovery />, { wrapper: LocaleProvider });
  const user = userEvent.setup();
  await user.type(screen.getByLabelText("E-Mail-Adresse"), "a@example.test");
  await user.click(screen.getByRole("button", { name: "Link senden" }));
  await screen.findByRole("status");
  history.replaceState(null, "", "/#recover/one-time.token");
  fireEvent(window, new HashChangeEvent("hashchange"));
  expect(await screen.findByLabelText("Neues Passwort")).toBeInTheDocument();
  expect(screen.queryByRole("status")).not.toBeInTheDocument();
  expect(location.hash).toBe("#recover");
});
it("names a refused link and offers a new one", async () => {
  history.replaceState(null, "", "/#recover/used");
  api.mockRejectedValue(new Error("This password link is invalid"));
  render(<PasswordRecovery />, { wrapper: LocaleProvider });
  const user = userEvent.setup();
  await user.type(screen.getByLabelText("Neues Passwort"), "a new passphrase");
  await user.click(screen.getByRole("button", { name: "Passwort speichern" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("invalid");
  await user.click(
    screen.getByRole("button", { name: "Neuen Link anfordern" }),
  );
  expect(screen.getByLabelText("E-Mail-Adresse")).toBeInTheDocument();
});
