"""The written digest rule of docs/model-digests.md in Python, independent of the server, and the rules every offered task has to meet."""
import hashlib
import json
import re
import subprocess
from decimal import Decimal

from testing.runtime import ROOT

# The agreement verbs a storefront visitor or customer may call (crates/kernel/src/eis/buyer.rs).
BUYER_VERBS = {'discover_offers', 'inspect_action_space', 'read_ledger_statement', 'reserve_allocation', 'request_quote',
               'commit_agreement', 'submit_attestation'}
# Metering and payments are handled by the merchant; a customer only agrees to the price.
AGREEMENT_ONLY = {('usage-billing', 'storefront'): {'commerce.eis.request_quote', 'commerce.eis.commit_agreement'}}


def written(value):
    """A value as the text its digest is taken of."""
    if isinstance(value, dict):
        return '{' + ','.join(f'{written(name)}:{written(value[name])}' for name in sorted(value)) + '}'
    if isinstance(value, (list, tuple)):
        return '[' + ','.join(map(written, value)) + ']'
    if isinstance(value, float) or type(value) is int and not -2**63 <= value < 2**64:
        shortest = repr(float(value))
        return format(Decimal(shortest), 'f') if 1e-5 <= abs(value) < 1e-4 else re.sub(r'(e[+-])0', r'\1', shortest)
    return json.dumps(value, ensure_ascii=False)


def digest(value):
    return hashlib.sha256(written(value).encode()).hexdigest()


def as_stored(value):
    """A definition with its numbers as the database returns them."""
    if isinstance(value, dict):
        return {name: as_stored(entry) for name, entry in value.items()}
    if isinstance(value, list):
        return [as_stored(entry) for entry in value]
    if isinstance(value, float):
        whole = int(Decimal(repr(value))) if abs(value) >= 1e16 else None
        return whole if whole is not None and -2**63 <= whole < 2**64 else value + 0.0
    return value


def model_digest(definitions, model, version):
    """The digest of one definition; nested models in the version the entry names."""
    known = {(d['id'], d['version']): d for d in as_stored(definitions)}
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


def tool_call(name, arguments):
    return {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': name, 'arguments': arguments}}


def plan_reads(profile):
    """Every route, tool and bundle that reads the plan of a model: its name, path, body and whether a merchant asks."""
    commerce = '/api/merchant/commerce'
    for channel in ('agent', 'storefront', 'admin', 'embed'):
        yield f'tasks/{channel}', f'{commerce}/tasks/{profile}/{channel}', None, True
        yield f'mcp/{channel}', '/mcp', tool_call('commerce.tasks.plan', {'profileId': profile, 'channel': channel}), True
    yield 'storefront', f'/store-api/commerce/tasks/{profile}', None, False
    design = {'profileId': profile, 'brandName': 'Plan'}
    yield 'design/plan', f'{commerce}/design/plan', design, True
    yield 'design/publish', f'{commerce}/design/publish', {**design, 'directionId': 'editorial'}, True
    yield 'handover/export', f'{commerce}/handover/export', {'profileId': profile, 'operatorApproved': True}, True


def plan_digest(name, answer):
    """The digest under which one of these answers names the plan."""
    if name.startswith('mcp/'):
        assert not answer['result'].get('isError'), answer
        answer = answer['result']['structuredContent']
    if name == 'design/publish':
        assert answer['published']['planDigest'] == answer['planDigest'], answer
    return answer['planDigest']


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
