# Saved views

A saved view is a list one person described once and opens every day from their own
navigation, for example the rentals that are due back today and at risk, with the
reason and the next step. A view holds typed data: which list, its filters, columns,
order and the steps to offer. Opening one calls no model.

## Make one

**My views → All views** in Studio has both ways:

1. **Describe what you want to see.** Type a sentence such as *Every morning the rentals
   that are due back today and at risk, with the reason and what can be done* and choose
   **Ask the assistant for a draft**. The assistant answers in the conversation. The draft
   shows the list, filters, columns and steps in words, and saves nothing.
   **Check and save the view** opens it in the editor.
2. **Build a view by hand.** Choose the list, then filters, columns, order and steps.

Both use the same editor. It has a preview read with your own rights, a name in every
language of the shop, and, for members who may manage the team, the role that sees the
view. A later change happens in the same editor.

![Editor of a new view, filled from a sentence: handovers and returns that are overdue or needed for the next booking](assets/screens/saved-view-editor.jpg)

*A draft from a sentence: the list **Handovers and returns**, narrowed to what is overdue or needed for the next booking.*

| List | What a view can narrow it by |
| --- | --- |
| Orders | state, payment, delivery, day placed, channel, app fields |
| Customers | group, account or guest, active, app fields |
| Products | category, active, low stock, search, app fields |
| Rentals (**Handovers and returns**) | offer (business model), state, day due, to watch (overdue, needed for the next booking, not collected) |
| Reservations | offer (business model), state, day due |
| Access rights, resource pools, metered periods, partner shares, agreements | offer (business model), state |

Orders and customers have no free-text filter: a view would keep the name of a person
after the shop erased that person's data. A row of these three native lists opens the
record, where its steps are. The other lists offer their steps in the row.

## What a view shows when something changes

The server resolves a view at every read, with the rights, business models and apps of
that moment. Every part that still works is shown. Every other part is named above the
list with its reason:

| What happened | What the view still shows | What it names |
| --- | --- | --- |
| Your role lost the right to the list | Nothing of the list | The list and the missing right |
| Your role lost the right to a column or step | Everything else | Each such column or step and the right |
| An app was removed or switched off, or its version no longer has the field | Everything else | The field and the app |
| A business model is no longer active | Its existing entries, still filtered by the model | That the model is no longer active |
| A state, group, channel or category no longer exists | The list, still narrowed to that value | The value |
| No AI is connected, or your role may not use the assistant | Every saved view | That a view cannot be described in a sentence |

Without a lost filter the list shows more entries than before; the notice says so. Taking
a lost part out is one click in the editor.

Rows and columns are left out on the server, not in the browser. A step is offered only
when the person may take it on that record; taking it is checked again.

## Sharing

A view belongs to the person who saved it. A member with `team.manage` can share a view
with one role; the members of that role see it in their navigation and read it with
their own rights. The author can take the sharing back or delete the view. Anyone else
who changes a shared view needs `team.manage`.

![A saved view opened by a colleague at the counter: two rentals due today, with their risk and next steps](assets/screens/saved-view-shared.jpg)

*A shared view in the navigation of a colleague at the counter, with the steps that person may take.*

In a private sandbox a person has the same views as in the shop. They show the records of the
sandbox, and a view changed there is changed in the shop too: a sandbox release has nothing to
publish for them.

A view stores no records and no names from them. Its title is free text of the person who
saves it, so it should name the list and not a customer.

## For clients and apps

| Route | Use |
| --- | --- |
| `GET /api/studio/views` | The views of the person and of their role |
| `GET /api/studio/views/sources` | Lists, filters, columns, orders and steps this person can use |
| `POST /api/studio/views/preview` | Read a definition without saving it |
| `GET /api/studio/views/{id}` | One page of a view: `columns`, `works`, `lost`, `elements`, `nextCursor` |
| `PUT /api/studio/views/{id}` | Save with `revision`, `titles`, `definition`, `sharedRole`; a new view has revision 0 |
| `DELETE /api/studio/views/{id}?revision=` | Remove it |

`zone` names the time zone of *today*. The [Studio reference](reference/studio.md) has the
full shapes.

## Owners

`components/studio/src/domain/saved_view.rs` resolves a definition, `view_sources.rs`
describes the native lists, `src/modular_commerce/view_sources.rs` the lists of the
business models. `components/studio/src/store/` keeps the table `studio_views` with
forced tenant isolation. The planner drafts a view through `described_view.rs`; its
answer is admitted by the same resolution as a change by hand.

## Proof

`saved_views` (four roles, every loss above, no model), `saved_view_sentences` (a
sentence with a recorded model answer), `frontend/tests/unit/saved-views.test.tsx` and
the [browser journey](testing.md) `saved-view`.
