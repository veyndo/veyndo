"""Disjoint outer integration partitions; nested production-rights repetitions stay intact."""
import re

PARTITIONS = ('core', 'signed', 'pooler')
# Suites that leave the default core partition. The kernel, EIS, recovery, Glass, App Studio and installation gates own their
# servers and scratch databases; they balance the shortest partition instead of extending the longest.
SPECIAL = {
    'signed': ('signed_runtime',),
    'pooler': ('signed_pooler', 'transaction_pooler', 'testing/eis_contract_suite', 'testing/model_algebra',
               'testing/kernel_invariants', 'testing/recovery_and_release', 'testing/glass_browser_suite',
               'testing/app_hook_programs', 'testing/app_release_reviews',
               'testing/vendor_free_install',
               'testing/glass_proposal_suite'),
}
GROUPS = {'http', 'providers', 'browser_contracts', 'tooling'}


def partition(registry, name):
    if name not in PARTITIONS or set(registry) != GROUPS:
        raise ValueError('Unknown integration partition or suite group')
    entries = [suite for suites in registry.values() for suite in suites]
    if (any(not isinstance(suite, str) or not re.fullmatch(r'[a-z][a-z0-9_-]*(/[a-z][a-z0-9_-]*)?', suite)
            for suite in entries) or len(entries) != len(set(entries))):
        raise ValueError('Invalid or duplicate suite registration')
    special = {suite for suites in SPECIAL.values() for suite in suites}
    if missing := special - set(entries):
        raise ValueError(f'Missing required integration suites: {sorted(missing)}')
    return {group: [suite for suite in suites
                    if (suite not in special if name == 'core' else suite in SPECIAL[name])]
            for group, suites in registry.items()}
