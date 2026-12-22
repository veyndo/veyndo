"""Commits an agreement on a service with one obligation that is due at once, one that waits for it and one that is due a day later."""


def late_service(shop, times=1):
    """Publish the service once and commit it `times`; returns the agreements."""
    def node(key, payload):
        return {'nodeKey': key, 'debtorParty': 'merchant', 'creditorParty': 'buyer', 'typeUri': f'veyndo:service:{key}', 'state': 'ready',
                'triggerKind': 'manual', 'payload': payload}
    shop.setup({
        'principals': [{'id': '@self', 'partyRef': '@self', 'displayKind': 'operator', 'active': True}],
        'mandates': [{'id': 'm-self', 'principalId': '@self', 'role': 'merchant', 'allowedActions': ['*'], 'active': True}],
        'blueprints': [{'modelId': 'care', 'version': '1.0.0', 'requiredCapabilities': [], 'pinnedPorts': {}, 'parameters': {}, 'values': {},
                        'edges': [{'fromNode': 'perform', 'toNode': 'accept', 'edgeKind': 'depends_on'}], 'submodels': [], 'crossEdges': [], 'exports': [],
                        'obligations': [node('perform', {'dueAfterSecs': 0}), node('accept', {'dueAfterSecs': 0}), node('report', {'dueAfterSecs': 86400})]}],
        'offers': [{'id': 'care', 'modelLockId': 'care@1.0.0', 'offerVersion': 1, 'parameters': {'unitMinor': 1000, 'currency': 'EUR'}, 'active': True}],
    })
    made = []
    for _ in range(times):
        quoted = shop.execute('request_quote', {'offerId': 'care', 'offerVersion': 1, 'valuationInput': {
            'selectionKey': 'care', 'unitMinor': 1000, 'quantity': 1, 'usageUnits': 0, 'taxBps': 0, 'currency': 'EUR', 'timeEpochSecs': 1}})['result']['quote']
        made.append(shop.execute('commit_agreement', {'quoteId': quoted['id']})['result']['agreement']['id'])
    return made
