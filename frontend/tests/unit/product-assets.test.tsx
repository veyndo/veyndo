/** The attachments of a product: every field says what it takes, in the language of the interface, and the form sends exactly that. */
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import ProductAssets from "../../../components/catalog/ui/admin/catalog/ProductAssets";
import { ContentLanguage } from "../../src/shared/i18n/ContentLanguage";
import { LocaleScope } from "../../src/shared/i18n/i18n";

function show(locale: string, request: (...args: any[]) => Promise<any>) {
  return render(
    <LocaleScope locale={locale}>
      <ContentLanguage
        locales={["en-GB", "de-DE"]}
        mainLocale="en-GB"
        language="en-GB"
      >
        <ProductAssets id="coat" request={request} />
      </ContentLanguage>
    </LocaleScope>,
  );
}

it("asks for the file and for who gets it, and uploads both", async () => {
  const user = userEvent.setup();
  const request = vi.fn(async (..._args: any[]) => ({ elements: [] }));
  show("en-GB", request);
  await user.type(screen.getByLabelText("Name"), "Size chart");
  expect(screen.getByLabelText("File")).toBeRequired();
  await user.selectOptions(
    screen.getByLabelText("Who gets the file"),
    "download",
  );
  // A chosen file is no part of the form's validity here; the browser suite chooses a real one.
  fireEvent.submit(
    screen.getByRole("button", { name: "Upload file" }).closest("form")!,
  );
  await waitFor(() =>
    expect(request.mock.calls.some(([, body]) => body)).toBe(true),
  );
  const sent = request.mock.calls.find(([, body]) => body)![1] as FormData;
  expect(sent.get("kind")).toBe("download");
  expect(sent.has("file")).toBe(true);
  expect(JSON.parse(String(sent.get("title")))).toEqual({
    "en-GB": "Size chart",
  });
});

it.each([
  ["de-DE", "Datei", "Wer die Datei bekommt"],
  ["es-ES", "Archivo", "Quién recibe el archivo"],
  ["fr-FR", "Fichier", "Qui reçoit le fichier"],
])("names the fields in %s", async (locale, file, kind) => {
  show(locale, async () => ({ elements: [] }));
  expect(await screen.findByLabelText(file)).toHaveAttribute("type", "file");
  expect(screen.getByLabelText(kind).tagName).toBe("SELECT");
});
