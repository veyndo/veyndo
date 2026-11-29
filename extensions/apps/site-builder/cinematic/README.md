# cinematic

This folder owns the site builder's cinematic element catalogue: the typed, versioned element configurations
(`elements.ts`, zod → `part-schemas.json`, checked again by `part_schemas.rs`), their storefront renderer
(`CinematicElement.tsx`, `cinematic.css`), the scroll-scene runtime (`scenes.ts`), the schema-driven element
editor (`CinematicForm.tsx`), the experience templates (`templates.ts`, `template-copy.ts`) and their vocabulary.
Cinematic elements are placed as `part` sections and changed with the ordinary typed commands (`insertSection`,
`setPart`, `setStyle` for the scroll timeline), so manual editing, the designer agent, MCP and external agents share
one contract. See [docs/cinematic-experiences.md](../../../../docs/cinematic-experiences.md).
