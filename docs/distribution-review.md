# Distribution review and governance proposal

**Status on 23 December 2026.** This is a proposal for a separately reviewed distribution. The [current license](../LICENSE), [contribution process](../CONTRIBUTING.md) and [third party notices](../THIRD_PARTY.md) remain in place. The [October change](https://github.com/veyndo/veyndo/commit/bd740330a0fdecd398a9e4f7b8a9f33fb5857329) replaced the root MIT license with the sustainable use terms. A checkout of the current code does not establish which individual lines were available before that change.

## Reproduce the release inventory

Use Python 3.11 or later and Git at the candidate commit. The [inventory](../scripts/distribution_inventory.py) reads committed blobs from the tree at HEAD. Staged and untracked files never enter the evidence. Run in a checkout with all blobs available. Choose a new output file outside the source tree.

```sh
python3 scripts/distribution_inventory.py --output ../distribution.json
python3 scripts/distribution_inventory.py --cargo-cache --npm-cache --output ../distribution-with-archives.json
python3 scripts/testing/distribution_inventory_test.py
python3 scripts/component_sources.py
```

The first report is independent of package caches. The second looks up only locked archive identities in the local Cargo and npm caches. It checks Cargo SHA-256 or npm SHA-512 before reading package metadata. It executes no package scripts. Compare reports by Git tree, file path, file SHA-256, package identity and integrity digest. Run the existing component source check from a clean checkout for full path sets, ownership and cross-component copies.

### Recorded evidence

The measured tree is `b25f04adddb643778dec575157bfab516838ec65`. It includes 8,762 tracked files, 1,062 media and subtitle files, four project archives, 39 static container declarations and 13 lock or requirement files. Categories can overlap. A declaration can be a build stage or a variable. It does not identify a running container.

| Inputs | Observed | Remaining evidence |
| --- | ---: | --- |
| Imported trees | 49 marketplace files, 256 app storage files and 14 automation files | Review the separate repositories and contributors. All 319 files matched their committed checksums |
| Cargo | 502 external records, 496 archives verified | Six uncached archives. Review declared expressions, notices and selected build features |
| npm | 297 records, 246 archives verified | 51 uncached archives. Verified package license fields matched lock metadata. Both pinned versions of the Veyndo SDK point to a license file |
| Python | Four direct pins | Resolve transitive tools and archive identities separately from the Rust service images |
| Media and datasets | Per-file hashes, media tags and notice locations | Inspect compressed projects, original files, trademarks, datasets and third party credits |
| Private integrations | Separate Payments and Storyfront or Experience implementations remain outside this tree | Test the public checkout with simulated payment, without private services or model credentials |

The file list also records notice markers and imported origins. A marker is a lead for review. Absence of a marker proves nothing about ownership. Lock records include development tools, optional and platform specific dependencies. This part of the inventory covers the source tree. It does not prove compatibility or certify authority to relicense.

## What the images ship

The same script answers a second question: which packages of others are in the images, under which licence, and whether their notices are inside. It measures the build itself and not the lock files:

- **Rust crates** come from the dependency graph of each image's binary, for Linux on amd64 and arm64, with the features its Dockerfile builds. Crates used only for building, macros or tests are listed and not counted as shipped.
- **npm packages** come from the module graph of the built interface, the bundled page runtimes and the lock file of the page verifier.
- **Vendored files** are listed in the [licence policy](../deploy/licenses/policy.json) with their notice. A file with a copyright marker that an image copies and nobody listed stops the check.

| Image | Recorded in `deploy/notices` on 23 December 2026 |
| --- | --- |
| Commerce | 321 crates, 53 npm packages |
| Connector service | 277 crates |
| Migration service | 184 crates |
| Page verifier | 9 npm packages, Node.js and Chromium from its base image |
| All together | 380 different packages; 69 more crates of the workspace are not shipped |

Ten licences pass without a further reason: MIT, Apache-2.0 with and without the LLVM exception, two BSD licences, ISC, 0BSD, Zlib, Unicode-3.0 and BSL-1.0. Six packages pass through a named exception with its reason. `MIT OR GPL-3.0` passes through its allowed branch, `MIT AND GPL-3.0` does not. An unknown or missing licence stops the run with the package name.

```sh
python3 scripts/distribution_inventory.py --shipped          # measure, decide every licence, compare the notices
python3 scripts/distribution_inventory.py --write-notices    # after a changed dependency: write deploy/notices again
python3 scripts/distribution_inventory.py --check-record     # quick comparison with the locks, no build needed
python3 scripts/distribution_inventory.py --image veyndo:local commerce   # look into a finished image
python3 scripts/distribution_inventory.py --names            # one source for the image names
python3 scripts/distribution_inventory.py --addresses        # no unreviewed address of our services in a shipped source
python3 scripts/distribution_inventory.py --anonymous        # ask the registry without signing in
python3 scripts/testing/distribution_release_test.py         # the cases that must stop a run
```

The first two commands need the locked archives in the local Cargo and npm caches, the installed packages and a built frontend. A notice text is taken from an archive only after its checksum matched the lock file. `--image` reads the files of the finished image: it compares every notice byte for byte, looks for crate names in the binaries that the notices do not mention, for base packages without a copyright file, and in the page verifier for the notices of Node.js and Chromium. A crate folder inside the repository counts as Veyndo's own only when its manifest points to the root `LICENSE`; any other one needs an entry as a vendored component. The [image workflow](../.github/workflows/preview-image.yml) runs `--shipped` and `--image` on `main` before it publishes, and on a pull request that changes a lock, a manifest, a Dockerfile, the notices or the configuration of the interface bundle.

The tests stop a run with a GPL-3.0 package among the shipped ones, with a removed notice and with an image that loads only after signing in.

### Open

- **Public images.** Whether everyone can load the images is a setting of the registry that only the owner can change. The job `anonymous` runs after publishing on `main`, fails until all three images are public and names each one. No pull request depends on it. On 23 December 2026 the registry still asked for a sign-in for all three.
- **Base images.** Debian, Ubuntu, Node.js and Chromium keep their own notices in the image. The check requires a copyright file for every installed base package. It does not decide the licence of each base package.
- **Images an operator builds.** The Marketplaces, EDI and ERP hand-off services, the app storage services, the benchmark tools and Product Lab have Dockerfiles, but no workflow publishes them. They carry no notices of their dependencies.
- **Owner decisions.** The licence of Veyndo itself, the ownership review below and the use of names and logos.
- **Published images.** On 23 December 2026 the image workflow built, checked and started the amd64 images on the pull request of this branch. It publishes only from `main`, which does not hold this state.

## Proposed release decisions

1. **Establish ownership.** For each candidate path, match the exact bytes to the upstream commit, authorship history, original grant and applicable notices. Record the evidence reference, responsible maintainer and decision against the candidate digest. Keep contact details and signed agreements outside the public tree. A missing grant stays unresolved. Split or replace material whose use cannot be established.
2. **Choose the distribution.** The owner decides on the terms. The [plan](plans/agent-commerce/MASTERPLAN.md) lists the options and what each one rules out. Record retained third party terms separately. Obtain the applicable rights holders' decisions before changing notices or publishing a differently licensed build. Keep hosted operations, merchant data, proprietary connectors and commercial support independent of the public build.
3. **Review changes in public.** Propose maintainers per component through a repository discussion with a record of prior contributions. Have an unaffected maintainer review a proposed appointment or removal and document the outcome. For a public contract change publish the use case, affected clients, examples, compatibility impact, migration, rollback and dissent. Require signoff by the contract owner and a downstream maintainer before announcing compatibility.
4. **Preserve interoperability.** Test old SDK clients, canonical locks and signed packages from another publisher on every candidate. Treat permission expansion, changed money semantics, action removal and changed signature inputs as breaking changes. Version the contract and demonstrate migration before retiring an older reader. Publish a support window per release.
5. **Separate branding and security.** Document permitted use of names, logos and endorsement claims with the trademark holder. Use the existing [security reporting process](../CONTRIBUTING.md#report-a-bug) for confidential reports. Coordinate affected maintainers, test the fix and revocation path, then publish impacted versions, remediation and signed replacement digests.
6. **Reproduce distribution.** Publish the exact source tree, build inputs, reviewed exceptions, image contents, notices and signed artifact digests together. Test on a clean machine using public dependencies. Record a cold download separately from a warm build. Keep the existing distribution while outstanding rights, signing or external installation evidence remains open.
