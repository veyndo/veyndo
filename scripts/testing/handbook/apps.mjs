/** The pictures of apps, App Studio and integrations. */
const button = (page, name) =>
  page.getByRole("button", { name, exact: true }).first();
const top = (area) =>
  area.evaluate((element) => element.scrollIntoView({ block: "start" }));

/** Opens one part of the editor. */
async function part(page, name) {
  const parts = page.getByRole("combobox", { name: "App Studio" });
  const option = parts.locator("option").filter({ hasText: name }).first();
  await option.waitFor({ state: "attached" });
  await parts.selectOption(await option.getAttribute("value"));
}

/** The tools above the canvas. */
const tool = (page, name) =>
  page.locator(".visual-workspace-toolbar").getByRole("button", { name });

/** Starts the five reviews and waits until none of them runs any more. */
async function review(area) {
  await area.getByRole("button", { name: "Run the reviews" }).click();
  await area
    .getByText("All five reviews allow the release.")
    .waitFor({ timeout: 90_000 });
}

export default async function take({ studio, shop }) {
  /** A saved version in the editor. A draft belongs to one person, so the pictures of one person follow each other. */
  const editor = (name, build, as, steps, size) =>
    studio(
      name,
      "developers",
      async (page, frame) => {
        await page.getByRole("combobox", { name: "Sandbox" }).waitFor();
        await page.getByText("Version saved").first().waitFor();
        return steps(page, frame);
      },
      { as, size, more: `&build=${build}` },
    );

  const areas = async (page) => {
    await page.getByRole("button", { name: /^Connected experience/ }).click();
    await page
      .getByRole("textbox", { name: "App name" })
      .fill("Material advice");
    for (const place of ["Global header banner", "Checkout · summary"])
      await page.getByRole("checkbox", { name: place, exact: true }).check();
    await top(page.locator(".app-assistant"));
  };

  const design = async () => {
    const mine = (name, steps, size) =>
      editor(name, shop.versions.advisor, "designer", steps, size);
    await mine("app-studio-tour", async (page, frame) => {
      await part(page, "Design");
      await top(page.locator(".app-studio-toolbar"));
      await frame();
      await page
        .locator(".app-canvas-main")
        .getByRole("button", { name: "Edit" })
        .last()
        .click();
      await frame();
      await tool(page, "Elements").click();
      await frame();
      await tool(page, "Agent").click();
      await frame();
    });
    const canvas = async (page) => {
      await part(page, "Design");
      await page
        .locator(".app-canvas-main")
        .getByRole("button", { name: "Edit" })
        .last()
        .click();
    };
    await mine("app-studio-designer", async (page) => {
      await canvas(page);
      await page.getByRole("button", { name: /^Merchant view/ }).click();
      await tool(page, "Elements").click();
      await page
        .getByLabel("Visual canvas", { exact: true })
        .getByText("Input form")
        .click();
    });
    await mine("app-studio-agent", async (page) => {
      await canvas(page);
      await tool(page, "Elements").click();
      await tool(page, "Agent").click();
    });
    await mine("app-studio-data-models", (page) => part(page, "Data models"));
    await mine("app-studio-settings", (page) => part(page, "App settings"));
    await mine("app-idea", async () => {});
    await mine("app-idea-agent", async (page) => {
      await button(page, "Continue with AI or a coding agent").click();
      await button(page, "Codex").click();
      await button(page, "Prepare agent task").click();
      await page
        .getByRole("heading", { name: "Task for your coding agent" })
        .waitFor();
      await button(page, "Review returned changes").scrollIntoViewIfNeeded();
    });
    await mine("app-idea-phone", async () => {}, "phone");
  };

  const preview = async () => {
    const open = async (page) => {
      await part(page, "Design");
      await button(page, "Working sandbox preview").click();
      await page
        .locator(".app-canvas-main")
        .getByRole("button", { name: "Edit" })
        .last()
        .click();
      await page.getByRole("button", { name: /^Merchant view/ }).click();
      const live = page.locator(".app-sandbox-preview");
      await live
        .getByRole("combobox", { name: "Core object" })
        .selectOption({ label: "Harbor Wool Coat" });
      await top(live);
      return live;
    };
    const advise = async (live, topic, instructions) => {
      await live.getByRole("textbox", { name: "Care topic" }).fill(topic);
      await live
        .getByRole("textbox", { name: "Instructions" })
        .fill(instructions);
      await button(live, "Save record").click();
      await live.getByRole("cell", { name: topic }).waitFor();
      await live.getByText("Record saved").first().waitFor();
      await top(live);
    };
    await editor(
      "app-preview-sequence",
      shop.versions.advisor,
      "tester",
      async (page, frame) => {
        const live = await open(page);
        await frame();
        await advise(live, "Washing", "Dry clean only. Do not machine wash.");
        await frame();
      },
    );
    await editor(
      "app-preview-record",
      shop.versions.advisor,
      "tester",
      async (page) => {
        const live = await open(page);
        for (const [topic, instructions] of [
          ["Washing", "Dry clean only. Do not machine wash."],
          ["Storage", "Hang it on a wide hanger, away from sunlight."],
          ["Brushing", "Brush the dry coat along the grain."],
        ]) {
          const record = live.getByRole("combobox", { name: "Record" });
          if (await record.count())
            await record.selectOption({ label: "New record" });
          await advise(live, topic, instructions);
        }
      },
    );
  };

  const rule = async () => {
    const mine = { as: "author" };
    await studio(
      "app-checkout-rule",
      "developers",
      async (page, frame) => {
        await page
          .getByRole("textbox", { name: "App name" })
          .fill("Bulk discount");
        await page
          .getByRole("textbox", { name: "What should your app do?" })
          .fill(shop.rule);
        await frame();
        await button(page, "Prepare with AI").click();
        await button(page, "Prepare a proposal").click();
        const accept = button(page, "Use this proposal");
        await accept.waitFor({ timeout: 90_000 });
        await top(
          page.getByRole("region", { name: "Review the AI proposal" }).last(),
        );
        await frame();
        await accept.click();
        await part(page, "App idea");
        await frame();
      },
      mine,
    );
    await studio(
      "app-test-bench",
      "developers",
      async (page, frame) => {
        await part(page, "Connections");
        await page.getByText("Server modules", { exact: true }).first().click();
        const program = page.getByRole("textbox", {
          name: "Program of the rule (TypeScript)",
        });
        const written = await program.inputValue();
        await program.fill(written.replace("PIECE = 100;", "PIECE = 200;"));
        await button(page, "Build the program").click();
        await page
          .getByText(/^The program changed/)
          .waitFor({ state: "detached", timeout: 90_000 });
        await top(program);
        await frame();
        await button(page, "Run the test situations").click();
        await page.getByText(/situations give another result/).waitFor();
        await top(page.getByRole("heading", { name: "Test bench" }));
        await frame();
        await top(
          page
            .locator(".vy-card")
            .filter({ has: page.getByText("Matches", { exact: true }) })
            .last(),
        );
        await frame();
      },
      mine,
    );
  };

  const reviews = async () => {
    await editor(
      "app-release-reviews",
      shop.versions.advisor,
      "reviewer",
      async (page) => {
        await part(page, "Versions");
        const version = page
          .locator(".app-version-row")
          .filter({ hasText: "Product advisor" })
          .first();
        await version.getByText("Show the reviews").click();
        await review(version);
        await page.mouse.move(0, 0);
        await page.setViewportSize({ width: 1440, height: 1400 });
        return version
          .locator(".vy-card")
          .filter({
            has: page.getByRole("heading", { name: "Reviews before release" }),
          })
          .first();
      },
    );
  };

  /** Parts of the editor for the guides that build one certain app. */
  const parts = async () => {
    const mine = (name, build, section, start) =>
      editor(name, build, "reviewer", async (page) => {
        await part(page, section);
        if (start) await top(start(page));
      });
    const model = (page) =>
      page
        .locator("section.app-model-card")
        .filter({ hasText: "Extend a shop object" })
        .first();
    await mine("app-studio-connections", shop.versions.returns, "Connections");
    await mine(
      "app-core-extension",
      shop.versions.context,
      "Data models",
      model,
    );
    await mine(
      "app-customer-fields",
      shop.versions.customers,
      "Data models",
      model,
    );
    await mine(
      "app-order-workflow",
      shop.versions.review,
      "Connections",
      (page) =>
        page
          .getByRole("heading", { name: "Order & quote workflows" })
          .locator(".."),
    );
  };

  await Promise.all([
    studio("apps", "apps", async (page) => {
      await page.getByRole("button", { name: /^Discover/ }).click();
    }),
    studio("app-studio-start", "developers"),
    studio("app-patterns", "developers", async (page) => {
      await top(
        page.getByRole("region", { name: "Start with a working pattern" }),
      );
    }),
    studio("app-kinds", "developers", async (page) => {
      await top(page.getByRole("button", { name: /^EDI procurement/ }));
      await page.getByRole("button", { name: /^Scheduled automation/ }).hover();
    }),
    studio("app-creation-areas", "developers", areas),
    studio("app-creation-areas-phone", "developers", areas, { size: "phone" }),
    studio(
      "app-creation-areas-dark",
      "developers",
      async (page) => {
        if (await page.locator('[data-theme="light"]').count())
          await button(page, "Switch theme").click();
        await areas(page);
      },
      { as: "evening" },
    ),
    studio("api-access", "developers", async (page) => {
      await button(page, "API & integrations").click();
      await page
        .getByRole("textbox", { name: "Key name" })
        .fill("Price comparison feed");
      await page
        .locator("summary", { hasText: "Products & catalog" })
        .first()
        .click();
      await page
        .getByRole("checkbox", { name: /\(catalog\.read\)/ })
        .first()
        .check();
    }),
    studio("system-index-need", "developers", async (page) => {
      await button(page, "System").click();
      await page
        .getByRole("textbox", { name: "What should the shop be able to do?" })
        .fill(shop.need);
      await button(page, "Find what exists").click();
      await page.getByRole("heading", { name: /^Entries that meet/ }).waitFor();
    }),
    studio("shared-capability-offer", "developers", async (page) => {
      await button(page, "Shared").click();
      const source = page.getByRole("combobox", { name: "Version to offer" });
      const flow = source
        .locator("option")
        .filter({ hasText: "Handwritten card" });
      await flow.waitFor({ state: "attached" });
      await source.selectOption(await flow.getAttribute("value"));
      await page
        .getByRole("textbox", { name: "Name other shops see" })
        .fill("Nord Atelier Workshop");
      await page
        .getByRole("textbox", { name: /^What it does/ })
        .fill("Reminds the packing table to add a card for regular customers.");
      await page.getByRole("combobox", { name: "Licence" }).fill("MIT");
      await button(page, "Show what would leave the shop").click();
      await page
        .getByRole("combobox", { name: "Decision for /card/publisher" })
        .selectOption("release");
      const open = page
        .getByRole("status")
        .filter({ hasText: "Places without a decision: 2." });
      await top(open);
    }),
    studio("shared-capability-take-over", "developers", undefined, {
      more: `&capability=${shop.offer}`,
    }),
    design(),
    preview(),
    // One runner builds programs and measures interfaces, one piece of work after the other.
    Promise.all([rule(), parts()]).then(reviews),
  ]);
}
