#!/usr/bin/env python3
"""Prepare private first-host configuration; no server purchase, SSH, deployment or secret logging."""

import argparse
import base64
import os
import pathlib
import re
import secrets
import urllib.parse

#: Keys a complete installation needs on both sides of an internal connection. The server names each missing one.
KEYS = {
    "PLATFORM_SECRET_KEY": lambda: secrets.token_hex(32),
    "GLASS_QA_SIGNING_KEY": lambda: secrets.token_hex(32),
    "CONNECTOR_GATEWAY_TOKEN": lambda: secrets.token_hex(32),
    "CONNECTOR_SECRET_KEY": lambda: base64.urlsafe_b64encode(secrets.token_bytes(32)).decode(),
}


def arguments():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--domain", help="public DNS name of a new installation")
    parser.add_argument("--admin-email", help="sign-in address of the first operator")
    parser.add_argument("--output", default="deploy/.env")
    parser.add_argument("--add-missing-keys", action="store_true",
                        help="Only append the installation keys an existing private file does not have yet")
    given = parser.parse_args()
    if given.add_missing_keys:
        if given.domain or given.admin_email:
            parser.error("--add-missing-keys changes nothing else, so it takes neither --domain nor --admin-email")
        return given
    given.domain = (given.domain or "").lower().strip()
    given.admin_email = (given.admin_email or "").lower().strip()
    labels = given.domain.split(".")
    if (
        not re.fullmatch(r"(?=.{1,253}$)[a-z0-9](?:[a-z0-9.-]*[a-z0-9])?", given.domain)
        or len(labels) < 2
        or any(not label or len(label) > 63 or label.startswith("-") or label.endswith("-") for label in labels)
    ):
        parser.error("--domain needs a public DNS hostname, without URL/path/port")
    if (
        given.admin_email.count("@") != 1
        or len(given.admin_email) > 254
        or any(c.isspace() or c in "'\"\\#$`" for c in given.admin_email)
    ):
        parser.error("--admin-email needs a valid operator email")
    return given


def configuration(domain, email):
    db, runtime, connector = (secrets.token_urlsafe(36) for _ in range(3))
    keys = "\n".join(f"{name}={generate()}" for name, generate in KEYS.items())

    def address(login, password):
        return f"postgres://{login}:{urllib.parse.quote(password, safe='')}@postgres:5432/commerce"

    return f"""# Private generated deployment configuration. Never commit or paste this file into logs.
COMMERCE_DOMAIN={domain}
DB_PASSWORD={db}
DB_RUNTIME_PASSWORD={runtime}
DB_CONNECTOR_PASSWORD={connector}
DATABASE_URL={address("commerce", db)}
DATABASE_RUNTIME_URL={address("veyndo_runtime_login", runtime)}
DATABASE_LISTENER_URL={address("veyndo_runtime_login", runtime)}
CONNECTOR_DATABASE_URL={address("veyndo_connectors", connector)}
DB_RLS_REQUIRED=true
DB_CLUSTER_CONNECTION_BUDGET=80
DB_MAX_PROCESSES=1
DB_POOLER_MODE=session
MERCHANT_TOKEN={secrets.token_urlsafe(48)}
# Keep these keys with your database backups: stored app secrets and signatures depend on them.
{keys}
COMMERCE_IMAGE_TAG=local
BOOTSTRAP_MODE=serve
SEED_DEMO=false
ALLOW_PUBLIC_SIGNUP=false
ALLOW_BOOTSTRAP_AUTH=false
PLATFORM_ADMIN_EMAIL={email}
PLATFORM_ADMIN_NAME=Platform operator
PLATFORM_ADMIN_PASSWORD={secrets.token_urlsafe(27)}
# Shop whose Email app sends account mail such as password links. Empty: the sign-in page says that recovery is off.
ACCOUNT_MAIL_SHOP=
# Host names of the mail servers the Email app may use, separated by commas.
EMAIL_SMTP_HOSTS=
OLLAMA_URL=http://your-private-model-host:11434
OLLAMA_MODEL=qwen3.6:35b
OPENAI_API_KEY=
ANTHROPIC_API_KEY=
APP_SERVICES={{}}
"""


def create(output, text):
    output.parent.mkdir(parents=True, exist_ok=True)
    try:
        descriptor = os.open(output, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    except FileExistsError:
        raise SystemExit("Refusing to overwrite an existing deployment configuration. "
                         "Use --add-missing-keys to complete one from an earlier release.")
    with os.fdopen(descriptor, "w") as file:
        file.write(text)


def add_missing_keys(output):
    """Completes a file from an earlier release. A key that is named but empty is a lost key, not a missing one."""
    if not output.is_file():
        raise SystemExit(f"{output} does not exist; prepare a new installation with --domain and --admin-email.")
    text = output.read_text()
    present = dict(line.split("=", 1) for line in text.splitlines() if "=" in line and not line.startswith("#"))
    empty = [name for name in KEYS if name in present and not present[name].strip()]
    if empty:
        raise SystemExit(f"{output} names {', '.join(empty)} without a value. Restore the value from your copy, or delete "
                         "the line if this installation never had one, then run this again.")
    missing = [name for name in KEYS if name not in present]
    os.chmod(output, 0o600)
    if missing:
        with output.open("a") as file:
            file.write(("" if text.endswith("\n") else "\n") + "".join(f"{name}={KEYS[name]()}\n" for name in missing))
    return missing


def main():
    given = arguments()
    output = pathlib.Path(given.output)
    if given.add_missing_keys:
        missing = add_missing_keys(output)
        print(f"Added {', '.join(missing)} to {output}." if missing else f"{output} already has every installation key.")
        return
    create(output, configuration(given.domain, given.admin_email))
    print(f"Private configuration saved to {output}, readable by you only. It holds the operator password and the keys of this "
          "installation; keep a copy with your database backups. Set inference and mail settings, deploy, then remove "
          "PLATFORM_ADMIN_PASSWORD after setup.")


if __name__ == "__main__":
    main()
