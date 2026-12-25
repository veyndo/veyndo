# Set up your business in six steps

Company, products, design, checkout, legal texts and a test purchase: the setup guide
takes you through these six areas and opens the right tool for each. Open
**Set up your business** (German: **Unternehmen einrichten**) near the top of the Studio
sidebar. The guide is optional. You can pause, continue your ordinary work and return to
the same step later.

As long as there are no orders, your first visit to an unconfigured personal workspace
also greets you with **Welcome to your Studio**. The guide and its controls support English, German, French
and Spanish.

Choose **Let’s set it up** to start, or **I’ll explore first** to look around.

![Welcome of the setup guide with its six areas and the choice to start or explore first](assets/screens/shop-setup-welcome.jpg)

*The welcome names the six areas of the guide.*

## What a new shop starts with

A new shop starts in the language you sign up in. The language Studio is shown in when you create the account, or
another shop, becomes the **main language** of the shop. A shop opened in German takes product names in German first, and
its categories, delivery, payment and tax names, flows and demo products read in German. English, German, Spanish and
French are all enabled, and [a text you did not translate](localization.md) shows in the main language.

A program that creates a shop names the language, and what the business does, with two optional fields. They have the
same names in all three requests:

| Request | Where the fields stand |
| --- | --- |
| `POST /api/auth/register`, a new account with its first shop | JSON body |
| `POST /api/workspaces`, another shop of a signed-in person | JSON body |
| `POST /api/identity/exchange`, the [hosted start page](experience-integration.md#identity-and-inference) | Signed claims. They count when the shop is created and change nothing in an existing one |

| Field | Value | What it does |
| --- | --- | --- |
| `locale` | A locale such as `de-DE` | Its language decides: `de-AT` and `de` open a shop in `de-DE`. Without the field, or in a language new shops do not have, the main language is `en-GB` |
| `businessModels` | A list of [built-in model IDs](modular-business-models.md#profiles) such as `["rental", "booking-capacity"]` | Activates these models, as if you had chosen them under [Active business models](modular-business-models.md#choose-the-models-your-shop-runs). Without the field no model is active |

An unknown model ID is refused with `400`, and the answer names it. A model that is named twice is refused as well.
Neither an account nor a shop is created then.

## Start with the basics

Start the guide from the welcome or sidebar. Enter the company name, contact email
and address directly in the first step, then save with the native company form.
These are real shop settings. Review them before moving on.

Each area shows available native shop information and a route to the tool that
owns the work. Review the result yourself, then choose **I’ve reviewed this, continue**.
Existing settings or a product count do not silently complete a step.

| Area | Name in the guide | Work to review | Where it leads |
| --- | --- | --- | --- |
| Basics | Make it your business | Company name, contact email and address | Inline native company form and existing settings |
| Products | Bring your first products | Product information, images, prices and catalogue preparation | Existing product catalogue and editors |
| Design | Make your shop feel like you | The shop appearance and its private changes | Existing Shop design editor |
| Checkout | From basket to order | Payment, delivery and checkout configuration | Existing settings and sandbox tools |
| Legal | Give customers clear information | The shop's legal information and pages | Existing legal settings and views |
| Test | Take the customer’s journey | A deliberate test and inspection of the resulting order | Existing sandbox and order views |

![Second area of the setup guide: products, with one area already reviewed](assets/screens/shop-setup-products.jpg)

*One of six areas is reviewed. The products area shows what the shop already has and opens the catalogue.*

On a phone the areas stand in [a row that scrolls sideways](assets/screens/shop-setup-phone.jpg)
above the open one.

Opening a tool retains the normal permissions, saves and publication controls.
Design changes follow the [private workspace and selected release path](personal-workspace-and-shop-design.md#design-the-standard-shop).
For catalogue intake, follow the [merchant catalogue guide](merchant-catalogue-setup.md).
For a first simulated purchase and a selected release, follow the [local tour](first-tour.md).

## Get help with the current step

Choose **Prepare with AI**, or **Prepare products with AI** in the products area, to open
the existing merchant assistant with the current setup area as context. You can ask for an
explanation or a proposal and inspect what it prepares. The assistant keeps its existing model configuration, authority
and approval path. The guide does not configure a provider or publish changes on
your behalf. [Model configuration and connections](connectors.md).

## Pause and return

**Continue later** pauses the guide when you want to work elsewhere. **Set up your business**
reopens it at the saved area. During active setup, a return banner also links back from other
live shop views. The banner is hidden inside a sandbox.

Your progress belongs to your personal account and the selected live shop. Reloading
or reopening retains saved progress. Another person has their own progress. Concurrent
updates use the existing workspace revision check, so a stale save produces a conflict
instead of overwriting a newer version. If another tab changes setup progress,
reload the guide before continuing. Its reviewed areas remain intact; unrelated
layout changes from another tab are retained when saving your progress.

Complete the guide after reviewing all six areas. Completion records your review;
it does not certify legal compliance, a real payment provider or a successful purchase.
Test those through the existing configuration and commerce paths and inspect the
actual result. The guide remains available through the sidebar.

## Source owners

The guide adds optional progress to the existing revisioned personal workspace.
It has no table, API operation or execution service of its own.
Existing workspace row security, revisions and history apply.

| Responsibility | Existing or feature owner |
| --- | --- |
| Welcome, guide, progress and return banner | `components/studio/ui/admin/setup/` |
| Inline company form | `SetupBasics.tsx`, reusing `useSettingsDraft`, `CompanyField` and `SettingsSaveBar` |
| Saved progress validation | `components/studio/src/domain/workspace.rs` |
| Bounded current setup context for AI | `components/intelligence/src/service/agent_runs.rs` |
| Layout, goals and personal identity | Existing personal workspace owner; setup saves preserve these fields |
| Company, products, design, orders and publication | Existing native owners reached from the guide |

Tests cover saving, reopening, pausing and completing the guide, a stale second tab, foreign
shops and invalid input. They do not establish a public deployment, a real AI provider or a
completed purchase.
