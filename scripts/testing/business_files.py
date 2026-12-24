"""Reads, changes and signs the files of a business package apart from the Rust code, from what docs/business-package.md states.

Whoever has the files and a key can do the same, so a suite makes packages here that no server would export: with a changed unit, a field
no list releases, an address nobody named or the signature of another key.
"""
import base64
import copy
import json
import secrets
from pathlib import Path

from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

from .model_plans import digest, written

HEAD, SIGNATURE = 'business.json', 'signature.json'
FOLDERS = ('apps', 'flows', 'models', 'offers', 'pages', 'pools', 'price-rules', 'products', 'promotions', 'rules', 'surfaces')


def _lines(value):
    if isinstance(value, dict):
        return {name: _lines(item) for name, item in value.items()}
    if isinstance(value, list):
        return [_lines(item) for item in value]
    return {'$lines': value.split('\n')} if isinstance(value, str) and '\n' in value else value


def _text(value):
    if isinstance(value, dict):
        return '\n'.join(value['$lines']) if set(value) == {'$lines'} else {name: _text(item) for name, item in value.items()}
    return [_text(item) for item in value] if isinstance(value, list) else value


def file(value):
    """The one text a value has in a package."""
    return json.dumps(_lines(value), ensure_ascii=False, indent=2, sort_keys=True) + '\n'


def value(text):
    return _text(json.loads(text))


def read(folder):
    """The files of the package in a folder; a repository around it is no part of it."""
    folder = Path(folder)
    places = [folder / HEAD, folder / SIGNATURE, *(place for units in FOLDERS for place in sorted((folder / units).glob('*')))]
    return {str(place.relative_to(folder)): place.read_text() for place in places if place.is_file()}


class Publisher:
    """Somebody with a private key; an installation knows the public part only."""

    def __init__(self, name, key_id):
        self.name, self.key_id, self.seed = name, key_id, secrets.token_bytes(32)
        self.key = Ed25519PrivateKey.from_private_bytes(self.seed)
        self.public = base64.b64encode(self.key.public_key().public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)).decode()

    def sign(self, files):
        """The files with a valid signature of this publisher for exactly them."""
        stated = {'publisher': self.name, 'keyId': self.key_id, 'digest': digest(value(files[HEAD]))}
        message = written({'statement': f"veyndo-business-package/{value(files[HEAD])['format']}", **stated}).encode()
        return {**files, SIGNATURE: file({**stated, 'signature': base64.b64encode(self.key.sign(message)).decode()})}


def changed(files, unit, edit, **head):
    """The files with one unit edited and the head stating it: a package its publisher could have made, not yet signed."""
    files = {name: text for name, text in files.items() if name != SIGNATURE}
    top = {**value(files[HEAD]), **head}
    named = next(one for one in top['units'] if one['key'] == unit)
    content = copy.deepcopy(value(files[named['file']]))
    edit(content)
    named['digest'] = digest(content)
    return {**files, named['file']: file(content), HEAD: file(top)}


def unit(files, key):
    """The value of a unit of the package."""
    return value(files[next(one['file'] for one in value(files[HEAD])['units'] if one['key'] == key)])
