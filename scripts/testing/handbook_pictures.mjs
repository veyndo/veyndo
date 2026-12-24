/** Opens the screens of the handbook's fictional shops in English and saves each as a picture; started by scripts/handbook_pictures.py. */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";

const { chromium } = await import(process.env.BROWSER_MODULE);
const fixture = JSON.parse(readFileSync(process.env.PICTURE_FIXTURE, "utf8"));
assert.match(
  fixture.base,
  /^https:\/\/127\.0\.0\.1:\d+$/,
  "Pictures are taken on loopback",
);
const only = new Set(
  (process.env.PICTURE_ONLY ?? "").split(",").filter(Boolean),
);
const folder = process.env.PICTURE_FOLDER;
const films = process.env.PICTURE_FRAMES;
const SIZES = {
  desktop: { width: 1440, height: 1000 },
  phone: { width: 390, height: 844 },
};
const browser = await chromium.launch();
const failed = [];
/** Pages a browser may have open at a time; a tour may ask for many pictures at once. */
const PLACES = 4;
let busy = 0;
const waiting = [];
const people = new Map();

async function place(work) {
  if (busy >= PLACES) await new Promise((next) => waiting.push(next));
  else busy += 1;
  try {
    return await work();
  } finally {
    if (waiting.length) waiting.shift()();
    else busy -= 1;
  }
}

/** Until the page stops loading; an area that keeps asking for news never does, so the wait is short. */
const settled = (page) =>
  page.waitForLoadState("networkidle", { timeout: 2500 }).catch(() => {});

/** Until nothing in view says that it is loading. A busy computer takes longer than the page stays quiet. */
async function loaded(page) {
  const until = Date.now() + 20_000;
  const waits = () =>
    page.getByText(/^Loading\b.*…$/).evaluateAll((texts) =>
      texts.some((text) => {
        const { top, bottom } = text.getBoundingClientRect();
        return text.checkVisibility() && bottom > 0 && top < innerHeight;
      }),
    );
  while (await waits()) {
    assert(Date.now() < until, "The picture would show an area that loads");
    await page.waitForTimeout(100);
  }
}

/** The browser of one person, signed in once and then shared by their pictures. */
async function browserOf(key, size, signIn) {
  const name = `${key} ${size}`;
  if (!people.has(name)) people.set(name, opened(size, signIn));
  return people.get(name);
}

async function opened(size, signIn) {
  const context = await browser.newContext({
    locale: "en-GB",
    timezoneId: "Europe/Berlin",
    ignoreHTTPSErrors: true,
    viewport: SIZES[size],
    reducedMotion: "reduce",
    deviceScaleFactor: size === "phone" ? 2 : 1,
  });
  await context.addInitScript(() =>
    localStorage.setItem("rac-locale", "en-GB"),
  );
  if (signIn) {
    const page = await context.newPage();
    await signIn(page);
    await page.close();
  }
  return context;
}

/** What a tour uses: a member's Studio, a visitor's storefront, the operator's platform. */
function camera(shop) {
  const { base } = fixture;
  const signedIn = (login, address) => async (page) => {
    await page.goto(address);
    await page
      .getByRole("textbox", { name: "Email" })
      .first()
      .fill(login.email);
    await page.getByRole("textbox", { name: /^Password/ }).fill(login.password);
    await page
      .getByRole("button", { name: "Sign in", exact: true })
      .last()
      .click();
    await page.getByRole("button", { name: "Sign out" }).waitFor();
  };
  const save = (name, context, steps) =>
    place(async () => {
      const page = await (await context()).newPage();
      page.setDefaultTimeout(20_000);
      try {
        let frames = 0;
        const shoot = async (target, file) => {
          await settled(page);
          await loaded(page);
          await page.evaluate(() => document.fonts.ready);
          await target.screenshot({
            path: file,
            type: "jpeg",
            quality: 84,
            caret: "hide",
            animations: "disabled",
          });
        };
        // A picture that calls `frame` becomes a sequence of what was on the screen at each call.
        const area = await steps(page, () => {
          frames += 1;
          return shoot(
            page,
            path.join(films, name, `${String(frames).padStart(2, "0")}.jpg`),
          );
        });
        if (!frames)
          await shoot(area ?? page, path.join(folder, `${name}.jpg`));
        console.log("picture", name, frames ? `${frames} frames` : "");
      } catch (error) {
        failed.push(name);
        console.error("FAILED", name, "\n", error);
        await page
          .screenshot({
            path: path.join("artifacts", `picture-failed-${name}.png`),
          })
          .catch(() => {});
      } finally {
        await page.close();
      }
    });
  const wanted = (name) => !only.size || only.has(name);
  return {
    base,
    shop,
    fixture,
    /** An area of the Studio (`studio=<area>`, further parameters in `more`) as a member of the shop sees it. */
    async studio(
      name,
      area,
      steps = async () => {},
      { as = "owner", size = "desktop", more = "" } = {},
    ) {
      if (!wanted(name)) return;
      const login = shop.members[as];
      const person = () =>
        browserOf(
          `${shop.id}/${as}`,
          size,
          signedIn(login, `${base}/?shop=${shop.id}#merchant`),
        );
      await save(name, person, async (page, frame) => {
        await page.goto(
          `${base}/?shop=${shop.id}&studio=${area}${more}#merchant`,
        );
        await page.getByRole("button", { name: "Sign out" }).waitFor();
        await settled(page);
        return steps(page, frame);
      });
    },
    /** A page of the storefront; every picture gets a visitor of its own who declined optional tracking. */
    async storefront(
      name,
      address,
      steps = async () => {},
      { size = "desktop" } = {},
    ) {
      if (!wanted(name)) return;
      await save(
        name,
        () => browserOf(`visitor ${name}`, size),
        async (page, frame) => {
          const [route, hash = ""] = address.split("#");
          await page.goto(
            `${base}${route}${route.includes("?") ? "&" : "?"}shop=${shop.id}${hash && `#${hash}`}`,
          );
          await page
            .getByRole("button", { name: "Reject optional" })
            .click({ timeout: 5000 })
            .catch(() => {});
          await settled(page);
          return steps(page, frame);
        },
      );
    },
    /** A page of the operator console. */
    async platform(name, address, steps = async () => {}) {
      if (!wanted(name)) return;
      const person = () =>
        browserOf(
          "operator",
          "desktop",
          signedIn(fixture.operator, `${base}/#platform`),
        );
      await save(name, person, async (page, frame) => {
        await page.goto(base + address);
        await settled(page);
        return steps(page, frame);
      });
    },
  };
}

await Promise.all(
  fixture.tours.map(async (tour) => {
    const { default: take } = await import(`./handbook/${tour}.mjs`);
    await take(camera(fixture.shops[tour]));
  }),
);
await browser.close();
assert.deepEqual(failed, [], "Every picture is taken");
