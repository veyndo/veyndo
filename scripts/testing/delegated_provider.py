"""Neutral contract-fixture behaviour for agent-supplied delegated credentials (`input.delegatedCredential`).

Shared by the payment provider fixtures: a credential on `create`/`authorize` is charged at once and
echoed exactly; tokens starting with `spt_declined`/`spt_expired` are refused with the contract's
refusal codes. No PSP is called and no real money moves."""
import hashlib

REFUSALS = {'spt_declined': 'credential_declined', 'spt_expired': 'credential_expired'}


def respond(body, reply, behavior=None):
    """Applies the delegated-credential contract to `reply` for request `body`; returns True when it handled the operation."""
    behavior = behavior or {}
    credential = (body.get('input') or {}).get('delegatedCredential')
    if body['operation'] not in ('create', 'authorize') or not credential:
        return False
    token = credential['token']
    assert credential['tokenDigest'] == 'sha256:' + hashlib.sha256(token.encode()).hexdigest()
    assert 'delegatedCredential' not in (body.get('context') or {}), 'context must not echo the credential'
    echo = {'credentialId': credential['credentialId'], 'tokenDigest': credential['tokenDigest']}
    refusal = next((code for prefix, code in REFUSALS.items() if token.startswith(prefix)), None)
    if refusal:
        reply.update(status='cancelled', confirmed=True, delegatedCredential={**echo, 'consumed': False, 'refusal': refusal})
        return True
    if body.get('intent') == 'authorize':
        reply.update(status='authorized', confirmed=True, authorizationId='AUTH-' + body['attemptId'], authorizedAmountMinor=body['amountMinor'])
    else:
        reply.update(status='captured', confirmed=True, captureId='CAP-' + body['attemptId'], settledAmountMinor=body['amountMinor'])
    if not behavior.get('dropEcho'):
        reply['delegatedCredential'] = {**echo, 'consumed': True, 'providerRef': 'PI-' + body['attemptId']}
    return True
