"""Publishes what metered usage costs and binds an agreement on it, as a merchant does before a period can be billed.

`call(path, body, headers)` is the request function of the suite; it returns the decoded answer.
"""
COMMERCE = '/api/merchant/commerce/'


def publish_tariff(call, auth, model, tariff, version='1.0.0', others=(), product=None, period=None):
    """Publish a version of a model whose usage line costs `tariff`.

    `product` is what the shop charges for the line with the order, `others` are further profiles of the composition,
    `period` is how often the shop bills the usage by itself.
    """
    usage = {'id': 'usage-billing', 'version': '1.0.0', 'tariffs': {'usage-meter': tariff}}
    if product:
        usage['products'] = {'usage-meter': product}
    if period:
        usage['billingPeriods'] = {'usage-meter': period}
    body = {'rootId': model, 'versionReq': '=' + version, 'definitions': [], 'composeProfiles': [usage, *others]}
    preview = call(COMMERCE + 'models/compile', {**body, 'previewOnly': True}, auth)
    published = call(COMMERCE + 'models/compile', {**body, 'reviewedDigest': preview['reviewedDigest']}, auth)
    return {**published, 'offerPlan': preview['offerPlan']}


def bind(call, auth, agreement, model, published, version='1.0.0'):
    """Bind an agreement on a published version. Its id also names the subscription whose usage it bills."""
    return call(COMMERCE + 'agreements', {
        'agreementId': agreement, 'modelId': model, 'modelVersion': version, 'compiledDigest': published['digest'],
        'openObligations': len(published['offerPlan']['lines'])}, auth)


def usage_agreement(call, auth, subscription, tariff, model='usage-plan'):
    """An agreement for one subscription on a model of its own."""
    return bind(call, auth, subscription, model, publish_tariff(call, auth, model, tariff))
