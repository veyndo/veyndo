// Progressive enhancement for the demo chapters and unedited screenshot viewer.
document.querySelectorAll("[data-showcase]").forEach((showcase) => {
  const tabs = [...showcase.querySelectorAll('[role="tab"]')];
  const panels = tabs.map((tab) =>
    document.getElementById(tab.getAttribute("aria-controls")),
  );
  let current = 0;
  const choose = (index, focus = false) => {
    current = index;
    tabs.forEach((tab, i) => {
      tab.setAttribute("aria-selected", String(i === index));
      tab.tabIndex = i === index ? 0 : -1;
      panels[i].hidden = i !== index;
      if (i !== index) panels[i].querySelector("video").pause();
    });
    if (focus) tabs[index].focus();
  };
  tabs.forEach((tab, index) => {
    tab.addEventListener("click", () => choose(index));
    tab.addEventListener("keydown", (event) => {
      const keys = {
        ArrowRight: (index + 1) % tabs.length,
        ArrowLeft: (index + tabs.length - 1) % tabs.length,
        Home: 0,
        End: tabs.length - 1,
      };
      if (!(event.key in keys)) return;
      event.preventDefault();
      choose(keys[event.key], true);
    });
  });
  showcase.querySelectorAll("[data-next-demo]").forEach((button) => {
    button.hidden = false;
    button.addEventListener("click", () =>
      choose((current + 1) % tabs.length, true),
    );
  });
  showcase.querySelectorAll("video").forEach((video) =>
    video.addEventListener("play", () => {
      document.querySelectorAll("[data-showcase] video").forEach((other) => {
        if (other !== video) other.pause();
      });
    }),
  );
  choose(0);
  showcase.classList.add("is-enhanced");
});

// Chapter jumps load only after a deliberate user click.
document.querySelectorAll("[data-showcase] [data-seek]").forEach((button) => {
  button.addEventListener("click", async () => {
    const video = document.getElementById(button.dataset.video);
    const seek = () => { video.currentTime = Number(button.dataset.seek); };
    if (video.readyState >= 1) seek();
    else video.addEventListener("loadedmetadata", seek, { once: true });
    try { await video.play(); } catch { video.focus(); }
  });
});

const viewer = document.querySelector("[data-shot-viewer]");
if (viewer && typeof viewer.showModal === "function") {
  document.querySelectorAll("[data-open-shot]").forEach((link) =>
    link.addEventListener("click", (event) => {
      event.preventDefault();
      viewer.querySelector("img").src = link.href;
      viewer.querySelector("img").alt = link.querySelector("img").alt;
      viewer.querySelector("figcaption").textContent = link.dataset.caption;
      viewer.showModal();
    }),
  );
  viewer
    .querySelector("button")
    .addEventListener("click", () => viewer.close());
  viewer.addEventListener("click", (event) => {
    if (event.target === viewer) viewer.close();
  });
}

// Compare captured states without contacting a merchant API.
document.querySelectorAll("[data-comparison]").forEach((group) => {
  const section = group.closest("section");
  const buttons = group.querySelectorAll("[data-choice]");
  buttons.forEach((button) => {
    button.addEventListener("click", () => {
      buttons.forEach((item) =>
        item.setAttribute("aria-pressed", String(item === button)),
      );
      section.querySelectorAll("[data-screen]").forEach((figure) => {
        figure.hidden = figure.dataset.screen !== button.dataset.choice;
      });
    });
  });
});

// Illustrative terms only. Keep the buyer, operator and agent projections in sync.
document.querySelectorAll(".vx-sim").forEach((demo) => {
  const views = [...demo.querySelectorAll("[data-view]")];
  const terms = [...demo.querySelectorAll("[data-term]")];
  const selected = (button) => button.getAttribute("aria-pressed") === "true";
  const render = () => {
    const active = new Set(terms.filter(selected).map((b) => b.dataset.term));
    const rent = active.has("rent");
    const setup = active.has("setup");
    const cloud = active.has("cloud");
    const usage = active.has("usage");
    const due = (rent ? 120 : 890) + (setup ? 60 : 0) + (cloud ? 25 : 0);
    const rows = [];
    const view = views.find(selected).dataset.view;
    demo.querySelector("#vx-type").textContent = [
      rent ? "7-day rental" : "Purchase",
      setup && "setup", cloud && "cloud", usage && "sessions",
    ].filter(Boolean).join(" + ");
    if (view === "buyer") {
      rows.push(rent ? ["Speaker pair · 7 days", "$120"] : ["Speaker pair · own it", "$890"]);
      if (setup) rows.push(["On-site setup", "$60"]);
      if (cloud) rows.push(["Cloud · first month today", "$25/mo"]);
      if (usage) rows.push(["Mixing · billed later", "$2/session"]);
      rows.push(["Due today", "$" + due]);
    } else if (view === "ops") {
      rows.push(rent ? ["Reserve pair", "Days 1–7"] : ["Ship pair", "Transfer ownership"]);
      if (setup) rows.push(["Book engineer", "Day 1"]);
      if (cloud) rows.push(["Grant cloud access", "Renew monthly"]);
      if (usage) rows.push(["Count sessions", "Rate at month end"]);
      rows.push(["After handover", rent ? "Collect on day 7" : "No return due"]);
    } else {
      rows.push(["inspect_action_space", rent ? "Select dates" : "Check stock"]);
      if (setup) rows.push(["reserve_allocation", "Engineer slot"]);
      if (cloud || usage) rows.push(["Future charges", "Approval required"]);
      rows.push(["request_quote", "$" + due + " today"]);
      rows.push(["$200 one-time mandate", due > 200 || cloud || usage ? "Ask buyer" : "Can commit"]);
    }
    demo.querySelector(".vx-output").replaceChildren(...rows.map(([label, value]) => {
      const row = document.createElement("div");
      const amount = document.createElement("b");
      amount.textContent = value;
      row.append(label, amount);
      return row;
    }));
  };
  terms.forEach((button) => button.addEventListener("click", () => {
    button.setAttribute("aria-pressed", String(!selected(button)));
    render();
  }));
  views.forEach((button) => button.addEventListener("click", () => {
    views.forEach((item) => item.setAttribute("aria-pressed", String(item === button)));
    render();
  }));
  render();
});

// Illustrations in D02–D13 order. Capability IDs and ranges come from host JSON.
document.querySelectorAll(".vx-builder").forEach((builder) => {
  const projections = [
    ["Choose quantity and delivery", "Reserve stock and ship units", "Check inventory and destination"],
    ["Select a digital license", "Grant access after settlement", "Identify the recipient"],
    ["Choose a free time slot", "Hold capacity for that window", "Reserve an available window"],
    ["Book an expert visit", "Assign staff and record completion", "Check staff availability"],
    ["Set pickup and return dates", "Hand over the asset and collect it", "Check dates and deposit terms"],
    ["Select a renewal interval", "Renew or suspend access each period", "Obtain recurring authorization"],
    ["Choose a tier and quota", "Track allowances per member", "Check membership and quota"],
    ["Accept a per-unit rate", "Record usage and close the period", "Check the variable spending limit"],
    ["Select an organization budget", "Route excess spend for approval", "Verify buyer role and mandate"],
    ["Request a custom quote", "Bind the accepted quote version", "Wait for agreed terms"],
    ["Choose a partner offer", "Release partner shares after checks", "Inspect split conditions"],
    ["Hire sensors, book a crew and pay per reading", "Manage returns, portal renewals, readings and partner splits", "Check slot, recurring access, usage authority and split terms"],
  ];
  const models = [...builder.querySelectorAll("[data-model]")];
  const presets = [...builder.querySelectorAll("[data-preset]")];
  const lenses = [...builder.querySelectorAll("[data-lens]")];
  const max = 2 ** models.length - 1;
  const maskFor = (button) => button.dataset.preset.split(",").reduce(
    (mask, number) => mask | (1 << (Number(number) - 2)), 0);
  const initial = new URLSearchParams(location.search).get("models");
  let mask = initial && /^\d+$/.test(initial) && Number(initial) <= max
    ? Number(initial) : maskFor(presets[0]);
  // Mirror the host matrix's parameter comparison. JSON keys are sorted at build time.
  const parameters = models.map((button) => JSON.parse(button.dataset.params));
  const conflict = (selection) => {
    const seen = new Map();
    for (const [i, params] of parameters.entries()) {
      if (!(selection & (1 << i))) continue;
      for (const [key, value] of Object.entries(params)) {
        if (key === "derivedFrom") continue;
        const encoded = JSON.stringify(value);
        if (seen.has(key) && seen.get(key) !== encoded) {
          return key + " differs · " + seen.get(key) + " vs " + encoded;
        }
        seen.set(key, encoded);
      }
    }
    return "";
  };
  const filter = builder.querySelector("#vx-filter");
  const compatible = Array.from({ length: max }, (_, i) => i + 1).filter((i) => !conflict(i));
  let lens = 0;
  const make = (tag, text) => {
    const node = document.createElement(tag);
    node.textContent = text;
    return node;
  };
  function render() {
    const list = builder.querySelector("#vx-lines");
    list.replaceChildren();
    const counts = new Map();
    let size = 0;
    for (const button of models) {
      const index = Number(button.dataset.number) - 2;
      const active = Boolean(mask & (1 << index));
      button.setAttribute("aria-pressed", String(active));
      if (!active) continue;
      size++;
      const row = document.createElement("div");
      const name = button.lastChild.textContent;
      const caps = JSON.parse(button.dataset.caps);
      for (const cap of caps) counts.set(cap.id, (counts.get(cap.id) || 0) + 1);
      if (lens === 3) {
        const link = make("a", button.dataset.model + " ↗");
        link.href = "https://github.com/veyndo/veyndo/blob/main/crates/host/profiles/" + button.dataset.model + ".json";
        row.append(link, make("span", caps.map((cap) => cap.id + " " + cap.version).join(" · ")));
      } else {
        row.append(make("b", name), make("span", projections[index][lens]));
      }
      list.append(row);
    }
    const match = presets.find((button) => maskFor(button) === mask);
    presets.forEach((button) => button.setAttribute("aria-pressed", String(match === button)));
    lenses.forEach((button, i) => button.setAttribute("aria-pressed", String(i === lens)));
    builder.querySelector("#vx-name").textContent = match?.textContent || (size + (size === 1 ? " profile" : " profiles"));
    if (!size) list.append(make("p", "Choose a profile to begin."));
    const shared = [...counts].filter(([, n]) => n > 1).map(([id]) => id);
    builder.querySelector("#vx-shared").textContent = size
      ? counts.size + " distinct capability IDs" + (shared.length ? " · Shared requirements include " + shared.slice(0, 3).join(", ") : " · Open Source to inspect versions.")
      : "Try an example above.";
    const reason = conflict(mask);
    const result = builder.querySelector("#vx-result");
    result.dataset.blocked = String(Boolean(reason));
    result.textContent = !mask ? "" : reason ? "Parameter conflict · " + reason : "Parameters compatible · " +
      (size === 2 || size === 3 ? "Lifecycle checked in Rust" : "Compile check only");
    if (reason || !mask) filter.checked = false;
    builder.querySelector("#vx-position").textContent = filter.checked
      ? "Compatible " + (compatible.indexOf(mask) + 1) + " / " + compatible.length
      : mask ? "Selection " + mask.toLocaleString("en-US") + " / 4,095" : "No selection";
    builder.querySelector("#vx-link").href = "?models=" + mask + "#prototype";
  }
  models.forEach((button, i) => button.addEventListener("click", () => {
    mask ^= 1 << i;
    render();
  }));
  presets.forEach((button) => button.addEventListener("click", () => {
    mask = maskFor(button);
    render();
  }));
  lenses.forEach((button, i) => button.addEventListener("click", () => {
    lens = i;
    render();
  }));
  builder.querySelector("[data-reset]").addEventListener("click", () => {
    mask = 0;
    render();
  });
  filter.addEventListener("change", () => {
    if (filter.checked && !compatible.includes(mask)) mask = compatible[0];
    render();
  });
  builder.querySelectorAll("[data-step]").forEach((button) => button.addEventListener("click", () => {
    if (filter.checked) {
      const index = compatible.indexOf(mask) + Number(button.dataset.step);
      mask = compatible[(index + compatible.length) % compatible.length];
    } else mask += Number(button.dataset.step);
    if (mask > max) mask = 1;
    if (mask < 1) mask = max;
    render();
  }));
  render();
});
