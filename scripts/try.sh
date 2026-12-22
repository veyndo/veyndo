#!/usr/bin/env bash
# Start or stop the complete system on this machine: commerce with its workers, the connector service,
# the page builder and the page verifier. Nothing is offered without the keys this script generates.
set -euo pipefail
cd "$(dirname "$0")/.."
action="${1:-start}"
case "$action" in start|stop|status|logs) ;; *) echo 'Usage: ./scripts/try.sh [start|stop|status|logs]' >&2; exit 1;; esac
command -v docker >/dev/null || { echo 'Install Docker with Compose and start it first.' >&2; exit 1; }
env_file="${TRY_ENV_FILE:-.run/try.env}"
project="${TRY_PROJECT:-veyndo-try}"
compose=(docker compose --env-file deploy/images.conf --env-file "$env_file" -p "$project" -f compose.try.yaml)
keys=(DB_PASSWORD PLATFORM_SECRET_KEY CONNECTOR_SECRET_KEY CONNECTOR_GATEWAY_TOKEN GLASS_QA_SIGNING_KEY)
# Files with this line hold every key; an older file holds only DB_PASSWORD and is completed once.
complete='# Complete key set. Do not remove a line: stored secrets and signatures depend on these values.'

generate() {
  case "$1" in
    CONNECTOR_SECRET_KEY) openssl rand -base64 32 | tr '+/' '-_';;
    DB_PASSWORD) openssl rand -hex 24;;
    *) openssl rand -hex 32;;
  esac
}

value() { sed -n "s/^$1=//p" "$env_file" | tail -n 1; }

write_keys() {
  command -v openssl >/dev/null || { echo 'OpenSSL is required to generate the keys of this installation.' >&2; exit 1; }
  local draft
  mkdir -p "$(dirname "$env_file")"
  draft=$(mktemp "$env_file.XXXXXX")   # mktemp creates it readable by the owner only
  if [ -f "$env_file" ]; then cat "$env_file" > "$draft"; fi
  for key in "${keys[@]}"; do
    if ! grep -q "^$key=" "$draft"; then
      # The database already has a password when the file exists; a new one would lock this installation out.
      if [ -f "$env_file" ] && [ "$key" = DB_PASSWORD ]; then rm -f "$draft"; refuse_key "$key"; fi
      printf '%s=%s\n' "$key" "$(generate "$key")" >> "$draft"
    fi
  done
  printf '%s\n' "$complete" >> "$draft"
  mv "$draft" "$env_file"
}

refuse_key() {
  echo "$env_file has no $1. Restore the line from your copy of the file. A new value would make data of this installation unreadable, so none is generated." >&2
  exit 1
}

check_keys() {
  # A stopped Docker cannot say whether data exists, and new keys would lock existing data out.
  docker info >/dev/null 2>&1 || { echo 'Docker does not answer. Start it, then run this again.' >&2; exit 1; }
  # Data without its keys would start with a wrong database password and unreadable secrets.
  if [ ! -f "$env_file" ] && docker volume inspect "${project}_try-data" >/dev/null 2>&1; then
    echo "The data of this installation exists (volume ${project}_try-data), but its keys in $env_file do not. Restore that file from your copy, or choose another TRY_PROJECT for a new installation." >&2
    exit 1
  fi
  if [ ! -f "$env_file" ] || ! grep -qxF "$complete" "$env_file"; then write_keys; fi
  chmod 600 "$env_file"
  for key in "${keys[@]}"; do [ -n "$(value "$key")" ] || refuse_key "$key"; done
}

explain_failure() {
  echo >&2
  echo 'The system is not complete, so it is not reported as started:' >&2
  local service state health named=
  while IFS='|' read -r service state health; do
    if [ "$state" != running ] || { [ -n "$health" ] && [ "$health" != healthy ]; }; then
      echo "- $service is $state${health:+ ($health)}. Last lines of its log:" >&2
      named=1
      "${compose[@]}" logs --no-color --no-log-prefix --tail 8 "$service" 2>&1 | sed 's/^/    /' >&2
    fi
  done < <("${compose[@]}" ps --all --format '{{.Service}}|{{.State}}|{{.Health}}')
  if [ -z "$named" ]; then
    echo '- Not every part could be created. Docker names the reason above. When an image cannot be loaded, docs/first-tour.md shows how to build the images yourself.' >&2
  fi
  echo 'Read the complete logs with ./scripts/try.sh logs' >&2
}

if [ "$action" != start ] && [ ! -f "$env_file" ]; then
  echo "There is no installation here: $env_file does not exist." >&2
  exit 1
fi
case "$action" in
  stop)
    "${compose[@]}" stop
    echo 'Stopped. Local orders and account data remain in the named volume.';;
  status) "${compose[@]}" ps --all;;
  logs) "${compose[@]}" logs --no-color;;
  start)
    check_keys
    if ! "${compose[@]}" up -d --wait --wait-timeout "${TRY_WAIT_SECONDS:-300}"; then
      explain_failure
      exit 1
    fi
    echo "Open http://127.0.0.1:${TRY_PORT:-8788}/, then Studio → Create shop."
    echo 'Running: shop server with its workers, connected apps, page builder and page verifier.'
    echo "The keys of this installation are in $env_file, readable by you only. Keep a copy with your data."
    echo 'Synthetic local tour. No model download or provider keys. Payments are simulated.'
    echo 'Stop with ./scripts/try.sh stop; start again to keep your data.';;
esac
