#!/usr/bin/env python3
"""Runs or packages the read-only slow-query report deploy/sql/slow-queries.sql; development/operator tool only.

--northflank-cmd prints a one-line CMD override for the Northflank job `postgres-check` (postgres:17 image):
the SQL travels base64-encoded, so no shell quoting can alter it, and psql connects with the job's
linked addon URI. --container runs the same file against a local Docker PostgreSQL.
"""
import argparse
import base64
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
REPORT = ROOT / "deploy/sql/slow-queries.sql"


def northflank_command(uri_variable: str) -> str:
    encoded = base64.b64encode(REPORT.read_bytes()).decode()
    return f'sh -c \'echo {encoded} | base64 -d | psql "${uri_variable}" -X -q\''


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    target = parser.add_mutually_exclusive_group(required=True)
    target.add_argument("--northflank-cmd", action="store_true", help="print the postgres-check CMD override")
    target.add_argument("--container", help="run against this local Docker PostgreSQL container")
    parser.add_argument("--uri-variable", default="NF_POSTGRES_COMPATIBILITY_POSTGRES_URI",
                        help="environment variable holding the connection URI inside the job")
    parser.add_argument("--database", default="commerce")
    parser.add_argument("--user", default="commerce")
    args = parser.parse_args()
    if args.northflank_cmd:
        print(northflank_command(args.uri_variable))
        return 0
    return subprocess.run(
        ["docker", "exec", "-i", args.container, "psql", "-X", "-q", "-U", args.user, "-d", args.database],
        input=REPORT.read_bytes(), check=False,
    ).returncode


if __name__ == "__main__":
    sys.exit(main())
