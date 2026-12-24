# Share a checked capability with other shops

A shop can offer what it built to the other shops of the same installation: a version of an app, a
flow or a business model. Another shop finds it when it describes a need, takes over a private copy
and releases it after its own tests and reviews. No model writes code on that way. Nothing leaves the
installation, and there is no public catalogue.

## Offer a version

Open **Developers → Shared → Offer a version**. You need the rights `apps.manage` and `customers.read`, because the check
names customers it finds in a text, and the right to change what you offer. Only a signed-in person can offer.

1. **Choose a version.** The list holds the latest versions of apps in App Studio, each flow and each
   published model of this shop. What came from another shop is not in it.
2. **Write the card.** Title and description in the words of another shop, the name others see and the
   licence as an SPDX expression. If the definition states a licence, the offer uses the same one.
3. **Look at every field.** The page lists each field that leaves, with its value, and each place that waits
   for you.
4. **Decide each place.** Either the value may leave, or it becomes a named input that the other shop fills
   with a value of its own. A place without a decision stops the offer.
5. **Run the five reviews.** An app uses the [reviews of its build](app-studio.md). A flow and a model
   have the same five areas, decided by fixed rules over exactly this version. Nothing records who wrote a flow or a
   model, so every one needs them.
6. **Approve.** The offer is bound to a digest over the document, the card and all decisions. If anything
   changed since you looked, the offer answers `409`.

![The check before a flow is offered: held places with a decision each and the fields that leave the shop](assets/screens/shared-capability-offer.jpg)

*Three places of this flow are held. The name of the shop may leave; the customer group and the sentence still wait for a decision, so nothing can be offered yet.*

A version has one running offer. The same offer again answers with it. Another card or other decisions about a version that
is on offer answer `409`: withdraw the running offer first, then offer the version again.

### What may leave

Only fields on the written list of the kind leave
([`components/core/src/document_release/`](../components/core/src/document_release/)). A field that
is not on it stops the offer and is named, also when somebody adds it to a contract later. The values of
listed fields and the names a document gives its own fields are checked too:

| Held because it is | Release possible | Named input possible |
| --- | --- | --- |
| a field nobody listed | no | no |
| a credential | no, and it is never shown | no |
| a record that belongs to this shop, such as a product or customer group a step names | no | flow and model |
| a mail or web address, phone, account or long random number | yes | where the field names such a value |
| the name of a customer, company or colleague, of somebody who ordered as a guest, or the number of a record | yes | no |
| the name or address of the shop | yes | no |
| a sentence, a price or another term | yes | no |
| a compiled program without its text | yes | no |

Each reason at a place needs its own decision. Whoever lets a web address go has not let the credential or the name in it
go. A credential is left out of every value the preview shows.

A saved flow already has [named inputs](automation.md#values-of-one-shop-named-inputs) for such values, and they leave as
they are. The name of an input leaves as well. A name that repeats an id, a customer or the name of the shop is held until you
give another one.

An app leaves unchanged or not at all, because its reviews hold for its exact digest. What belongs to a shop
stands in its [settings and secrets](app-settings-service.md), which are declared without values. A flow
leaves without its author and switched off.

If the shop published the version with a [contract](app-platform.md#signed-packages-versions-and-rollback), the
contract is part of the offer: its fields are in the same list, and the digest of the offer covers both. A version
has one running offer. If it got its contract after that, withdraw the offer first; until then another one with the
contract is answered with `409`, and the running offer stays as it was approved.

The languages of an offer are those in which every text of the version exists. Only shops with one of these as
main language are offered it.

## Find and take over

The [system index](business-capabilities.md#capability-contracts-and-the-system-index) answers a need in one
order: native, installed, installable, shared. A shared entry is compared by the words of its released texts and by
meaning, so the question may be in another language than the offer. The planner answers such a need with
the verdict `reuse` ([one entrance for every need](durable-agent-runs.md#one-entrance-for-every-need)), and
App Studio names the offer instead of building it again.

![The system index answers a need with an app that can be installed and a flow another shop offers](assets/screens/system-index-need.jpg)

*Under **Developers → System**, the offer of another shop stands below what this shop has or can install. **Look at it** opens it.*

Open the offer, read its complete definition, choose a sandbox, fill the named inputs and select
**Take over** (right `developer.manage`; a model also needs `settings.write`).

![The flow of another shop with version, licence and fingerprint before it is taken over](assets/screens/shared-capability-take-over.jpg)

*An offered flow with its version, licence, languages and fingerprint. The copy goes into the sandbox App workshop.*

What arrives:

| Kind | In your sandbox | Then |
| --- | --- | --- |
| App | the same definition with the same digest as a new version in App Studio, with the contract of the offer and without any review; a program is built again from its text for your shop | your five reviews, sandbox, release |
| Flow | a flow that is switched off, with your values as named inputs of the environment | your test, then release the flow and its inputs |
| Model | the model with your products, resources and partners, published there under its name | your test, then [release it with its offer](modular-business-models.md#release-a-model-from-a-sandbox) |

A record keeps the chosen name of the publisher, version, digest and licence. A value of a known kind, such as a
product or a customer group, has to exist in the environment. Other values are listed for you to check.

Who a model pays is never part of an offer. The offer shows the role and the size of each share, and you name a partner of
your own for it. A mail address and the shop itself are refused.

The contract of an app says which tools an agent runs without asking and which apps call each other. Studio shows it with
the version, and **Approve & install in sandbox** repeats its digest as `contractDigest`; without it the answer is `409`. It is
checked like the contract of any other installation, and the release brings it to your shop with the app.

Taken over again, a version you already have is not copied a second time and keeps its values; the answer says `replayed`.
That also holds for several requests at once and after an attempt that ended early. An app or a model is refused with
`409` if your shop uses its id for work of its own or took that id over from another shop, because the next version of
an id replaces the one before. The same `409` answers an offer that has another contract for a version you have: your
version keeps its own, and the publisher needs a higher number.

What came from another shop stays its work. This shop cannot offer it, nor a part that came with a model.

## Withdraw

**Withdraw** ends an offer. No other shop finds or takes it any more. Shops that use it keep their copy and see a
notice in **Shared** and on the installed app. An offer also ends for others while the shop is not active.

## What other shops learn

- Only released fields: the card, the inputs and the released document. The offering shop appears under the
  chosen name and nothing else.
- An offer that does not exist, was withdrawn or is the shop's own gets the same `404`. No answer states how many
  offers there are, how near a need came or how many shops use one. The owner does not see who took a version.
- The vector index holds the offer id, the model and the digest next to a vector of the released texts.
- Rows have forced row security. The catalogue is read in one place,
  [`service/shared_capabilities.rs`](../components/apps/src/service/shared_capabilities.rs), under system scope.

## API

| Route | Right |
| --- | --- |
| `GET /api/shared-capabilities` | `apps.read` |
| `GET /api/shared-capabilities/sources` | `apps.manage` |
| `POST /api/shared-capabilities/preview`, `/reviews` | `apps.manage`, `customers.read` |
| `POST /api/shared-capabilities` with `approve: true` | `apps.manage`, `customers.read`, signed-in person |
| `POST /api/shared-capabilities/{id}/withdraw` with `approve: true` | `apps.manage`, signed-in person |
| `GET /api/shared-capabilities/{id}` | `apps.read` |
| `POST /api/shared-capabilities/{id}/take` | `developer.manage` |

There is no MCP tool for these steps: sharing and taking over are decisions of a person. Fields and answers are in
the [API reference](reference/apps.md).

## Two older formats for moving a business

They are signed or digest-checked files for another installation or another team. They have no catalogue, no card and
no decision per field, and they get no new features.

| Format | Carries | Checks | Use |
| --- | --- | --- | --- |
| Model handover, `POST /api/merchant/commerce/handover/export` and `/import` | published business models with their definitions and tariffs | the import computes every digest again and resolves the model against the target shop | move a model with its real terms ([details](modular-business-models.md#handing-a-model-over-handoverexport--handoverimport)) |
| Glass handover `veyndo-handover/v1`, `POST /api/merchant/commerce/glass/handover/export` and `/import` | model locks, offers, evaluators, resource pools, generated pages and which of them were live | signature with the key of the installation; fields with names such as `email` or `token` are removed; the target rebuilds and audits every page | move generated pages ([details](glass-experiences.md#versions-from-earlier-releases)) |

Neither looks at the values it carries. The Glass handover leaves out fields by their name and nothing else. The model handover has
no field for customers, orders or credentials; it leaves out only definitions that no other shop can import and names them in
`omittedDefinitions`. A name, an address or a key that somebody wrote into a text or a parameter travels along in both, whatever
`containsSecrets`, `secretsStripped` or `piiStripped` say. Read an exported file before you hand it to anybody else.

## Limits

- The list of an app covers its definition. Whether a program does what its card says is the subject of the reviews,
  and the shop that takes it over has to run its own.
- A name inside a text is found when the shop knows it as a customer, company, colleague or from an order, with the last
  word at its end or at its start. A single surname, a name written as one word and other names are not recognised, nor
  is a record number in another spelling. That is why every sentence waits for a decision; a short label does not, so read
  the labels in the list of fields.
- Whoever may read an offer can copy its definition by hand and import it. Such a copy counts as work of the shop that
  imports it; the licence of the offer says what it may do with it.
- Search by meaning needs the embedding model and Qdrant. Without them only words are compared, and an offer in
  another language may be missed.
- A page made with [Glass](glass-experiences.md) is no capability of its own. It goes to another installation inside
  [a business package](business-package.md#pages-made-with-glass), by the same list of fields.
- There are no updates: a new version is a new offer. A shop that has the app installed is not shown another version of
  it and is told only of a withdrawal.
- A search looks at the newest 1000 offers of the installation. An older one stays open under its address.

The suite `capability_reuse` runs two shops over HTTP, PostgreSQL and Qdrant. `testing/app_hook_programs` takes a
program over, and the journey `shared-capability` walks through both Studios in Chromium.
[Real runs with a local model](testing.md#shared-capabilities) are reported separately.
