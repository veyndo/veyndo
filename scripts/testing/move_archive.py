"""Reads and writes the archive of a moving shop after docs/managed-hosting.md, apart from the Rust code that makes it.

A suite uses it as the spectator who changes one byte, takes a row out or writes a whole archive that agrees with itself.
"""
import hashlib
import json
import struct

from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PrivateKey, X25519PublicKey
from cryptography.hazmat.primitives.ciphers.aead import AESGCM
from cryptography.hazmat.primitives.kdf.hkdf import HKDF

FORMAT = 'veyndo-shop-move/1'
PIECE, TAG, LAST = 1024 * 1024, 16, 1 << 31


def _derived(salt, secret, info):
    return HKDF(algorithm=hashes.SHA256(), length=32, salt=salt, info=info).derive(secret)


def _raw(public):
    return public.public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)


def target_secret(platform_key):
    """The secret key of an installation, from its platform key in hexadecimal digits."""
    return X25519PrivateKey.from_private_bytes(_derived(b'veyndo', bytes.fromhex(platform_key), b'veyndo-shop-move/1 target'))


def shown_key(platform_key):
    """The public key as the operator hands it on."""
    key = _raw(target_secret(platform_key).public_key()).hex()
    return f'{key}-{hashlib.sha256(key.encode()).hexdigest()[:8]}'


def _cipher(shared, ephemeral, target):
    return AESGCM(_derived(ephemeral + target, shared, FORMAT.encode()))


def _nonce(index, last):
    return struct.pack('>Q', index) + bytes([0, 0, 0, int(last)])


def opened(file, platform_key):
    """The header and the lines of an archive; fails with `InvalidTag` when a byte of it was changed."""
    end = file.index(b'\n') + 1
    header, bound = json.loads(file[:end]), hashlib.sha256(file[:end]).digest()
    secret, ephemeral = target_secret(platform_key), bytes.fromhex(header['ephemeralKey'])
    cipher = _cipher(secret.exchange(X25519PublicKey.from_public_bytes(ephemeral)), ephemeral, _raw(secret.public_key()))
    text, at, index, last = b'', end, 0, False
    while not last:
        [marked] = struct.unpack('>I', file[at:at + 4])
        length, last = marked & ~LAST, bool(marked & LAST)
        text += cipher.decrypt(_nonce(index, last), file[at + 4:at + 4 + length], bound)
        at, index = at + 4 + length, index + 1
    assert at == len(file)
    return header, text.decode().splitlines()


def sealed(header, lines, target_key):
    """An archive with these lines for the installation whose public key is `target_key`; anybody who knows the key can make one."""
    target, secret = bytes.fromhex(target_key[:64]), X25519PrivateKey.generate()
    ephemeral = _raw(secret.public_key())
    first = (json.dumps({**header, 'targetKey': target.hex(), 'ephemeralKey': ephemeral.hex()}) + '\n').encode()
    cipher, bound = _cipher(secret.exchange(X25519PublicKey.from_public_bytes(target)), ephemeral, target), hashlib.sha256(first).digest()
    text = ''.join(line + '\n' for line in lines).encode()
    pieces = [text[i:i + PIECE] for i in range(0, len(text), PIECE)] or [b'']
    out = [first]
    for index, piece in enumerate(pieces):
        last = index == len(pieces) - 1
        box = cipher.encrypt(_nonce(index, last), piece, bound)
        out += [struct.pack('>I', len(box) | (LAST if last else 0)), box]
    return b''.join(out)


def chained(lines):
    """The same lines with every hash and every count computed again, so that the archive agrees with itself."""
    out, state, rows = [], b'', 0
    for line in lines:
        kind, _, rest = line.partition(' ')
        if kind == 'T':
            state, rows = hashlib.sha256(rest.encode()).digest(), 0
        elif kind == 'R':
            _, numbers, content = rest.split('\t', 2)
            state, rows = hashlib.sha256(state + content.encode()).digest(), rows + 1
            line = f'R {state.hex()}\t{numbers}\t{content}'
        elif kind == 'E':
            line = f'E {rows} {state.hex()}'
        out.append(line)
    return out


def rows(lines, table):
    """`[(position of the line, the row)]` of one table."""
    found, inside = [], False
    for place, line in enumerate(lines):
        if line.startswith('T '):
            inside = line == f'T {table}'
        elif inside and line.startswith('R '):
            found.append((place, json.loads(line.split('\t', 2)[2])['row']))
    return found


def without(lines, *places):
    return [line for place, line in enumerate(lines) if place not in places]


def naming(lines, table, value):
    """The places of the rows of a table that hold the value in any column."""
    return [place for place, row in rows(lines, table) if value in row.values()]


def replaced(lines, place, old, new):
    """The row at `place` with one piece of its text exchanged."""
    assert lines[place].count(old) == 1, (old, lines[place])
    return [*lines[:place], lines[place].replace(old, new), *lines[place + 1:]]


def manifest(lines):
    return json.loads(lines[0][2:])


def with_manifest(lines, value):
    return ['M ' + json.dumps(value), *lines[1:]]
