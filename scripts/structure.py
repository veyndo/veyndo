#!/usr/bin/env python3
"""Guard the documented Rust domain split and public extension examples."""
import subprocess
import os
from pathlib import Path
root=Path(__file__).resolve().parents[1]
subprocess.run(['python3', 'scripts/commerce_plan.py', 'check'], cwd=root, check=True)
subprocess.run(["python3", "scripts/testing/commerce_plan_test.py"], cwd=root, check=True)
subprocess.run(['python3', 'scripts/testing/component_mirrors_check.py', '--manifest-only'], cwd=root, check=True)
subprocess.run(['python3', 'scripts/component_sources.py'], cwd=root, check=True)
subprocess.run(['python3', 'scripts/testing/host_exchange_contract.py'], cwd=root, check=True)
subprocess.run(['python3', 'scripts/testing/component_sources_test.py'], cwd=root, check=True)
subprocess.run(['python3', 'scripts/testing/distribution_inventory_test.py'], cwd=root, check=True)
# Licences and notices of what the images ship, and one source for the image names. The image workflow measures them again.
subprocess.run(['python3', 'scripts/testing/distribution_release_test.py'], cwd=root, check=True)
subprocess.run(['python3', 'scripts/distribution_inventory.py', '--check-record', '--names', '--addresses'], cwd=root, check=True)
# One command starts a complete installation: its key file, its refusals and the host file for operators.
subprocess.run(['python3', 'scripts/testing/try_script_test.py'], cwd=root, check=True)
subprocess.run(['python3', 'scripts/testing/prepare_host_test.py'], cwd=root, check=True)
subprocess.run(['python3', 'scripts/testing/page_verifier_test.py'], cwd=root, check=True)
subprocess.run(['python3', 'scripts/testing/staging_template_test.py'], cwd=root, check=True)
subprocess.run(['python3', 'scripts/testing/composition_release_test.py'], cwd=root, check=True)
if os.environ.get('GITHUB_ACTIONS') == 'true':
    subprocess.run(['python3', 'scripts/composition_release.py', '--shared-schema', '--fetch-pinned'],
                   cwd=root, check=True)
files=[*(root/'src').rglob('*.rs'),*(root/'crates').rglob('*.rs'),*(root/'components').rglob('*.rs'),*(root/'extensions').rglob('*.rs')]
for path in files:
    lines=path.read_text().splitlines()
    assert lines and (lines[0].startswith('//!') or lines[0].startswith('///')),str(path.relative_to(root))+' needs a responsibility comment'
assert len((root/'src/main.rs').read_text().splitlines())<=120
for path in (root/'extensions').glob('*.wat'):assert path.name in (root/'extensions/README.md').read_text(),path.name+' needs documentation'
subprocess.run(["python3", "scripts/testing/plugin_ownership.py"], cwd=root, check=True)
subprocess.run(["python3", "scripts/security_route_gate.py"], cwd=root, check=True)
# File length is not limited: a component keeps related code together. Function length is limited by clippy
# (clippy.toml), and component boundaries, table ownership and SQL placement by scripts/components.py.
subprocess.run(['python3', 'scripts/components.py'], cwd=root, check=True)
# Every table that carries money, rights, stock or obligations names the function that writes the kernel with it.
subprocess.run(['python3', 'scripts/testing/value_tables_test.py'], cwd=root, check=True)
subprocess.run(['python3', 'scripts/value_tables.py'], cwd=root, check=True)
# Every table says what becomes of its rows when a shop moves to another installation; the server reads the same file.
subprocess.run(['python3', 'scripts/testing/move_tables_test.py'], cwd=root, check=True)
subprocess.run(['python3', 'scripts/move_tables.py'], cwd=root, check=True)
# Economic code asks one clock, so that a sandbox with a clock of its own runs through a year of its business.
subprocess.run(['python3', 'scripts/testing/economic_time_test.py'], cwd=root, check=True)
subprocess.run(['python3', 'scripts/economic_time.py'], cwd=root, check=True)
subprocess.run(['python3', 'scripts/testing/typed_inputs.py'], cwd=root, check=True)
print(f'PASS {len(files)} Rust modules: responsibility documented; main <=120; every WAT example documented')

subprocess.run(["python3", "scripts/module_contracts.py"], cwd=root, check=True)
subprocess.run(["node", "frontend/scripts/localization.mjs"], cwd=root, check=True)
subprocess.run(["python3", "scripts/testing/source_inventory.py"], cwd=root, check=True)
subprocess.run(["python3", "scripts/api_catalogue.py", "--check"], cwd=root, check=True)
# API v1 routes follow docs/api-style.md (paths, idempotency, If-Match, lists, schemas, targets, deprecation).
subprocess.run(["python3", "scripts/api_style.py"], cwd=root, check=True)
# Component contracts and the generated SDKs follow the router, the operation registry and the failure type.
subprocess.run(["python3", "scripts/sdks/generate.py", "--check"], cwd=root, check=True)
# The handbook API reference follows the same contracts and the browser-read list; templates keep their shared files.
subprocess.run(["python3", "scripts/api_reference.py", "--check"], cwd=root, check=True)
subprocess.run(["python3", "scripts/templates.py"], cwd=root, check=True)
