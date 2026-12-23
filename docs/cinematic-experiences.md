# Cinematic shopping experiences

Merchants build full-screen, animated shopping pages (product launches, lookbooks,
campaigns, brand stories) from ready-made **cinematic elements** in the shop designer, much
like composing a Shopware Shopping Experiences layout from blocks and elements. Everything
stays an ordinary page of typed sections: manual editing, the designer agent, MCP and
external agents use the same commands, the private sandbox and the reviewed release.

![A product launch page on the storefront, scrolled from the hero through the text reveal, three story steps and the spotlight to the countdown](assets/screens/cinematic-launch-scroll.gif)

*The product launch template on the storefront, from the hero to the countdown.*

## Start in one click

**Shop design → Elements → Cinematic experiences** creates a complete private landing page
from one of six templates. Each fills itself from the shop's real products and product
images, the brand theme and every enabled content language that has bundled copy (English,
German, Spanish, French; the main language always gets text). Elements that need media the
shop does not have are left out; nothing is invented.

| Template | Sections |
| --- | --- |
| Product launch | full-screen hero (slow zoom), text reveal, scroll story, product spotlight, countdown |
| Lookbook | tall hero, shoppable lookbook with hotspots, image sequence, slider |
| Seasonal campaign | ticker, hero, stage composition, offer countdown, slider |
| Brand story | parallax opening, large statement, split screen, scroll story, a quote to fill in |
| Collection drop | full-screen hero, release countdown, image sequence, ticker |
| Gift guide | hero, statement, three product spotlights, shoppable look |

The page starts as a private draft with expressive motion; every section, text, image and
animation is editable afterwards.

![Shop designer with the Elements tab open on the six cinematic page templates: product launch, lookbook, seasonal campaign, brand story, collection drop and gift guide](assets/screens/cinematic-experiences.jpg)

*The six templates in the Elements panel.*

## The element set

Cinematic elements are placeable parts (`part` sections with an id `cinema-…`, version 1).
Their configurations are zod contracts in `extensions/apps/site-builder/cinematic/elements.ts`;
`part-schemas.json` is generated from them and the server (`part_schemas.rs`) validates every
configuration again, including lists, text per language, owned media, button targets and the
rules a schema cannot state (a hero video needs a poster; a stage app item names an installed
app element).

![Shop designer with the group Cinematic elements in the Elements tab, beside a seasonal campaign page](assets/screens/cinematic-elements.jpg)

*Six of the thirteen cinematic elements. Each can be added to any page.*

| Element | What shoppers see | Configuration (bounded) |
| --- | --- | --- |
| `cinema-hero` | Full-bleed image or muted looping video with overlay text and a button | headline, subline, image or HTTPS MP4/WebM video with poster, overlay 0–90 %, height, text position, button |
| `cinema-scroll-story` | Sticky image beside 2–8 steps; the active step follows the scroll | steps (title, text, image), image side |
| `cinema-parallax` | 1–4 image layers moving at different depths | layers (image, depth −100…100), headline |
| `cinema-text-reveal` | Large statement that brightens word by word or line by line | text, unit, size |
| `cinema-sequence` | 2–24 frames that play as shoppers scroll | frames, caption |
| `cinema-lookbook` | Image with 1–8 product hotspots; each opens a card with add to cart | image, headline, hotspots (product, x/y %) |
| `cinema-slider` | 1–8 slides with headline and button; optional autoplay with pause | slides, autoplay, seconds per slide (3–12) |
| `cinema-split` | Image and story side by side | image, headline, text, side, button |
| `cinema-marquee` | Ticker of 1–10 short messages | items, speed |
| `cinema-countdown` | Promotion banner with a live countdown; "offer ended" afterwards | headline, end (ISO 8601), tone, button |
| `cinema-quote` | A real customer quote with its author | quote, author, source |
| `cinema-spotlight` | One product or category in the spotlight | product or category, headline, text, image |
| `cinema-stage` | Free composition: text, images, buttons, shapes and app elements on a 12-column grid | rows 4–12, up to 16 items (kind, x/y/w/h, text, image, button, tone, size, entrance, delay) |

The element editor in **Edit** is generated from the same schema: one content language at a
time (`LocalizedField`), product and page pickers with real data, product-image pickers, and
lists with add, remove and move. Every change is one `setPart` command; a cinematic
configuration is checked when it is placed or changed (browser and server), so one bad element
never sinks the rest of a plan.

![Settings of a cinematic hero in the shop designer: headline, subline, image, video and overlay darkness](assets/screens/cinematic-element-editor.jpg)

*The fields of the selected cinematic hero next to its preview.*

## Scene and timeline

Every section, including app elements, can animate while shoppers scroll. **Scene and
timeline** (section toolbar or inspector) sets, per viewport (desktop, tablet, mobile; tablet
and mobile inherit desktop until they set their own):

- a **preset** (fade up, zoom out, parallax drift, slide in, blur in, tilt) or custom keyframes;
- **start and end** on the section's pass through the viewport (0–100 %);
- **from/to frames**: opacity and scale in percent, x/y in px (±400), rotate (±30°), blur (0–24 px);
- an **entrance** motion (fade, rise, zoom, blur, slide);
- **preview scrubbing** (pin the section to a progress) and **play preview**.

The scene is a bounded style token (`style.<viewport>.scroll`), never CSS; `setStyle` carries it
and both command models reject anything else. At run time `cinematic/scenes.ts` reads the
scene for the current width with one passive scroll listener. Motion follows the shop's
intensity (its motion tokens): **off** shows every scene in its final still state,
**subtle** halves distances, **expressive** plays them fully. A page can set its own intensity
(templates start expressive). Shoppers who prefer reduced motion always see the final state;
marquees and autoplay stop, videos do not autoplay.

A section that fills the screen measures itself by the screen (`vh`). The frame of the
designer's preview is as tall as its page, so it names the height of the screen it stands
for in `--site-vh` (one hundredth of it): 800 px for desktop, 1024 px for tablet and 844 px
for mobile. This frame does not scroll; it draws each section as it looks in the middle of
the screen. Scrubbing and **play preview** show the movement.

![Scene and timeline of a hero with the animation Blur in, previewed at 25 percent of the scroll](assets/screens/cinematic-timeline.jpg)

*The scene runs from 0 to 40 % of the scroll. The preview stands at 25 %, so the hero is still partly blurred.*

## With the agent

"Create a cinematic launch page for X" (create mode) composes 4–7 cinematic elements in a
clear arc as tracked changes; "make this more cinematic" replaces the selected section by the
matching cinematic element, keeping its text, image, products and button, or adds a scroll
scene. The agent knows the element set from the page block contract (`partSchemas`) and the
command schema, where each element's configuration is a typed alternative for constrained
decoding. The server refuses, change by change:

- images that do not exist in the shop (`unknownMedia`): only product images, the shop's page
  images and images already on the page are allowed, and the prompt lists the real ones;
- products outside the catalogue, invalid configurations and out-of-bounds scenes;
- video (the agent has no video sources; merchants add video with a poster).

The prompt (`site-edit@2`) forbids invented quotes, reviews, ratings, names and product facts
and passes each product's own description; a quote element needs a real quote from the page or
product data.

![The request 'Make this more cinematic' in the Agent tab of the shop designer, for the selected section and not yet sent](assets/screens/cinematic-agent-request.jpg)

*A request for the selected section, before it is sent.*

## App elements

Installed apps contribute elements through their existing contract: a `storefront.block`
surface with a native view. Such an element is placed as an `app` section, nested in columns,
animated with the same entrance and scroll timeline, or placed on a **stage** grid (item kind
`app`, `{app, surface}`) beside native text, images and buttons. The bundled example
[`extensions/apps/cinema-highlights`](../extensions/apps/cinema-highlights/README.md) registers
one such element.

## Quality, accessibility and performance

All media keep their space (fixed aspect ratios, no layout shift), images below the opening
load lazily, a hero video loads only its poster until it may play, and sliders pause on hover
and focus. **Quality** also checks cinematic sections and scenes, with a command fix where
possible:

| Check | Group | Fix |
| --- | --- | --- |
| The page animates but the shop's motion is off | Motion and media | set motion to subtle |
| More than six scroll scenes | Motion and media | — |
| Large movement (x/y over 200 px or rotate over 15°) | Motion and media | replace with a gentle fade-up |
| A quote is still a placeholder | Accessibility | remove the section (or write a real quote) |
| Slider autoplay faster than every 5 s | Accessibility | set 6 s |
| A countdown has ended | Motion and media | remove the section |
| A lookbook without headline (its image description) | Accessibility | — |
| A video below the opening | Performance | — |
| Heavy media over the page budget (12) | Performance | — |

Simulated shoppers (**Quality → Run simulated shoppers on this draft**) also follow cinematic hotspots,
spotlights and buttons and report products that no longer exist.

![Quality tab of a seasonal campaign page with a placeholder quote, a missing search description and a large movement as findings](assets/screens/cinematic-quality-checks.jpg)

*The checks find a placeholder quote, a missing search description and a large movement.*

## On the live storefront

The release publishes cinematic pages like any page; the storefront renders the same
components. Four pages of a fictional shop, as a visitor sees them:

![Opening of a product launch page on the storefront with the headline Meet the new Harbor Wool Coat](assets/screens/cinematic-launch-page.jpg)

*The opening of the product launch.*

![Scroll story of the launch page: the picture stays in place while the step The making becomes active](assets/screens/cinematic-launch-story.jpg)

*In the scroll story the picture stays in place and changes with the active step.*

![Shoppable lookbook with three hotspots; the open one offers the Everyday Leather Tote with Add to cart](assets/screens/cinematic-lookbook.jpg)

*A hotspot of the lookbook opens a product with Add to cart.*

![Seasonal campaign page on the storefront with a ticker and the headline The season starts here](assets/screens/cinematic-seasonal-campaign.jpg)

*The seasonal campaign opens with a ticker and a hero.*

![Brand story page on the storefront that opens with a leather tote and the title Our story](assets/screens/cinematic-brand-story.jpg)

*The brand story opens with a parallax picture.*

## Verification and known boundaries

- Browser and server command parity (`tests/command-fixtures.json`) covers cinematic
  insertion, refused configurations and scroll scenes; component tests cover the templates,
  scene maths, quality checks, rendering, the palette, the timeline and an editor for every
  element; the `site_commands` suite covers elements and scenes on the real server, an app
  element animated like a native section and the agent's media guard.
- The model may choose a headline that does not fit (for example a year); every change is a
  tracked proposal.
- The storefront renders in the shop's own theme; the Studio light/dark mode does not change it.
- App elements use the `storefront.block` native-view contract; a component document cannot be
  placed on a page.
