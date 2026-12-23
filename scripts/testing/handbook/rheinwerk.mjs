/** The pictures of a business that rents, meters and shares: models, records, portals and simulations. */
export default async function take({ base, shop, studio, storefront }) {
  const region = (page, name) =>
    page.getByRole("region", { name, exact: true });
  /** Scrolls the pane of `part` until it begins `gap` under the top edge. */
  const top = (part, gap = 20) =>
    part.first().evaluate((element, gap) => {
      let pane = element.parentElement;
      while (
        pane.parentElement &&
        !/auto|scroll/.test(getComputedStyle(pane).overflowY)
      )
        pane = pane.parentElement;
      const edge = Math.max(0, pane.getBoundingClientRect().top);
      const distance = element.getBoundingClientRect().top - edge - gap;
      pane.scrollBy({ top: distance, behavior: "instant" });
    }, gap);
  /** An area of a sandbox; the introduction to the designer was read before. */
  const staged = (name, area, sandbox, steps) =>
    studio(name, "workspace", async (page) => {
      await page.evaluate(
        ([key, value]) => {
          sessionStorage.setItem(key, value);
          localStorage.setItem("veyndo.designer.coach.v1", "done");
        },
        [`veyndo-studio-environment:${shop.id}`, sandbox],
      );
      await page.goto(`${base}/?shop=${shop.id}&studio=${area}#merchant`);
      return steps(page);
    });
  const blur = (page) => page.evaluate(() => document.activeElement.blur());
  const fill = async (part, values) => {
    for (const [field, value] of Object.entries(values))
      await part.getByLabel(field, { exact: true }).fill(value);
  };
  /** Holds a time of an offer, `days` from today. */
  const reserve = async (offer, days, from, until) => {
    const day = new Date(Date.now() + days * 86400000).toLocaleDateString(
      "sv-SE",
      { timeZone: "Europe/Berlin" },
    );
    await offer.getByLabel("Start").first().fill(`${day}T${from}`);
    await offer.getByLabel("End").first().fill(`${day}T${until}`);
    await offer.getByRole("button", { name: "Reserve window" }).first().click();
    const held = offer.getByText(/is reserved for you/).first();
    await held.waitFor();
    return held;
  };
  const account = async (page, person) => {
    await page.getByRole("button", { name: "My account" }).click();
    const own = page.getByRole("dialog");
    await own.getByRole("textbox", { name: "Email" }).fill(person.email);
    await own.getByLabel("Password", { exact: true }).fill(person.password);
    await own.locator("form").getByRole("button", { name: "Sign in" }).click();
    await own.getByRole("button", { name: "Sign out" }).waitFor();
    return own;
  };
  const simulator = "knowledge&knowledgeSection=scenarios";

  await Promise.all([
    studio(
      "rental-returns",
      "modularCommerce",
      async (page) => {
        const list = region(page, "Handovers and returns");
        await list.getByText("Overdue").first().waitFor();
        await top(page.getByRole("heading", { name: "Handovers and returns" }));
      },
      { more: "&view=reservations" },
    ),
    studio("business-models", "modularCommerce", async (page) => {
      await region(page, "Offers").getByText("Replaced").waitFor();
    }),
    studio("business-figures", "overview", (page) =>
      page.getByText("Payouts due to partners").waitFor(),
    ),
    studio("offer-versions", "modularCommerce", async (page) => {
      const offers = region(page, "Offers");
      await offers.getByText("Replaced").waitFor();
      await top(offers);
    }),
    studio("compose-offer", "modularCommerce", async (page) => {
      const compose = region(page, "Combine business models");
      for (const model of [/^Rental & handover/, /^Booking & time-slot/])
        await compose.getByRole("checkbox", { name: model }).check();
      const prices = compose.getByRole("group", {
        name: "Product that sets the price (ID or number)",
      });
      const pools = compose.getByRole("group", { name: "Capacity pool" });
      for (const [part, product, pool] of [
        [/^Rental & handover/, "mixer_day", "Concrete mixer"],
        [/^Booking & time-slot/, "course_room_day", "Course room"],
      ]) {
        await prices.getByLabel(part).fill(product);
        await pools.getByLabel(part).fill(pool);
      }
      await compose.getByLabel("Model ID").fill("concrete-weekend");
      await blur(page);
      await top(prices, 45);
    }),
    studio("usage-tariff", "modularCommerce", async (page) => {
      const compose = region(page, "Combine business models");
      await compose
        .getByRole("checkbox", { name: /^Metered usage billing/ })
        .check();
      const tariff = compose.getByRole("group", { name: /^Usage tariff/ });
      await fill(tariff, {
        "Metered unit": "kWh",
        "Base fee per period (EUR)": "5",
        "Included units": "20",
        "Price per further unit (EUR)": "0.44",
        "Highest amount per period (optional) (EUR)": "250",
      });
      await compose.getByLabel("Model ID").fill("studio-power");
      await blur(page);
      await top(tariff);
    }),
    studio(
      "billed-usage",
      "modularCommerce",
      async (page) => {
        await page.getByPlaceholder("Search this list").fill("Workshop unit");
        await page.getByRole("button", { name: "Clear filters" }).waitFor();
        await page.getByText("Workshop unit 12").first().waitFor();
        await blur(page);
      },
      { more: "&view=metering" },
    ),
    studio(
      "order-shares",
      "modularCommerce",
      (page) => page.getByText("Costa Tool Service").first().waitFor(),
      { more: "&view=settlements" },
    ),
    studio(
      "order-obligations",
      "orders",
      async (page) => {
        const owed = region(page, "What is still owed");
        await owed.getByRole("row").nth(1).waitFor();
        await top(owed);
      },
      { more: `&entity=${shop.orders.whole}` },
    ),
    studio("mandates", "mandates", (page) =>
      page.getByText("Ida Sommer").first().waitFor(),
    ),
    studio("release-comparison", "environments", async (page) => {
      await page
        .getByLabel("Private sandbox")
        .first()
        .selectOption({ label: "Spring prices" });
      await page
        .getByText(/keep their terms/)
        .first()
        .waitFor();
      await top(page.getByRole("button", { name: "Select all" }));
    }),
    studio("release-contents", "environments", async (page) => {
      await page.getByRole("button", { name: "Show contents" }).first().click();
      const contents = page.getByRole("region", {
        name: /^Contents of the release/,
      });
      await contents.getByRole("listitem").first().waitFor();
      await top(contents);
    }),
    studio(
      "saved-view-shared",
      "savedViews",
      (page) => page.getByText("Overdue").last().waitFor(),
      { more: "&view=rentals_today", as: "counter" },
    ),
    staged(
      "simulated-year-assumptions",
      simulator,
      shop.stages.spring,
      async (page) => {
        await page.getByRole("tab", { name: "A year" }).click();
        const offer = page.getByRole("combobox", { name: "Offer" });
        await offer.selectOption({ label: "excavator-hire@2.0.0" });
        await fill(page, {
          Title: "March at the new price",
          "First day": shop.march,
          Days: "31",
          "Start value": "7",
          "Customers: Low": "5",
          "Customers: Value": "7",
          "Bookings per customer: Value": "2",
          "Length of a booking, on average: Low": "2",
          "Length of a booking, on average: Value": "3",
          "Customers: Note": "Order book of last March",
        });
        await blur(page);
        await top(offer, 90);
      },
    ),
    staged(
      "simulated-year-comparison",
      simulator,
      shop.stages.year,
      async (page) => {
        await page.getByRole("tab", { name: "A year" }).click();
        const years = page.getByLabel("Earlier years");
        await years.first().selectOption({ index: 1 });
        await years.nth(1).selectOption({ index: 1 });
        await page.getByText(/The same customers came to both/).waitFor();
        await top(years.nth(1), 90);
      },
    ),
    staged("offer-parts-designer", "design", shop.stages.page, async (page) => {
      const scenes = page.getByRole("combobox", { name: "Choose a view" });
      await scenes.waitFor();
      while (!(await scenes.innerText()).includes("Workshop day"))
        await page.getByRole("button", { name: "Next views" }).click();
      await scenes.selectOption({ label: "Workshop day" });
      await page
        .getByRole("button", { name: "Design page", exact: true })
        .click();
      const canvas = page.locator(".designer-layout iframe").contentFrame();
      await canvas.getByText("Scissor lift, one day").first().waitFor();
      await page.getByRole("button", { name: "Properties" }).click();
      await page.getByRole("tab", { name: "Elements" }).click();
      await page
        .getByPlaceholder("Find an element…")
        .or(page.getByPlaceholder("Find an element..."))
        .fill("offer");
      await page
        .locator(".designer-layout")
        .evaluate((node) => node.scrollIntoView({ block: "end" }));
    }),
    storefront("combined-offer", "/#booking/workshop-day", async (page) => {
      await reserve(page.getByRole("main"), 13, "09:00", "17:00");
    }),
    storefront(
      "combined-offer-phone",
      "/#booking/workshop-day",
      async (page) => {
        await reserve(page.getByRole("main"), 14, "09:00", "17:00");
        await page.getByText("Combined offer").evaluate((node) => {
          node.scrollIntoView({ block: "start" });
          scrollBy({ top: -90, behavior: "instant" });
        });
      },
      { size: "phone" },
    ),
    storefront("customer-portal", "/", async (page) => {
      const own = await account(page, shop.people.customer);
      const rentals = own.getByRole("heading", { name: "Rentals and returns" });
      await rentals.waitFor();
      await top(rentals, 40);
    }),
    storefront("partner-portal", "/", async (page) => {
      const own = await account(page, shop.people.partner);
      await own.getByRole("button", { name: "Partner portal" }).click();
      await own
        .getByText(/Your share/)
        .first()
        .waitFor();
    }),
    storefront("embedded-offer", "/", async (page) => {
      await page.goto(shop.neighbour);
      const offer = page.locator("veyndo-commerce-flow");
      await offer.getByText("€48.00").first().waitFor();
      await reserve(offer, 15, "18:00", "20:00");
    }),
  ]);

  // The question stays in the list of conversations, so it is asked after the other pictures.
  await studio("saved-view-editor", "savedViews", async (page) => {
    await page.getByLabel("Describe what you want to see").fill(shop.sentence);
    await page
      .getByRole("button", { name: "Ask the assistant for a draft" })
      .click();
    await page.getByRole("button", { name: "Send", exact: true }).click();
    await page
      .getByRole("region", { name: /^Draft of a view/ })
      .getByRole("button", { name: "Check and save the view" })
      .click();
    await page.getByRole("button", { name: "Close", exact: true }).click();
    await page
      .getByLabel("Name", { exact: true })
      .fill("Today’s rentals at risk");
    await blur(page);
  });
}
