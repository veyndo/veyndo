#!/usr/bin/env python3
"""A running shop moves between two installations with different keys, each with another shop: everything it owes arrives, is checked, and goes on exactly once; the source refuses every write, keeps a locked copy and proves its deletion; synthetic data only.

The source and the target are real servers with restricted logins and enforced scopes on databases of their own. `testing/move_archive.py` reads and writes the
archive apart from the Rust code, so the suite can change it like somebody who has the file and the public key of the target.
"""
import contextlib
import hashlib
import itertools
import json
import os
import shlex
import subprocess
import sys
import tempfile
import threading
import urllib.parse
import uuid
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from cryptography.exceptions import InvalidTag

from security import authenticated_scope
from testing import move_archive as archive
from testing.business_records import Shop
from testing.database import client
from testing.installation import Installation, detail, until
from testing.kernel_replay import differences, rebuild
from testing.move_provider import Provider
from testing.moving_business import DAY, DEPOSIT, DUG, FIRST, HIRED, HOURS, PENCIL, SECOND, UNITS, Business, second_factor
from testing.object_store import ObjectStore
from testing.published_sale import cart_lines
from testing.runtime import ROOT
from testing.spending import Refusal
from testing.usage_agreement import publish_tariff

MOVES, ARRIVALS = '/api/shop-moves', '/api/platform/shop-moves'
CLIENT = ROOT / 'sdks/cli/target/debug/veyndo'
SOURCE, TARGET = '11' * 32, '22' * 32
MARK = uuid.uuid4().hex[:8]
MOVING = f'leihwerk-{MARK}'
OWN = [MOVING]
OWNER_PASSWORD = 'Synthetic-target-password-2026!'
# There is no model server here, so the queue of embeddings keeps trying in every shop, and at every full hour an installation writes down its own capacity. Tables without a shop column may change at an installation because of the move: what a shop adds for everybody and what the installation keeps for itself.
SNAPSHOT = """
CREATE TEMP TABLE found(name text, rows bigint, digest text);
DO $$ DECLARE t record; BEGIN
  FOR t IN SELECT c.table_name AS name, max(CASE WHEN c.column_name IN ('tenant','live_tenant') THEN c.column_name WHEN c.table_name='tenants' AND c.column_name='id' THEN 'id' END) AS shop
    FROM information_schema.columns c JOIN information_schema.tables b USING(table_schema,table_name)
    WHERE c.table_schema='public' AND b.table_type='BASE TABLE' AND c.table_name NOT IN ('embedding_jobs','embedding_turns','resource_leases','platform_capacity_samples') GROUP BY 1 LOOP
    EXECUTE format('INSERT INTO found SELECT %L,count(*),md5(coalesce(string_agg(t::text,chr(10) ORDER BY t::text),'''')) FROM public.%I t WHERE %s', t.name, t.name,
      CASE WHEN t.shop IS NULL THEN 'true' ELSE format('(t.%I=ANY(%L::text[])) IS NOT TRUE', t.shop, current_setting('move.shops')) END);
  END LOOP;
END $$;
SELECT jsonb_object_agg(name,jsonb_build_array(rows,digest)) FROM found;
"""
ROWS_OF_SHOP = SNAPSHOT.replace('IS NOT TRUE', 'IS TRUE').replace("WHEN t.shop IS NULL THEN 'true'", "WHEN t.shop IS NULL THEN 'false'")


def passed(text):
    print('PASS', text, flush=True)


def snapshot(host, query=SNAPSHOT):
    """`{table: [rows, digest]}` of every other shop of a host, or of the moving one; a test environment belongs to its shop."""
    return json.loads(host.sql("SET bytea_output='hex'; SET move.shops='{" + ','.join(OWN) + "}'; " + query))


def rows_of_shop(host):
    return {name: rows for name, (rows, _) in snapshot(host, ROWS_OF_SHOP).items() if rows}


def quiet(host):
    """What the other shops of a host hold, once nothing in them waits for a worker any more."""
    until('the events of the other shops', lambda: host.sql(f"SELECT count(*) FROM outbox WHERE tenant<>'{MOVING}' AND delivered_at IS NULL") == '0')
    def still():
        before = snapshot(host)
        return before if before == snapshot(host) else None
    return until('the other shops to rest', still)


def unchanged(before, after, *allowed):
    changed = {name: (before.get(name), after.get(name)) for name in {*before, *after} if before.get(name) != after.get(name)}
    assert set(changed) <= set(allowed), {name: value for name, value in changed.items() if name not in allowed}


def told(host, headers, *arguments, shop=None, code=0):
    """What the command-line client answers a person who is signed in at a host."""
    env = {name: value for name, value in os.environ.items() if not name.startswith('VEYNDO_')}
    with tempfile.TemporaryDirectory() as folder:
        env.update({'VEYNDO_CONFIG_DIR': folder, 'VEYNDO_SERVER': host.base, 'NO_COLOR': '1', 'VEYNDO_API_KEY': headers['Authorization'].removeprefix('Bearer '),
                    **({'VEYNDO_SHOP': shop} if shop else {})})
        run = subprocess.run([str(CLIENT), '--json', 'move', *map(str, arguments)], env=env, capture_output=True, text=True, timeout=300)
    assert run.returncode == code, (arguments[0], run.returncode, run.stdout[-1500:], run.stderr[-1500:])
    return json.loads(run.stdout) if code == 0 else run.stderr


def neighbour(host, name):
    """Another shop of the host with a business of its own."""
    shop = Shop(host.call, name)
    shop.post('/capacity/pools', {'resourceKey': 'drills', 'totalCapacity': 3, 'unit': 'device'})
    shop.rent(shop.publish('tools', shop.product('Drill of the neighbour'), 'drills'), (1900000000, 1900000000 + DAY))
    shop.order([{'referencedId': shop.product('Goods of the neighbour'), 'quantity': 3}], 'neighbour-order')
    publish_tariff(host.call, shop.owner, 'readings', FIRST, period='day')
    return shop


def move(host, business):
    """The only move of the shop at the source."""
    return host.call(MOVES, headers=business.owner)['moves'][0]


def moved_to(host, business, state):
    def there():
        found = move(host, business)
        assert found['state'] not in ('failed',) or state == 'failed', found
        return found if found['state'] == state else None
    return until(f'the move is {state}', there, 120)


def arrival(host):
    return next(one for one in host.call(ARRIVALS, headers=host.operator)['moves'] if one['direction'] == 'in' and one['shop'] == MOVING)


def announce(host, file, digest, owner, expected=200):
    header = file[:file.index(b'\n') + 1].decode()
    return host.call(ARRIVALS, {'header': header, 'size': len(file), 'digest': digest, 'ownerEmail': owner}, host.operator, expected)


def bring(host, file, digest, owner):
    """Sends an archive as the operator does; returns how it ended."""
    made = announce(host, file, digest, owner)
    path, size = f"{ARRIVALS}/{made['shop']}/{made['id']}", made['pieceSize']
    for seq in range((len(file) + size - 1) // size):
        status, _, raw = host.send(f'{path}/pieces/{seq}', file[seq * size:(seq + 1) * size], {**host.operator, 'Content-Type': 'application/octet-stream'}, 'PUT')
        assert status == 200, raw
    host.call(path + '/check', {}, host.operator)
    return until('the archive is checked', lambda: (one := arrival(host))['state'] in ('arrived', 'refused') and one, 180)


def digest_of(file):
    return hashlib.sha256(file).hexdigest()


def refusals_at_the_start(source, business, target_key, codes):
    """Who may not move a shop, and with what."""
    shop = business.shop
    body = {'targetKey': target_key, 'retentionDays': 14, 'code': codes[0]}
    colleague = source.call('/api/workspace/invitations', {'email': f'colleague-{MARK}@example.test', 'role': 'admin'}, business.owner)
    colleague = source.call('/api/auth/accept', {'name': 'Colleague', 'password': OWNER_PASSWORD, 'invitationToken': colleague['token']})
    colleague = {'x-tenant': MOVING, 'Authorization': 'Bearer ' + colleague['token']}
    source.call(MOVES, body, colleague, 403)
    source.call(MOVES, body, shop.key('settings.read', 'settings.write'), 400)
    source.call(MOVES, body, shop.public, 401)
    assert 'second factor' in detail(source.call(MOVES, {**body, 'code': ''}, business.owner, 403))
    source.call(MOVES, {**body, 'code': '000000'}, business.owner, 401)
    for wrong in ('', target_key[:-1] + ('0' if target_key[-1] != '0' else '1')):
        assert 'not the key of an installation' in detail(source.call(MOVES, {**body, 'targetKey': wrong, 'code': codes.pop()}, business.owner, 400))
    own = source.call(ARRIVALS, headers=source.operator)['targetKey']
    assert 'key of this installation' in detail(source.call(MOVES, {**body, 'targetKey': own, 'code': codes.pop()}, business.owner, 400))
    for days in (0, 366):
        source.call(MOVES, {**body, 'retentionDays': days}, business.owner, 400)
    # A table nobody has classified stops the move before anything is frozen.
    source.sql(f"CREATE TABLE public.loyalty_cards(tenant text, id text); ALTER TABLE public.loyalty_cards OWNER TO {source.roles['owner']};"
               f"GRANT SELECT ON public.loyalty_cards TO {source.roles['system']};")
    assert 'loyalty_cards' in detail(source.call(MOVES, {**body, 'code': codes.pop()}, business.owner, 409))
    source.sql('DROP TABLE public.loyalty_cards')
    found = source.call(MOVES, headers=business.owner)
    assert found['status'] == 'active' and found['moves'] == [], found
    source.call(MOVES + '/pages', {}, business.owner, 409)
    passed('Only the owner starts a move, with a code of the second factor, the key of another installation and every table classified; each refusal leaves the shop open')


def busy(source, business):
    """Visitors who open carts and members who add places while the shop freezes; returns what they were told exists."""
    kept, gate = {'carts': set(), 'capacity_pools': set()}, threading.Event()

    def visit():
        while True:
            status, _, raw = source.send('/store-api/checkout/cart', {}, business.shop.public)
            if status != 200:
                return status
            kept['carts'].add(json.loads(raw)['id'])
            gate.set()

    def work(member):
        for number in itertools.count():
            name = f'late-{member}-{number}'
            status, _, _ = source.send('/api/merchant/commerce/capacity/pools', {'resourceKey': name, 'totalCapacity': 1, 'unit': 'device'}, business.owner)
            if status != 200:
                return status
            kept['capacity_pools'].add(name)
    pool = ThreadPoolExecutor(max_workers=6)
    ended = [pool.submit(visit) for _ in range(4)] + [pool.submit(work, member) for member in range(2)]
    gate.wait(20)
    return kept, ended


def start(source, business, target_key, code):
    return source.call(MOVES, {'targetKey': target_key, 'retentionDays': 14, 'code': code}, business.owner)


def taken_back(source, business, target_key, codes):
    """Until the shop has been handed over its owner takes the move back, and the shop goes on where it stood."""
    first = start(source, business, target_key, codes.pop())
    ready = moved_to(source, business, 'ready')
    source.call(MOVES, {'targetKey': target_key, 'code': codes.pop()}, business.owner, 409)
    file = source.send(f"{MOVES}/{first['id']}/archive", headers=business.owner)[2]
    told(source, business.owner, 'cancel', shop=MOVING)
    for step, body in (('archive', None), ('confirm', {'arrivalCode': 'x'})):
        source.call(f"{MOVES}/{first['id']}/{step}", body, business.owner, 409)
    assert source.call(MOVES, headers=business.owner)['status'] == 'active' and business.quote() == 4500
    passed('A move is taken back before the handover: the archive is gone from the source, the shop sells again, and a second move starts afresh')
    return file, ready


def leave(source, business, target_key, codes, folder):
    """Freezes and packs the shop with the command-line client while its people still work in it."""
    kept, ended = busy(source, business)
    ready = told(source, business.owner, 'start', '--to', target_key, '--keep-days', 14, '--code', codes.pop(), shop=MOVING)
    assert {one.result(timeout=30) for one in ended} == {503}
    path = Path(folder) / 'leihwerk.veyndo-move'
    written = told(source, business.owner, 'download', path, shop=MOVING)
    file = path.read_bytes()
    assert ready['state'] == 'ready' and ready['openingCode'] is None and len(file) == ready['size'], ready
    assert digest_of(file) == ready['digest'] == written['digest']
    told(source, business.owner, 'download', path, shop=MOVING, code=6)
    header, lines = archive.opened(file, TARGET)
    assert header['shop'] == MOVING and header['move'] == ready['id']
    usage = {json.loads(one['value'])['units'] for one in archive.manifest(lines)['statement'] if one['section'] == 'usage'}
    assert usage == {UNITS, DUG} and set(ready['owed']) == {'balance', 'booking', 'hold', 'obligation', 'payment', 'payout', 'usage'}, (usage, ready['owed'])
    for table, column in (('carts', 'id'), ('capacity_pools', 'resource_key')):
        there = {row[column] for _, row in archive.rows(lines, table)}
        assert len(kept[table]) > 1 and kept[table] <= there, (table, len(kept[table]), kept[table] - there)
    # What the archive says about itself is what a reader without Veyndo code counts and hashes.
    counted = {name: len(archive.rows(lines, name)) for name in archive.manifest(lines)['tables']}
    assert archive.chained(lines) == lines and counted == {name: one['rows'] for name, one in ready['tables'].items()}
    frozen(source, business, business.notice('partly paid'))
    database_refuses(source, [name for name, one in ready['tables'].items() if one['rows'] and name != 'tenants'])
    passed(f"Every write that got an answer is in the archive ({sum(map(len, kept.values()))} while it froze); after that the interface, the webhooks and the database itself refuse each change of {MOVING.split('-')[0]}")
    return ready, path, header, lines


def frozen(host, business, notice):
    """Nothing changes a shop that is leaving or gone; its people go on reading."""
    goods = {'referencedId': 'none', 'quantity': 1}
    for path, body, headers in (('/store-api/checkout/cart', {}, business.shop.public),
                                ('/store-api/checkout/cart/line-item', {'items': [goods]}, business.shop.public),
                                ('/api/merchant/commerce/capacity/pools', {'resourceKey': 'new', 'totalCapacity': 1, 'unit': 'device'}, business.owner),
                                ('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': 'cart.create', 'arguments': {}}}, business.agent.headers),
                                (f"/api/payments/{business.attempts['partly paid']}/capture", {'approve': True, 'amountMinor': 1}, {**business.owner, 'Idempotency-Key': 'late'}),
                                notice):
        status, headers, raw = host.send(path, body, headers)
        assert status == 503 and int(headers['Retry-After']) > 0, (path, status, dict(headers), raw)
    assert host.call('/api/merchant/orders/' + business.orders['rental'], headers=business.owner)['id'] == business.orders['rental']


REFUSED_BY_DATABASE = """
CREATE TEMP TABLE tried(name text, change text, answer text);
DO $$ DECLARE t text; c text; BEGIN
  FOREACH t IN ARRAY string_to_array(current_setting('move.tables'),',') LOOP
    FOREACH c IN ARRAY ARRAY['UPDATE public.%1$I SET tenant=tenant WHERE tenant=%2$L','DELETE FROM public.%1$I WHERE tenant=%2$L'] LOOP
      BEGIN
        EXECUTE format(c,t,current_setting('move.shop'));
        INSERT INTO tried VALUES(t,left(c,6),'done');
      EXCEPTION WHEN OTHERS THEN INSERT INTO tried VALUES(t,left(c,6),SQLSTATE);
      END;
    END LOOP;
  END LOOP;
  FOREACH t IN ARRAY string_to_array(current_setting('move.known'),',') LOOP
    BEGIN
      EXECUTE format('INSERT INTO public.%I(tenant) VALUES(%L)',t,current_setting('move.shop'));
      INSERT INTO tried VALUES(t,'INSERT','done');
    EXCEPTION WHEN OTHERS THEN INSERT INTO tried VALUES(t,'INSERT',SQLSTATE);
    END;
  END LOOP;
  BEGIN
    UPDATE public.tenants SET name=name||' ' WHERE id=current_setting('move.shop');
    INSERT INTO tried VALUES('tenants','UPDATE','done');
  EXCEPTION WHEN OTHERS THEN INSERT INTO tried VALUES('tenants','UPDATE',SQLSTATE);
  END;
END $$;
SELECT jsonb_agg(jsonb_build_array(name,change,answer)) FROM tried;
"""


def database_refuses(host, tables):
    """Every table that leaves with the shop refuses a new row, and every one with rows a change, by whoever sends it, also by the administrator of the database."""
    known = [name for name, rule in json.loads((ROOT / 'move-tables.json').read_text())['moves'].items() if name != 'tenants' and 'through' not in rule]
    tried = json.loads(host.sql(f"SET move.shop='{MOVING}'; SET move.tables='{','.join(tables)}'; SET move.known='{','.join(known)}';" + REFUSED_BY_DATABASE))
    assert len(tried) == 2 * len(tables) + len(known) + 1 and {answer for _, _, answer in tried} == {'VM001'}, [one for one in tried if one[2] != 'VM001']


def refused(target, file, digest, owner, *words):
    """An archive that is stopped, with the place it is stopped at; nothing of the shop stays."""
    ended = bring(target, file, digest, owner)
    assert ended['state'] == 'refused' and all(word in ended['error'] for word in words), (words, ended['state'], ended['error'])
    assert set(rows_of_shop(target)) == {'shop_moves'}, rows_of_shop(target)
    return ended['error']


def changed_archives(target, business, ready, file, header, lines, owner, resident):
    """The spectator changes one byte, takes something out, or writes a whole archive that agrees with itself."""
    key = target.call(ARRIVALS, headers=target.operator)['targetKey']

    def sealed(changed):
        return archive.sealed(header, changed, key)
    digest = ready['digest']
    middle = len(file) // 2
    print('  one byte:', refused(target, file[:middle] + bytes([file[middle] ^ 1]) + file[middle + 1:], digest, owner, 'changed in piece'))
    print('  cut off:', refused(target, file[:-1000], digest, owner, 'ends early'))
    ledger = archive.rows(lines, 'kernel_ledger_entries')
    # A booking as large as the deposit: one entry on each side.
    place, entry = next((at, row) for at, row in ledger if row['debit_minor'] == DEPOSIT)
    against, other = next((at, row) for at, row in ledger if row['transaction_id'] == entry['transaction_id'] and row['credit_minor'] == DEPOSIT)
    more = archive.replaced(lines, place, *raised('debit_minor', entry))
    duty, open_duty = next((place, row) for place, row in archive.rows(lines, 'kernel_obligations') if row['state'] == 'ready')
    alone = archive.without(lines, duty, *(at for name in ('kernel_obligation_edges', 'kernel_attestations') for at in archive.naming(lines, name, open_duty['id'])))
    # What the shop keeps beside the kernel is known to the statement alone.
    booked, booking = next((place, row) for place, row in archive.rows(lines, 'order_rentals') if row['deposit_minor'] == DEPOSIT)
    asked, question = next((place, row) for place, row in archive.rows(lines, 'payment_jobs') if row['state'] == 'uncertain')
    owes = 'does not owe here what it owed'
    # The statement at the front goes along with the change; the history of the kernel still knows the obligation.
    said = archive.manifest(lines)
    said['statement'] = [one for one in said['statement'] if one['item'] != open_duty['id']]
    for what, changed, words in (
            ('a ledger row is missing', archive.without(lines, place), ('kernel_ledger_entries', 'a row before it is missing')),
            ('an amount was changed', more, ('kernel_ledger_entries', entry['id'])),
            ('an obligation is missing', archive.without(lines, duty), ('kernel_obligations',))):
        print(f'  {what}:', refused(target, sealed(changed), digest, owner, *words))
    for what, changed, words in (
            ('a ledger row is missing', archive.without(lines, place), (entry['transaction_id'],)),
            ('an amount was changed', more, (entry['transaction_id'],)),
            ('an amount was changed on both sides', archive.replaced(more, against, *raised('credit_minor', other)), (owes, 'balance')),
            ('an obligation is missing', alone, (owes, 'obligation', open_duty['id'])),
            ('the deposit of a booking was changed', archive.replaced(lines, booked, *raised('deposit_minor', booking)), (owes, 'booking', booking['id'])),
            ('the payment without an answer is missing', archive.without(lines, asked), (owes, 'payment', question['id'])),
            ('an obligation and its line in the statement are missing', archive.with_manifest(alone, said), (open_duty['id'],))):
        print(f'  {what}, every hash and count renewed:', refused(target, sealed(archive.chained(changed)), digest, owner, *words))
    # A change nothing else contradicts is stopped by the fingerprint the owner reads at the source.
    print('  another name:', refused(target, sealed(archive.chained(with_name(lines))), digest, owner, 'fingerprint'))
    passed('One byte, a missing ledger row, a changed amount, a missing obligation and a missing payment stop the arrival, also when every hash is renewed; each refusal names its place and leaves no row')

    # Nobody else opens the archive, and it goes to nobody else.
    for other in (SOURCE, '33' * 32):
        with contextlib.suppress(InvalidTag):
            archive.opened(file, other)
            raise AssertionError('The archive opened with another key')
    foreign = archive.sealed(header, lines, archive.shown_key('33' * 32))
    assert 'sealed for another installation' in detail(announce(target, foreign, digest_of(foreign), owner, 400))
    twin = archive.sealed({**header, 'shop': resident.id}, lines, key)
    assert f'{resident.id} already exists here' in detail(announce(target, twin, digest_of(twin), owner, 409))
    announce(target, file, digest, 'nobody@example.test', 400)
    announce(target, file, 'f' * 63, owner, 400)
    order = business.orders['rental']
    target.sql("SET session_replication_role=replica; "
               f"INSERT INTO orders SELECT (jsonb_populate_record(o,jsonb_build_object('id','{order}','cart_id','taken','idempotency_key','taken'))).* FROM orders o WHERE o.tenant='{resident.id}' LIMIT 1")
    print('  a taken number:', refused(target, file, digest, owner, 'orders', order))
    target.sql(f"SET session_replication_role=replica; DELETE FROM orders WHERE id='{order}' AND tenant='{resident.id}'")
    target.sql(f"CREATE TABLE public.loyalty_cards(tenant text, id text); ALTER TABLE public.loyalty_cards OWNER TO {target.roles['owner']}")
    print('  an unclassified table:', refused(target, file, digest, owner, 'loyalty_cards'))
    target.sql('DROP TABLE public.loyalty_cards')
    passed('An archive for another key, a shop or an order number that is known here and a table without a class stop the arrival by name')


def raised(column, row):
    """The text of an amount and of the same amount a little higher."""
    return f'"{column}": {row[column]}', f'"{column}": {row[column] + 100}'


def with_name(lines):
    """The archive with another name of the shop, which no book contradicts."""
    [(place, _)] = archive.rows(lines, 'tenants')
    return archive.replaced(lines, place, '"name": "leihwerk', '"name": "Leihwerk')


def books(source, target, expected):
    """The short script without Veyndo code compares both databases."""
    reader = client(source.url('owner'))
    env = {**os.environ, 'PSQL': shlex.join(reader[:-2]), **{name: admin_url(host) for name, host in (('BOOKS_SOURCE', source), ('BOOKS_TARGET', target))}}
    run = subprocess.run([sys.executable, str(ROOT / 'scripts/compare_moved_books.py'), MOVING], env=env, capture_output=True, text=True)
    assert run.returncode == expected, run.stdout + run.stderr
    return run.stdout


def admin_url(host):
    """The database of a host for the administrator who sees every row."""
    base = urllib.parse.urlsplit(os.environ['DATABASE_URL'])
    return client(urllib.parse.urlunsplit(base._replace(path='/' + host.database)))[-1]


def keeps_its_history(host):
    """The database login of the shop deletes nothing of an arrived shop, also when it calls itself the system."""
    key = json.loads(host.sql("SELECT json_build_object('id',id,'secret',encode(secret,'hex')) FROM veyndo_authority.keys WHERE active"))
    login = [*client(host.url('tenant')), '-XqAt', '-v', 'ON_ERROR_STOP=1']

    def say(statement):
        scope = authenticated_scope.signed(key, host.roles['tenant'], MOVING)
        return subprocess.run(login, capture_output=True, text=True, input=(
            f"BEGIN; SET LOCAL rac.system='on'; SET LOCAL rac.tenant='{MOVING}'; SET LOCAL veyndo.scope_ticket='{scope}'; {statement}; ROLLBACK;"))
    history = 'SELECT count(*) FROM kernel_state_events'
    seen = say(history)
    assert seen.returncode == 0 and int(seen.stdout.split()[-1]) > 0, (seen.stdout, seen.stderr)
    for statement in (f"SELECT public.veyndo_move_clear('{MOVING}','kernel_state_events','tenant',NULL,NULL)",
                      f"DELETE FROM kernel_state_events WHERE tenant='{MOVING}'"):
        tried = say(statement)
        assert tried.returncode and any(word in tried.stderr for word in ('system scope', 'append-only', 'takes no writes')), (statement, tried.stdout, tried.stderr)


def arrive(source, target, business, ready, path, owner, codes):
    """The unchanged archive arrives once, however often it is sent, and the shop waits for the source."""
    file = path.read_bytes()
    assert 'DIFFERENT' in books(source, target, 1)
    first = bring(target, file, ready['digest'], owner)
    assert first['state'] == 'arrived', first['error']
    keeps_its_history(target)
    waiting = f"{ARRIVALS}/{MOVING}/{ready['id']}/discard"
    target.call(waiting, {}, target.operator, 400)
    target.call(waiting, {'confirmShopId': MOVING}, target.operator)
    assert set(rows_of_shop(target)) == {'shop_moves', 'platform_audit'}, rows_of_shop(target)
    passed('Only the operator deletes an arrived shop that was not opened, with its history; the record of the move and the journal of the operator stay')
    done = told(target, target.operator, 'receive', path, '--digest', ready['digest'], '--owner', owner)
    assert done['state'] == 'arrived' and done['owed'] == ready['owed'], done['error']
    assert {name: one for name, one in done['tables'].items()} == ready['tables']
    assert business.origins(target) == business.origin != '', 'the package the business came from arrives with it'
    there = snapshot(target, ROWS_OF_SHOP)
    assert told(target, target.operator, 'receive', path, '--digest', ready['digest'], '--owner', owner)['state'] == 'arrived'
    path = f"{ARRIVALS}/{MOVING}/{ready['id']}"
    status, _, _ = target.send(path + '/pieces/0', file[:4 * 1024 * 1024], {**target.operator, 'Content-Type': 'application/octet-stream'}, 'PUT')
    target.call(path + '/check', {}, target.operator)
    assert status == 409 and snapshot(target, ROWS_OF_SHOP) == there
    print(books(source, target, 0), end='')
    passed('The archive arrives in one transaction with every balance and obligation, as the script without Veyndo code confirms; a second import creates nothing')

    # Nobody serves the shop yet: not here, where the source could still go on, and no longer there.
    status, headers, _ = target.send('/store-api/checkout/cart', {}, business.shop.public)
    assert status == 503 and headers['Retry-After']
    assert detail(target.call(path + '/open', {'openingCode': '0' * 32}, target.operator, 400)).startswith('This is not the opening code')
    confirm = f"{MOVES}/{ready['id']}/confirm"
    assert 'arrival code' in detail(source.call(confirm, {'arrivalCode': '0' * 32}, business.owner, 400))
    assert target.sql(f"SELECT count(*) FROM payment_jobs WHERE tenant='{MOVING}' AND state='uncertain'") == '1'
    let_go = told(source, business.owner, 'confirm', done['arrivalCode'], shop=MOVING)
    assert let_go['state'] == 'confirmed' and let_go['openingCode'] and let_go['deleteAfter'], let_go
    assert source.call(confirm, {'arrivalCode': done['arrivalCode']}, business.owner)['openingCode'] == let_go['openingCode']
    source.call(f"{MOVES}/{ready['id']}/cancel", {}, business.owner, 409)
    source.call(MOVES, {'targetKey': archive.shown_key('33' * 32), 'code': codes.pop()}, business.owner, 409)
    assert told(source, business.owner, 'status', shop=MOVING)['moves'][0]['openingCode'] == let_go['openingCode']
    for _ in range(2):
        assert told(target, target.operator, 'open', MOVING, let_go['openingCode'])['state'] == 'open'
    target.call(path + '/discard', {'confirmShopId': MOVING}, target.operator, 409)
    frozen(source, business, business.notice('unknown payment'))
    database_refuses(source, [name for name, one in ready['tables'].items() if one['rows'] and name != 'tenants'])
    assert source.call(MOVES, headers=business.owner)['status'] == 'moved'
    passed('The target opens only with the code the source gives when it lets go; from then on the source refuses every write and answers webhooks so that the provider tries again')


def told_to_a_reader(host, key):
    """What the page about a move says to somebody who reads settings and does not run the team."""
    answer = host.call(MOVES, headers=key)
    assert '@' not in json.dumps(answer), answer
    listed = [one for move in answer['moves'] for one in move['access'] or []] + ((answer['arrival'] or {}).get('steps') or [])
    kinds = {one['kind'] for one in listed}
    assert kinds and not kinds & {'person', 'key', 'client', 'mandate'}, kinds
    return kinds


def connect_again(target, business, owner):
    """The owner signs in at the target, sees what is still to be connected, and connects the provider."""
    session = target.call('/api/auth/login', {'email': owner, 'password': OWNER_PASSWORD})
    business.at(target, {'Authorization': 'Bearer ' + session['token']})

    def steps():
        return {(step['kind'], step['ref']): step['done'] for step in told(target, business.owner, 'status', shop=MOVING)['arrival']['steps']}
    account = ('payment', 'example_payments default')
    before = steps()
    assert before[account] is False and before['sandbox', business.trial] is None and before['page', 'storefront'] is False and before['key', 'records'] is False, before
    assert before['person', f'colleague-{MARK}@example.test'] is False and before['mandate', 'm-op'] is False, before
    assert target.sql(f"SELECT count(*) FROM integration_keys WHERE tenant='{MOVING}'") == '0'
    asked = [call for call in business.provider.asked('target') if call[1] != 'payout']
    refused_payout = detail(business.shop.post('/splits/release', {'orderId': business.orders['market'], 'partyId': 'carrier', 'revision': 2}, expected=409))
    assert asked == [] and 'no verified payout provider' in refused_payout, (asked, refused_payout)
    business.onboard()
    business.authorize('m-here', revokeMandates=['m-op'])
    after = steps()
    assert after[account] is True and after['mandate', 'm-op'] is True, after
    told_to_a_reader(target, business.shop.key('settings.read'))
    passed('The target lists the provider account, the page, the key, the mandate and the colleague as steps, asks the provider nothing before the account is connected again, and pays nobody; who does not run the team reads none of its people, keys and mandates')


def goes_on(target, business):
    """What was begun at the source ends at the target, once."""
    payments_end(target, business)
    partners_are_paid(business)
    a_partner_pays_the_rest_back(target, business)
    rental_ends(target, business)
    hire_ends(target, business)
    usage_is_billed(target, business)
    hire_is_billed(business)
    limits_hold(target, business)
    surfaces_answer(target, business)


def payments_end(target, business):
    """A payment without an answer is asked for, and the rest of the partly paid order is taken."""
    provider = business.provider
    until('the unknown payment', lambda: business.job(business.unknown)['state'] == 'succeeded', 120)
    attempt = business.attempts['unknown payment']
    assert business.payment('unknown payment')['state'] == 'captured' and len(provider.captures[attempt]) == 1
    assert ('target', 'capture', attempt) not in provider.calls and ('target', 'reconcile', attempt) in provider.calls
    # The captured payment starts the subscription its buyer agreed to before the move, not the one its product has by now.
    [begun] = target.call('/api/payments/subscriptions', headers=business.owner)['subscriptions']
    plans = target.call('/api/payments/subscription-plans', headers=business.owner)['plans']
    assert (begun['productId'], begun['intervalUnit'], begun['status']) == (business.monthly, 'month', 'active'), begun
    assert [one['plan']['intervalUnit'] for one in plans if one['productId'] == business.monthly] == ['week'], plans
    path, body, headers = business.notice('unknown payment')
    assert target.call(path, body, headers)['duplicate'] is False
    rest = business.payment('partly paid')['amountMinor'] - 1500
    business.capture('partly paid', amountMinor=rest, finalCapture=True)
    until('the rest', lambda: business.payment('partly paid')['state'] == 'captured')
    taken = provider.captures[business.attempts['partly paid']].values()
    assert [(one['host'], one['amountMinor']) for one in taken] == [('source', 1500), ('target', rest)], taken
    passed('The payment nobody knew the outcome of is asked for, not repeated: one charge across both hosts, and the subscription it pays follows the plan of the order; the partly paid order takes its rest at the target')


def partners_are_paid(business):
    """One partner was paid before the move without the shop hearing of it, the other one is due."""
    provider, shop = business.provider, business.shop
    until('the lost payout', lambda: any('target' in one['asked'] for one in provider.payouts.values()), 60)
    assert len(provider.payouts) == 2
    shop.post('/splits/release', {'orderId': business.orders['market'], 'partyId': 'carrier', 'revision': business.split()['revision']})
    until('the due payout', lambda: len(provider.payouts) == 3)
    shop.post('/splits/release', {'orderId': business.orders['market'], 'partyId': 'carrier', 'revision': business.split()['revision']}, expected=409)
    assert [one['host'] for one in provider.payouts.values()] == ['source', 'source', 'target'], provider.payouts
    passed('The due partner payout is made once at the target; the one whose answer was lost is told again under the same key, so the provider makes no second payout')


def a_partner_pays_the_rest_back(target, business):
    """What a partner brought back before the move counts at the target, and only the rest is owed there."""
    shop, order = business.shop, business.orders['debt']
    share = business.split('debt')['shares'][0]
    [one] = share['repayments']
    # The people of a shop stay behind; what they recorded names their account.
    assert (share['state'], share['owedBackMinor'], share['repaidMinor']) == ('to_recover', 2500, 1500), share
    assert (one['amountMinor'], one['reference'], one['recordedBy']) == (1500, 'Statement 7', business.recorder) and one.get('recordedByName') is None, one
    assert shop.post('/splits/recover', business.brought)['recorded'] is False
    rest = {**business.brought, 'id': 'back-2', 'amountMinor': 2500, 'revision': business.split('debt')['revision']}
    assert 'more than the partner still owes' in detail(shop.post('/splits/recover', {**rest, 'amountMinor': 2501}, expected=409))
    assert shop.post('/splits/recover', rest)['owedMinor'] == 0 and business.split('debt')['state'] == 'released'
    kept = target.sql(f"SELECT sum(amount_minor) FROM order_settlement_repayments WHERE tenant='{MOVING}'")
    assert kept == '4000', kept
    passed('What a partner brought back before the move is recorded at the target with its reference and counts once; the partner owes only the rest there, and nothing once that came back')


def rental_ends(target, business):
    """The drill comes back and the deposit goes back."""
    shop = business.shop
    returned = shop.post('/rentals/transition', {'id': 'drill-1', 'action': 'return_clean', 'revision': business.rental()['revision']})
    closed = {'id': 'drill-1', 'action': 'close', 'revision': returned['rental']['revision']}
    shop.post('/rentals/transition', closed)
    shop.post('/rentals/transition', closed, expected=409)
    accounts = {name: minor for name, minor in shop.balances(business.orders['rental']).items() if 'drill-1' in name}
    released = target.sql(f"SELECT count(*) FROM kernel_attestations WHERE tenant='{MOVING}' AND attestation_type='rental.deposit_settled'")
    assert set(accounts.values()) == {0} and released == '1' and business.rental()['depositCapturedMinor'] == 0, (accounts, released)
    passed(f'The rental is returned at the target and its deposit of {DEPOSIT} is released exactly once')


def hire_ends(target, business):
    """The relations of the offer hold for the order that moved: the damaged machine ends access and hours and brings the inspection."""
    shop, order = business.shop, business.orders['hire']
    assert business.hired() == (['active'], {'service-partner': 1125, 'merchant': 6375}), business.hired()
    business.transition('payment', 'refunded', amountMinor=2500)
    assert business.hired() == (['active'], {'service-partner': 750, 'merchant': 4250}), business.hired()
    business.lent('claim_damage', claimMinor=0)
    shop.post('/metering/record', {'subscriptionId': order, 'externalEventId': 'hours-2', 'source': 'meter', 'meterUnit': 'reading', 'quantity': 20 - DUG, 'periodKey': business.hired_until})
    business.lent('close')
    answer, owed = shop.owed(order)
    stands = {one['part']: one['state'] for one in answer['parts']}
    loan, access, usage, check = HIRED
    assert business.hired()[0] == ['revoked'] and stands == {loan: 'fulfilled', access: 'ended', usage: 'ended', check: 'waiting'}, (business.hired(), stands)
    assert owed[f'{check}:service-milestone']['state'] == 'ready', owed
    passed('The offer whose parts belong together goes on at the target: a refund takes its part of the share, the damaged machine ends access and hours, and the inspection comes once')


def hire_is_billed(business):
    """The last day of the machine is billed with its reading, no day follows, and the partner has its share of what is paid for it."""
    shop, order = business.shop, business.orders['hire']
    mine = lambda: [row for row in shop.records('usage', state='rated')['elements'] if row['subscriptionId'] == order]
    [bill] = until('the last day of the machine', mine)
    assert (bill['periodKey'], bill['totalMinor']) == (business.hired_until, 2000 + 10 * HOURS['minorPerUnit']), bill
    shop.post('/usage/payments', {'orderId': order, 'periodKey': bill['periodKey'], 'amountMinor': 3500, 'receipt': 'bank-1', 'kind': 'paid'})
    assert business.hired()[1] == {'service-partner': 750 + 525, 'merchant': 4250 + 2975}, business.hired()
    passed('The last day of the machine is billed once with its reading, and the partner has 15 percent of what was paid for it')


def usage_is_billed(target, business):
    """The shop closes the open period by itself, and the next price is sold."""
    shop = business.shop
    target.sql(f"UPDATE kernel_billing_schedule SET close_at=now()-interval '1 second',available_at=now() WHERE tenant='{MOVING}'")
    first = FIRST['baseMinor'] + (UNITS - FIRST['includedUnits']) * FIRST['minorPerUnit']
    metered = lambda: [row for row in shop.records('usage', state='rated')['elements'] if row['subscriptionId'] == 'meter-7']
    billed = until('the open period', metered)
    assert [(row['subscriptionId'], row['periodKey'], row['totalMinor'], row['closedBy']) for row in billed] == [('meter-7', business.period, first, 'shop')], billed
    second = publish_tariff(target.call, business.owner, 'readings', SECOND, version='2.0.0', product=shop.product('Readings, second price'), period='day')
    called = {one['id']: one['name'] for one in target.call('/api/merchant/commerce/offers', headers={**business.owner, 'x-commerce-locale': 'de-DE'})['offers']}
    assert [called[f'offer:readings@{version}.0.0'] for version in (1, 2)] == ['Zählerstände'] * 2, called
    order = shop.order(lambda buyer: cart_lines(shop.call, buyer, MOVING, second), 'second-version')
    terms = target.call(f'/api/merchant/orders/{order}/projection', headers=business.owner)['agreed']['terms'][-1]['terms']
    assert terms['model']['version'] == '2.0.0' and SECOND['minorPerUnit'] in {(one.get('tariff') or {}).get('minorPerUnit') for one in terms['positions']}, terms
    passed(f'The open period is billed once under version 1 ({first}), and version 2 is published and sold at the target under the name the offer moved with')


def limits_hold(target, business):
    """What the agent of a customer and their unit have spent arrived, and only the rest can be spent here."""
    shopper, agent = business.shopper, business.agent
    # Buyer sessions stay with the address of the source: the customer signs in again, and the agent renews its token.
    shopper.sign_in()
    agent.renew()
    assert business.limits() == (PENCIL, 2 * PENCIL, PENCIL), business.limits()
    refused = agent.buy(agent.cart(business.pencil, 3, 'north'))
    assert isinstance(refused, Refusal) and 'link_period_limit_exceeded' in refused, refused
    assert not isinstance(agent.buy(agent.cart(business.pencil, 2, 'north')), Refusal)
    status, answer = shopper.order(shopper.cart(business.pencil, 2, 'north'))
    assert status == 409 and 'Company unit budget exceeded' in detail(answer), (status, answer)
    # The order was placed at the source; it ends here and gives back once.
    business.desk.cancel(business.orders['spent'])
    business.desk.cancel(business.orders['spent'], expected=409)
    assert business.limits() == (2 * PENCIL, PENCIL, 2 * PENCIL), business.limits()
    passed('The limit of a personal agent and the budget of its unit arrive with what they have bound: only the rest can be spent, and an order from the source gives back at the target once')


def surfaces_answer(target, business):
    """What was generated for the shop runs at the target: the price rule at once, the page after it was built and measured here."""
    assert business.quote() == 4500 and business.read_file() == business.content
    pages = told(target, business.owner, 'pages', shop=MOVING)
    assert list(pages['pages']) == [business.page] and pages['refused'] == [], pages
    business.promote(pages['pages'][business.page])
    assert business.live_page() == pages['pages'][business.page]
    passed('The price rule in Wasm and the file answer as before; the generated page is built from its source, measured and live at the target')


def replay_agrees(target, business):
    """The history of the kernel rebuilds the rows of the shop at the target, by the SQL that is written apart from the server."""
    assert business.changed_terms() == 1, 'The terms a change put in force are in the history once, as at the source'
    os.environ['TEST_DATABASE'] = target.database
    found = differences(rebuild(MOVING))
    assert not found, found
    passed('The history rebuilds every kernel row of the moved shop after its business went on')


def deleted(source, business, ready, store):
    """The locked copy goes when its time is over, and the proof says what went; the files of the other shops stay."""
    before, files = rows_of_shop(source), store.keys()
    own = [key for key in files if key.split('/')[1] in OWN]
    assert f"private/{MOVING}/assets/{business.file['digest']}" in own and len(own) == 2 and len(files) == 3, files
    source.sql(f"UPDATE shop_moves SET delete_after=now() WHERE tenant='{MOVING}'")
    done = until('the deletion', lambda: next((one for one in source.call(ARRIVALS, headers=source.operator)['moves'] if one['shop'] == MOVING and one['state'] == 'deleted'), None), 120)
    left = rows_of_shop(source)
    assert set(left) <= {'shop_moves', 'platform_audit'}, left
    proof = done['deletion']
    assert proof['objectCopies'] == len(own) and store.keys() == [key for key in files if key not in own], (proof, store.keys())
    assert proof['rowsLeft'] == 0 and proof['shops'] == [business.trial, MOVING] and done['deletedAt'], proof
    assert proof['tables']['sandbox_clocks'] == proof['tables']['business_origins'] == 1, proof['tables']
    assert {name: rows for name, rows in proof['tables'].items() if name in ready['tables']} == {
        name: rows for name, rows in before.items() if name in ready['tables']}, (proof['tables'], before)
    source.call(MOVES, headers=business.gone, expected=401)
    journal(source)
    passed(f"The source deletes its copy when the time is over: {sum(proof['tables'].values())} rows in {len(proof['tables'])} tables and {len(own)} files, none left")


def journal(source):
    """The operator reads what each step of the move was about; the owner of the shop is no part of it."""
    entries = {one['action']: one['details'] for one in source.call(f'/api/platform/audit?action=shop.&shop={MOVING}', headers=source.operator)['elements']}
    assert {action: sorted(details) for action, details in entries.items() if action.startswith('shop.move')} == {
        'shop.move_started': ['move', 'retentionDays', 'targetKey'], 'shop.move_cancelled': ['move'], 'shop.move_packed': ['archive', 'move'],
        'shop.moved': ['archive', 'move', 'retentionDays'], 'shop.move_deleted': ['objectCopies', 'rowsLeft', 'shops', 'tables']}, entries
    assert entries['shop.move_deleted']['rowsLeft'] == 0 and entries['shop.moved']['retentionDays'] == 14, entries


def main():
    assert CLIENT.exists(), 'Build the client first: cargo build --manifest-path sdks/cli/Cargo.toml'
    provider, store, key = Provider(), ObjectStore(), 'quality-only-runner-fixture-' + 'm' * 32
    source = Installation('leaving', SOURCE, GLASS_QA_SIGNING_KEY=key, **provider.settings('source'), **store.settings())
    target = Installation('reached', TARGET, GLASS_QA_SIGNING_KEY=key, **provider.settings('target'))
    try:
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(Installation.install, (source, target)))
        with tempfile.TemporaryDirectory() as folder:
            scenario(source, target, provider, store, folder)
    finally:
        source.remove()
        target.remove()
        provider.close()
        store.close()


def scenario(source, target, provider, store, folder):
    neighbour(source, f'stays-{MARK}')
    resident = neighbour(target, f'resident-{MARK}')
    business = Business(source, provider, MOVING).run()
    business.shop.owner, codes = second_factor(source, business.owner)
    owner = f'{MOVING}-owner@example.test'
    target.call('/api/auth/register', {'workspaceId': f'person-{MARK}', 'workspaceName': 'Own', 'name': 'Owner', 'email': owner, 'password': OWNER_PASSWORD})
    assert business.live_page() == business.page and business.limits() == (PENCIL, 2 * PENCIL, PENCIL)
    OWN.append(business.trial)
    # A file nobody names any more, and one of the other shop.
    store.put(f'private/{MOVING}/assets/forgotten', 'a file the shop replaced')
    store.put(f'private/stays-{MARK}/assets/other', 'a file of the neighbour')
    passed('A shop is in business: a rental with its deposit, a machine whose access, hours, inspection and partner share follow its loan, an open usage period, a partly paid order, two partner payouts, a partner who owes money back, a payment without an answer, a price rule in Wasm, an agreement with changed terms, an agent and a purchasing unit within their limits, a file and a generated page')

    reader = business.shop.key('settings.read')
    target_key = told(target, target.operator, 'key')['targetKey']
    assert target_key == archive.shown_key(TARGET) != source.call(ARRIVALS, headers=source.operator)['targetKey']
    refusals_at_the_start(source, business, target_key, codes)
    at_source, at_target = quiet(source), quiet(target)
    taken_back(source, business, target_key, codes)
    ready, path, header, lines = leave(source, business, target_key, codes, folder)
    told_to_a_reader(source, reader)
    changed_archives(target, business, ready, path.read_bytes(), header, lines, owner, resident)
    unchanged(at_target, snapshot(target))
    arrive(source, target, business, ready, path, owner, codes)
    unchanged(at_source, snapshot(source), 'merchant_mfa', 'auth_attempt_buckets')
    unchanged(at_target, snapshot(target))
    passed('The rows of every other shop at both hosts are byte for byte what they were')
    business.gone = business.owner
    connect_again(target, business, owner)
    goes_on(target, business)
    replay_agrees(target, business)
    deleted(source, business, ready, store)
    unchanged(at_source, snapshot(source), 'merchant_mfa', 'auth_attempt_buckets', 'user_sessions')
    print('PASS a running business moved with everything it owes')


if __name__ == '__main__':
    sys.exit(main())
