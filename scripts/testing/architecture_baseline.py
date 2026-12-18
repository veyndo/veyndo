"""Measure the local order commit and empty-process startup on disposable test instances."""
import argparse
import hashlib
import importlib.util
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import time
from urllib.request import urlopen
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parents[2]


def measure(module, binary, count):
    if urlparse(module.BASE).hostname != "127.0.0.1" or not os.getenv("PGDATABASE", "").endswith("_runs"):
        raise ValueError("Use a disposable local *_runs database and loopback HTTP endpoint")
    orders, startup, failures = [], [], 0
    original = module.req

    def timed(path, *args, **kwargs):
        if path != "/store-api/checkout/order" or kwargs.get("expected", 200) != 200:
            return original(path, *args, **kwargs)
        nonlocal failures
        start = time.perf_counter()
        try:
            receipt = original(path, *args, **kwargs)
            if not receipt.get("id"):
                raise ValueError("No order receipt")
            orders.append(round((time.perf_counter() - start) * 1000, 3))
            return receipt
        except Exception:
            failures += 1
            raise

    module.req = timed
    with tempfile.TemporaryDirectory() as work:
        subprocess.run([binary, "init", "empty"], cwd=work, check=True, stdout=subprocess.DEVNULL)
        for _ in range(count):
            start = time.perf_counter()
            child = subprocess.Popen([binary, "dev"], cwd=work, stdout=subprocess.PIPE,
                                     env={"BIND_ADDR": "127.0.0.1:0"}, text=True)
            try:
                base = child.stdout.readline().strip().split()[-1]
                with urlopen(base + "/health", timeout=10) as response:
                    if json.load(response) != {"status": "ok", "modules": []}:
                        raise ValueError("Unexpected empty process")
                startup.append(round((time.perf_counter() - start) * 1000, 3))
            finally:
                child.terminate()
                child.wait(timeout=10)
    for _ in range(count):
        module.main()
    if len(orders) < count:
        raise ValueError("Missing order samples")
    with binary.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    return dict(binarySha256=digest, binaryBytes=binary.stat().st_size,
                db=subprocess.check_output(["psql", "-Atc", "select version()"], text=True).strip(),
                fixtureSha256=hashlib.sha256(Path(module.__file__).read_bytes()).hexdigest(),
                emptyAppStartupMs=startup, medianStartupMs=statistics.median(startup),
                orderCommitMs=orders, failedOrderAttempts=failures,
                p95Ms=sorted(orders)[math.ceil(.95 * len(orders)) - 1])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/veyndo")
    parser.add_argument("--fixture", type=Path, default=ROOT / "scripts/modular_commerce_p03.py")
    parser.add_argument("--samples", type=int, default=20)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    spec = importlib.util.spec_from_file_location("suite", args.fixture)
    suite = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(suite)
    args.output.write_text(json.dumps(measure(suite, args.binary.resolve(), args.samples), indent=2) + "\n")
