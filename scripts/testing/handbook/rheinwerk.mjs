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
    await offer
      .getByRole("button", { name: "Reserve this time" })
      .first()
      .click();
    const held = offer.getByText(/is reserved for you/).first();
    await held.waitFor();
    return held;
  };
  /** Takes one of the two parts an offer leaves open and holds the time of the machine, `days` from today. */
  const choice = async (page, days) => {
    const parts = page.getByRole("group", { name: "Choose one" });
    await parts.getByRole("radio", { name: /^Full protective/ }).check();
    await reserve(page.getByRole("main"), days, "08:00", "17:00");
    await blur(page);
    return parts;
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
  const history = (page) =>
    page.locator("section.vy-card", {
      has: page.getByRole("heading", { name: "Release history" }),
    });
  /** The entry of the release history that names `model`. */
  const released = (page, model) =>
    page.getByRole("article").filter({
      hasText: `Business model: ${model}`,
      has: page.getByRole("button", { name: "Show contents" }),
    });
  /** Asks what comes back when the release that brought `model` is taken back. */
  const takeBack = async (page, model) => {
    await released(page, model)
      .getByRole("button", { name: "Take back" })
      .click();
    const review = page.getByRole("region", {
      name: /^Take back the release of/,
    });
    await review.getByText(/is sold in version 1.0.0 again/).waitFor();
    return review;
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
      await region(page, "Offers").getByText("Replaced").first().waitFor();
    }),
    studio("business-figures", "overview", (page) =>
      page.getByText("Payouts due to partners").waitFor(),
    ),
    studio("offer-versions", "modularCommerce", async (page) => {
      const offers = region(page, "Offers");
      await offers.getByText("Replaced").first().waitFor();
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
    studio("offer-relations", "modularCommerce", async (page) => {
      const compose = region(page, "Combine business models");
      const [hire, briefing, hours] = [
        "Rental & handover",
        "Booking & time-slot capacity",
        "Metered usage billing",
      ];
      const [visor, clothing] = [
        "Visor and gloves",
        "Full protective clothing",
      ];
      const check = "Services & SLA";
      for (const model of [hire, briefing, hours, visor, clothing, check])
        await compose
          .getByRole("checkbox", { name: new RegExp(`^${model}`) })
          .check();
      const pools = compose.getByRole("group", { name: "Capacity pool" });
      for (const part of [hire, briefing])
        await pools.getByLabel(new RegExp(`^${part}`)).fill("Wood chipper");
      const relations = compose.getByRole("group", {
        name: "How the parts belong together",
      });
      const rows = relations.locator(":scope > * > fieldset");
      const stated = [
        [hire, "shares its booking with", briefing],
        [visor, "is the alternative to", clothing],
        [hire, "sets the time of", hours],
        [hire, "decides at its end about", briefing, "What happens then"],
        [hire, "can add later", check, "Condition"],
      ];
      const details = {
        "What happens then": "It ends, and a withdrawal refunds it",
        Condition: "damaged",
      };
      for (const [at, [first, relation, second, detail]] of stated.entries()) {
        await relations.getByRole("button", { name: "Add a relation" }).click();
        const choose = (field, label) =>
          rows
            .nth(at)
            .getByLabel(field, { exact: true })
            .selectOption({ label });
        await choose("Relation", relation);
        await choose("First part", first);
        await choose("Second part", second);
        if (detail) await choose(detail, details[detail]);
      }
      await relations
        .getByText("Carried out by this shop")
        .nth(stated.length - 1)
        .waitFor();
      await blur(page);
      await page.setViewportSize({ width: 1440, height: 1600 });
      await top(relations);
      return relations;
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
        const owed = region(page, "Still to do");
        await owed.getByRole("row").nth(1).waitFor();
        await top(owed);
      },
      { more: `&entity=${shop.orders.whole}` },
    ),
    studio(
      "end-part-preview",
      "orders",
      async (page) => {
        const owed = region(page, "Still to do");
        const part = owed
          .getByRole("table", { name: "Parts of the offer" })
          .getByRole("row")
          .filter({ hasText: "Wood chipper, one day" });
        await part
          .getByRole("button", { name: /^Take out of the order/ })
          .click();
        await page
          .getByRole("dialog")
          .getByText(/^You owe the customer/)
          .waitFor();
      },
      { more: `&entity=${shop.orders.garden}` },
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
      await released(page, "workshop-power")
        .getByRole("button", { name: "Show contents" })
        .click();
      const contents = page.getByRole("region", {
        name: /^Contents of the release/,
      });
      await contents.getByRole("listitem").first().waitFor();
      await top(history(page));
      return history(page);
    }),
    studio("release-take-back", "environments", async (page) => {
      const review = await takeBack(page, "compactor-hire");
      await page.setViewportSize({ width: 1440, height: 1590 });
      await top(review, 8);
    }),
    studio("business-new-version", "environments", async (page) => {
      const files = page.locator("section.vy-card", {
        has: page.getByRole("heading", { name: "Business as files" }),
      });
      await files.getByRole("tab", { name: "Take over" }).click();
      await files.getByLabel("ZIP file").setInputFiles({
        name: "repair-evening-1.1.0.zip",
        mimeType: "application/zip",
        buffer: Buffer.from(shop.evening.archive, "base64"),
      });
      await files.getByLabel("Sandbox").selectOption(shop.evening.sandbox);
      await files.getByRole("button", { name: "Check the package" }).click();
      const heading = files.getByRole("heading", {
        name: "repair-evening: from version 1.0.0 to 1.1.0",
      });
      await heading.waitFor();
      await page.setViewportSize({ width: 1440, height: 1240 });
      await top(heading);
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
    staged(
      "simulated-year-parts",
      simulator,
      shop.stages.choice,
      async (page) => {
        await page.getByRole("tab", { name: "A year" }).click();
        await page
          .getByLabel("Earlier years")
          .first()
          .selectOption({ index: 1 });
        const parts = page.getByRole("heading", {
          name: "Calculated for each part of the offer",
        });
        await parts.waitFor();
        await page.setViewportSize({ width: 1440, height: 1560 });
        await top(parts, 45);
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
      // From the title of the page on; then the button is in view as well.
      await page
        .getByRole("main")
        .getByRole("heading", { name: "Offers", exact: true })
        .evaluate((node) =>
          scrollBy({
            top: node.getBoundingClientRect().top - 24,
            behavior: "instant",
          }),
        );
    }),
    storefront(
      "combined-offer-phone",
      "/#booking/workshop-day",
      async (page) => {
        await reserve(page.getByRole("main"), 14, "09:00", "17:00");
        await page
          .getByRole("main")
          .getByRole("button", { name: "Add to cart" })
          .evaluate((node) =>
            scrollBy({
              top: node.getBoundingClientRect().bottom + 28 - innerHeight,
              behavior: "instant",
            }),
          );
      },
      { size: "phone" },
    ),
    storefront("offer-choice", "/#booking/garden-day", async (page) => {
      await choice(page, 11);
      await page.evaluate(() => scrollTo({ top: 0, behavior: "instant" }));
    }),
    storefront(
      "offer-choice-phone",
      "/#booking/garden-day",
      async (page) => {
        await choice(page, 12);
        await page
          .getByRole("main")
          .getByRole("heading", { name: "Garden day" })
          .evaluate((node) =>
            scrollBy({
              top: node.getBoundingClientRect().top - 70,
              behavior: "instant",
            }),
          );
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

  // A release is taken back once, and the shop sells the earlier version from then on: after the pictures that show it before.
  await studio("release-taken-back", "environments", async (page) => {
    const review = await takeBack(page, "compactor-hire");
    await review
      .getByRole("button", { name: "Check with these choices" })
      .click();
    await review
      .getByRole("button", { name: /^Approve and take back/ })
      .click();
    await page.getByText(/^The release was taken back/).waitFor();
    await page.getByText(/^Taken back on .* by Tomas Berger$/).waitFor();
    await top(history(page));
    return history(page);
  });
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
