#!/usr/bin/env python3
"""Checks a stored release manifest against the live database, independently of the server.

It reads the rows of the shop itself, builds the value of every unit as docs/model-digests.md states it, computes each
digest anew and names every unit that differs. It imports nothing from the server and asks it nothing.

    python3 scripts/release_manifest.py --shop <shop> [--manifest <id>] [--stored] [--take-back <release>~<n>] [--database-url postgresql://...]

Without `--manifest` it takes the newest one, which describes the live shop. `--stored` leaves the live rows out and checks
only what is kept: the history of manifests and the content of the units. The database role has to be allowed to read the
rows of the shop. Every difference is one line; the last line is a JSON report. The exit code is 1 when anything differs.
`--take-back` reads what a release that took another one back changed, from the stored manifests alone: it says what became of
every unit of the release that went back and names each other unit that changed with it, which none may.
"""
import argparse
import hashlib
import json
import re
import subprocess
import sys

from testing.database import client, psql, target
from testing.model_plans import digest

SIMULATED = re.compile(r'sim_[0-9a-f]{12}_')
LANGUAGES = ('en', 'de', 'fr', 'es')
MINE = "tenant=:'shop'"
# Kinds whose unit is one row: the id, the value and where they are stored.
ROWS = {
    'asset': ('id', "to_jsonb(r)-'tenant'-'content'-'created_at'", f'product_assets r WHERE {MINE}'),
    'sitemedia': ('id', "jsonb_build_object('id',id,'filename',filename,'mime',mime,'digest',digest)", f'page_media WHERE {MINE}'),
    'category': ('id', "to_jsonb(r)-'tenant'-'revision'", f'categories r WHERE {MINE}'),
    'document': ('id', "to_jsonb(r)-'tenant'-'revision'-'created_at'-'updated_at'-'domain'-'origin_kind'-'origin_id'-'origin_digest'",
                 f'knowledge_documents r WHERE {MINE} AND origin_kind IS NULL'),
    'settings-channel': ('channel_id', 'data', f'commerce_overrides WHERE {MINE}'),
    'experiment': ('id', "jsonb_build_object('design',data)",
                   f"intelligence_experiments WHERE {MINE} AND data->>'control' LIKE 'page:%' ORDER BY id LIMIT 100"),
    'rule': ('id', "jsonb_build_object('name',name,'condition',condition,'active',active)", f'commerce_rules WHERE {MINE}'),
    'promotion': ('id', 'data', f'commerce_promotions WHERE {MINE}'),
    'flow': ('id', 'data', f'commerce_flows WHERE {MINE}'),
    # Of a value that can name a person the record only says that there is one.
    'input': ('id', "CASE WHEN data->>'kind' IN ('mail','webhook','text') THEN jsonb_build_object('kind',data->'kind','valued',data->>'value' IS NOT NULL) ELSE data END",
              f'automation_inputs WHERE {MINE}'),
    'channel': ('id', 'data', f'sales_channels WHERE {MINE}'),
    # The contract states the version it was published with; one of another version says nothing about this one.
    'app': ('id', "jsonb_build_object('manifest',manifest,'active',active)||CASE WHEN contract->>'version'=version THEN jsonb_build_object('contract',contract) ELSE '{}' END",
            f'app_packages WHERE {MINE}'),
    'b2b-company': ('id', 'data', f'b2b_companies WHERE {MINE}'),
    'pool': ('resource_key', "jsonb_build_object('resourceKey',resource_key,'totalCapacity',total_capacity,'unit',unit)",
             f'capacity_pools WHERE {MINE}'),
    # The rules the shop registered itself; an app brings its own, and those of the host have no code here.
    'price-rule': ("port_id||'@'||version", "jsonb_build_object('name',port_id,'version',version,'digest',artifact_digest,'source',"
                   "coalesce(metadata->>'sourceWat',''),'unitSchema',unit_schema,'active',status='active')",
                   f"kernel_evaluator_registry WHERE {MINE} AND runtime_kind='wasm' AND port_id NOT LIKE 'app.%'"),
    'business': ("publisher||'/'||name", "jsonb_build_object('publisher',publisher,'name',name,'version',version,'digest',digest,'head',head::jsonb,"
                 "'signature',signature)", f'business_origins WHERE {MINE}'),
}
# What a composition is recognised by in the lock agreements are made on.
COMPOSED = "l.canonical_json#>'{definition,parameters,composedOf}' IS NOT NULL"


class Database:
    """Reads rows through the PostgreSQL client."""

    def __init__(self, shop, url=None):
        options = ('-X', '-qAt', '-v', 'ON_ERROR_STOP=1', '-v', f'shop={shop}')
        self.command = [*client(url), *options] if url else psql(*target(), *options)

    def rows(self, columns, source, **values):
        """The columns of each row as a list."""
        variables = [part for name, value in values.items() for part in ('-v', f'{name}={value}')]
        run = subprocess.run([*self.command, *variables], input=f'SELECT jsonb_build_array({columns})::text FROM {source};',
                             text=True, capture_output=True)
        if run.returncode:
            raise RuntimeError(run.stderr.strip())
        return [json.loads(line) for line in run.stdout.splitlines() if line]


def default_workflow():
    """The order workflow of a shop that stored none."""
    label = lambda *texts: dict(zip(LANGUAGES, texts))
    states = (('placed', False, label('Received', 'Eingegangen', 'Reçue', 'Recibido')),
              ('in_progress', False, label('In progress', 'In Bearbeitung', 'En cours', 'En proceso')),
              ('completed', True, label('Completed', 'Abgeschlossen', 'Terminée', 'Completado')),
              ('cancelled', True, label('Cancelled', 'Storniert', 'Annulée', 'Cancelado')))
    cancel = label('Cancel order', 'Bestellung stornieren', 'Annuler la commande', 'Cancelar pedido')
    edges = (('start', 'placed', 'in_progress', label('Start processing', 'Bearbeitung starten', 'Commencer le traitement', 'Iniciar gestión')),
             ('complete', 'in_progress', 'completed', label('Complete order', 'Bestellung abschließen', 'Terminer la commande', 'Completar pedido')),
             ('cancel_new', 'placed', 'cancelled', cancel), ('cancel_active', 'in_progress', 'cancelled', cancel))
    return {'sourceApp': None, 'states': [{'id': name, 'label': text, 'terminal': end} for name, end, text in states],
            'transitions': [{'id': name, 'from': start, 'to': end, 'label': text} for name, start, end, text in edges]}


def grouped(rows):
    """The second column of each row by its first, in the order the database gave."""
    found = {}
    for owner, value in rows:
        found.setdefault(owner, []).append(value)
    return found


def products(db):
    parts = {
        'translations': grouped(db.rows("product_id, jsonb_build_object('language_id',language_id,'name',name,'description',description)",
                                        f'product_translations WHERE {MINE} ORDER BY product_id, language_id')),
        'categoryIds': grouped(db.rows('product_id, category_id', f'product_categories WHERE {MINE} ORDER BY product_id, category_id')),
        'channelVisibility': grouped(db.rows("product_id, jsonb_build_object('id',channel_id,'visible',visible)",
                                             f'product_channel_visibility WHERE {MINE} ORDER BY product_id, channel_id')),
    }
    for product, value in db.rows("id, to_jsonb(r)-'tenant'-'stock'-'revision'-'content_revision'", f'products r WHERE {MINE}'):
        yield f'product:{product}', {**value, **{part: rows.get(product, []) for part, rows in parts.items()}}


def companies(db):
    """The company of the shop and of single channels, with the digest of the logo each one names."""
    logos = dict(db.rows('id, digest', f'company_logos WHERE {MINE}'))
    found = [('company', data) for _, data in db.rows('1, data', f'receipt_settings WHERE {MINE}')]
    found += [(f'company-channel:{channel}', data) for channel, data in db.rows('channel_id, data', f'company_overrides WHERE {MINE}')]
    for key, data in found:
        logo = data.get('logoId')
        yield key, {'data': data, **({'logoDigest': logos[logo]} if isinstance(logo, str) and logo else {})}


def app_records(db):
    """The records of an app that configure the shop; what customers or orders left behind is no unit."""
    fields = {}
    for app, manifest in db.rows('id, manifest', f'app_packages WHERE {MINE}'):
        submitted = {action.get('entity') for action in manifest.get('actions', []) if action.get('handler') == 'submit'}
        for entity in manifest.get('entities', []):
            extends = (entity.get('extends') or {}).get('object')
            if entity.get('operational') is not True and extends in (None, 'product', 'company') and entity['name'] not in submitted:
                fields[app, entity['name']] = [field['name'] for field in entity.get('fields', [])]
    for app, entity, record, values in db.rows('app, entity, id, fields', f'app_records WHERE {MINE}'):
        if (app, entity) in fields:
            yield f'appdata:{app}:{entity}:{record}', {'id': record, **{name: values.get(name) for name in fields[app, entity]}}


def purchasing(db):
    catalogs = grouped(db.rows('unit_id, product_id', f'b2b_catalog WHERE {MINE} ORDER BY unit_id, product_id'))
    for unit, company, parent, data in db.rows('id, company_id, parent_id, data', f'b2b_units WHERE {MINE}'):
        yield f'b2b-unit:{unit}', {'companyId': company, 'parentId': parent, 'data': data, 'catalogIds': catalogs.get(unit, [])}


def business(db):
    """The published models with their locks and the newest version of each offer. A lock that only the record of an
    order refers to describes that order, not the business."""
    models = {}
    for model, version, stored, definition in db.rows('model_id, version, compiled_digest, definition', f'business_model_definitions WHERE {MINE}'):
        models[model, version] = {'id': model, 'version': version, 'digest': stored, 'definition': definition, 'lock': None}
    for name, model, version, stored, lock, sold in db.rows(
            f"""l.id, l.model_id, l.version, l.digest, l.canonical_json, {COMPOSED} OR EXISTS (SELECT 1 FROM kernel_offers o
              WHERE o.tenant=l.tenant AND o.model_lock_id=l.id AND o.id<>'offer:'||l.id)""", f'kernel_model_locks l WHERE l.{MINE}'):
        if sold and (model, version) not in models:
            models[model, version] = {'id': model, 'version': version, 'digest': stored, 'definition': None, 'lock': None}
        if (model, version) in models:
            models[model, version]['lock'] = lock
    for (model, version), unit in models.items():
        yield f'model:{model}@{version}', unit
    newest = {}
    for offer, number, unit, sold in db.rows(
            f"""o.id, o.offer_version, jsonb_build_object('id',o.id,'version',o.offer_version,'modelLockId',o.model_lock_id,
              'digest',o.digest,'parameters',o.parameters,'active',o.active), o.id<>'offer:'||l.id OR {COMPOSED}""",
            f'kernel_offers o JOIN kernel_model_locks l ON l.tenant=o.tenant AND l.id=o.model_lock_id WHERE o.{MINE}'):
        if sold and number > newest.get(offer, (0,))[0]:
            newest[offer] = (number, unit)
    for offer, (_, unit) in newest.items():
        yield f'offer:{offer}', unit


def live_units(db):
    """Every unit of the live shop, read from its rows."""
    units = {}
    for kind, (name, value, source) in ROWS.items():
        units.update((f'{kind}:{unit}', data) for unit, data in db.rows(f'{name}, {value}', source))
    for read in (products, companies, app_records, purchasing, business):
        units.update(read(db))
    for key, table in (('settings', 'commerce_settings'), ('experience', 'experiences'), ('order-workflow', 'order_state_machines')):
        units.update((key, data) for _, data in db.rows('1, data', f'{table} WHERE {MINE}'))
    units.setdefault('order-workflow', default_workflow())
    return {key: value for key, value in units.items() if not (':' in key and SIMULATED.match(key.split(':', 1)[1]))}


def sha256(text):
    return hashlib.sha256(text.encode()).hexdigest()


def check(db, wanted=None, stored_only=False):
    """What differs in one manifest, by unit, with the facts of the check."""
    found = []
    differs = lambda unit, reason: found.append({'unit': unit, 'reason': reason})
    history = db.rows('id, position, digest, document', f'release_manifests WHERE {MINE} ORDER BY position')
    if not history:
        raise SystemExit('The shop has no release manifest yet')
    before = None
    for number, (name, position, stated, document) in enumerate(history, 1):
        parent = json.loads(document)['parent']
        if position != number or parent != (before and {'id': before[0], 'digest': before[1]}):
            differs(f'manifest {name}', 'does not follow the manifest before it')
        if sha256(document) != stated or digest(json.loads(document)) != stated:
            differs(f'manifest {name}', 'does not match its digest')
        before = (name, stated)
    chosen = next((row for row in history if row[0] == wanted), None) if wanted else history[-1]
    if not chosen:
        raise SystemExit(f'The shop has no manifest {wanted}')
    units = {unit['key']: unit for unit in json.loads(chosen[3])['units']}
    kept = {name: text for name, text in db.rows('digest, value', f'release_unit_values WHERE {MINE}')}
    for key, unit in units.items():
        if unit['kind'] != key.split(':', 1)[0]:
            differs(key, f'is listed as {unit["kind"]}')
        if unit['digest'] not in kept:
            differs(key, 'has no stored content')
        elif sha256(kept[unit['digest']]) != unit['digest'] or digest(json.loads(kept[unit['digest']])) != unit['digest']:
            differs(key, 'has stored content that does not match its digest')
    if not stored_only:
        live = live_units(db)
        for key in sorted({*units, *live}):
            if key not in live:
                differs(key, 'is in the manifest and not in the shop')
            elif key not in units:
                differs(key, 'is in the shop and not in the manifest')
            elif digest(live[key]) != units[key]['digest']:
                differs(key, 'differs from the manifest')
    return {'manifest': chosen[0], 'position': chosen[1], 'manifests': len(history), 'units': len(units), 'live': not stored_only, 'differences': found}


def taken_back(db, name):
    """What the release `name` made of the release it took back. The id says which one that was: `R~1` takes back `R`, `R~2` takes back `R~1`."""
    before, _, number = name.rpartition('~')
    if not before or not number.isdigit() or int(number) < 1:
        raise SystemExit(f'{name} names no release that took another one back')
    source = before if number == '1' else f'{before}~{int(number) - 1}'
    history = [(row[0], {unit['key']: unit['digest'] for unit in json.loads(row[1])['units']})
               for row in db.rows('id, document', f'release_manifests WHERE {MINE} ORDER BY position')]
    kept = {digest: json.loads(text) for digest, text in db.rows('digest, value', f'release_unit_values WHERE {MINE}')}

    def around(wanted):
        """The units before and after a release."""
        at = next((at for at, (release, _) in enumerate(history) if release == wanted), None)
        if not at:
            raise SystemExit(f'The shop has no manifest {wanted} that follows another one')
        return history[at - 1][1], history[at][1]

    def without(key, value):
        """What of a unit may not change beside a release that goes back: the settings may name another version of a model."""
        return {name: part for name, part in value.items() if (key, name) != ('settings', 'activeBusinessModels')}

    def same_offer(one, other):
        return all(kept[one][part] == kept[other][part] for part in ('modelLockId', 'parameters', 'active'))
    old, new = around(source)
    now, then = around(name)
    concerned = {key for key in {*old, *new} if old.get(key) != new.get(key)}
    apps = tuple(f"appdata:{key.removeprefix('app:')}:" for key in concerned if key.startswith('app:'))
    units, found = {}, []
    for key in sorted(concerned):
        if then.get(key) == old.get(key):
            units[key] = 'restored'
        elif then.get(key) == now.get(key):
            units[key] = 'stays'
        elif key not in old:
            units[key] = 'off'
        elif key.startswith('offer:') and key in then and same_offer(then[key], old[key]):
            units[key] = 'next offer'
        else:
            units[key] = 'decided'
    for key in sorted(key for key in {*now, *then} - concerned if now.get(key) != then.get(key)):
        settings = key == 'settings' and without(key, kept[now[key]]) == without(key, kept[then[key]])
        if not settings and not (apps and key.startswith(apps)):
            found.append({'unit': key, 'reason': f'changed with {name} and is no unit of {source}'})
    return {'manifest': name, 'takesBack': source, 'units': units, 'differences': found}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--shop', required=True)
    parser.add_argument('--manifest', help='the id of a release or of a recorded state; the newest one by default')
    parser.add_argument('--stored', action='store_true', help='check only what is stored, not the live rows')
    parser.add_argument('--take-back', metavar='RELEASE', help='check what this release made of the one it took back')
    parser.add_argument('--database-url', help='otherwise DATABASE_URL')
    options = parser.parse_args()
    db = Database(options.shop, options.database_url)
    report = taken_back(db, options.take_back) if options.take_back else check(db, options.manifest, options.stored)
    for difference in report['differences']:
        print(f"{difference['unit']} {difference['reason']}")
    print(json.dumps(report, ensure_ascii=False))
    return 1 if report['differences'] else 0


if __name__ == '__main__':
    sys.exit(main())
