/** Percentages, file sizes and durations: written as the interface language writes them, and a dash where nothing was measured. */
import { expect, it } from "vitest";
import { measures } from "../../src/shared/i18n/measures";

/** The spaces a language puts before its unit, as plain ones. */
const plain = (text: string) => text.replace(/[\u00a0\u202f]/g, " ");

it.each([
  ["en-GB", "0.05%", "7.7%", "19%", "1.5 MB", "2.0 h"],
  ["de-DE", "0,05 %", "7,7 %", "19 %", "1,5 MB", "2,0 h"],
  ["fr-FR", "0,05 %", "7,7 %", "19 %", "1,5 Mo", "2,0 h"],
  ["es-ES", "0,05 %", "7,7 %", "19 %", "1,5 MB", "2,0 h"],
])("writes the numbers of %s", (locale, share, rate, whole, size, time) => {
  const write = measures(locale);
  expect(plain(write.share(0.0005))).toBe(share);
  expect(plain(write.rate(7.7))).toBe(rate);
  expect(plain(write.rate(19))).toBe(whole);
  expect(plain(write.fileSize(1.5 * 1024 * 1024))).toBe(size);
  expect(plain(write.duration(7200))).toBe(time);
});

it("keeps the unit that fits and names nothing that is not known", () => {
  const write = measures("en-GB");
  expect(write.share(0.123)).toBe("12.3%");
  expect(write.fileSize(2048)).toBe("2.0 kB");
  expect(write.fileSize(-3 * 1024 ** 3)).toBe("-3.0 GB");
  expect(write.duration(30)).toBe("30 s");
  expect(write.duration(3 * 86400)).toBe("3.0 d");
  for (const nothing of [null, undefined, NaN])
    expect([
      write.share(nothing),
      write.rate(nothing),
      write.fileSize(nothing),
      write.duration(nothing),
      write.decimal(nothing, 1),
    ]).toEqual(["—", "—", "—", "—", "—"]);
});
