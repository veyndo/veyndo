# Atelier · Compare three businesses on one catalogue

[Open the illustrated experiment](venture-demo.html) by downloading the HTML and opening it locally. It works offline. Compare two rounds, switch the cost and purchasing power assumptions, inspect 500 SKUs and try the three workflows. The browser only replays recorded results and allowed local state transitions. It cannot reach a shop. An edited offer exports a new input for a new trial. It does not change the recorded evidence.

## What changes in Veyndo

One venture holds a goal, stable SKU identities, content, explicit terms per business and reviewed workflow definitions. The same chair can be a new item, a 30 day rental or a consignment listing. The commercial rights, service costs and cash flows differ. A single price multiplier cannot describe those differences.

| Step | Authority and evidence |
| --- | --- |
| Define the capability | Three [saved model drafts and prompts](../evaluations/venture/drafts/) from local Qwen 3.6 35B, then an explicitly edited [fixture](../evaluations/venture/studio.json) |
| Expand the catalogue | Rust CLI emits ordinary format 3 sources and a digest graph linking the shared input, business definitions, process definitions and batches |
| Install privately | Existing merchant permission checks, package validation and staging transactions. Each continuation requires the identical active app under a database lock |
| Test | The original Rust cart verifies every unit at every proposed tier. The connected fixture also checks the actual private Store API totals and native app record transitions |
| Compare | The World research client runs the same visitors through separate ownership and settlement assumptions |
| Remember | The graph keeps hypotheses, model code identity, manifests, experiments and prior evidence. An approved summary goes into private shop knowledge |
| Iterate | The next experiment reads the recorded report and selected prices, checks their source and uses fresh seeds. Publication still requires separate pilot reviews |

The three model families were specified in advance. The model generated private processes. It recorded assumptions about prices, manual operations and permissions as gaps. These were reviewed against the synthetic brief. The edited fixture uses only the item reference, removes personal fields, adds explicit return and renewal paths and separates handover from settlement. This is a documented edit for this fixture. New model gaps must be reviewed. There is no generic gap removal.

The application handles records, transitions, guides and native offer pricing. It does not transfer money, guarantee inventory reservations over time, collect subscriptions, settle with third parties or provide a full vendor portal. These actions need independently authorized capabilities. The research client models their economics only.

## Reproduce from a checkout

Run from the repository root with the workspace toolchain, Python 3 and the frontend dependencies installed for the last check. No remote model calls are required.

```sh
cargo build --locked --workspace --bins
cargo build --locked --manifest-path sdks/cli/Cargo.toml
cli=sdks/cli/target/debug/veyndo
python3 scripts/testing/venture_catalogue.py > catalogue.json
"$cli" --json commerce venture catalogue.json drafts
python3 scripts/venture.py first --source catalogue.json
python3 scripts/venture.py second --prior first
python3 scripts/testing/venture_demo.py first second --check
node scripts/testing/venture_ui.cjs first second
```

Every output directory must be new. For a different input use `--source` with the exported JSON. The illustrated renderer intentionally checks the reference catalogue. Other inputs get the JSON reports and native packages. The experiment requires EUR, en-GB, a unit minimum and one of three implemented settlement models. The CLI expander can also work with other reviewed native workflows, provided the target accepts their language, terms and currency.

Use the same [design command as Studio](commerce-ir.md#from-a-brief-to-a-private-business) for fresh drafts. Select a configured provider. Review the structured output and replace the corresponding model source in a copy of the input. The first and only prototype offer supplies the guide, minimum and steps. Each catalogue entry supplies its own identity, stock, price, tax, lead time and content. The CLI refuses unresolved gaps and duplicate identities. Compilation and native product admission remain with the server.

### Private shop and release

With a selected, authenticated disposable parent and a fresh fork per model, set `scope` to the returned sandbox. Inspect the entire proposal before each approval.

```sh
"$cli" --json commerce bootstrap Atelier
"$cli" --json commerce stage-model "$scope" first/selected.json store journal.jsonl
"$cli" --json commerce stage-model "$scope" first/selected.json store journal.jsonl --approve "$review"
"$cli" --json commerce remember first/memory.json
"$cli" --json commerce remember first/memory.json --approve "$noteReview"
```

The other model IDs are `lease` and `resale`. The stage command binds the ordered server previews to the source, shop and environment. It reserves no publication rights. Each group of at most 20 products and guides commits atomically. Earlier committed groups survive a failure. The journal records pending and confirmed groups. Reconcile any pending group in the shop before a new review using `--start N` and a new journal. A lost acknowledgement must never trigger automatic replay.

To publish reviewed changes use [the existing pilot](commerce-pilot.md) on the first source, then on each continuation, in order. Expand the exact selected input with `commerce venture` first. Every release needs a fresh trial and approval. A continuation requires the identical active app in both the current shop and its fork. The first release creates the app. Later releases select only new products and guides. The parent starts with zero stock. There is no automatic production rollout.

The private evidence note is an operator supplied document. Its digest is a reference, not a publisher signature. The full graph, report and exact inputs stay in the local experiment folder. The next round runs on that report, not on arbitrary text retrieved from the shop.

### Connected acceptance

On a disposable loopback test server with personal signup, test products and encrypted checkpoints enabled, the following harness creates a new synthetic owner. Use a disposable database. Without `--all` it tests 21 SKUs per model to cross the batch boundary.

```sh
TEST_PERSONAL=1 python3 scripts/testing/venture_shop.py http://127.0.0.1:8080 --all --note first/memory.json
python3 scripts/verify_integration.py --only app_generation tenant_isolation --keep-going
```

The [local record](../evaluations/venture/shop-checks.json) contains 75 successful 20 item Store API baskets, with every line identity and total checked against the initial catalogue, and one saved native workflow journey per app. These 1,500 offers were installed through individually reviewed batches. The combined CLI and journal were subsequently tested on another 21 items per model. The isolated integration suite releases an initial app and one continuation, rejects changed apps and duplicate products, and checks restart, repricing and inventory. No live tenant was modified.

## How to read the economics

A market draws 110 visitors per day for 90 days. Each visitor considers the same SKU in every arm. Taste, willingness to pay, seller supply, defaults, retention, damage and returns use synthetic rules in [the client](../scripts/testing/venture_world.py). The starting price assumptions are list price for retail, 9% per rental period and 60% for used goods. Commission is 18% of the net used sale. Acquisition cost is 50% of net list in the baseline. Inventory is a supply ceiling. Unused capacity carries no holding cost. Service costs, capital during use or delivery, damage and wear are charged to the appropriate model. The last rental period runs to completion. The curve assigns later costs and renewals back to the original cohort. It is not a cash balance.

Each round trains on four markets at 95%, 100% and 105% of the current prices. Eight separate markets compare the winner with that round's starting prices. A nonpositive lower bound of the paired resampling interval retains starting prices. Two rounds produced 9,000 checked unit quotes across 450 batch trials. The 75 connected baskets above are a separate measurement.

| Mean contribution per simulated market | Direct | Rental | Resale |
| --- | ---: | ---: | ---: |
| [First round](../evaluations/venture/round1.json) | €344,751 | €17,707 | €54,561 |
| [Second round](../evaluations/venture/round2.json) | €349,396 | €20,446 | €54,986 |
| Second round, procurement at 85% | €53,929 | €10,961 | €54,986 |

The second round uses different visitors. The difference between rows is not a treatment effect. Under high procurement cost, resale leads in five of eight second round markets. The paired 95% resampling range for its advantage is about −€379 to +€2,607. The ranking is inconclusive there. These are exploratory intervals with small samples and multiple comparisons. No empirical demand estimates, fixed overhead, live payments or causal business results are present.
