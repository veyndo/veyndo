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
