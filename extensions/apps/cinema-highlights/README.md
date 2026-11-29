# Cinematic highlights: app element example

A small declarative app that registers one storefront element (`storefront.block` surface `highlight_cards`,
native view `highlights`) for the shop designer. After installation through the usual package review and consent,
the element appears in **Shop design → Elements → From apps**; it is placed, moved, nested in columns and animated
(entrance motion and the scroll timeline) exactly like the built-in cinematic elements, because it is an ordinary
`app` section of the page contract. Merchants maintain the highlight records (title and caption per content language,
product reference) through the app's own data editor or `save_highlights`.

When the catalog document contract from the ui-server work lands, the same surface can carry a validated
`veyndo-ui/1` document instead of the native view; the placement and motion contract stays unchanged.
