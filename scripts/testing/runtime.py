"""Owned synthetic server lifetime, child checks and loopback readiness for verification."""
from pathlib import Path
import os
import signal
import socket
import subprocess
import time
import urllib.request
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[2]


def artifact_path(name):
    """Keep concurrently repeated fixtures' logs and reports in their owned directory."""
    path = Path(os.environ.get('TEST_ARTIFACT_DIR', str(ROOT / 'artifacts'))) / name
    path.parent.mkdir(parents=True, exist_ok=True)
    return path


def free_port():
    """A loopback port nobody listens on, so two checkouts can run the same suite at once without reaching each other's server."""
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', 0))
        return probe.getsockname()[1]


RUST_SOURCES = ('src', 'components', 'crates', 'extensions/services', 'fixtures/demo')


def stale_binary(binary=None, roots=RUST_SOURCES):
    """The newest Rust, SQL or manifest source that is newer than the server binary, if any.

    JSON beside Rust sources counts too: tables such as `src/api_v1/routes.json` are compiled in with `include_str!`.

    The suites start the prebuilt `target/debug/veyndo`; they never compile it.
    """
    binary = Path(binary or ROOT / 'target/debug/veyndo')
    if not binary.exists():
        return binary
    built = binary.stat().st_mtime
    for root in roots:
        for path in (ROOT / root).rglob('*'):
            compiled = path.suffix in ('.rs', '.sql', '.toml') or (path.suffix == '.json' and 'src' in path.parts)
            if compiled and 'target' not in path.parts and path.stat().st_mtime > built:
                return path
    return None


def require_fresh_binary():
    """Refuse to verify an old build: run `cargo build --workspace --bins` first."""
    newer = stale_binary()
    if newer is not None:
        raise SystemExit(f'target/debug/veyndo is missing or older than {newer}; run cargo build --workspace --bins first')


def browser_driver():
    """The Node binary and the Playwright module that drive the browser suites."""
    node, module = os.environ.get('BROWSER_NODE'), os.environ.get('BROWSER_MODULE')
    if node and module:
        return node, module
    try:
        import playwright
    except ImportError:
        raise SystemExit('Browser suites need the pinned driver: python3 -m pip install -r scripts/testing/requirements.txt '
                         'and python3 -m playwright install chromium-headless-shell')
    driver = Path(playwright.__file__).parent / 'driver'
    return str(driver / 'node'), str(driver / 'package' / 'index.mjs')


def run(args, env):
    label = ' '.join(str(arg) for arg in args[:2])
    started = time.monotonic()
    print('START', label, flush=True)
    try:
        subprocess.run(args, cwd=ROOT, env=env, check=True)
    finally:
        print(f'ELAPSED {time.monotonic()-started:.2f}s: {label}', flush=True)


def stop(process):
    if process.poll() is None:
        process.send_signal(signal.SIGINT)
        try:
            process.wait(timeout=20)
        except subprocess.TimeoutExpired:
            process.terminate()
            process.wait(timeout=10)


READY_SECONDS = 60


def await_ready(process, probe, hint=''):
    """Waits for a server the caller started and returns its process.

    `probe` is the address of the server, whose `/health` is opened, or a call that raises `OSError` until the server
    answers. A process that stopped fails at once. A living one may still migrate and seed an empty database, which takes
    more than ten seconds on a busy machine; every suite gives it the same time.
    """
    def opened():
        urllib.request.urlopen(probe + "/health", timeout=1).close()

    ask = probe if callable(probe) else opened
    note = f"; {hint}" if hint else ""
    deadline = time.monotonic() + READY_SECONDS
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError(f"Synthetic verification server stopped during startup{note}")
        try:
            ask()
        except OSError:
            time.sleep(0.1)
            continue
        if process.poll() is not None:
            raise RuntimeError(f"Synthetic verification server exited before readiness{note}")
        return process
    raise RuntimeError(f"Synthetic verification server did not become ready within {READY_SECONDS} s{note}")


def serve(env, url, log, *, project_lock=None, binary=None):
    target=urlsplit(url)
    try:
        occupied=socket.create_connection((target.hostname,target.port or 80),timeout=.2)
    except OSError:
        pass
    else:
        occupied.close()
        raise RuntimeError("Synthetic verification port is already occupied; refusing to test another server")
    process = subprocess.Popen(
        [str(binary or ROOT / "target/debug/veyndo"), *(["--serve-project", project_lock] if project_lock else [])],
        cwd=ROOT,
        env=env,
        stdout=log,
        stderr=log,
    )
    try:
        return await_ready(process, url)
    except BaseException:
        stop(process)
        raise
