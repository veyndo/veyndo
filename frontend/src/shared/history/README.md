# Entity history

`EntityHistory` loads summaries on disclosure, then exact snapshots on selection.
All restores require an explicit confirmation, a current revision and the owning
editor's reload callback. Dirty drafts disable restoration. Historical rich text
is rendered as text; it is never evaluated. This folder has no admin/storefront
dependencies.

`history-model` finds the values that differ and bounds the comparison;
`history-fields` turns them into lines for people (a name for the field, each value
once, nothing internal); `history-i18n` holds the names of fields, list items and
sources in four languages. A field without a name of its own is shown in the words of
its key, so a new field needs a line there. IDs of other records stay as stored.
