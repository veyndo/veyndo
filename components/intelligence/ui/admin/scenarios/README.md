# Customer scenario workspace

`business/` is the second tab: a whole business with several roles
([its contract](business/README.md)). `year/` is the third: an offer of the
sandbox through a year of its own time ([its contract](year/README.md)). The rest
of this folder is about customers.

Owns the private customer cohort editor, native run progress and saved comparisons.
Consumes Studio scope and the registered scenario/task API; it owns no commerce,
identity, inference or publication logic. Reports contain fictional profiles and
native observations, never provider credentials or cart capabilities.

`ScenarioStudio` holds the tabs and coordinates scoped requests. `ScenarioProfiles`
edits the fictional customers; `ScenarioSuggestions` previews profiles derived from
the catalogue before explicit adoption, without customer records or inference.
`ScenarioReport` renders a run, `ScenarioHistory` selects saved runs,
`ScenarioComparison` compares two and `ScenarioEvidence` says whether the shop changed
since. `ScenarioSource` names the proposal a test belongs to, and `ScenarioLaunch` is
the entry other areas use to start a test. `scenario-access` keeps the required rights
in one place, `scenario-history` the labels and links of saved tests.
`scenario-types` defines safe projections; `scenario-i18n` supplies EN/DE/FR/ES;
`scenarios.css` and `scenario-labs.css` own responsive presentation. Browser coverage and
conversion predictions must not be inferred from these API journeys.

`ScenarioAttacks` runs the scripted attack test (`POST /api/agent/scenario-probes`)
for the selected sandbox and lists native refusals; `scenario-attack-i18n` holds
its closed probe and finding vocabulary. The last saved result of the sandbox is shown
again. A result is not a security certification of the shop.

`ScenarioTwin` reads `GET /api/agent/scenario-readiness` for the selected
sandbox and lists catalog, test stock, simulated checkout and saved tests with a
link to the owning workspace for each open step; `scenario-twin-i18n` holds its
vocabulary. Its only write is the test stock a person asks for
(`POST /api/agent/scenario-stock`). See [the shop twin](../../../../../docs/shop-twin.md)
and [customer scenarios](../../../../../docs/customer-scenarios.md).
