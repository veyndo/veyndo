# VEYNDO Studio interface

Studio is the place where a merchant's team works. This page explains how the interface is
built up and who owns which part. What each area does is listed in the
[feature overview](features.md#your-business-in-studio).

## The sidebar

The sidebar shows only what your role may open. From top to bottom it contains:

| Part | Entries |
| --- | --- |
| **Your business** | The areas of the business models your shop works with, for example **Lent & reserved**, **Usage & bills** or **Partners & payouts**, together with the products, orders, customers and channels such a business needs. Without an active model this group does not exist. |
| **My views** | Your own [saved views](saved-views.md). They follow the first group your role sees. |
| **Intelligence** | My workspace, Set up your business, Assistant, Shop today, Shop intelligence and Agent commerce. |
| **Commerce** | Products, Import centre, Orders, Agent payments, Business Models, Customers, Personal agents, Point of sale and Payments. |
| **Experiences** | Shop design, Storyfronts, Sales channels, Rules & flows and Apps. |
| **Workspace** | Developers, Staging & releases, Shop health, Team & access, Mandates & budgets and Settings. |
| B2B, Marketplaces and apps | Appear once B2B, the marketplace app or an app with its own Studio page is active. |
| Conversations | Your latest conversations with the assistant. |

![Studio of a hire business: what is lent and reserved, usage and bills, partners and payouts, and staff tasks in the sidebar, rentals with their due date, what to watch and next step in the list](assets/screens/rental-returns.jpg)

*The sidebar of a hire business starts with **Products**, **Lent & reserved**, **Usage & bills**, **Partners & payouts** and **Staff tasks**. **My views** and **Intelligence** follow.*

An area that a business model puts under **Your business** is not listed a second time in its
usual group. Studio opens with the first entry of that group. Which models are active is chosen
under **Business Models → Active business models** ([business models](modular-business-models.md)).

The header keeps the shop, the live shop or [sandbox](workbench.md#what-a-sandbox-contains), the
interface language and **Ask Veyndo**, which opens the assistant beside the current screen
([shop by intent](ui-experience.md)).

## How an area joins Studio

Each area declares its page, icon, rights, sidebar group and place among the daily work in its own
`studio-extension.ts`. The [registry](../frontend/src/admin/shell/registry/README.md) derives the
sidebar from these declarations, checks them once and answers whether an address may open. Installed
apps join at the same named places: pages of their own and the details of products, orders,
customers and companies. The server checks shop, identity and rights again for every request.

## Ownership

| Part | Owner |
| --- | --- |
| Sidebar and header | `frontend/src/admin/shell/StudioSidebar.tsx`, `StudioHeader.tsx` |
| Areas | `components/<name>/ui/admin/<area>/`, listed in the [frontend guide](../frontend/README.md) |
| Spacing, typography, theme tokens and breakpoints of the shell | `frontend/src/admin/styles/workspace-polish.css`; `forms.css` owns form grids |
| Settings navigation, search and the question before unsaved changes are dropped | `components/shop/ui/admin/settings/SettingsWorkspace.tsx` |
| Load, save, conflicts and unsaved state of a settings form | `useSettingsDraft.ts` and `SettingsSaveBar.tsx` in the same folder |
| Navigation and settings vocabulary | `frontend/src/shared/i18n/studio-ui-i18n.ts`, in English, German, French and Spanish |
| Buttons, dialogs, tables and other building blocks | [Design system](design-system.md) |

Settings are described in [find the right setting](admin-workflows.md#find-the-right-setting), checkout
settings per channel in [settings and media](settings-media.md), countries and taxes in
[international commerce](international-commerce.md) and the app library in the
[app library guide](app-library.md).

## Boundaries

Switching the interface language keeps an unsaved settings draft. The question before unsaved changes
are dropped covers moving between settings areas and closing the browser tab; it does not
intercept every possible move inside Studio. Interface tests cover drafts, conflicts, read-only
access and translated views; they do not cover every screen.
