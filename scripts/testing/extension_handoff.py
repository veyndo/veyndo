"""Shared sandbox integration with two personal identities and no live installation."""
import copy
import json
import uuid
from .runtime import ROOT


def exercise(call, owner):
    token = call('/api/workspace/invitations', {'email': uuid.uuid4().hex+'@example.test', 'role':'admin'}, owner)['token']
    second = call('/api/auth/accept', {'name': 'Reviewer', 'password': 'Synthetic-review-2026!', 'invitationToken':token})
    scope = call('/api/environments', {'name': 'Extension review'}, owner)['id']
    author = {**owner, 'x-tenant':scope}
    reviewer = {**author, 'Authorization':'Bearer '+second['token']}
    source = json.loads((ROOT/'sdks/cli/examples/commerce/extension.json').read_text())
    locale = call('/api/developer', h=owner)['mainLocale']
    for module in source['modules']:
        module['locale'] = locale

    def operation(headers, document, approval=None, denied=False):
        name = 'merchant.operations.launch' if approval else 'merchant.operations.package'
        arguments = {'source':document, **(approval or {})}
        response = call('/mcp', {'jsonrpc':'2.0','id':1,'method':'tools/call',
                                 'params':{'name':name,'arguments':arguments}}, headers)
        if denied:
            assert 'error' in response or response['result'].get('isError'), name
            return
        assert not response['result'].get('isError'), name
        return response['result']['structuredContent']

    operation(owner, source, denied=True)
    plan = operation(author, source)
    assert plan['ready'] and not plan['independentReviewer']
    source['ticket'] = plan['ticket']
    approval = {'approve':True,'digest':plan['reviewDigest'],'permissions':plan['permissions']}
    operation(author, source, approval, denied=True)
    changed = copy.deepcopy(source)
    changed['goal'] += ' and do more'
    operation(reviewer, changed, approval, denied=True)
    operation(reviewer, source, {**approval,'permissions':[]}, denied=True)
    assert operation(reviewer, source)['independentReviewer']
    result = operation(reviewer, source, approval)
    assert [r['app'] for r in result['installations']] == plan['lock']['order']
    assert result['published'] is False
    operation(reviewer, source, approval, denied=True)
    del source['ticket']
    reused = operation(author, source)
    assert reused['gaps'] == [] and reused['lock']['order'] == []
    assert all(m['origin']['kind']=='installed' for m in reused['modules'])
    call('/api/apps/collective_quality/actions/save_batches',
         {'id':'lot_check','revision':0,'fields':{'lot':'test','status':'received'}}, reviewer)
    response = call('/api/apps/collective_dispatch/ports/supply.quality', {}, reviewer)
    assert response['provider']=='collective_quality' and response['version']=='1.0.0'
    assert any(row['lot']=='test' for row in response['result']['elements'])
    print('PASS two distinct sessions, changed grants refused, replay refused, private install and live app port read')
