"""Publishes what metered usage costs and binds an agreement on it, as a merchant does before a period can be billed.

`call(path, body, headers)` is the request function of the suite; it returns the decoded answer.
"""
from testing import published_sale


def publish_tariff(call, auth, model, tariff, version='1.0.0', others=(), product=None, period=None, texts=None):
    """Publish a version of a model whose usage line costs `tariff`.

    `product` is what the shop charges for the line with the order, `others` are further profiles of the composition,
    `period` is how often the shop bills the usage by itself, `texts` are the name and the description buyers read.
    """
    usage = {'id': 'usage-billing', 'version': '1.0.0', 'tariffs': {'usage-meter': tariff}}
    if product:
        usage['products'] = {'usage-meter': product}
    if period:
        usage['billingPeriods'] = {'usage-meter': period}
    return published_sale.publish(call, auth, model, [usage, *others], version, texts=texts)


def bind(call, auth, agreement, model, published, version='1.0.0'):
    """Bind an agreement on a published version. Its id also names the subscription whose usage it bills."""
    return published_sale.bind(call, auth, agreement, {**published, 'modelId': model}, version)


def usage_agreement(call, auth, subscription, tariff, model='usage-plan'):
    """An agreement for one subscription on a model of its own."""
    return bind(call, auth, subscription, model, publish_tariff(call, auth, model, tariff))
