"""Runs a suite so that it and every process it starts reach this machine only; the kernel refuses any other address."""
import os
from pathlib import Path
import shutil
import socket
import sys

MARK = 'VEYNDO_SUITE_OFFLINE'
#: Loopback, local socket files (Docker, PostgreSQL) and nothing else. Names cannot be looked up either.
MACOS_PROFILE = '''(version 1)
(allow default)
(deny network-outbound)
(allow network-outbound (remote ip "localhost:*"))
(allow network-outbound (remote unix-socket))
(deny network-outbound (literal "/private/var/run/mDNSResponder"))
'''
#: Addresses of the documentation range: they belong to nobody, so a refusal cannot come from the other side.
OUTSIDE = (('192.0.2.1', 443), ('198.51.100.7', 80))


def command(arguments):
    """The command that repeats this process without access to other machines."""
    if sys.platform == 'darwin':
        return ['/usr/bin/sandbox-exec', '-p', MACOS_PROFILE, *arguments]
    if sys.platform.startswith('linux') and shutil.which('systemd-run') and shutil.which('setpriv'):
        # The filter needs the system manager; the suite itself continues as the calling user with the calling environment.
        keep = [f'{name}={os.environ[name]}' for name in ('PATH', 'HOME', 'LD_LIBRARY_PATH') if name in os.environ]
        root = [] if os.geteuid() == 0 else ['sudo', '--non-interactive', '--preserve-env']
        return [*root, 'systemd-run', '--quiet', '--scope', '--property=IPAddressDeny=any', '--property=IPAddressAllow=localhost',
                '--', 'setpriv', f'--reuid={os.getuid()}', f'--regid={os.getgid()}', '--init-groups', 'env', *keep, *arguments]
    raise SystemExit('This suite proves something only without access to other machines. It needs sandbox-exec (macOS) or systemd-run with setpriv (Linux).')


def refused(address):
    """Whether the kernel of this machine refuses to send before anything leaves it. A datagram tells at once; Linux lets a TCP connection run into its timeout."""
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as probe:
        try:
            probe.sendto(b'offline?', address)
        except PermissionError:
            return True
        except OSError:
            return False
    return False


def loopback_works():
    with socket.socket() as listener:
        listener.bind(('127.0.0.1', 0))
        listener.listen()
        with socket.create_connection(listener.getsockname(), timeout=3):
            return True


def enter():
    """Restarts the calling script without access to other machines, then proves that this holds."""
    if os.environ.get(MARK) != '1':
        environment = {**os.environ, MARK: '1'}
        arguments = command([sys.executable, *sys.argv])
        sys.stdout.flush()
        os.execvpe(arguments[0], arguments, environment)
    open_ways = [f'{host}:{port}' for host, port in OUTSIDE if not refused((host, port))]
    if open_ways:
        raise SystemExit(f'This machine does not refuse to send to other machines ({", ".join(open_ways)}); this suite would prove nothing')
    if not loopback_works():
        raise SystemExit('This machine cannot be reached either')
    print('PASS isolation: the kernel refuses to send to other machines, loopback works', flush=True)


if __name__ == '__main__':
    sys.argv[0] = str(Path(__file__).resolve())
    enter()
