#!/usr/bin/env python3
"""From a Glass proposal to the published page in a real browser, with a person's edits in between (synthetic model).

Starts its own server and a local model fixture on a scratch database, releases one measured Glass experience and runs
`frontend/tests/browser/glass-proposal.spec.ts`: the merchant picks a region of the generated page, sends the request to
the designer, changes the heading while the proposal waits, applies it, decides one real conflict and publishes. The
suite then compares the stored live page with what the browser saw. Needs Docker with `node:24-bookworm-slim`.
"""
import json
import os
from pathlib import Path
import secrets
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT / "scripts/testing"))

from eis_contract_suite import DTC_BLUEPRINT, create_temp_db, drop_temp_db, http_req, run_cmd  # noqa: E402
from glass_browser_suite import create_browser_tenant, start_patiently  # noqa: E402
from testing.app_approval import consent  # noqa: E402
from testing.runtime import browser_driver, require_fresh_binary, stop  # noqa: E402

LANGUAGE = "en-GB"
HEADING, STORY = "Heading from the start", "Paragraph from the start"
# The requests the merchant makes, with the section the model answers each of them with.
ANSWERS = {
    # Only the paragraph changes; the heading comes back as the model read it.
    "Make the paragraph calmer": {"heading": HEADING, "story": "A calmer paragraph from the AI"},
    # Paragraph and heading change; the person changes the heading, too.
    "Make the heading bolder": {"heading": "Bold heading from the AI", "story": "A bolder paragraph from the AI"},
}
answered = []


def hero(heading: str, story: str) -> dict:
    return {"id": "hero", "kind": "hero", "text": {LANGUAGE: heading}, "rich": {LANGUAGE: [{"type": "paragraph", "text": story}]}}


class Model(BaseHTTPRequestHandler):
    """Local Ollama-wire fixture: answers a design request with the section it names, everything else visibly not at all."""

    def log_message(self, *_):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.path == "/api/embed":
            return self.reply({"embeddings": [[1.0] + [0.0] * 1023 for _ in body["input"]]})
        prompt = " ".join(str(message.get("content", "")) for message in body.get("messages", []))
        asked = next((text for text in ANSWERS if text in prompt), None)
        if not asked:
            return self.reply({"error": "the fixture answers only the two requests of this journey"}, 503)
        answered.append(asked)
        content = json.dumps({"blocks": [hero(**ANSWERS[asked])]})
        other = json.dumps({"blocks": [hero(HEADING, "Another paragraph from the AI")]})
        variants = [{"summary": summary, "content_json": blocks, "theme_json": "{}"} for summary, blocks in ((asked, content), ("Other", other))]
        self.reply({"message": {"role": "assistant", "content": json.dumps({"interpretation": asked, "variants": variants})}, "done": True, "done_reason": "stop"})

    def reply(self, value: dict, status: int = 200):
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(value).encode())


def release_experience(base: str, shop: dict) -> str:
    """Builds the merchant surface, has it measured and puts it live, the way a merchant does."""
    headers = {"Authorization": f"Bearer {shop['token']}", "x-tenant": shop["id"]}
    glass = "/api/merchant/commerce/glass"
    wish = {"role": "builder", "modelLockId": shop["modelId"], "brandName": "Merge Studio", "directionId": "editorial", "surface": "admin", "locale": "en"}
    built = http_req(base, f"{glass}/runs", wish, headers=headers, expected=200)[1]
    run_cmd([sys.executable, str(ROOT / "scripts/glass_qa_runner.py"), "--base", base, "--tenant", shop["id"]])
    measured = http_req(base, f"{glass}/runs/{built['run']['id']}", headers=headers, expected=200)[1]
    assert measured["promotion"]["allowed"] is True, measured
    digest = measured["run"]["candidateDigest"]
    http_req(base, f"{glass}/promote", {"role": "operator", "surface": "admin", "expectedActiveDigest": None, "candidateDigest": digest}, headers=headers, expected=200)
    return digest


def main() -> int:
    require_fresh_binary()
    assert (ROOT / "frontend/dist/index.html").exists(), "frontend/dist/index.html missing; run npm --prefix frontend run build"
    node, browser_module = browser_driver()
    os.environ["GLASS_QA_SIGNING_KEY"] = secrets.token_hex(32)
    model = ThreadingHTTPServer(("127.0.0.1", 0), Model)
    threading.Thread(target=model.serve_forever, daemon=True).start()
    os.environ["OLLAMA_URL"] = f"http://127.0.0.1:{model.server_port}"
    db_name, scratch_url, _, admin_url, psql_bin = create_temp_db(os.environ["DATABASE_URL"], prefix="veyndo_glass_proposal")
    proc = log_handle = None
    try:
        run_cmd([str(ROOT / "target/debug/veyndo")], env={**os.environ, "DATABASE_URL": scratch_url, "BOOTSTRAP_MODE": "migrate"})
        proc, base, _, log_handle = start_patiently(scratch_url)
        shop = create_browser_tenant(base, "glassmerge", {
            "pools": [{"id": "pool-dtc", "owner": "merchant", "kind": "stock", "resourceId": "sku-dtc-1", "rev": 1, "capacity": 20, "unit": "unit"}],
            "blueprints": [{**DTC_BLUEPRINT, "modelId": "dtc-glass-store", "version": "1.0.0"}],
            "offers": [{"id": "offer-dtc", "modelLockId": "dtc-glass-store@1.0.0", "offerVersion": 1, "parameters": {"unitMinor": 2500, "currency": "EUR"}, "active": True}],
        })
        live = {"Authorization": f"Bearer {shop['token']}", "x-tenant": shop["id"]}
        http_req(base, "/api/apps", consent({"builtIn": "site_builder"}), headers=live, expected=200)
        page = {"channel": "default", "slug": "home", "title": {LANGUAGE: "Shop"}, "kind": "landing", "status": "published", "starts_at": None,
                "content": {"blocks": [hero(HEADING, STORY)]}, "theme": {}, "seo": None, "author": None, "category": None}
        http_req(base, "/api/apps/site_builder/actions/save_page", {"id": "home", "revision": 0, "fields": page}, headers=live, expected=200)
        release_experience(base, shop)

        with tempfile.TemporaryDirectory(prefix="veyndo_glass_proposal_") as folder:
            fixture, summary = Path(folder) / "fixture.json", Path(folder) / "summary.json"
            fixture.write_text(json.dumps({"base": base, "shop": shop, "answers": ANSWERS, "start": {"heading": HEADING, "story": STORY}, "summaryOut": str(summary)}), encoding="utf-8")
            env = {**os.environ, "GLASS_FIXTURE": str(fixture), "BROWSER_NODE": node, "BROWSER_MODULE": browser_module}
            run_cmd([node, str(ROOT / "frontend/tests/browser/glass-proposal.spec.ts")], env=env, capture=False)
            seen = json.loads(summary.read_text(encoding="utf-8"))

        # The database holds what the browser showed: the person's headings and the paragraphs of the AI.
        assert answered == list(ANSWERS), answered
        stored = http_req(base, "/api/apps/site_builder/actions/editor_pages", {"id": "home"}, headers=live, expected=200)[1]["elements"][0]
        block = stored["content"]["blocks"][0]
        assert block["text"][LANGUAGE] == seen["published"]["heading"] == seen["headings"][-1], (block, seen)
        assert block["rich"][LANGUAGE][0]["text"] == seen["published"]["story"] == ANSWERS["Make the heading bolder"]["story"], (block, seen)
        assert seen["afterFirst"] == {"heading": seen["headings"][0], "story": ANSWERS["Make the paragraph calmer"]["story"]}, seen
        print("PASS glass proposal journey:", json.dumps(seen))
        return 0
    finally:
        if proc is not None:
            stop(proc)
        if log_handle is not None:
            log_handle.close()
        model.shutdown()
        drop_temp_db(psql_bin, admin_url, db_name)


if __name__ == "__main__":
    raise SystemExit(main())
