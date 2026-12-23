"""A checkout rule another shop takes over: its program travels as text, is compiled again in the locked container for
the shop that takes it, and has to become the same component. For suites whose server has the real signed runner."""
import os
import subprocess

from testing.database import client
from testing.reuse_shops import Shop


def compiled(database, shop):
    """How many programs were compiled for one shop."""
    query = f"SELECT count(*) FROM developer_jobs WHERE tenant='{shop}' AND kind='hook_build'"
    return int(subprocess.check_output([*client(database), '-XqAt', '-v', 'ON_ERROR_STOP=1', '-c', query], text=True))


def rule_taken(api, database, model, first, build):
    """The rule of the first shop decides carts in the sandbox of a second one, and no model was asked for it."""
    north = object.__new__(Shop)
    api.key = os.environ['GLASS_QA_SIGNING_KEY']
    north.server, north.session, north.environment = api, first['headers'], first['stage']
    south = Shop(api, 'rule-taker', 'es-ES')
    asked = len(model.asked)
    north.reviewed(build)
    made = north.share('app', build['id'], build['manifest']['version'])
    assert made['digest'] == build['digest'], made
    program = build['manifest']['commerceHooks']['program']['source']
    leaving = {field['pointer']: field for field in made['preview']['leaving']}
    assert leaving['/commerceHooks/program/source']['value'] == program, sorted(leaving)
    # A shop that never compiled this program has no measured build of it.
    assert compiled(database, south.id) == 0
    seen = south.call(f"/api/shared-capabilities/{made['id']}")['document']
    assert seen['commerceHooks']['program']['source'] == program and seen['commerceHooks']['source'] == '', seen['commerceHooks']
    taken = south.take(made['id'], made['digest'])['taken']
    assert taken['targetDigest'] == build['digest'], taken
    assert compiled(database, south.id) == 1
    mine = south.build(taken['targetId'])
    assert mine['manifest']['commerceHooks'] == build['manifest']['commerceHooks'], mine['origin']
    south.call(f"/api/developer/builds/{mine['id']}/stage", {'approve': True, 'digest': mine['digest']})

    def bought(quantity):
        cart = south.call('/store-api/checkout/cart', {}, session=south.stage)
        inside = {**south.stage, 'sw-context-token': cart['token']}
        cart = south.call('/store-api/checkout/cart/line-item', {'items': [{'referencedId': 'mug', 'quantity': quantity}]}, session=inside)
        return [outcome['minor'] for outcome in cart['appHookOutcomes']]

    assert (bought(9), bought(10)) == ([0], [1000])
    assert len(model.asked) == asked, 'Taking a rule over asked a model'
    print('PASS a second shop takes the rule over: its program is compiled again for that shop, gives the same component and decides its carts, without a request to a model')
