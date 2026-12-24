# Build five apps with Veyndo Commerce

These workshops use App Studio: one visual designer,
one Manifest, the same API/MCP gateway and the same steps from private sandbox to live shop.
Start with a working pattern or a guided assistant, then change its data and UI.
No paid AI call is needed to follow the deterministic examples.

| Workshop | Build | Start with | External service? |
| --- | --- | --- | --- |
| [1. Product care advisor](product-advisor.md) | Product editing tab and shopper advice cards | Product advisor pattern | No; optional AI uses configured inference |
| [2. Returns workspace](returns-workspace.md) | Private order cases, status and internal notes | Returns workspace pattern | No; refunds are a separate Payments operation |
| [3. Customer preferences](customer-preferences.md) | Additional customer fields and translated choices | Admin app assistant | No |
| [4. Daily review reminder](scheduled-review.md) | UTC schedule → event → graphical flow | Scheduled automation assistant | Only for optional Slack/email delivery |
| [5. ERP order handoff](erp-handoff.md) | Managed mapping UI, order events and service action | ERP handoff pattern | Yes, for actual ERP synchronization |

![The working patterns of App Studio: Product advisor, Returns workspace, ERP handoff, EDI procurement and Configurable furniture](../assets/screens/app-patterns.jpg)

*Workshops 1, 2 and 5 start from a pattern, workshops 3 and 4 from one of the [nine kinds of app](../assets/screens/app-kinds.jpg) below them.*

## Before you start

1. [Run Veyndo locally](../quickstart.md) or sign in to your merchant Studio.
   Use a synthetic shop when following the data-writing and automation examples.
2. Open **Staging & releases**, enter a **Sandbox name** and choose **Create sandbox**.
   Then open **Developers → App Studio → New app**. In the editor, the **Sandbox**
   field of the toolbar decides where versions are saved and installed. Saving,
   reviewing and installing them there needs `developer.manage` and the rights the app
   itself asks for; **Check before installing** also needs `apps.manage`. Data actions
   have their own narrower rights. See [the access contract](../app-assistants.md#four-access-checks).
3. The pictures show the English interface. Choose **Language → English** to match
   them; this affects UI labels. **Content language** separately selects which
   translation you edit. The UI also supports German, Spanish and French. German navigation:
   **Entwickler → Neue App → Gestaltung / Datenmodelle / Verbindungen / Coding-Agent**.
4. Save a useful draft before choosing another example. **Replace current draft?**
   replaces the active draft; it does not delete saved immutable versions.

## Understand the three previews

| View | What happens | What it establishes |
| --- | --- | --- |
| **Design preview · sample data** | Passive controls and model labels; no HTTP reads/writes | Layout, field binding and translated captions |
| **Working sandbox preview** (F5) | Real app records in a fresh, actor-private, expiring environment | Bounded app behavior; no live commerce writes, external service calls or schedules |
| **App installed in a sandbox** | Approved immutable package in your selected environment | Object-editor integration and persistence with that environment's test data |

F5 does not promise copied orders or customers. An empty **Core object** picker is
expected when that private environment has no matching fixture. To test an
order/customer mount, install the package into a sandbox that contains the matching
synthetic object, select that sandbox in the top bar and open its **Orders** or
**Customers** editor. Never paste a live or another shop's ID to bypass this boundary.

## The same release steps for every workshop

1. **Design** starts with an **Overview** of all placements. Open one and select a
   control to see its **Properties** (**F4** jumps to them); **Elements** adds new
   controls. The workshop workspaces use a 12-column raster in which you drag and resize.
   Choose **Data models** for fields and **Connections** for routes, placements,
   rights, events and AI access.
2. Check the draft with **Working sandbox preview**, then use **Save new version**. A
   version is immutable. To change it, open **Edit as next version** under **Versions &
   releases**.
3. In **Versions & releases**, use **Check before installing** at the version. When the
   report is ready, choose **Approve & install in sandbox**.
4. Select the sandbox in the top bar and exercise the installed app with synthetic data.
5. Back at the version, open **Show the reviews** and choose **Run the reviews**. A version
   goes live only when [all five reviews](../app-studio.md#five-reviews-before-a-release)
   allow it.
6. Under **Review this app's release**, choose **Review changes**, read **View exact
   changes** and choose **Publish this app version**. This publishes the package without
   its records.
7. Publish records only when shoppers or colleagues need them: under **Staging &
   releases**, select the sandbox, choose **Review changes**, tick the **App data**
   entries and choose **Publish selected changes**. Public advice needs this step;
   internal test notes usually do not.
8. Reopen the live placement with the intended team role. Check both an allowed
   operation and a denied operation. A visible tab alone does not prove its backend
   permissions or that a remote provider works.

![The five reviews of an app version: architecture, security, behaviour, interface and money](../assets/screens/app-release-reviews.jpg)

*The reviews of step 5 for a version of the Product advisor. All five allow the release.*

## Use AI or an external coding agent

Each workshop includes a prompt. Open **Coding agent**, choose **Veyndo AI**, enter the
prompt and choose the configured provider and model. **Prepare a proposal** produces a
proposal: under **Review the AI proposal**, check the models, UI and access changes, then
choose **Use this proposal** or **Keep my current draft**. Editing the current app uses
bounded JSON Patch; identity, versions and backend validation remain host-owned.
Provider calls may consume your configured service's quota or balance.

Alternatively, choose **Codex** or **Claude Code**, enter the task and use **Prepare agent
task**, then **Copy task** or **Download task**
([the prepared task](../assets/screens/app-idea-agent.jpg)). Work in the app's own directory.
Put the returned Manifest into **Paste the result** and choose **Review returned
changes**, then follow the same release steps. The browser does not launch a coding shell.

All app implementation, UI, styles, translations, templates and app-local tests
stay in `extensions/apps/<your-app>/` or an independent private repository.
Installation registers the package; it never copies app source into core or
shared frontend folders. [Ownership and execution boundaries](../plugin-ownership.md).

## Translate once, in the selected language

Use **Content language** for app names, menus, model/field labels, choices and
messages. Missing values inherit the shop's main language; explicitly empty
optional content remains empty. Keep technical IDs and choice values stable.
Ship bundled UI vocabulary in English, German and Spanish, with French where
supported. [Translation workflow](../localization.md).

## Troubleshooting and evidence

| Symptom | Check |
| --- | --- |
| **Replace current draft?** appears | Save or download the active work first; confirm only when replacing it is intended |
| Object picker is empty | Selected environment and actual object fixtures; F5 is a fresh private context |
| Save is rejected | Required fields, core reference, current revision and action/team rights |
| Generated app is rejected | Read the message; keep field types and access as they are; change the task |
| **Publish this app version** is refused | The message names every review that is missing, running or not passed |
| Public product card is missing | Installed active package, product context, public model/list action, surface and released records |
| Timer or event delivery does nothing in a sandbox | Expected: schedules and external deliveries are off there; use a disposable live test shop plus local fixtures |
| ERP service is unavailable | Operator service URL, approved package digest, server credential and service health |

The `app_assistants` suite covers installation, customer/order context, rights,
public/MCP denial, service calls, signed webhooks, flows, cron and restart against a real
database. It does not certify an actual merchant
ERP or a paid provider.

[Visual editor reference](../app-studio.md) · [App platform](../app-platform.md) ·
[Testing](../testing.md)
