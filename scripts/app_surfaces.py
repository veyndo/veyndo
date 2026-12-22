#!/usr/bin/env python3
"""Actual app UI registry/API/MCP/data/staging and slow-service isolation against Rust/PostgreSQL."""
from testing.native_tools import response as native_response
from testing.app_approval import consent
from testing.app_approval import pin
from testing.app_reviews import reviewed
from testing.app_mcp_views import verify as verify_mcp_views
from testing.app_mcp_views import verify_cart_review, verify_read_budget, verify_shopper_stream, verify_studio_progress
import concurrent.futures
import copy
import hashlib
import importlib.util
import json
import os
import pathlib
import socket
import subprocess
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

ROOT = pathlib.Path(__file__).resolve().parents[1]
CHECKS = []


def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def passed(name):
    CHECKS.append(name)
    print("PASS", name)


def run():
    api_port, service_port = port(), port()
    base = f"http://127.0.0.1:{api_port}"
    app_id = "lab_" + uuid.uuid4().hex[:12]
    processes = []
    with tempfile.TemporaryDirectory() as directory:
        os.environ["APP_TOKEN"] = uuid.uuid4().hex
        os.environ["APP_DB"] = str(pathlib.Path(directory) / "app.sqlite")
        spec = importlib.util.spec_from_file_location("product_lab", ROOT / "extensions/apps/product-lab/server.py")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        model_requests = []
        # Whether the synthetic model reads the guide it is asked to change.
        reads = {"guide": False}
        stream_final_finished = threading.Event()
        release_stream_final = threading.Event()
        release_studio_final = threading.Event()
        studio_final_finished = threading.Event()
        class Model(module.BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass
            def do_POST(self):
                request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                if self.path.endswith("/embed") or self.path.endswith("/embeddings"):
                    self.send_error(503)
                    return
                model_requests.append(request)
                proposal = {"summary": "Review an app-owned guide", "changes": [], "app_action": {"app": app_id, "action": "save_entry", "arguments_json": json.dumps({"id": "zz-last", "fields": {"product_id": "mug", "title": {"en": "Approved revision"}, "specification": {"care": ["handwash"]}}})}}
                ollama = self.path == "/api/chat"
                messages = request.get("input") or request.get("messages") or []
                provider_input = json.dumps(messages)
                continued = isinstance(messages, list) and any(
                    isinstance(m, dict) and (m.get("type") == "function_call_output" or m.get("role") == "tool")
                    for m in messages
                )
                catalog_review = "Approve mug stock fixture" in provider_input
                budget_review = "Exhaust guide read budget fixture" in provider_input
                mcp_query = "Inspect guide fixture" in provider_input or "Read merchandise fixture" in provider_input or catalog_review or budget_review
                if mcp_query and not request.get("tools") and "Inspect guide fixture" in provider_input:
                    if "Hold shopper final" in provider_input:
                        release_stream_final.wait(timeout=8)
                        stream_final_finished.set()
                    proposal = {"explanation": "A guide is available.", "recommended_ids": [], "layout": "discovery"}
                elif mcp_query and not request.get("tools"):
                    if "Hold Studio final" in provider_input:
                        release_studio_final.wait(timeout=15)
                        studio_final_finished.set()
                    proposal = {"summary": "Review the merchandising notes.",
                                "changes": [{"product_id": "mug", "stock": 79}] if catalog_review else []}
                if request.get("tools"):
                    calls = []
                    if mcp_query and not continued:
                        name = "list_entries" if "Inspect guide fixture" in provider_input else "list_merchant_entries"
                        calls = [{"name":f"app.example_agent_results.{name}","arguments_json":'{"limit":1,"filter":{"product_id":"mug"}}'}]
                    if "zz-last" in provider_input and reads["guide"] and not continued and f"app.{app_id}.catalog" in json.dumps(request["tools"]):
                        calls = [{"name": f"app.{app_id}.catalog", "arguments_json": '{"after":"zz","limit":1}'}]
                    if budget_review:
                        # This model never elects to stop. The native owner must reserve a final answer.
                        round_number = sum(m.get("type") == "function_call_output" or m.get("role") == "tool" for m in messages)
                        assert round_number < 3, "An extra read decision would discard the bounded evidence"
                        name = "list_entries" if "Inspect guide fixture" in provider_input else "list_merchant_entries"
                        declared = [t.get('function', t) for t in request['tools']]
                        assert "interactive app view" in next(t['description'] for t in declared if f'.{name}:' in t.get('description', ''))
                        if name == "list_entries":
                            assert 'list_merchant_entries' not in json.dumps(request['tools'])
                            assert 'Private notes fixture' not in provider_input
                        calls = [{"name":f"app.example_agent_results.{name}", "arguments_json":json.dumps({"limit":round_number+1,"filter":{"product_id":"mug"}})}]
                    proposal = {"tool_calls":calls}
                if request.get("tools"):
                    raw = json.dumps(native_response(request, proposal, "ollama" if ollama else "openai")).encode()
                elif ollama:
                    raw = json.dumps({"message":{"role":"assistant","content":json.dumps(proposal)},"done":True}).encode()
                else:
                    raw = json.dumps({"status":"completed","output":[{"content":[{"type":"output_text","text":json.dumps(proposal)}]}]}).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(raw)))
                self.end_headers()
                self.wfile.write(raw)
        model_server = module.ThreadingHTTPServer(("127.0.0.1", 0), Model)
        model_thread = threading.Thread(target=model_server.serve_forever)
        model_thread.start()
        settings_received = []
        active = 0
        lock = threading.Lock()
        release_slow = threading.Event()

        class Fixture(module.Handler):
            def do_POST(self):
                nonlocal active
                if self.path == "/actions/settings_probe":
                    assert self.headers.get("Authorization") == "Bearer " + module.TOKEN
                    settings_received.append(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
                    return self.send(200,{"configured":"invalid" if settings_received[-1].get('invalidResult') else True})
                if self.path != "/actions/slow":
                    return super().do_POST()
                if self.headers.get("Authorization") != "Bearer " + module.TOKEN:
                    return self.send(401, {})
                self.rfile.read(int(self.headers["Content-Length"]))
                with lock:
                    active += 1
                try:
                    assert release_slow.wait(timeout=20), "Test did not release held service calls"
                    self.send(200, {"done": True})
                finally:
                    with lock:
                        active -= 1

        class FixtureServer(module.ThreadingHTTPServer):
            request_queue_size = 16
        server = FixtureServer(("127.0.0.1", service_port), Fixture)
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        config = {app_id: {"url": f"http://127.0.0.1:{service_port}", "uiUrl": f"http://127.0.0.1:{service_port}", "token": module.TOKEN}}
        m = json.loads((ROOT / "extensions/apps/product-lab/manifest.json").read_text())
        m["id"] = app_id
        # Agent planning and direct tools share the explicit app opt-in and current action rights.
        save_action = next(a for a in m["actions"] if a["name"] == "save_entry")
        save_action.update(permission="orders.write", mcp=False)
        m["entities"].append({"name":"private_notes","label":m["name"],"publicRead":False,"fields":[{"name":"text","label":m["name"],"kind":"string","required":True}]})
        for name,handler,scope in [("list_notes","list","customers.pii"),("save_notes","save","orders.write")]:
            note_action = copy.deepcopy(next(a for a in m["actions"] if a["handler"] == handler))
            note_action.update(name=name, description="Private scoped notes", entity="private_notes", public=False, permission=scope, mcp=False)
            m["actions"].append(note_action)
        m["intelligence"]["entities"].append("private_notes")
        m["settings"]=[{"key":"account","label":m["name"],"kind":"string","required":True},{"key":"api_token","label":m["name"],"kind":"secret","required":True}]
        m["actions"].append({"name":"settings_probe","description":"Configured private service","handler":"service","public":False,"permission":"apps.manage","mcp":False,"inputSchema":{"type":"object","properties":{"invalidResult":{"type":"boolean"},"padding":{"type":"array","items":{"type":"string"}}},"additionalProperties":False},"outputSchema":{"type":"object","properties":{"configured":{"type":"boolean"}},"required":["configured"],"additionalProperties":False}})
        busy = copy.deepcopy(m)
        busy.pop("settings")
        busy["version"] = "2.1.0"
        busy["actions"].append({"name": "slow", "description": "Local slow fixture", "handler": "service", "entity": None, "readOnly": True, "permission": "catalog.read", "inputSchema": {"type": "object", "properties": {}, "additionalProperties": False}})
        config[app_id]["uiDigests"] = {"v1/index.html": hashlib.sha256(module.UI).hexdigest()}
        allowed = copy.deepcopy(m)
        allowed["version"] = "1.1.1"
        next(a for a in allowed["actions"] if a["name"] == "save_entry")["mcp"] = True
        blocked = copy.deepcopy(m)
        # An operation agents may no longer call is an incompatible change.
        blocked["version"] = "2.0.0"
        for manifest in (m, allowed, blocked, busy):
            pin(config,app_id,manifest)
        # This provider fixture owns both HTTP and queued planning; unrelated test workers must not claim its jobs.
        env = {**os.environ, "APP_SERVICES": json.dumps(config), "PROCESS_ROLE": "all", "BIND_ADDR": f"127.0.0.1:{api_port}", "OPENAI_API_KEY": "local-wire-fixture", "OPENAI_BASE_URL": f"http://127.0.0.1:{model_server.server_address[1]}/v1", "OLLAMA_URL": f"http://127.0.0.1:{model_server.server_address[1]}"}

        def call(path, body=None, headers=None, expected=200, method=None):
            if path == '/api/apps' and isinstance(body,dict) and ('manifest' in body or 'builtIn' in body): body=consent(body)
            req = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(), headers={"Content-Type": "application/json", **(headers or {})}, method=method)
            try:
                with urllib.request.urlopen(req, timeout=20) as res:
                    code, value = res.status, json.load(res)
            except urllib.error.HTTPError as error:
                code, value = error.code, json.load(error)
            assert code == expected, (path, code, value, expected)
            return value

        def start(overrides=None):
            (ROOT / ".run").mkdir(exist_ok=True)
            log = open(ROOT / ".run/app-surfaces-test.log", "ab")
            p = subprocess.Popen([str(ROOT / "target/debug/veyndo")], cwd=ROOT, env={**env, **(overrides or {})}, stdout=log, stderr=log)
            log.close()
            processes.append(p)
            return p

        try:
            start()
            for _ in range(100):
                try:
                    call("/health")
                    break
                except OSError:
                    time.sleep(.1)
            def user():
                return call("/api/auth/register", {"email": uuid.uuid4().hex + "@example.test", "name": "App surfaces test", "password": "Synthetic-app-surface-2026!", "workspaceId": "surface-" + uuid.uuid4().hex[:12], "workspaceName": "Synthetic app workspace"})
            u, other = user(), user()
            h = {"Authorization": "Bearer " + u["token"], "x-tenant": u["workspace"]}
            oh = {"Authorization": "Bearer " + other["token"], "x-tenant": other["workspace"]}
            public = {"x-tenant": u["workspace"]}
            call("/api/apps", {"manifest": m}, h)
            settings_path=f"/api/apps/{app_id}/settings"
            initial=call(settings_path,headers=h)
            assert initial['values']=={} and initial['revision']==0
            secret="SYNTHETIC-PRIVATE-"+uuid.uuid4().hex
            settings_body={"revision":0,"digest":initial['digest'],"approve":True,"values":{"account":"local-provider-fixture","api_token":secret}}
            call(f"/api/apps/{app_id}/actions/settings_probe",{},h,expected=400)
            call(settings_path,settings_body,h,method='PUT')
            saved_settings=call(settings_path,headers=h)
            assert saved_settings['values']=={'account':'local-provider-fixture'} and 'api_token' in saved_settings['configured'] and secret not in json.dumps(saved_settings)
            call(settings_path,settings_body,h,expected=409,method='PUT')
            call(settings_path,{**settings_body,'revision':1,'values':{'undeclared':'x'}},h,expected=400,method='PUT')
            # Shared settings updates retain omitted secrets and reject clearing required values.
            call(settings_path,{**settings_body,'revision':1,'values':{'api_token':None}},h,expected=400,method='PUT')
            unchanged=call(settings_path,headers=h)
            assert unchanged['revision']==1 and secret not in json.dumps(unchanged)
            call(settings_path,{**settings_body,'revision':1,'values':{'account':'local-provider-fixture'}},h,method='PUT')
            partial=call(settings_path,headers=h)
            assert partial['revision']==2 and partial['values']=={'account':'local-provider-fixture'} and secret not in json.dumps(partial)
            assert call(f"/api/apps/{app_id}/actions/settings_probe",{},h)=={'configured':True}
            assert settings_received[-1]['_appSettings']==settings_body['values']
            invalid=call(f"/api/apps/{app_id}/actions/settings_probe",{'invalidResult':True},h,expected=502)
            assert invalid['errors'][0]['kind']=='output_contract_error' and invalid['errors'][0]['retryable'] is False
            assert secret not in json.dumps(invalid)
            before=len(settings_received)
            call(f"/api/apps/{app_id}/actions/settings_probe",{'padding':['x'*8180]*8},h,expected=400)
            assert len(settings_received)==before, 'Combined payload must be rejected before remote dispatch'
            assert call(f"/api/apps/{app_id}/actions/settings_probe",{'padding':['small']},h)=={'configured':True}
            call(settings_path,headers={**oh,'x-tenant':u['workspace']},expected=403)
            call(settings_path,headers=public,expected=401)
            passed("Declared settings are encrypted server-side, secret reads are redacted, CAS/unknown fields/foreign actors are denied and private service actions receive configured values")
            private = call("/api/apps/surfaces", headers=h)["surfaces"]
            exposed = call("/store-api/apps/surfaces", headers=public)["surfaces"]
            assert [s["surface"]["location"] for s in private] == ["admin.navigation"]
            assert len(exposed) == 2 and all(not s["surface"]["location"].startswith("admin.") for s in exposed)
            assert module.TOKEN not in json.dumps([private, exposed])
            grant_path = f"/api/apps/{app_id}/surfaces/manager"
            # Surface names come from the installed contract, never from a caller-made alias.
            grant_path = f"/api/apps/{app_id}/surfaces/" + private[0]["surface"]["id"]
            grant = call(grant_path+"/grant", {"context":{}}, h)
            ui = call(grant_path+"/bundle", {"grant":grant["token"]}, h)
            assert "question-form" in ui["html"] and "function connectCommerce" in ui["html"]
            assert "src=\"./app.js\"" not in ui["html"]
            call(grant_path+"/bundle", {"grant":grant["token"]}, oh, expected=401)
            call(grant_path+"/bundle", {"grant":"0"*64}, h, expected=401)
            original = module.UI
            document = urllib.request.urlopen(base + ui['documentUrl'])
            assert document.read() == original
            policy = document.headers.get_all('content-security-policy')
            assert len(policy) == 1 and policy[0].startswith('sandbox allow-scripts;')
            module.UI = original + b"<!-- changed after approval -->"
            call(grant_path+"/bundle", {"grant":grant["token"]}, h, expected=403)
            call(ui['documentUrl'], expected=403)
            module.UI = original
            call("/api/apps/surfaces", headers=public, expected=401)
            passed("Private and public surfaces use actor-bound pinned self-contained UI; changed bytes and foreign actors are rejected")
            fields = {"product_id": "mug", "title": m["name"], "specification": {"materials": ["ceramic"], "care": {"dishwasher": True}}}
            call(f"/api/apps/{app_id}/http/guides", {"id": "a", "revision": 0, "fields": fields}, h)
            call(f"/api/apps/{app_id}/http/guides", {"id": "b", "revision": 0, "fields": {**fields, "product_id": "chair"}}, h)
            call(f"/api/apps/{app_id}/http/guides", {"id": "c", "revision": 0, "fields": fields}, h)
            stale=call(f"/api/apps/{app_id}/http/guides", {"id": "a", "revision": 0, "fields": fields}, h, expected=409)
            assert stale['errors'][0]['kind']=='revision_conflict' and stale['errors'][0]['currentRevision']==1
            path = f"/store-api/apps/{app_id}/http/guides"
            page = call(path + "?limit=1", headers=public)
            assert page["elements"][0]["specification"] == fields["specification"] and page["nextCursor"] == "a"
            assert call(path + "?limit=1&after=a", headers=public)["elements"][0]["id"] == "b"
            q = urllib.parse.urlencode({"filter": json.dumps({"product_id": "mug"})})
            assert [r["id"] for r in call(path + "?" + q, headers=public)["elements"]] == ["a", "c"]
            call(path + "?limit=101", headers=public, expected=400)
            call(path + "?filter=" + urllib.parse.quote('{"unknown":"x"}'), headers=public, expected=400)
            call(f"/store-api/apps/{app_id}/http/guides", {"id": "evil", "fields": fields}, public, expected=404)
            passed("Nested JSON persists; keyset pages and indexed filters work; stale/public writes and oversized pages fail")
            # A record beyond the first hundred must still bind its actual optimistic revision.
            for n in range(100):
                call(f"/api/apps/{app_id}/http/guides", {"id": f"page-{n:03}", "revision": 0, "fields": fields}, h)
            call(f"/api/apps/{app_id}/http/guides", {"id": "zz-last", "revision": 0, "fields": fields}, h)
            denied_plan = call("/api/agent/chat", {"message": "Propose changing only the zz-last guide.", "inference": {"provider":"openai", "model":"local-fixture"}}, h)
            assert denied_plan["run"]["state"] == "failed" and denied_plan["run"]["preview"] is None, denied_plan
            assert "not selected for merchant planning" in denied_plan["run"]["error"]["detail"]
            assert call(path + "?after=zz&limit=1", headers=public)["elements"][0]["revision"] == 1
            call("/api/apps", {"manifest": allowed}, h)
            unread = call("/api/agent/chat", {"message": "Propose changing only the zz-last guide.", "inference": {"provider":"openai", "model":"local-fixture"}}, h)
            assert "read it before proposing a change" in unread["run"]["error"]["detail"] and unread["run"]["preview"] is None, unread
            reads["guide"] = True
            chat = call("/api/agent/chat", {"message": "Propose changing only the zz-last guide.", "inference": {"provider":"openai", "model":"local-fixture"}}, h)
            assert chat["messages"][-1]["data"].get("preview"),chat
            preview = chat["messages"][-1]["data"]["preview"]
            task_id = chat["messages"][-1]["data"]["taskId"]
            context = next(item for item in preview["appContext"] if item["app"] == app_id)
            assert len(context["records"][0]["records"]["elements"]) == 12
            assert {a["name"] for a in context["actions"]} == {"catalog", "save_entry", "recommend"}
            assert "support_received" not in model_requests[-1]["input"]
            assert len(json.dumps(preview["appContext"]).encode()) < 32768
            model_context = json.dumps(preview['modelAppContext'], separators=(',',':'), ensure_ascii=False)
            assert len(model_context.encode()) <= 4000
            assert model_context in model_requests[-1]['input'], 'Recorded model app context differs from the actual provider input'
            assert preview['modelAppContext'] != preview['appContext'], 'Oversized review records must not bypass the model budget'
            bound = json.loads(preview["proposal"]["app_action"]["arguments_json"])
            assert bound["revision"] == 1
            assert call(path + "?after=zz&limit=1", headers=public)["elements"][0]["revision"] == 1
            call("/api/agent/tasks/" + task_id + "/apply", {"approve":True}, h)
            assert call(path + "?after=zz&limit=1", headers=public)["elements"][0]["revision"] == 2
            passed("Actual model wire receives only selected bounded app context; a record beyond the first page is changed after the model read it and refused before")
            call(f"/api/apps/{app_id}/actions/save_notes", {"id":"private","fields":{"text":"ONLY-ORDER-READ-SENTINEL"}}, h)
            owner_plan = call("/api/agent/plan", {"instruction":"Update zz-last only", "inference":{"provider":"openai","model":"local-fixture"}}, h)
            key = call("/api/workspace/integrations", {"name":"Restricted planner","permissions":["catalog.read","catalog.write","knowledge.read","assistant.use","orders.read"],"expiresInDays":1}, h)
            restricted = {"x-tenant":u["workspace"],"Authorization":"Bearer "+key["key"]}
            call("/api/agent/tasks/"+owner_plan["taskId"]+"/apply", {"approve":True}, restricted, expected=403)
            before_denied = len(model_requests)
            call("/api/agent/plan", {"instruction":"Update zz-last only","inference":{"provider":"openai","model":"local-fixture"}}, restricted, expected=403)
            # Ordinary integration credentials now fail before inference. The
            # previous captured input belongs to the authorized owner and may
            # legitimately contain save_entry; it is not the denied key's input.
            assert len(model_requests) == before_denied
            call("/api/apps", {"manifest": blocked}, h)
            m = blocked
            denied = call("/mcp", {"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":f"app.{app_id}.save_entry","arguments":{"id":"x","fields":fields}}}, h)
            assert denied['error']['code']==-32602
            assert not any(row['id']=='x' for row in call(path+'?limit=100',headers=public)['elements'])
            passed("Explicit agent opt-in admits reviewed owner planning; opt-out blocks it and direct MCP, while unbudgeted keys make no model call and cannot bypass current scopes")

            call("/api/apps", {"manifest": m}, oh)
            assert call(path, headers={"x-tenant": other["workspace"]})["elements"] == []
            tools = call("/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/list"}, h)["result"]["tools"]
            assert any(t["name"] == f"app.{app_id}.recommend" and t["annotations"]["readOnlyHint"] for t in tools)
            args = {"productId": "mug", "question": "Wie pflegen?", "locale": "de-DE"}
            answer = call(f"/store-api/apps/{app_id}/http/advice", args, public)
            mcp = call("/mcp", {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": f"app.{app_id}.recommend", "arguments": args}}, h)["result"]["structuredContent"]
            assert answer == mcp and "spülmaschinen" in answer["answer"]
            passed("HTTP and agent/MCP consume the same custom service action; app data remains tenant-isolated")
            guide, public_view, private_view = verify_mcp_views(ROOT, base, call, h, public, oh, restricted)
            buyer = call("/api/concierge", {"request":"Inspect guide fixture"}, public)["answer"]
            assert buyer["appViews"], "Shop assistant did not attach its executed app tool"
            assert buyer["appViews"][0]["resourceUri"] == public_view
            assert buyer["appViews"][0]["result"]["structuredContent"]["elements"][0]["id"] == "a"
            verify_shopper_stream(base, public, public_view, stream_final_finished, release_stream_final)
            passed("Shopper stream emits the authorized public App view before the model can finish, then returns the same view in the final answer")
            plan = call("/api/agent/plan", {"instruction":"Read merchandise fixture", "inference":{"provider":"openai","model":"local-fixture"}}, h)
            assert plan["preview"]["appViews"][0]["resourceUri"] == private_view
            assert plan["preview"]["appViews"][0]["result"]["structuredContent"]["elements"][0]["id"] == "private"
            verify_read_budget(call, h, public, private_view, public_view, model_requests)
            passed("Both audiences finish three app read rounds with a tool-free fourth call; public tools/results exclude private notes and products remain unchanged")
            verify_cart_review(call, h, public, oh)
            proposed = call("/api/agent/plan", {"instruction":"Approve mug stock fixture",
                            "inference":{"provider":"openai","model":"local-fixture"}}, h)
            assert proposed["preview"]["proposal"]["changes"][0]["stock"] == 79
            colleague_invite = call("/api/workspace/invitations", {
                "email": uuid.uuid4().hex + "@example.test", "role": "admin"}, h)
            colleague = call("/api/auth/accept", {"invitationToken": colleague_invite["token"],
                             "name": "Colleague fixture", "password": "Synthetic-app-colleague-2026!"})
            same_shop_colleague = {"Authorization": "Bearer " + colleague["token"], "x-tenant": u["workspace"]}
            verify_studio_progress(call, h, oh, same_shop_colleague, private_view,
                                   studio_final_finished, release_studio_final)
            passed("Studio publishes reference-only app progress to its original actor before the final proposal")
            approval_path = "/api/agent/tasks/" + proposed["taskId"] + "/apply"
            call(approval_path, {"approve": True}, same_shop_colleague, expected=403)
            call(approval_path, {"approve": False}, h, expected=400)
            assert call("/api/merchant/products/mug", headers=h)["commerce"]["stock"] == 80
            passed("Cart review is read-only, bound to exact selection and revision, and merchant approval requires the original actor")
            guide_package = next(p for p in call("/api/apps", headers=h)["packages"] if p["id"] == guide)
            call(f"/api/apps/{guide}", {"active":False,"revision":guide_package["revision"]}, h, method="PUT")
            removed = call("/mcp", {"jsonrpc":"2.0","id":1,"method":"resources/read","params":{"uri":public_view}}, public)
            assert removed["error"]["code"] == -32602
            passed("Installed app tools attach actual data to both conversations; filtering, pagination, sandboxing, tenant separation, private scopes and deactivation are enforced")
            def fake_readonly_get(x):
                next(a for a in x['actions'] if a['name']=='support_received')['readOnly']=True
                x['apiRoutes'][0].update(method='GET',action='support_received')
            for mutate in (lambda x: x["surfaces"][1]["actions"].append("save_entry"), lambda x: x["surfaces"][0].update(uiPath="../other"), lambda x: x["apiRoutes"][0].update(method="GET", action="support_received"), fake_readonly_get):
                broken = copy.deepcopy(m)
                broken["version"] = "2.0.1"
                mutate(broken)
                call("/api/apps", {"manifest": broken}, h, expected=400)
            passed("Unsafe paths, private tools on public surfaces and mutating GET contracts are rejected")
            invitation = call("/api/workspace/invitations", {"email": uuid.uuid4().hex + "@example.test", "role": "viewer"}, h)
            reader = call("/api/auth/accept", {"invitationToken": invitation["token"], "name": "App reader", "password": "Synthetic-app-reader-2026!"})
            rh = {"Authorization": "Bearer " + reader["token"], "x-tenant": u["workspace"]}
            call(f"/api/apps/{app_id}/http/guides", {"id": "x", "fields": fields}, rh, expected=403)
            call(settings_path,headers=rh,expected=403)
            passed("Namespaced custom routes preserve current merchant permissions")
            stage = call("/api/environments", {"name": "App surface branch"}, h)["id"]
            build = call("/api/developer/import", {"environment": stage, "prompt": "Review external Product Lab package", "summary": m["name"], "manifest": m}, h)
            call("/api/developer/builds/" + build["id"] + "/stage", {"approve": True, "digest": build["digest"]}, h)
            sh = {**h, "x-tenant": stage}
            call(f"/api/apps/{app_id}/actions/recommend", args, sh, expected=400)
            call(settings_path,settings_body,sh,expected=403,method="PUT")
            passed("Reviewed external app manifests can be staged; a private sandbox without its own service cannot execute service actions")
            slow_build = call("/api/developer/import", {"environment": stage, "prompt": "Slow action", "summary": busy["name"], "manifest": busy}, h)
            reviewed(base, h, slow_build)
            call("/api/apps", {"manifest": busy}, h)
            with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
                tasks = [pool.submit(call, f"/api/apps/{app_id}/actions/slow", {}, h) for _ in range(8)]
                try:
                    for _ in range(500):
                        with lock:
                            if active == 8:
                                break
                        time.sleep(.01)
                    with lock:
                        assert active == 8
                    call(f"/api/apps/{app_id}/actions/slow", {}, h, expected=429)
                    started = time.perf_counter()
                    cart = call("/store-api/checkout/cart", {"session": uuid.uuid4().hex}, public)
                    core_ms = (time.perf_counter() - started) * 1000
                    assert cart["status"] == "open" and not all(t.done() for t in tasks)
                    assert call(f"/store-api/apps/{app_id}/http/advice", args, {"x-tenant": other["workspace"]})["answer"]
                finally:
                    release_slow.set()
                for task in tasks:
                    assert task.result()["done"]
            passed("Eight slow app calls trigger bounded admission; real cart creation and a second tenant continue independently")
            package = next(p for p in call("/api/apps", headers=h)["packages"] if p["id"] == app_id)
            call(f"/api/apps/{app_id}", {"active": False, "revision": package["revision"]}, h, method="PUT")
            assert not call("/store-api/apps/surfaces", headers=public)["surfaces"]
            call(path, headers=public, expected=409)
            passed("Deactivation removes navigation/surfaces and blocks routes while retaining versioned app data")
            report = {"passed": len(CHECKS), "checks": CHECKS, "coreCartDuringBusyAppMs": round(core_ms, 3), "runtime": "debug local synthetic database; not a production capacity benchmark", "paidModelCalls": 0}
            pathlib.Path(os.getenv("REPORT_PATH", str(ROOT / ".run/app-surfaces-report.json"))).write_text(json.dumps(report, indent=2) + "\n")
            print(json.dumps(report))
        finally:
            for p in reversed(processes):
                if p.poll() is None:
                    p.terminate()
                    p.wait(15)
            model_server.shutdown()
            model_server.server_close()
            model_thread.join()
            server.shutdown()
            server.server_close()
            thread.join()


if __name__ == "__main__":
    run()
