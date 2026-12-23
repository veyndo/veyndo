"""An installation of its own for a suite: a database with restricted logins and enforced scopes, its own platform key, one server and the operator who runs it.

Two installations share nothing but the PostgreSQL server that holds both databases, so a suite can let a shop go from one to the other.
Every role and database has a unique name and is removed at the end; passwords are generated and never printed.
"""
import json
import os
import secrets
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

from testing.database import psql
from testing.runtime import ROOT, artifact_path, free_port, serve, stop

BINARY = str(ROOT / 'target/debug/veyndo')
# Settings of the surrounding run that would make two installations one, or send their visitors from loopback to a public address.
# A suite that wants shops with an address of their own states SHOP_DOMAIN_SUFFIX itself.
FOREIGN = ('SHOP_DOMAIN_SUFFIX', 'CANONICAL_DOMAIN', 'LEGACY_DOMAINS',
           'DATABASE_RUNTIME_URL', 'DATABASE_TENANT_URL', 'DATABASE_LISTENER_URL', 'DB_RLS_REQUIRED', 'DB_SCOPE_REQUIRED', 'DB_SCOPE_STAGED',
           'MERCHANT_TOKEN', 'PAYPAL_ACCOUNTS', 'OPENAI_API_KEY', 'ANTHROPIC_API_KEY', 'PLATFORM_ADMIN_EMAIL', 'PLATFORM_ADMIN_PASSWORD',
           'DB_SYSTEM_LOGIN', 'DB_TENANT_LOGIN', 'DB_RUNTIME_ROLE', 'DB_CONNECTOR_LOGIN', 'HOSTED_FRONTEND_ORIGIN', 'HOSTED_FRONTEND_KEY')


def container():
    return os.environ.get('TEST_DB_CONTAINER') or os.environ.get('DB_CONTAINER', 'veyndo-postgres-1')


def psql_run(text, database='postgres', role=None, check=True, **variables):
    """SQL as the administrator of the database server, or as one of its roles; the text stays out of the error message."""
    options = [part for name, value in variables.items() for part in ('-v', f'{name}={value}')]
    prefix = f'SET ROLE "{role}";' if role else ''
    run = subprocess.run(psql(container(), 'commerce', database, '-XqAt', '-v', 'ON_ERROR_STOP=1', *options),
                         input=prefix + text, capture_output=True, text=True)
    if check and run.returncode:
        raise AssertionError(run.stderr[-3000:])
    return run.stdout.strip() if check else run


class Refused(AssertionError):
    """An answer with another status than the caller expected."""


class Installation:
    """One host: `name` marks its database and its log, `key` is its platform key, `binary` the release it runs.

    `project` is the lock file of a host that installs fewer modules; without one it installs all of them."""

    project = None

    def __init__(self, name, key, binary=BINARY, **settings):
        self.name, self.binary, mark = name, binary, uuid.uuid4().hex[:10]
        self.database = f'{name}_{mark}'
        self.roles = {part: f'{name}_{part}_{mark}' for part in ('admin', 'owner', 'runtime', 'system', 'tenant', 'connector')}
        self.passwords = {part: secrets.token_hex(24) for part in ('owner', 'system', 'tenant', 'connector')}
        self.base = f'http://127.0.0.1:{free_port()}'
        self.server = self.log = self.operator = self.operator_login = None
        env = {k: v for k, v in os.environ.items() if k not in FOREIGN}
        self.env = {**env, 'APP_SERVICES': '{}', 'OLLAMA_URL': 'http://127.0.0.1:1', 'SEED_DEMO': 'false', 'ALLOW_BOOTSTRAP_AUTH': 'false',
                    'PROCESS_ROLE': 'all', 'DB_POOL_MAX': '6', 'DB_POOL_MIN': '0', 'PLATFORM_SECRET_KEY': key, 'BASE_URL': self.base,
                    'BIND_ADDR': self.base.removeprefix('http://'), 'RATE_LIMITS': 'observe', 'TENANT_CONCURRENCY': '16', **settings}

    def url(self, part):
        base = urllib.parse.urlsplit(os.environ['DATABASE_URL'])
        login = f'{self.roles[part]}:{self.passwords[part]}@{base.hostname}:{base.port}'
        return urllib.parse.urlunsplit(base._replace(netloc=login, path='/' + self.database))

    def sql(self, text, **variables):
        return psql_run(text, self.database, **variables)

    def install(self):
        """Roles, database, migrations, grants, enforced scopes and the operator, as the handbook sets a host up."""
        r, p = self.roles, self.passwords
        login = 'LOGIN NOSUPERUSER NOBYPASSRLS NOCREATEDB NOCREATEROLE'
        psql_run(f"""CREATE ROLE {r['admin']} NOLOGIN;
            CREATE ROLE {r['owner']} {login} PASSWORD '{p['owner']}';
            CREATE ROLE {r['runtime']} NOLOGIN NOSUPERUSER NOBYPASSRLS;
            CREATE ROLE {r['system']} {login} PASSWORD '{p['system']}' IN ROLE {r['runtime']};
            CREATE ROLE {r['tenant']} {login} NOINHERIT PASSWORD '{p['tenant']}';
            CREATE ROLE {r['connector']} {login} PASSWORD '{p['connector']}';
            GRANT {r['system']} TO {r['owner']} WITH ADMIN OPTION;
            CREATE DATABASE {self.database} OWNER {r['admin']};""")
        everyone = ','.join(r[part] for part in ('runtime', 'system', 'tenant', 'connector'))
        self.sql(f"""ALTER SCHEMA public OWNER TO {r['admin']};
            REVOKE CREATE ON SCHEMA public FROM PUBLIC;
            GRANT USAGE,CREATE ON SCHEMA public TO {r['owner']};
            GRANT USAGE ON SCHEMA public TO {everyone};
            REVOKE TEMPORARY ON DATABASE {self.database} FROM PUBLIC;
            GRANT CONNECT,CREATE,TEMPORARY ON DATABASE {self.database} TO {r['owner']};
            GRANT CONNECT ON DATABASE {self.database} TO {everyone};
            GRANT TEMPORARY ON DATABASE {self.database} TO {r['system']};
            CREATE EXTENSION pgcrypto; CREATE EXTENSION pg_trgm WITH SCHEMA public;""")
        self.job()
        self.job('--provision', DB_SYSTEM_LOGIN=r['system'], DB_TENANT_LOGIN=r['tenant'])
        self.start()
        operator = {'PLATFORM_ADMIN_EMAIL': f'{self.database}@example.test', 'PLATFORM_ADMIN_PASSWORD': secrets.token_urlsafe(27),
                    'PLATFORM_ADMIN_NAME': 'Synthetic Operator'}
        self.job('--provision', **operator)
        self.operator_login = {'email': operator['PLATFORM_ADMIN_EMAIL'], 'password': operator['PLATFORM_ADMIN_PASSWORD']}
        session = self.call('/api/auth/login', self.operator_login)
        self.operator = {'Authorization': 'Bearer ' + session['token']}
        return self

    def job_env(self, **extra):
        """The environment of a setup job, which alone gets the login that owns the tables."""
        return {**self.env, 'BOOTSTRAP_MODE': 'migrate', 'DATABASE_URL': self.url('owner'), 'DB_RUNTIME_ROLE': self.roles['runtime'],
                'DB_CONNECTOR_LOGIN': self.roles['connector'], **extra}

    def job(self, *arguments, **extra):
        selected = ['--serve-project', str(self.project)] if self.project else []
        run = subprocess.run([str(self.binary), *selected, *arguments], cwd=ROOT, env=self.job_env(**extra), capture_output=True, text=True, timeout=300)
        output = run.stdout + run.stderr
        assert not any(secret in output for secret in self.passwords.values()), 'A password reached the job output'
        assert run.returncode == 0, (arguments, output[-3000:])
        return output

    def start(self, **extra):
        self.log = self.log or artifact_path(f'{self.name}-server.log').open('w')
        env = {**self.env, 'BOOTSTRAP_MODE': 'serve', 'DATABASE_URL': self.url('system'), 'DATABASE_RUNTIME_URL': self.url('system'),
               'DATABASE_TENANT_URL': self.url('tenant'), 'DB_RLS_REQUIRED': 'true', 'DB_SCOPE_REQUIRED': 'true', **extra}
        self.server = serve(env, self.base, self.log, project_lock=self.project, binary=self.binary)

    def stop(self):
        if self.server:
            stop(self.server)
            self.server = None

    def remove(self):
        self.stop()
        if self.log:
            self.log.close()
        psql_run(f'DROP DATABASE IF EXISTS "{self.database}" WITH (FORCE);', check=False)
        for role in reversed(self.roles.values()):
            psql_run(f'DROP ROLE IF EXISTS {role};', check=False)

    def send(self, path, body=None, headers=None, method=None):
        """`(status, headers, bytes)` of one request; `body` is JSON unless it is bytes already."""
        raw = body if isinstance(body, bytes) or body is None else json.dumps(body).encode()
        request = urllib.request.Request(self.base + path, data=raw, method=method or ('GET' if body is None else 'POST'),
                                         headers={'Content-Type': 'application/json', **(headers or {})})
        try:
            with urllib.request.urlopen(request, timeout=60) as answer:
                return answer.status, answer.headers, answer.read()
        except urllib.error.HTTPError as error:
            return error.code, error.headers, error.read()

    def call(self, path, body=None, headers=None, expected=200, method=None):
        status, _, raw = self.send(path, body, headers, method)
        try:
            value = json.loads(raw)
        except json.JSONDecodeError:
            value = {'text': raw.decode(errors='replace')}
        if status != expected:
            raise Refused(self.name, path, status, expected, value)
        return value


def detail(answer):
    """The sentence a refusal gives."""
    return answer['errors'][0]['detail']


def until(what, probe, seconds=60):
    """The first true answer of `probe`; fails with the last one."""
    deadline = time.monotonic() + seconds
    while True:
        found = probe()
        if found:
            return found
        if time.monotonic() > deadline:
            raise AssertionError((what, found))
        time.sleep(.15)
