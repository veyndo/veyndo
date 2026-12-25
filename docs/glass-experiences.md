# Glass experiences: build, measure, release

A Glass experience is a complete page that Veyndo builds from a business model for one shop and one surface: `storefront`, `embed` or `admin`. This guide explains how a version goes live, what stops it and how to run the quality runner.

## From sources to a live version

1. **Build request.** `POST /api/merchant/commerce/glass/runs` writes the sources and the served page and puts the run in the queue. The answer has the state `queued` and the step `awaiting_build`. Nothing is marked as passed at this point.
2. **Measured build.** The quality runner fetches the work and compiles the TypeScript sources in a local container without network. The exit code of the type check, its log, the image, the duration and the result of the network probe are stored with the run. For a custom frontend the runner also bundles the page that is served later.
3. **Browser check.** The runner opens the page with exactly the digest of this version in Chromium at 1280, 768 and 375 pixels. It checks the layout, runs axe and completes every mandatory action with the keyboard alone. The signed result and three screenshots are stored under this digest.
4. **Release.** `POST /api/merchant/commerce/glass/promote` accepts a version only with a passed browser audit for its digest, and only if it keeps what is [locked](#regions-that-survive-a-new-build) on the live version. Rollback follows the same rules. Everything else is answered with `409`.

A merchant can read a result with `GET /api/merchant/commerce/glass/artifacts/{digest}/audit` and queue a new check with an empty `POST` to the same address. A result in the request body is refused with `403`, because only the runner may submit measurements.

Pages are built and measured in the live shop. The runner has no login and cannot reach a private sandbox, so every request there that would queue a build or a check is refused with `409`. Release the sandbox first, then build the page.

## The page verifier of a complete installation

`scripts/try.sh` and `deploy/compose.yaml` start the quality runner as two containers of one image, `deploy/Dockerfile.verifier`:

- The **page builder** compiles the sources of a page and the [checkout rules of App Studio](app-studio.md#the-language-and-the-locked-build). It has no network, no key and no writable disk. It checks and bundles the sources one build at a time and never executes them.
- The **page verifier** opens the built page in Chromium, and app views for the [review of the interface](app-studio.md#five-reviews-before-a-release). It holds `GLASS_QA_SIGNING_KEY` and reaches the shop server and nothing else.

Neither container gets the Docker socket or a folder of the machine. Nothing is skipped when one of them is missing. Without the key a complete installation does not start; elsewhere the server answers `503` to the runner and to a request for a measurement, and the refused release names the setting. While the verifier or the builder is stopped, a new version waits and Studio says so; after two minutes the refused release names the verifier as the reason. The live version stays online.

### Both in one container

Some hosts run one container per service and share no volume between two services. There the same image starts both programs with another command:

```sh
node /app/scripts/glass/verifier.mjs --both
```

| | Two containers | One container |
| --- | --- | --- |
| Network of the builder | none | none: the kernel gives it an empty network of its own, and every build proves it as before |
| Signing key | only in the verifier | not handed to the builder, but both programs run as the same user |
| Files and memory | separate, the disk is read-only | shared; the disk is read-only only if the host makes it so |
| Rights of the container | none (`cap_drop: ALL`) | what the host grants |

The kernel must allow `unshare --user --net` to a program without rights. The default seccomp profile of Docker refuses it, many Kubernetes hosts allow it. When it is refused, or when the builder ends, the container ends too and names the reason. Nothing is built with a network. Prefer two containers wherever a host can run them.

## Run the quality runner from source

The same runner works outside the containers for development. It needs Docker, the installed packages in `frontend/` and the browser driver of the test environment.

```sh
export GLASS_QA_SIGNING_KEY="<the same random value as on the server>"
python3 scripts/glass_qa_runner.py --base http://127.0.0.1:8080 --watch 10
```

| Variable | Where | Meaning |
| --- | --- | --- |
| `GLASS_QA_SIGNING_KEY` | server and runner | Shared key that signs claims and results. Without it the server answers `503`, no new Glass version can go live, and App Studio can neither build a checkout rule nor finish the review of an app with views. |
| `GLASS_BUILD_IMAGE` | runner | Build image, `node:24-bookworm-slim` by default. It must be present locally because the runner never downloads it. |
| `GLASS_QA_RUNNER_ID` | runner | Name of the runner in stored results. |

`--tenant` limits the work to one shop. Without `--watch` the runner stops when the queue is empty.

## Regions that survive a new build

Two marker lines enclose a protected part of a source file: `@veyndo:<kind>:start:<id>` and `@veyndo:<kind>:end:<id>`.

- **`locked`** parts are carried over byte for byte. A request with other content is refused with `409` until it sets `allowLockedOverride`. That requires the right `settings.write`, and the run records who changed which region under `regionOverride`.
- **`manual`** parts hold edits by the merchant and are carried over as well. A newer edit replaces them.
- **`releaseRegions`** names the regions that a new build may write again.

New builds, SDK upgrades, Studio edits and custom frontends take over the protected regions of the live version. The checksum covers the served page as well as the sources.

A version can be older than a lock. Release and rollback therefore compare the live version with the one that shall replace it, while the live version cannot change:

- If a locked region is missing, differs or is no longer locked, the answer is `409`. It names the regions, and the live version stays.
- `"allowLockedOverride": true` lets them give way. It needs `settings.write`; without that right the answer is `403` and names the regions, too. The answer and the run of the new live version record who decided it, the run under `onlineOverride`.
- This also holds in an emergency. Going back to a version that keeps the locked regions needs nothing more. Going back further needs this one confirmation.

Studio shows the regions and then offers **Replace what is locked on the page that is online**.

## Mandatory actions

The server derives the mandatory actions from the business model and the surface. A request cannot remove one. A custom frontend lists its actions in `src/operations.json` and marks the control of each action with `data-operation`:

```json
[{ "operation": "request_quote" }, { "operation": "commit_agreement" }]
```

```html
<button data-operation="commit_agreement">Buy now</button>
```

Sources without a mandatory action are refused with `400`. The keyboard check then looks for the marked controls. A hidden or unreachable control fails the audit.

## Preview and Studio dock

The dock for design wishes appears only in the merchant preview in Studio. It sends the region that the person selected, for example `brandHero`, together with the instruction. Buyers get neither the dock nor the admin surface. The preview address carries a pass that expires after 15 minutes.

**Send** opens the shop designer at the section the region stands for; from the live shop it first offers a private draft and takes the request along. The proposal is merged with everything you change on the page in the meantime ([when you change the page while a proposal waits](personal-workspace-and-shop-design.md#when-you-change-the-page-while-a-proposal-waits)).

## A page at another installation

A live page can go to another installation inside [a business as files](business-package.md#pages-made-with-glass): as the sources and protected regions a person wrote, with the model, direction, name and language it is built from. The document, its signature and its measurement stay. The shop that takes the business over [builds the page itself](business-package.md#build-a-page-that-arrived) and follows the four steps above.

## Versions from earlier releases

Live versions stay live after the upgrade. A stored version without a browser audit cannot be released or restored. Build it again or queue a check, then release it. An imported handover follows the same rule: the target shop rebuilds every experience, lists it under `pendingDeployments` and releases nothing by itself. In a private sandbox nothing is rebuilt, and `refusedExperiences` names every page with the reason. The handover file `veyndo-handover/v1` is one of [two older transfer formats](shared-capabilities.md#two-older-formats-for-moving-a-business) and gets no new features.

## Proof

- `scripts/testing/glass_browser_suite.py` runs the complete path in Chromium against PostgreSQL. It includes frontends with a type error, a page that is too wide, a hidden action, an invisible focus, a locked region that an earlier and a later version lack, and a private sandbox in which nothing is queued.
- `scripts/testing/vendor_free_install.py` stops the runner of a running installation, checks the refusal and its reason, and publishes the page after the restart. `scripts/testing/packaged_install.py` repeats this with the finished images and also stops the page builder.
- `scripts/testing/glass_proposal_suite.py` goes from the dock to the published page in Chromium, with a heading a person changes while the proposal waits and one real conflict.
- `scripts/testing/recovery_and_release.py` covers crash recovery, SDK upgrades, competing releases, rollback and the handover to a second instance.
- After a change in `crates/host/assets/glass` or `sdks/headless`, run `node scripts/glass/runtime.mjs --write`. The browser suite and the host tests reject a stale runtime.
