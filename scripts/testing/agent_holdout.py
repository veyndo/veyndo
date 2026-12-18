"""Score externally supplied blind results. The hidden briefs, agents and oracle live outside this repository."""
import argparse
import hashlib
import itertools
import json
import math
from pathlib import Path
import re
import statistics

HEX = re.compile('[0-9a-f]{64}')


def require(ok, message):
    if not ok:
        raise ValueError(message)


def score(plan, rows, evidence):
    briefs, environments, variants = (plan[key] for key in ('briefs', 'environments', 'variants'))
    for column, count in ((briefs, 30), (environments, 3), (variants, 1)):
        require(isinstance(column, list) and all(isinstance(s, str) and s.strip() for s in column)
                and len(column) == len(set(column)) >= count, 'Incomplete or duplicated design')
    require(all(HEX.fullmatch(d) for d in briefs), 'Expected precommitted brief hashes')
    for budget in ('seconds', 'tokens'):
        require(type(plan[budget]) is int and plan[budget] > 0, 'Missing budget')
    remaining = set(itertools.product(variants, environments, briefs))
    used = set()
    runs = {v: [] for v in variants}
    for row in rows:
        key = (row['variant'], row['environment'], row['brief'])
        require(key in remaining, 'Repeated or out-of-scope run')
        remaining.remove(key)
        for field in ('trace', 'oracle', 'handover', 'design'):
            digest = row[field]
            require(HEX.fullmatch(digest) and digest not in used, 'Reused or missing artifact')
            used.add(digest)
            path = evidence / digest
            require(not path.is_symlink() and path.is_file() and path.stat().st_size, 'Missing artifact')
            with path.open('rb') as f:
                require(hashlib.file_digest(f, 'sha256').hexdigest() == digest, 'Artifact mismatch')
        for field in ('seconds', 'tokens', 'costMicroUsd', 'coreChanges', 'customLines', 'designScore'):
            require(type(row[field]) is int and row[field] >= 0, 'Invalid measurement')
        require(row['seconds'] > 0 and row['tokens'] > 0 and 1 <= row['designScore'] <= 5, 'Invalid score')
        require(all(type(row[f]) is bool for f in ('functional', 'handoverPassed')), 'Expected boolean result')
        eligible = (row['functional'] and row['handoverPassed'] and row['coreChanges'] == 0
                    and row['tokens'] <= plan['tokens'] and row['seconds'] <= plan['seconds'])
        runs[key[0]].append((row, eligible))
    require(not remaining, f'Missing {len(remaining)} runs, no comparison possible')
    report = {}
    for variant, batch in runs.items():
        durations = sorted(r['seconds'] for r, ok in batch if ok)
        report[variant] = dict(
            attempts=len(batch), successes=len(durations),
            functional=sum(r['functional'] for r, _ in batch),
            handovers=sum(r['handoverPassed'] for r, _ in batch),
            p90SuccessfulSeconds=durations[math.ceil(.9*len(durations))-1] if durations else None,
            totalCostMicroUsd=sum(r['costMicroUsd'] for r, _ in batch),
            totalTokens=sum(r['tokens'] for r, _ in batch),
            medianCustomLines=statistics.median(r['customLines'] for r, _ in batch),
            medianBlindDesignScore=statistics.median(r['designScore'] for r, _ in batch),
            changedCore=sum(r['coreChanges'] > 0 for r, _ in batch))
    return report


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('plan', type=Path)
    parser.add_argument('sha256', help='Plan hash fixed by the independent team before any attempt')
    parser.add_argument('results', type=Path)
    parser.add_argument('evidence', type=Path)
    args = parser.parse_args()
    raw = args.plan.read_bytes()
    require(hashlib.sha256(raw).hexdigest() == args.sha256, 'Changed evaluation plan')
    print(json.dumps(score(json.loads(raw), json.loads(args.results.read_bytes()), args.evidence),
                     indent=2, sort_keys=True))
