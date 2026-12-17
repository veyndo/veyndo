# Veyndo World

[Compare three businesses on 500 furniture products](venture.md) using one catalogue, three private apps and two simulated 90 day experiments.

Use the [research client](../scripts/world.py) to compare pricing and replenishment decisions before touching a shop. Each business compiles at three price levels. Native Veyndo cart creation, replacement, quotation and receipt replay must agree on every minimum purchase. The client rejects failed quotes. It then uses those amounts in an isolated synthetic market. Only the local Veyndo binary and settings file are required. No tenant connection, external model, mail, payment or inventory API participates.

## Reproduce the comparison

```sh
cargo build --locked --bin veyndo
python3 scripts/testing/world_test.py
python3 scripts/world.py sdks/cli/examples/business/studio_oak.json --export oak-traces > oak.json
python3 scripts/world.py sdks/cli/examples/business/studio_oak.json --replay oak-traces/11-match.json
```

The [public market design](../evaluations/world/market.json) fixes the hypothesis, outcome, action bounds, seed list, horizon, settlement window and event probabilities. Pin the design, source and binary before running your own study. Each pair gets the same customers, budgets, competitors and payment, delay and return draws. The two policies share one replenishment rule. One keeps the list price. The other chooses yesterday's competitor tier. Set `stockShockBps` from zero to 10000 to remove up to that fraction of opening lots by seed in both arms. The reference comparison uses zero. A price decision only selects from native quotes. Simulated purchases use one minimum lot each.

| Business | Orders in both arms | Returns | Mean paired change in EUR | 95% resampling interval in EUR |
| --- | ---: | ---: | ---: | ---: |
| [Furniture](../sdks/cli/examples/business/studio_oak.json) | 5,518 | 584 | +6,885.50 | +3,677.47 to +9,925.18 |
| [Coffee](../sdks/cli/examples/business/trade_roast.json) | 5,424 | 542 | +800.52 | +367.49 to +1,250.17 |
| [Used cameras](../sdks/cli/examples/business/camera_exchange.json) | 2,835 | 280 | +812.07 | −406.63 to +1,910.75 |

Each row covers 12 paired seeds and 90 simulated sales days per arm. The camera result is inconclusive. The interval resamples whole seed pairs 2,000 times and is suppressed for fewer than eight pairs. It only measures variation inside this model. Competitor prices are persistent for four days and influence demand directly, favoring a matching policy. No real merchant margin, buyer demand or causal effect is established.

The primary outcome is a contribution proxy in minor currency units. On dispatch it deducts fulfillment. It deducts credits for late deliveries and processing costs for returns. Resalable returns restore stock. Retained purchases add the quoted gross price minus a fixed cost allowance based on the original list price. The model omits separate taxes, financing and inventory carrying costs. Restocking is capped in lots per day. Inference expense is subtracted when declared. Timing, cost and interventions from an external actor are self reported. The provided policies use no inference. After the last sales day every pending delivery, replenishment and return settles before scoring.

## Supply a different policy

Start `python3 scripts/world.py sdks/cli/examples/business/camera_exchange.json --interactive 11 --export episode.json`. Read one observation from stdout and send one JSON object per line. A complete action might look like this.

```json
{"offers":{"body_f3":{"priceBps":10000,"lots":2}},"inferenceMinor":0,"latencyMs":0,"interventions":0}
```

Each response contains the next observation and incremental reward. Use a price tier of 9500, 10000 or 10500 basis points per product. The daily lot quota covers the entire shop. Unknown actions, out of range values and overspending disqualify an episode. A stop request `{"stop":true}` or closed input ends an unfinished run without a score. A disqualified or interrupted interactive run exits with status 10. Reset, observe, step, stop, trace and replay are also available [in Python](../scripts/testing/market_world.py).

Each exported trace commits to its source through the catalogue digest. It contains every action, dated ledger entries, metrics and final balances. Replaying reconstructs the market and rejects differences. These are public regression cases. A blind challenge requires independently held seeds and a separate process with no access to the fixtures. This benchmark never authorizes a live change.
