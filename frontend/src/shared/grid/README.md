# Shared agentic grids

`AgenticGrid` renders domain-owned columns, visible server criteria, bounded pages,
layout controls and optional reviewed model filters. It does not fetch or authorize
business records. `useGridPage` calls the existing native list APIs, debounces input
and fences superseded requests; errors clear rows instead of retaining stale data.
`GridAgent` calls the Rust read-only filter planner, validates returned field names,
and waits for Apply. `GridColumns` provides keyboard/touch ordering as well as drag
headers. With `cards` a grid shows its rows as labelled cards on a phone instead of scrolling
sideways; the table roles stay for screen readers. A server that answers `total` gets it shown beside the rows of the page.
Layout storage contains column IDs/density only, never PII or search text.

Every new entity directory uses this shell; supply explicit allowed columns and
server-backed filter/sort keys. Permission-restricted columns must not be supplied
or fetched. Agents propose the same typed criteria as manual controls; no model SQL,
new customer truth, privileged browser token or mutation endpoint is introduced.
`extension-columns.tsx` and `ExtensionFilter.tsx` add the columns and exact filters of installed apps,
`preferences.ts` keeps the layout, `pinned-view.ts` and `workspace-view.ts` hand a view to a personal
workspace, `useGridAccess.ts` hides what the role may not use.
Interface vocabulary lives in `grid-i18n.ts` in EN/DE/FR/ES. Domain labels and content
inheritance remain with their existing owners.
