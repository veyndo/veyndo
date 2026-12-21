//! Direction-differentiated, self-contained HTML/CSS and React TSX rendering for Generative Glass bundles, integrating schema-driven task cards, dual-mode receipts, and the site-builder design prompt hook.
use crate::design_system::DesignDirection;
use crate::glass::ExperienceGenerationInput;

fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Direction-specific palette, surface elevation, and typographic geometry (zero external CDN requests).
pub fn render_direction_css(direction: &DesignDirection) -> String {
    let (
        bg,
        bg_grad,
        surface,
        surface_alt,
        fg,
        muted,
        border,
        accent,
        accent_fg,
        radius,
        display_font,
        body_font,
        grid_cols,
    ) = match direction.id.as_str() {
        "editorial" => (
            "#f7f3ec",
            "radial-gradient(circle at 12% 0%, rgba(154,52,18,0.08), transparent 42%), radial-gradient(circle at 92% 18%, rgba(28,25,23,0.04), transparent 36%)",
            "#ffffff",
            "#f0e9dd",
            "#181512",
            "#5f564c",
            "rgba(24,21,18,0.12)",
            "#9a3412",
            "#ffffff",
            "18px",
            "Georgia, 'Times New Roman', serif",
            "ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif",
            "minmax(0, 1.35fr) minmax(300px, 0.85fr)",
        ),
        "utilitarian" => (
            "#f3f6fa",
            "linear-gradient(180deg, rgba(11,95,255,0.05) 0%, transparent 240px)",
            "#ffffff",
            "#eaf0f7",
            "#0b1220",
            "#475569",
            "rgba(15,23,42,0.12)",
            "#0b5fff",
            "#ffffff",
            "10px",
            "'IBM Plex Sans', ui-sans-serif, system-ui, sans-serif",
            "'IBM Plex Sans', ui-sans-serif, system-ui, sans-serif",
            "minmax(0, 1.45fr) minmax(320px, 0.75fr)",
        ),
        "expressive" => (
            "#07090f",
            "radial-gradient(circle at 18% -10%, rgba(245,158,11,0.22), transparent 44%), radial-gradient(circle at 86% 12%, rgba(56,189,248,0.16), transparent 40%)",
            "rgba(17,22,34,0.88)",
            "rgba(255,255,255,0.04)",
            "#f4f7fb",
            "#9aa8be",
            "rgba(255,255,255,0.11)",
            "#f59e0b",
            "#111318",
            "20px",
            "ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif",
            "ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif",
            "minmax(0, 1.3fr) minmax(320px, 0.85fr)",
        ),
        _ => (
            "#f5f7f8",
            "radial-gradient(circle at 80% 0%, rgba(15,118,110,0.09), transparent 45%)",
            "#ffffff",
            "#ebf1f1",
            "#101820",
            "#4b5b66",
            "rgba(16,24,32,0.12)",
            "#0f766e",
            "#ffffff",
            "14px",
            "ui-sans-serif, system-ui, -apple-system, sans-serif",
            "ui-sans-serif, system-ui, -apple-system, sans-serif",
            "minmax(0, 1.35fr) minmax(300px, 0.85fr)",
        ),
    };
    format!(
        ":root {{ --bg:{bg}; --bg-grad:{bg_grad}; --surface:{surface}; --surface-alt:{surface_alt}; --fg:{fg}; --muted:{muted}; --border:{border}; --accent:{accent}; --accent-fg:{accent_fg}; --radius:{radius}; --display:{display_font}; --body:{body_font}; --ok:#15803d; --err:#b91c1c; }}\n\
* {{ box-sizing:border-box; }}\n\
html, body {{ margin:0; padding:0; min-height:100%; background:var(--bg); background-image:var(--bg-grad); color:var(--fg); font-family:var(--body); -webkit-font-smoothing:antialiased; }}\n\
.vy-topbar {{ position:sticky; top:0; z-index:20; backdrop-filter:blur(14px); background:color-mix(in srgb, var(--bg) 82%, transparent); border-bottom:1px solid var(--border); }}\n\
.vy-topbar-inner {{ max-width:1240px; margin:0 auto; padding:12px 24px; display:flex; align-items:center; justify-content:space-between; gap:12px; flex-wrap:wrap; }}\n\
.vy-brand-mark {{ display:flex; align-items:center; gap:10px; font-weight:700; font-size:15px; letter-spacing:-0.01em; white-space:nowrap; flex-shrink:0; }}\n\
.vy-brand-glyph {{ width:30px; height:30px; border-radius:9px; background:var(--accent); color:var(--accent-fg); display:grid; place-items:center; flex-shrink:0; box-shadow:0 6px 20px color-mix(in srgb, var(--accent) 30%, transparent); }}\n\
.vy-pills {{ display:flex; align-items:center; gap:8px; flex-wrap:wrap; min-width:0; }}\n\
.vy-pill {{ font-size:12px; font-weight:600; padding:5px 10px; border-radius:999px; background:var(--surface-alt); color:var(--fg); border:1px solid var(--border); white-space:nowrap; }}\n\
.vy-status {{ display:inline-flex; align-items:center; gap:6px; }}\n\
.vy-dot {{ width:8px; height:8px; border-radius:999px; background:var(--accent); }}\n\
.vy-dot.ok {{ background:var(--ok); }} .vy-dot.err {{ background:var(--err); }}\n\
.vy-shell {{ max-width:1240px; margin:0 auto; padding:28px 24px 104px; display:grid; gap:24px; }}\n\
.vy-hero {{ display:grid; grid-template-columns:minmax(0,1.25fr) minmax(280px,0.9fr); gap:20px; align-items:stretch; }}\n\
.vy-hero-copy {{ background:var(--surface); border:1px solid var(--border); border-radius:var(--radius); padding:32px; display:flex; flex-direction:column; justify-content:space-between; gap:18px; box-shadow:0 18px 40px rgba(0,0,0,0.06); }}\n\
.vy-eyebrow {{ font-size:11px; letter-spacing:0.14em; text-transform:uppercase; font-weight:700; color:var(--accent); margin:0; }}\n\
.vy-hero h1 {{ margin:0; font-family:var(--display); font-size:clamp(30px, 4.4vw, 52px); line-height:1.05; letter-spacing:-0.028em; }}\n\
.vy-tagline {{ margin:0; font-size:16px; line-height:1.55; color:var(--muted); max-width:58ch; }}\n\
.vy-meta {{ margin:0; font-size:13px; color:var(--muted); display:flex; gap:12px; flex-wrap:wrap; }}\n\
.vy-kpis {{ display:grid; grid-template-columns:repeat(2, minmax(0,1fr)); gap:12px; }}\n\
.vy-kpi {{ background:var(--surface); border:1px solid var(--border); border-radius:var(--radius); padding:18px; display:flex; flex-direction:column; justify-content:space-between; gap:8px; box-shadow:0 10px 26px rgba(0,0,0,0.04); }}\n\
.vy-kpi small {{ font-size:11px; text-transform:uppercase; letter-spacing:0.08em; color:var(--muted); font-weight:600; }}\n\
.vy-kpi strong {{ font-family:var(--display); font-size:26px; font-variant-numeric:tabular-nums; letter-spacing:-0.02em; }}\n\
.vy-kpi span {{ font-size:12px; color:var(--muted); }}\n\
.vy-workspace {{ display:grid; grid-template-columns:{grid_cols}; gap:20px; align-items:start; }}\n\
.vy-panel {{ background:var(--surface); border:1px solid var(--border); border-radius:var(--radius); padding:24px; box-shadow:0 14px 36px rgba(0,0,0,0.05); }}\n\
.vy-panel-head {{ display:flex; align-items:baseline; justify-content:space-between; gap:12px; margin-bottom:16px; flex-wrap:wrap; }}\n\
.vy-panel h2 {{ margin:0; font-size:19px; font-weight:700; letter-spacing:-0.015em; }}\n\
.vy-muted {{ color:var(--muted); font-size:13px; }}\n\
.vy-actions-grid {{ display:grid; grid-template-columns:repeat(auto-fill, minmax(260px, 1fr)); gap:14px; }}\n\
.vy-action-card {{ background:var(--surface-alt); border:1px solid var(--border); border-radius:calc(var(--radius) - 4px); padding:16px; display:flex; flex-direction:column; gap:12px; transition:transform .16s ease, border-color .16s ease, box-shadow .16s ease; }}\n\
.vy-action-card:hover {{ transform:translateY(-2px); border-color:color-mix(in srgb, var(--accent) 48%, var(--border)); box-shadow:0 10px 24px rgba(0,0,0,0.07); }}\n\
.vy-stage {{ font-size:11px; font-weight:700; text-transform:uppercase; letter-spacing:0.1em; color:var(--accent); }}\n\
.vy-action-card h3 {{ margin:2px 0 0; font-size:16px; line-height:1.25; }}\n\
.vy-fields {{ display:grid; gap:8px; }}\n\
.vy-field {{ display:grid; gap:4px; font-size:12px; color:var(--muted); }}\n\
.vy-field-check {{ display:flex; flex-direction:row; align-items:center; justify-content:space-between; gap:10px; padding:8px 10px; border-radius:8px; border:1px solid var(--border); background:var(--surface); font-size:13px; color:var(--fg); cursor:pointer; }}\n\
.vy-field input:not([type=\"checkbox\"]) {{ width:100%; padding:8px 10px; border-radius:8px; border:1px solid var(--border); background:var(--surface); color:var(--fg); font:inherit; font-size:13px; }}\n\
.vy-field-check input[type=\"checkbox\"] {{ width:16px; height:16px; margin:0; accent-color:var(--accent); cursor:pointer; }}\n\
.vy-field input:focus-visible, .vy-field-check input:focus-visible {{ outline:2px solid var(--accent); outline-offset:1px; }}\n\
.vy-action-card .vy-btn {{ margin-top:auto; width:100%; }}\n\
.vy-btn {{ appearance:none; border:0; border-radius:10px; padding:11px 16px; background:var(--accent); color:var(--accent-fg); font-weight:700; font-size:13px; cursor:pointer; display:inline-flex; align-items:center; justify-content:center; gap:8px; transition:transform .12s ease, opacity .12s ease; }}\n\
.vy-btn:hover {{ opacity:0.94; transform:translateY(-1px); }}\n\
.vy-btn:focus-visible {{ outline:2px solid var(--accent); outline-offset:3px; }}\n\
.vy-btn:disabled {{ opacity:0.55; cursor:wait; transform:none; }}\n\
.vy-receipt-summary {{ display:grid; gap:10px; margin-bottom:14px; }}\n\
.vy-kv {{ display:flex; justify-content:space-between; align-items:baseline; gap:12px; padding:9px 12px; background:var(--surface-alt); border-radius:10px; border:1px solid var(--border); font-size:13px; }}\n\
.vy-kv span {{ color:var(--muted); }} .vy-kv strong {{ font-variant-numeric:tabular-nums; text-align:right; word-break:break-word; }}\n\
.vy-details {{ border-top:1px solid var(--border); padding-top:12px; }}\n\
.vy-details summary {{ cursor:pointer; font-size:12px; font-weight:600; color:var(--muted); user-select:none; }}\n\
pre#receipt-out {{ margin:10px 0 0; padding:14px; border-radius:10px; background:var(--surface-alt); border:1px solid var(--border); color:var(--fg); font-size:12px; line-height:1.45; overflow:auto; max-height:280px; white-space:pre-wrap; word-break:break-word; }}\n\
.vy-studio-dock {{ position:fixed; bottom:14px; left:50%; transform:translateX(-50%); width:min(780px, calc(100% - 28px)); background:color-mix(in srgb, var(--surface) 94%, transparent); backdrop-filter:blur(16px); border:1px solid var(--border); border-radius:999px; padding:7px 7px 7px 18px; display:flex; align-items:center; gap:10px; box-shadow:0 20px 50px rgba(0,0,0,0.18); z-index:30; }}\n\
.vy-studio-dock input {{ flex:1; border:0; background:transparent; color:var(--fg); font:inherit; font-size:13px; outline:none; min-width:0; }}\n\
.vy-studio-dock small {{ color:var(--muted); font-size:11px; white-space:nowrap; }}\n\
.vy-empty {{ padding:20px; border:1px dashed var(--border); border-radius:12px; color:var(--muted); font-size:13px; }}\n\
@media (max-width: 920px) {{ .vy-hero, .vy-workspace {{ grid-template-columns:1fr; }} }}\n\
@media (max-width: 640px) {{ .vy-topbar-inner {{ flex-wrap:nowrap; padding:10px 14px; }} .vy-pills {{ flex-wrap:nowrap; overflow-x:auto; scrollbar-width:none; }} .vy-pills::-webkit-scrollbar {{ display:none; }} .vy-shell {{ padding:14px 12px 104px; gap:14px; }} .vy-hero-copy, .vy-panel {{ padding:16px; }} .vy-kpis {{ grid-template-columns:1fr 1fr; gap:10px; }} .vy-kpi {{ padding:14px; }} .vy-studio-dock {{ border-radius:16px; padding:8px 8px 8px 14px; }} .vy-studio-dock small {{ display:none; }} }}\n\\
@media (prefers-reduced-motion: reduce) {{ .vy-action-card, .vy-btn {{ transition:none; }} }}\n"
    )
}

/// Upgraded React TSX artifact backed strictly by `@veyndo/headless` with structured forms, dual-mode receipts, and `@veyndo:locked` preservation.
pub fn render_rich_tsx(
    input: &ExperienceGenerationInput,
    direction: &DesignDirection,
    sdk_version: &str,
    custom_hero: &str,
) -> String {
    format!(
        "import {{ createHeadlessClient, formatMinorUnits }} from \"@veyndo/headless\";\n\
import {{ useEffect, useState }} from \"react\";\n\
import \"./theme.css\";\n\n\
// Generated against @veyndo/headless v{sdk_version}\n\
// ModelLockDigest: {model_digest}\n\
type ActionItem = {{ actionId: string; title?: string; verb: string; executable?: boolean; requiresApproval?: boolean; defaults?: Record<string, unknown> }};\n\
export default function GeneratedExperience({{ client }}: {{ client: ReturnType<typeof createHeadlessClient> }}) {{\n\
  const [space, setSpace] = useState<{{ actions: ActionItem[] }} | null>(null);\n\
  const [drafts, setDrafts] = useState<Record<string, Record<string, unknown>>>({{}});\n\
  const [receipt, setReceipt] = useState<Record<string, any> | null>(null);\n\
  const [busyId, setBusyId] = useState<string | null>(null);\n\
  useEffect(() => {{ void client.inspectActionSpace().then((next: any) => setSpace(next)); }}, [client]);\n\
  const actions = (space?.actions ?? []).filter((a) => a.executable !== false);\n\
  const setField = (id: string, key: string, value: unknown) => setDrafts((p) => ({{ ...p, [id]: {{ ...(p[id] ?? {{}}), [key]: value }} }}));\n\
  const runAction = async (act: ActionItem) => {{\n\
    setBusyId(act.actionId);\n\
    try {{ setReceipt(await client.discoverAndExecute(act.actionId, drafts[act.actionId] ?? act.defaults ?? {{}})); }}\n\
    finally {{ setBusyId(null); }}\n\
  }};\n\
  return (\n\
    <div className=\"vy-shell\" data-direction=\"{dir}\">\n\
      <section className=\"vy-hero\">\n\
        <div className=\"vy-hero-copy\">\n\
          <p className=\"vy-eyebrow\">{dir_label}</p>\n\
          <h1>{brand}</h1>\n\
          // @veyndo:locked:start:brandHero\n\
          {custom_hero}\n\
          // @veyndo:locked:end:brandHero\n\
        </div>\n\
        <div className=\"vy-kpis\">\n\
          <article className=\"vy-kpi\"><small>Actions</small><strong>{{actions.length}}</strong><span>Live EIS surface</span></article>\n\
          <article className=\"vy-kpi\"><small>SDK</small><strong>v{sdk_version}</strong><span>@veyndo/headless</span></article>\n\
          <article className=\"vy-kpi\"><small>Isolation</small><strong>Zero</strong><span>External egress</span></article>\n\
          <article className=\"vy-kpi\"><small>Total</small><strong>{{receipt?.result?.totalMinor != null ? formatMinorUnits(receipt.result.totalMinor, receipt.result.currency ?? \"EUR\") : \"-\"}}</strong><span>Latest receipt</span></article>\n\
        </div>\n\
      </section>\n\
      <section className=\"vy-workspace\">\n\
        <main className=\"vy-panel\" aria-label=\"Action controls\">\n\
          <div className=\"vy-actions-grid\">\n\
            {{actions.map((act) => (\n\
              <article key={{act.actionId}} className=\"vy-action-card\">\n\
                <div><span className=\"vy-stage\">{{act.verb.replace(/_/g, \" \")}}</span><h3>{{act.title ?? act.verb}}</h3></div>\n\
                <div className=\"vy-fields\">\n\
                  {{Object.entries(act.defaults ?? {{}}).map(([k, v]) => (\n\
                    <label key={{k}} className=\"vy-field\"><span>{{k}}</span>\n\
                      <input value={{String((drafts[act.actionId]?.[k]) ?? v ?? \"\")}} onChange={{(e) => setField(act.actionId, k, e.target.value)}} />\n\
                    </label>\n\
                  ))}}\n\
                </div>\n\
                <button className=\"vy-btn\" disabled={{busyId === act.actionId}} onClick={{() => void runAction(act)}}>{{busyId === act.actionId ? \"Running...\" : act.title ?? act.verb}}</button>\n\
              </article>\n\
            ))}}\n\
          </div>\n\
        </main>\n\
        <aside className=\"vy-panel\" aria-label=\"Verified receipt\">\n\
          <h2>Verified receipt</h2>\n\
          <pre data-testid=\"glass-receipt\">{{receipt ? JSON.stringify(receipt, null, 2) : \"Awaiting action...\"}}</pre>\n\
        </aside>\n\
      </section>\n\
    </div>\n\
  );\n\
}}\n",
        sdk_version = sdk_version,
        model_digest = input.model_lock_digest,
        dir = direction.id,
        dir_label = escape_html(&direction.label),
        brand = escape_html(&input.brand_name),
        custom_hero = custom_hero,
    )
}

/// Direction-differentiated standalone HTML retaining every existing Glass contract ID and test attribute.
pub fn render_rich_standalone_html(
    input: &ExperienceGenerationInput,
    direction: &DesignDirection,
    sdk_version: &str,
    css_source: &str,
    custom_hero: &str,
    actions_json: &str,
) -> String {
    let brand = escape_html(&input.brand_name);
    let dir_label = escape_html(&direction.label);
    let dir_id = escape_html(&direction.id);
    let model_id = escape_html(&input.model_lock_id);
    let rhythm = escape_html(&direction.rhythm);
    let surface = escape_html(&input.surface);
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\" />\n\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\" />\n\
<title>{brand} - {dir_label}</title>\n<style>{css_source}</style>\n</head>\n<body>\n\
<header class=\"vy-topbar\">\n  <div class=\"vy-topbar-inner\">\n\
    <div class=\"vy-brand-mark\"><span class=\"vy-brand-glyph\" aria-hidden=\"true\"><svg width=\"16\" height=\"16\" viewBox=\"0 0 16 16\" fill=\"none\"><path d=\"M3 3h4v10H3zM9 3h4v6H9z\" fill=\"currentColor\"/></svg></span><span>{brand}</span></div>\n\
    <div class=\"vy-pills\">\n      <span class=\"vy-pill\">{surface}</span>\n      <span class=\"vy-pill\">{model_id}</span>\n      <span class=\"vy-pill\">SDK v{sdk_version}</span>\n      <span class=\"vy-pill vy-status\"><i id=\"status-dot\" class=\"vy-dot\"></i><span id=\"status-label\">Ready</span></span>\n    </div>\n  </div>\n</header>\n\
<div class=\"vy-shell\" data-direction=\"{dir_id}\" data-model=\"{model_id}\" data-sdk=\"{sdk_version}\">\n\
  <section class=\"vy-hero\">\n    <div class=\"vy-hero-copy\">\n      <div>\n        <p class=\"vy-eyebrow\">{dir_label} · {rhythm}</p>\n        <h1>{brand}</h1>\n      </div>\n      <div id=\"locked-brand-hero\" data-locked-region=\"brandHero\">{custom_hero}</div>\n      <p id=\"direction-meta\" class=\"vy-meta\"><span>{dir_label} ({rhythm})</span><span>·</span><span>Isolated sandbox · zero external egress</span></p>\n    </div>\n    <div class=\"vy-kpis\" aria-label=\"Live surface summary\">\n      <article class=\"vy-kpi\"><small>Available actions</small><strong id=\"kpi-actions\">0</strong><span>Live EIS capabilities</span></article>\n      <article class=\"vy-kpi\"><small>Protected regions</small><strong>1</strong><span>@veyndo:locked intact</span></article>\n      <article class=\"vy-kpi\"><small>Direction</small><strong style=\"font-size:20px\">{dir_id}</strong><span>{rhythm}</span></article>\n      <article class=\"vy-kpi\"><small>Last total</small><strong id=\"kpi-total\">—</strong><span id=\"kpi-agreement\">No active agreement</span></article>\n    </div>\n  </section>\n\
  <section class=\"vy-workspace\">\n    <main id=\"actions-root\" class=\"vy-panel\" aria-label=\"EIS Action Surface\"></main>\n\
    <aside class=\"vy-panel\" aria-label=\"Verified Receipt Output\">\n      <div class=\"vy-panel-head\"><h2>Server Receipt</h2><span id=\"receipt-badge\" class=\"vy-pill\">Awaiting</span></div>\n      <div id=\"receipt-summary\" class=\"vy-receipt-summary\"><div class=\"vy-empty\">Execute an action on the left to observe live quotes, agreements, obligations, and balanced ledger entries.</div></div>\n      <details class=\"vy-details\" open><summary>Raw JSON receipt</summary><pre id=\"receipt-out\" data-testid=\"glass-receipt\">Awaiting action...</pre></details>\n    </aside>\n  </section>\n</div>\n\
<form id=\"studio-bar\" class=\"vy-studio-dock\" data-studio-prompt=\"true\">\n  <input id=\"studio-input\" type=\"text\" placeholder=\"Describe a layout edit (e.g. tighten cards or change headline)...\" aria-label=\"Studio design prompt\" />\n  <small>@veyndo:locked safe</small>\n  <button class=\"vy-btn\" type=\"submit\">Propose edit</button>\n</form>\n\
<script>\n(function(){{\n  var INITIAL_ACTIONS = {actions_json};\n  var pendingCalls = {{}};\n  var lastQuoteId = null;\n  function setStatus(kind, label){{\n    var dot = document.getElementById('status-dot');\n    var lbl = document.getElementById('status-label');\n    var badge = document.getElementById('receipt-badge');\n    if(dot) dot.className = 'vy-dot ' + (kind || '');\n    if(lbl) lbl.textContent = label;\n    if(badge) badge.textContent = label;\n  }}\n  function callHost(verb, actionId, args){{\n    var reqId = 'req-' + Math.random().toString(36).slice(2);\n    var outgoing = Object.assign({{}}, args || {{}});\n    if(verb === 'commit_agreement' && (!outgoing.quoteId || outgoing.quoteId === '') && lastQuoteId) outgoing.quoteId = lastQuoteId;\n    setStatus('', 'Running');\n    return new Promise(function(resolve, reject){{\n      pendingCalls[reqId] = {{ resolve: resolve, reject: reject }};\n      window.parent.postMessage({{ type: 'veyndo.headless.exec', requestId: reqId, verb: verb, actionId: actionId, args: outgoing }}, '*');\n    }});\n  }}\n  function addKv(box, k, v){{\n    var row = document.createElement('div'); row.className = 'vy-kv';\n    var sk = document.createElement('span'); sk.textContent = k;\n    var sv = document.createElement('strong'); sv.textContent = v;\n    row.appendChild(sk); row.appendChild(sv); box.appendChild(row);\n  }}\n  function renderReceiptSummary(rcpt){{\n    var box = document.getElementById('receipt-summary'); if(!box) return; box.innerHTML = '';\n    if(!rcpt || typeof rcpt !== 'object') return;\n    var r = rcpt.result || rcpt;\n    if(r.quote && r.quote.id) addKv(box, 'Quote ID', String(r.quote.id));\n    if(r.agreement && r.agreement.id){{ addKv(box, 'Agreement', String(r.agreement.id)); document.getElementById('kpi-agreement').textContent = String(r.agreement.id); }}\n    if(rcpt.agreementId){{ addKv(box, 'Agreement', String(rcpt.agreementId)); document.getElementById('kpi-agreement').textContent = String(rcpt.agreementId); }}\n    var total = r.totalMinor != null ? r.totalMinor : (r.quote && r.quote.totalMinor != null ? r.quote.totalMinor : null);\n    if(total != null){{ var cur = r.currency || (r.quote && r.quote.currency) || 'EUR'; var fmt = (Number(total)/100).toFixed(2) + ' ' + cur; addKv(box, 'Total', fmt); document.getElementById('kpi-total').textContent = fmt; }}\n    if(rcpt.idempotencyKey || rcpt.lastIdempotencyKey) addKv(box, 'Idempotency', String(rcpt.idempotencyKey || rcpt.lastIdempotencyKey));\n    if(rcpt.reloadedFromServer) addKv(box, 'Source', 'Server state reloaded');\n    if(!box.childNodes.length) addKv(box, 'Status', 'Executed via @veyndo/headless');\n  }}\n  window.addEventListener('message', function(ev){{\n    var msg = ev.data || {{}};\n    if(msg.type === 'veyndo.headless.result' && pendingCalls[msg.requestId]){{\n      var cb = pendingCalls[msg.requestId]; delete pendingCalls[msg.requestId];\n      if(msg.error){{ setStatus('err', 'Error'); cb.reject(new Error(msg.error)); }} else {{\n        var qid = msg.receipt && msg.receipt.result && msg.receipt.result.quote && msg.receipt.result.quote.id;\n        if(qid) lastQuoteId = qid;\n        setStatus('ok', 'Verified'); cb.resolve(msg.receipt);\n      }}\n    }} else if(msg.type === 'veyndo.headless.actionSpace'){{\n      if(msg.lastQuoteId) lastQuoteId = msg.lastQuoteId;\n      if(Array.isArray(msg.actions)) renderActions(msg.actions);\n      if(msg.reloadedFromServer && (msg.persistedAgreementId || msg.persistedLedger || msg.lastIdempotencyKey)){{\n        var snap = {{ reloadedFromServer: true, lastOperation: msg.lastOperation || null, lastIdempotencyKey: msg.lastIdempotencyKey || null, agreementId: msg.persistedAgreementId || null, ledger: msg.persistedLedger || null }};\n        document.getElementById('receipt-out').textContent = JSON.stringify(snap, null, 2);\n        renderReceiptSummary(snap); setStatus('ok', 'Synced');\n      }}\n    }}\n  }});\n  function renderActions(list){{\n    var root = document.getElementById('actions-root'); root.innerHTML = '';\n    var head = document.createElement('div'); head.className = 'vy-panel-head';\n    var h2 = document.createElement('h2'); h2.textContent = 'Interactive Workspace';\n    var execList = list.filter(function(a){{ return a && a.executable; }});\n    var sub = document.createElement('span'); sub.className = 'vy-muted'; sub.textContent = execList.length + ' actions bound';\n    head.appendChild(h2); head.appendChild(sub); root.appendChild(head);\n    var kpi = document.getElementById('kpi-actions'); if(kpi) kpi.textContent = String(execList.length);\n    if(!execList.length){{ var empty = document.createElement('div'); empty.className = 'vy-empty'; empty.textContent = 'No executable actions advertised by the host yet.'; root.appendChild(empty); return; }}\n    var grid = document.createElement('div'); grid.className = 'vy-actions-grid';\n    execList.forEach(function(act){{\n      var card = document.createElement('article'); card.className = 'vy-action-card';\n      var stage = document.createElement('div'); stage.className = 'vy-stage'; stage.textContent = String(act.verb || 'action').replace(/_/g, ' ');\n      var title = document.createElement('h3'); title.textContent = act.title || act.verb;\n      var top = document.createElement('div'); top.appendChild(stage); top.appendChild(title); card.appendChild(top);\n      var draft = Object.assign({{}}, act.defaults || {{}});\n      var keys = Object.keys(draft);\n      if(keys.length){{\n        var fields = document.createElement('div'); fields.className = 'vy-fields';\n        keys.forEach(function(k){{\n          var val = draft[k];\n          var isBool = typeof val === 'boolean';\n          var lbl = document.createElement('label'); lbl.className = isBool ? 'vy-field-check' : 'vy-field';\n          var span = document.createElement('span'); span.textContent = k.replace(/([a-z])([A-Z])/g, '$1 $2').replace(/^./, function(c){{ return c.toUpperCase(); }});\n          var inp = document.createElement('input');\n          inp.type = typeof val === 'number' ? 'number' : (isBool ? 'checkbox' : 'text');\n          if(isBool) inp.checked = Boolean(val); else inp.value = val == null ? '' : String(val);\n          inp.addEventListener('input', function(){{ draft[k] = inp.type === 'number' ? Number(inp.value) : (isBool ? inp.checked : inp.value); }});\n          lbl.appendChild(span); lbl.appendChild(inp); fields.appendChild(lbl);\n        }});\n        card.appendChild(fields);\n      }}\n      var btn = document.createElement('button'); btn.className = 'vy-btn'; btn.type = 'button';\n      btn.setAttribute('data-action-id', act.actionId); btn.textContent = act.title || act.verb;\n      btn.addEventListener('click', function(){{\n        btn.disabled = true;\n        callHost(act.verb, act.actionId, draft).then(function(rcpt){{\n          document.getElementById('receipt-out').textContent = JSON.stringify(rcpt, null, 2);\n          renderReceiptSummary(rcpt);\n        }}).catch(function(err){{\n          document.getElementById('receipt-out').textContent = 'ERROR: ' + err.message;\n          var box = document.getElementById('receipt-summary'); if(box){{ box.innerHTML = ''; addKv(box, 'Error', err.message); }}\n        }}).finally(function(){{ btn.disabled = false; }});\n      }});\n      card.appendChild(btn); grid.appendChild(card);\n    }});\n    root.appendChild(grid);\n  }}\n  var bar = document.getElementById('studio-bar');\n  if(bar) bar.addEventListener('submit', function(ev){{\n    ev.preventDefault();\n    var inp = document.getElementById('studio-input');\n    var text = inp && inp.value.trim(); if(!text) return;\n    window.parent.postMessage({{ type: 'veyndo.studio.propose', region: 'headline', instruction: text }}, '*');\n    setStatus('', 'Edit proposed'); inp.value = '';\n  }});\n  renderActions(INITIAL_ACTIONS);\n}})();\n</script>\n</body>\n</html>\n"
    )
}

#[cfg(test)]
mod tests {
    use crate::glass::{
        ExperienceGenerationInput, SandboxDriverKind, synthesize_experience_bundle,
    };
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn renders_distinct_directions_preserving_contract_hooks_and_zero_egress() {
        let mut outputs = Vec::new();
        let actions = vec![
            json!({
                "actionId": "discover_fleet",
                "verb": "discover_offers",
                "title": "Browse available fleet units",
                "executable": true,
                "defaults": { "category": "cranes", "region": "EU-DE" }
            }),
            json!({
                "actionId": "quote_window",
                "verb": "request_quote",
                "title": "Request authoritative quote",
                "executable": true,
                "defaults": { "quantity": 2, "days": 7 }
            }),
            json!({
                "actionId": "commit_deal",
                "verb": "commit_agreement",
                "title": "Commit agreement & reserve",
                "executable": true,
                "defaults": { "quoteId": "", "acceptTerms": true }
            }),
            json!({
                "actionId": "close_period",
                "verb": "close_billing_period",
                "title": "Close metered billing period",
                "executable": true,
                "defaults": { "period": "2026-12" }
            }),
        ];
        for dir in ["editorial", "utilitarian", "expressive"] {
            let bundle = synthesize_experience_bundle(
                &ExperienceGenerationInput {
                    tenant: "nordic-fleet".into(),
                    model_lock_id: "fleet-marketplace".into(),
                    model_lock_digest: "a".repeat(64),
                    project_lock_digest: "b".repeat(64),
                    brand_name: "Nordic Fleet Studio".into(),
                    direction_id: dir.into(),
                    surface: "storefront".into(),
                    sandbox_driver: SandboxDriverKind::LocalIsolated,
                    sdk_version: None,
                    action_descriptors: actions.clone(),
                    locked_overrides: BTreeMap::new(),
                    custom_files: None,
                },
                "test-secret-render",
            )
            .unwrap();
            let html = bundle.source_files["dist/index.html"].clone();
            for hook in [
                "id=\"locked-brand-hero\"",
                "id=\"direction-meta\"",
                "id=\"actions-root\"",
                "id=\"receipt-out\"",
                "data-testid=\"glass-receipt\"",
                "data-studio-prompt=\"true\"",
            ] {
                assert!(html.contains(hook), "{dir} missing hook {hook}");
            }
            assert!(!html.contains("https://") && !html.contains("http://"));
            if let Ok(out_dir) = std::env::var("GLASS_PREVIEW_DIR") {
                std::fs::create_dir_all(&out_dir).unwrap();
                std::fs::write(format!("{out_dir}/{dir}.html"), &html).unwrap();
            }
            outputs.push(html);
        }
        assert_ne!(outputs[0], outputs[1]);
        assert_ne!(outputs[1], outputs[2]);
    }
}
