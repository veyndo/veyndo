/** A content language has one name in every editor, whether the editor uses full or short keys. */
import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import {
  ContentLanguage,
  languageName,
} from "../../src/shared/i18n/ContentLanguage";
import ContentLanguagePicker from "../../src/shared/i18n/ContentLanguagePicker";
import LocalizedField from "../../src/shared/i18n/LocalizedField";
import { LocaleScope } from "../../src/shared/i18n/i18n";

const options = () =>
  screen.getAllByRole("option").map((option) => option.textContent);

it("names the languages of short keys like the shop's languages", () => {
  const full = render(
    <LocaleScope locale="en-GB">
      <ContentLanguage locales={["en-GB", "de-DE"]} mainLocale="en-GB">
        <ContentLanguagePicker />
      </ContentLanguage>
    </LocaleScope>,
  );
  const names = options();
  expect(names[0]).toBe("British English · Shop main language");
  full.unmount();
  render(
    <LocaleScope locale="en-GB">
      <ContentLanguage
        locales={["en", "de"]}
        regions={["en-GB", "de-DE"]}
        mainLocale="en"
        language="de"
      >
        <ContentLanguagePicker />
        <ContentLanguage locales={["en", "de"]} mainLocale="en" language="de">
          <LocalizedField
            label="Name"
            value={{ en: "Coat" }}
            onChange={() => {}}
          />
        </ContentLanguage>
      </ContentLanguage>
    </LocaleScope>,
  );
  expect(options()).toEqual(names);
  expect(
    screen.getByRole("button", { name: /British English/ }),
  ).toBeInTheDocument();
});

it("keeps a short key short where a shop has two regions of it", () => {
  expect(languageName("en", ["en-GB", "en-US"], "en-GB")).toBe("English");
  expect(languageName("en-US", ["en-GB", "en-US"], "en-GB")).toBe(
    "American English",
  );
});
