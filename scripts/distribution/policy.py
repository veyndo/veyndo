"""Decide a declared licence against the reviewed policy: an expression passes only through licences the policy allows."""
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
POLICY = ROOT / 'deploy/licenses/policy.json'
TOKEN = re.compile(r'\s*(\(|\)|/|[A-Za-z0-9.+-]+)')


class Refused(ValueError):
    """A shipped package whose licence the policy does not admit; the message names the package."""


def tokens(expression):
    position, found = 0, []
    while position < len(expression.rstrip()):
        match = TOKEN.match(expression, position)
        if not match:
            raise ValueError(f'unreadable licence expression {expression!r}')
        found.append(match[1])
        position = match.end()
    return found


def parse(expression):
    """SPDX precedence: WITH binds tighter than AND, AND tighter than OR. Cargo's older `/` means OR."""
    rest = tokens(expression)

    def either():
        branches = [every()]
        while rest and rest[0].upper() in ('OR', '/'):
            rest.pop(0)
            branches.append(every())
        return branches[0] if len(branches) == 1 else ('or', branches)

    def every():
        parts = [single()]
        while rest and rest[0].upper() == 'AND':
            rest.pop(0)
            parts.append(single())
        return parts[0] if len(parts) == 1 else ('and', parts)

    def single():
        token = rest.pop(0) if rest else ''
        if token == '(':
            inside = either()
            if not rest or rest.pop(0) != ')':
                raise ValueError(f'unbalanced licence expression {expression!r}')
            return inside
        if not token or token in (')', '/') or token.upper() in ('AND', 'OR', 'WITH'):
            raise ValueError(f'unreadable licence expression {expression!r}')
        if rest and rest[0].upper() == 'WITH':
            rest.pop(0)
            if not rest:
                raise ValueError(f'unreadable licence expression {expression!r}')
            return f'{token} WITH {rest.pop(0)}'
        return token

    tree = either()
    if rest:
        raise ValueError(f'unreadable licence expression {expression!r}')
    return tree


def admitted(tree, accepted):
    """The licences the package is used under, or None when no branch is fully accepted."""
    if isinstance(tree, str):
        return [tree] if tree in accepted else None
    kind, parts = tree
    found = [admitted(part, accepted) for part in parts]
    if kind == 'or':
        return next((branch for branch in found if branch is not None), None)
    if any(branch is None for branch in found):
        return None
    return sorted({licence for branch in found for licence in branch})


def load(path=POLICY):
    policy = json.loads(Path(path).read_text())
    if policy.get('format') != 'veyndo.licence-policy/1':
        raise ValueError('Unknown licence policy format')
    for name, reason in policy['allowed'].items():
        if len(str(reason).split()) < 4:
            raise ValueError(f'The allowed licence {name} needs a reason')
    for row in policy['exceptions']:
        if not {'ecosystem', 'package', 'licence', 'reason'} <= set(row) or len(row['reason'].split()) < 6:
            raise ValueError(f'The licence exception for {row.get("package")} needs a reason')
    return policy


def decide(package, policy):
    """The licences one shipped package is used under, plus the exception that admitted it, if any."""
    label = f'{package["ecosystem"]} package {package["name"]} {package["version"]}'
    declared = package.get('licence')
    if not isinstance(declared, str) or not declared.strip():
        raise Refused(f'{label} declares no licence')
    exceptions = [row for row in policy['exceptions']
                  if (row['ecosystem'], row['package']) == (package['ecosystem'], package['name'])]
    # A package that only points to its own licence file has no expression to evaluate; an exception must quote it.
    for row in exceptions:
        if row['licence'] == declared:
            return [declared], row
    try:
        tree = parse(declared)
    except ValueError as error:
        raise Refused(f'{label}: {error}') from error
    chosen = admitted(tree, set(policy['allowed']))
    if chosen is not None:
        return chosen, None
    for row in exceptions:
        chosen = admitted(tree, {*policy['allowed'], row['licence']})
        if chosen is not None:
            return chosen, row
    raise Refused(f'{label} is offered under {declared!r}, which the licence policy does not allow')


def unused_exceptions(packages, policy):
    """An exception that admits nothing any more is stale and must be removed."""
    used = {(row['ecosystem'], row['name']) for row in packages if row.get('exception')}
    return [f'{row["ecosystem"]} {row["package"]}' for row in policy['exceptions']
            if (row['ecosystem'], row['package']) not in used]
