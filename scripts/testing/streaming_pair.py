"""A disposable PostgreSQL primary with one streaming standby, in one container of its own or from native server tools."""
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile
import time
import uuid

CONFIG = """
listen_addresses = '{listen}'
port = {port}
unix_socket_directories = '{socket}'
wal_level = replica
max_wal_senders = 5
hot_standby = on
max_connections = 60
"""


def _free_port():
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', 0))
        return probe.getsockname()[1]


class StreamingPair:
    """Two server processes of one PostgreSQL version. With `TEST_DB_CONTAINER` (and no `TEST_PSQL`)
    they run inside one new container of that container's image, so neither a host installation nor
    a Docker network is needed; otherwise native tools beside `TEST_PSQL` or on PATH start them."""

    def __init__(self):
        self.container = None
        self.running = []

    def __enter__(self):
        try:
            self._start()
            return self
        except BaseException:
            self.__exit__()
            raise

    def __exit__(self, *_):
        for name in reversed(self.running):
            self._run('pg_ctl', '-D', f'{self.root}/{name}', '-m', 'immediate', 'stop', check=False)
        if self.container:
            subprocess.run(['docker', 'rm', '-f', '-v', self.container], capture_output=True, check=False)
        else:
            shutil.rmtree(self.root, ignore_errors=True)

    def _start(self):
        native, reference = os.environ.get('TEST_PSQL'), os.environ.get('TEST_DB_CONTAINER')
        self.tools = Path(native).parent if native else None
        if reference and not native:
            image = self._docker('inspect', '-f', '{{.Config.Image}}', reference)
            self.container, self.root = 'veyndo-streaming-pair-' + uuid.uuid4().hex[:12], '/tmp/pair'
            self._docker('run', '-d', '--name', self.container, '--user', 'postgres',
                         '-p', '127.0.0.1::5432', '-p', '127.0.0.1::5433', image, 'sleep', 'infinity')
            inside, listen, clients = {'primary': 5432, 'standby': 5433}, '*', 'all'
            self.ports = {name: int(self._docker('port', self.container, f'{port}/tcp').splitlines()[0].rsplit(':', 1)[1])
                          for name, port in inside.items()}
        else:
            self.root = tempfile.mkdtemp(prefix='veyndo_pair_')
            self.ports = inside = {'primary': _free_port(), 'standby': _free_port()}
            listen, clients = '127.0.0.1', '127.0.0.1/32'
        self.inside = inside
        self._shell(f'mkdir -p {self.root}/primary_socket {self.root}/standby_socket')
        self._run('initdb', '-D', f'{self.root}/primary', '-U', 'commerce', '--auth=trust', '--encoding=UTF8', '--locale=C')
        self._append('primary/postgresql.conf', CONFIG.format(listen=listen, port=inside['primary'], socket=f'{self.root}/primary_socket'))
        # Synthetic data on loopback-published ports only.
        self._append('primary/pg_hba.conf', f'\nhost replication all {clients} trust\nhost all all {clients} trust\n')
        self._launch('primary')
        self.sql('primary', 'CREATE DATABASE commerce;', database='postgres')

    def start_standby(self):
        """Copy the current primary and follow its WAL stream."""
        self._run('pg_basebackup', '-h', '127.0.0.1', '-p', str(self.inside['primary']), '-U', 'commerce',
                  '-D', f'{self.root}/standby', '-R', '-X', 'stream', '-c', 'fast')
        self._shell(f'chmod 700 {self.root}/standby')
        self._append('standby/postgresql.conf', f"\nport = {self.inside['standby']}\nunix_socket_directories = '{self.root}/standby_socket'\n")
        self._launch('standby')

    def url(self, name, user='commerce', password='', database='commerce'):
        """The connection URL of one server as seen from this host."""
        credentials = user + (':' + password if password else '')
        return f'postgres://{credentials}@127.0.0.1:{self.ports[name]}/{database}'

    def sql(self, name, statement, database='commerce'):
        return self._run('psql', '-h', '127.0.0.1', '-p', str(self.inside[name]), '-U', 'commerce', '-d', database,
                         '-X', '-qAt', '-v', 'ON_ERROR_STOP=1', stdin=statement + '\n')

    def _launch(self, name):
        try:
            self._run('pg_ctl', '-D', f'{self.root}/{name}', '-l', f'{self.root}/{name}.log', '-w', 'start')
        except RuntimeError as error:
            log = self._shell(f'tail -20 {self.root}/{name}.log', check=False)
            raise RuntimeError(f'{name} did not start: {error}\n{log}') from error
        self.running.append(name)

    def _append(self, relative, text):
        self._shell(f'cat >> {self.root}/{relative}', stdin=text)

    def _shell(self, script, **options):
        return self._execute(['sh', '-c', script], **options)

    def _run(self, tool, *arguments, **options):
        return self._execute([str(self.tools / tool) if self.tools else tool, *arguments], **options)

    def _execute(self, command, stdin='', check=True):
        if self.container:
            command = ['docker', 'exec', '-i', self.container, *command]
        # On macOS a postmaster without an explicit locale becomes multithreaded while it starts and refuses
        # to run ("Set the LC_ALL environment variable to a valid locale"). C exists on every system.
        # A server inherits this process's pipes, so output goes to files: communicate() would wait for it.
        with tempfile.TemporaryFile('w+') as out, tempfile.TemporaryFile('w+') as err:
            result = subprocess.run(command, input=stdin, text=True, stdout=out, stderr=err, env={**os.environ, 'LC_ALL': 'C'})
            out.seek(0)
            err.seek(0)
            output, problem = out.read(), err.read()
        if check and result.returncode:
            raise RuntimeError(f'{" ".join(command)[:200]} failed ({result.returncode}): {output[-500:]}{problem[-1500:]}')
        return output.strip()

    @staticmethod
    def _docker(*arguments):
        return subprocess.run(['docker', *arguments], text=True, capture_output=True, check=True).stdout.strip()


def wait_until(check, what, timeout=20.0):
    """The first truthy answer of `check`; errors while the servers settle count as not yet."""
    deadline, last = time.monotonic() + timeout, None
    while time.monotonic() < deadline:
        try:
            if answer := check():
                return answer
        except Exception as error:  # noqa: BLE001
            last = error
        time.sleep(0.2)
    raise AssertionError(f'Timed out waiting for {what}; last error: {last}')
