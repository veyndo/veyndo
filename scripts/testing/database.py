"""PostgreSQL client commands and scratch databases for the suites, through the selected container or explicitly native tools."""
import os
from pathlib import Path
import subprocess
from urllib.parse import urlsplit, urlunsplit
import uuid

def psql(container,user,database,*options):
    native=os.environ.get('TEST_PSQL')
    if native:
        url=urlsplit(os.environ['DATABASE_URL'])
        return [native,'-h',url.hostname or '127.0.0.1','-p',str(url.port or 5432),'-U',user,'-d',database,*options]
    return ['docker','exec','-i',container,'psql','-U',user,'-d',database,*options]

def target():
    """`(container, user, database)` of the running suite, from the variables every harness sets."""
    url=urlsplit(os.environ['DATABASE_URL'])
    return os.environ.get('TEST_DB_CONTAINER',''),url.username or 'commerce',os.environ.get('TEST_DATABASE') or url.path[1:]

def client(url, tool='psql'):
    """`tool` (psql, pg_dump, pg_restore) connected to `url`, a database on the server of DATABASE_URL.

    `TEST_PSQL` selects native tools beside that executable. Otherwise the tool runs inside the
    container the runner names (`TEST_DB_CONTAINER`), so its version always matches the server and
    the host needs no PostgreSQL installation. Without either, the tool comes from PATH.
    """
    native, container = os.environ.get('TEST_PSQL'), os.environ.get('TEST_DB_CONTAINER')
    if native:
        return [str(Path(native).with_name(tool)), '-d', url]
    if not container:
        return [tool, '-d', url]
    target, server = urlsplit(url), urlsplit(os.environ['DATABASE_URL'])
    if (target.hostname, target.port) != (server.hostname, server.port):
        raise ValueError(f'{target.hostname}:{target.port} is not the server published by {container}')
    credentials = target.netloc.rpartition('@')[0]
    return ['docker', 'exec', '-i', container, tool, '-d', urlunsplit(target._replace(netloc=credentials + '@127.0.0.1:5432'))]


def _execute(url, sql, tool='psql', check=True):
    result = subprocess.run([*client(url, tool), '-X', '-qAt', '-v', 'ON_ERROR_STOP=1', '-c', sql], text=True, capture_output=True)
    if check and result.returncode:
        raise RuntimeError(f'psql failed ({result.returncode}): {sql[:120]}\n{result.stderr}')
    return result.stdout.strip()


def create_temp_db(base_url, prefix):
    """An empty database beside the given one: (name, url, server version, admin url, client tool)."""
    parsed = urlsplit(base_url)
    name = f'{prefix}_{uuid.uuid4().hex[:12]}'
    admin_url = urlunsplit(parsed._replace(path='/postgres'))
    version = _execute(admin_url, 'SELECT version();')
    assert 'PostgreSQL' in version and 'PGlite' not in version, version
    _execute(admin_url, f'CREATE DATABASE "{name}";')
    return name, urlunsplit(parsed._replace(path='/' + name)), version, admin_url, 'psql'


def drop_temp_db(tool, admin_url, name):
    """Remove a scratch database with its remaining sessions; a failed removal must not hide the suite's own error."""
    _execute(admin_url, f'DROP DATABASE IF EXISTS "{name}" WITH (FORCE);', tool, check=False)
