"""The written digest rule of docs/model-digests.md in Python, independent of the server, and the rules every offered task has to meet."""
import hashlib
import json
import re
import subprocess

from testing.runtime import ROOT

# The agreement verbs a storefront visitor or customer may call (crates/kernel/src/eis/buyer.rs).
BUYER_VERBS = {'discover_offers', 'inspect_action_space', 'read_ledger_statement', 'reserve_allocation', 'request_quote',
               'commit_agreement', 'submit_attestation'}
# Metering and payments are handled by the merchant; a customer only agrees to the price.
AGREEMENT_ONLY = {('usage-billing', 'storefront'): {'commerce.eis.request_quote', 'commerce.eis.commit_agreement'}}


def digest(value):
    text = json.dumps(value, sort_keys=True, separators=(',', ':'), ensure_ascii=False)
    return hashlib.sha256(text.encode()).hexdigest()


def model_digest(definitions, model, version):
    """The digest of one definition; nested models in the version the entry names."""
    known = {(d['id'], d['version']): d for d in definitions}
    entries, instances, exports, bindings, specs = {}, set(), set(), {}, {}

    def expand(definition, prefix, given):
        scoped = lambda name: f'{prefix}::{name}' if prefix else name
        values = {}
        for name, spec in definition.get('parameters', {}).items():
            specs[scoped(name)] = spec
            for source in (given, definition.get('values', {})):
                if name in source:
                    values[name] = source[name]
                    break
            else:
                if spec.get('default') is not None:
                    values[name] = spec['default']
        if values:
            bindings[prefix] = values
        for entry in definition['entries']:
            if entry['kind'] == 'capability':
                entries[scoped(entry['entryId'])] = {'namespace': prefix, **{k: v for k, v in entry.items() if k != 'kind'}}
            else:
                name = scoped(entry['instanceId'])
                instances.add(name)
                expand(known[entry['modelId'], entry['version'].lstrip('=^')], name, entry.get('bindings', {}))
        exports.update(scoped(name) for name in definition.get('exports', []))

    root = known[model, version]
    expand(root, '', root.get('values', {}))
    return digest([model, version, entries, sorted(instances), sorted(exports), bindings, specs])


def bundle_digest(bundle):
    return digest({name: value for name, value in bundle.items() if name != 'digest'})


def operations(plan):
    """The operations a plan of one channel offers."""
    return {action['operation'] for task in plan['tasks'] for action in task['actions']}


class Offers:
    """Checks what a channel offers against the operations the binary exports."""

    def __init__(self):
        exported = json.loads(subprocess.check_output([str(ROOT / 'target/debug/veyndo'), '--operation-contracts'], cwd=ROOT))
        self.audience = {op['name']: op['facts']['audience'] for op in exported['operations']}

    def check(self, plan, profile, channel, apps=()):
        """Every task names an operation this shop can call; a shopper is offered none that needs a merchant right."""
        assert plan['profileId'] == profile and plan['channel'].lower() == channel, plan
        assert re.fullmatch('[0-9a-f]{64}', plan['planDigest']) and plan['missingBindings'] == [], plan
        offered = operations(plan)
        unknown = {name for name in offered if name not in self.audience and name not in apps}
        assert not unknown, unknown
        if channel in ('storefront', 'embed'):
            forbidden = {name for name in offered if name.removeprefix('commerce.eis.') not in BUYER_VERBS
                         and self.audience.get(name) != 'shopper'}
            assert not forbidden, (profile, forbidden)
            assert not any(action['requiredPermissions'] for task in plan['tasks'] for action in task['actions']), plan
        assert 'commerce.eis.commit_agreement' in offered, offered
        expected = AGREEMENT_ONLY.get((profile, channel))
        if expected:
            assert offered == expected, offered
        else:
            assert len(plan['tasks']) >= 3, plan
        return offered
