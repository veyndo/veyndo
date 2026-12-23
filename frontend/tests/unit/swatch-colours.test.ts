/** The colour of a variant's dot: names in four languages, compounds, shades and hexadecimal values; an unknown name has none. */
import { expect, it } from "vitest";
import { swatchColour } from "../../src/kit/storefront/swatch-colours";

it("knows a colour by its name in English, German, French and Spanish", () => {
  for (const names of [
    ["oak", "Eiche", "chêne", "roble"],
    ["black", "Schwarz", "noir", "negro"],
    ["green", "Grün", "vert", "verde"],
    ["silver", "Silber", "argent", "plata"],
  ]) {
    const colours = names.map((name) => swatchColour(name));
    expect(colours[0]).toMatch(/^#[0-9a-f]{6}$/);
    expect(new Set(colours).size).toBe(1);
  }
  expect(
    new Set(["oak", "ocean", "camel"].map((n) => swatchColour(n))).size,
  ).toBe(3);
});

it("reads compounds, shades and hexadecimal values", () => {
  expect(swatchColour("Ozeanblau")).toBe(swatchColour("blue"));
  expect(swatchColour("oak-veneer")).toBe(swatchColour("oak"));
  expect(swatchColour("Dunkelgrün")).toBe(swatchColour("dark green"));
  expect(swatchColour("dark green")).not.toBe(swatchColour("green"));
  expect(swatchColour("light blue")).not.toBe(swatchColour("dark blue"));
  expect(swatchColour("#C0FFEE")).toBe("#C0FFEE");
});

it("has no colour for a word that only ends in the letters of one", () => {
  for (const name of ["Manhattan", "Berlin", "Dublin", "Toro", "Sultan"])
    expect(swatchColour(name), name).toBeUndefined();
  expect(swatchColour("Berlin Blue")).toBe(swatchColour("blue"));
  expect(swatchColour("Edelstahl")).toBe(swatchColour("steel"));
  expect(swatchColour("Hell Taubenblau")).toBe(swatchColour("light blue"));
});

it("takes the label when the stored value says nothing and has no colour for an unknown name", () => {
  expect(swatchColour("c-17", "Camel")).toBe(swatchColour("camel"));
  for (const name of ["Nebula", "XL", "42", "striped", "", undefined])
    expect(swatchColour(name)).toBeUndefined();
});
