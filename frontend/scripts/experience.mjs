/** Build an editable React experience outside the server. Never import or execute the generated module in Node. */
import { build } from "esbuild";
import { createHash } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { join, resolve } from "node:path";
import ts from "typescript";

const root = resolve(import.meta.dirname, "..");
const digest = (bytes) => createHash("sha256").update(bytes).digest("hex");
const allowed = new Set([
  "react",
  "react/jsx-runtime",
  "@veyndo/ui-headless",
  "@veyndo/ui-patterns",
]);
const base = `*{box-sizing:border-box}body{margin:0;overflow-wrap:anywhere;font:1rem/1.5 system-ui;color:#17221e}main{min-height:100vh;padding:clamp(22px,6vw,90px)}h1,h2{line-height:1.04;text-wrap:balance}h1{font-size:clamp(2rem,7vw,6rem);margin:0 0 .65em;letter-spacing:-.04em}h2{font-size:clamp(1.25rem,3vw,2rem);margin:0 0 1em}input,select,textarea,button{font:inherit;padding:.65rem;border:1px solid currentColor;max-width:100%}input:not([type=checkbox]),textarea,select{width:100%;display:block;background:transparent;color:inherit}label{display:block;margin-bottom:1rem}button{background:#102524;color:white;padding-inline:1.15rem;cursor:pointer}button:disabled{opacity:.72}button:hover{text-decoration:underline}:focus-visible{outline:3px solid currentColor;outline-offset:3px}button:focus-visible{outline-color:#a22828}article{min-width:0}form+form{margin-top:1.5rem}output,[role=status]:not(:empty){display:block;margin-top:1rem;font-weight:bold}dl{margin:0}dd{margin-inline:0}dt{font-weight:bold}`;

const designs = {
  editorial: {
    css: `main{display:grid;grid-template-columns:1fr 1fr;gap:4vw;background:#f7f3e8}h1,h2{font-family:Georgia,serif;font-weight:normal}header{border-top:5px solid;padding-top:1.75rem}article{padding:1.7rem 0;border-top:1px solid}button{border-radius:3rem;padding-inline:2rem}aside{font:italic 3rem Georgia;color:#905034}@media(max-width:700px){main{display:block}}`,
    jsx: `<main><header><h1>{brand}</h1><aside aria-hidden="true">{surface.tasks.length.toString().padStart(2,"0")}</aside></header><section>{panels}</section></main>`,
  },
  utilitarian: {
    css: `main{background:#eef1f6;padding:4vw}h1{font:700 clamp(1.7rem,4vw,3rem) monospace}ol{list-style:none;padding:0;border-top:3px solid #163b95}li{display:grid;grid-template-columns:3rem 1fr;border-bottom:1px solid #617089;padding:1.4rem 0}article{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,260px),1fr));gap:1rem}h2{font-size:1.1rem}b{font:1.1rem monospace;color:#143c89}button{background:#143c89}form{align-self:start}input{background:white!important}`,
    jsx: `<main><h1>{brand}</h1><ol>{panels.map((panel,i)=><li key={panel.key}><b aria-hidden="true">{i+1}</b>{panel}</li>)}</ol></main>`,
  },
  expressive: {
    css: `main{background:#281638;color:#fff4ea}h1{font-weight:900}section{display:grid;gap:1.25rem;grid-template-columns:repeat(auto-fit,minmax(min(100%,290px),1fr))}article{background:#fcddd4;color:#281638;border-radius:1.8rem;padding:1.65rem;position:relative}article:nth-child(even){background:#d6fb8c}h2{font-weight:850}button{background:#281638;border-radius:.6rem;width:100%}header{display:flex;align-items:flex-start;justify-content:space-between;gap:1rem}svg{width:15%;flex:none;color:#d6fb8c}`,
    jsx: `<main><header><h1>{brand}</h1><svg aria-hidden="true" viewBox="0 0 100 100"><path fill="currentColor" d="M50 0L60 30L86 14L70 40L100 50L70 60L86 86L60 70L50 100L40 70L14 86L30 60L0 50L30 40L14 14L40 30Z"/></svg></header><section>{panels}</section></main>`,
  },
};

function generate(directionId) {
  if (!Object.hasOwn(designs, directionId)) throw Error("Unknown direction");
  const { css, jsx } = designs[directionId];
  return `/** Editable experience layout. Task contracts and host gateway are injected at build time. */
import {text,isBuyerTask,type View,type OfferSelection} from "@veyndo/ui-headless";
import { TaskPanel } from "@veyndo/ui-patterns";

export default function Experience({surface,locale,dispatch,brand,selection}: View & {brand:string;selection?:OfferSelection}) {
  const request = surface.tasks.find(t=>t.actions.some(a=>a.operation==="commerce.offers.request"))
  const panels = surface.tasks.filter(t=>!selection||!isBuyerTask(t)).map(task => <TaskPanel key={task.id} task={task} dispatch={dispatch} locale={locale}/>);
  if(selection&&request)for(const offer of selection.offers)panels.unshift(
    <article key={JSON.stringify([offer.offerId,offer.offerVersion])}>
      <h2>{offer.offerId}</h2>
      <button onClick={()=>selection.choose(offer)}>{text(request,locale,request.goalKey)}</button>
    </article>
  )
  return <><style>{${JSON.stringify(base + css)}}</style>${jsx}</>
}
`;
}

// Restrict source imports before bundling, including paths in type-only imports.
// This is a build boundary. Runtime confinement relies on sandbox+CSP and the host's scope checks.
function checkSource(source) {
  if (!source || Buffer.byteLength(source) > 96 * 1024)
    throw Error("Invalid source size");
  const file = ts.createSourceFile(
    "Experience.tsx",
    source,
    ts.ScriptTarget.Latest,
    true,
    ts.ScriptKind.TSX,
  );
  function visit(node) {
    if (
      (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) &&
      node.moduleSpecifier &&
      !allowed.has(node.moduleSpecifier.text)
    )
      throw Error("Unapproved dependency");
    if (
      ts.isImportEqualsDeclaration(node) ||
      node.kind === ts.SyntaxKind.ImportKeyword ||
      (ts.isIdentifier(node) &&
        [
          "require",
          "eval",
          "fetch",
          "XMLHttpRequest",
          "WebSocket",
          "indexedDB",
        ].includes(node.text))
    )
      throw Error("Unapproved API");
    ts.forEachChild(node, visit);
  }
  visit(file);
}

export async function buildExperience(plan, directionId, manualSource) {
  const { surface } = plan;
  const direction = plan.directions.find((d) => d.id === directionId);
  if (
    !direction ||
    !surface?.tasks?.length ||
    surface.missingBindings.length ||
    surface.channel === "agent"
  )
    throw Error("Incomplete plan");
  const source = manualSource ?? generate(directionId);
  checkSource(source);
  const bindings = surface.tasks.flatMap((t) =>
    t.actions.map((a) => {
      if (
        !t.instanceId ||
        a.operation !== a.contract?.name ||
        !a.contract.inputSchema
      )
        throw Error("Unbound action");
      return {
        taskId: t.id,
        instanceId: t.instanceId,
        actionId: a.id,
        operation: a.operation,
      };
    }),
  );
  if (
    !bindings.length ||
    new Set(surface.tasks.map((t) => t.id)).size !== surface.tasks.length
  )
    throw Error("Ambiguous tasks");
  const brandName = direction.tokens.brandName;
  const props = JSON.stringify({ surface, brand: brandName });
  if (Buffer.byteLength(props) > 512 * 1024) throw Error("Oversized plan");
  const bootstrap = `import {createRoot} from "react-dom/client";
import {frameDispatch} from "@veyndo/ui-headless";
import Experience from "generated:layout";
const locale=navigator.language;
document.documentElement.lang=locale;
const props=JSON.parse(${JSON.stringify(props)});
document.title=props.brand;
const root=createRoot(document.querySelector("#app"));
function render(locale,selection){
  document.documentElement.lang=locale;
  root.render(<Experience {...props} locale={locale} dispatch={dispatch} selection={selection}/>);
}
const dispatch=frameDispatch(render);
render(locale);`;
  const result = await build({
    absWorkingDir: root,
    stdin: { contents: bootstrap, loader: "tsx", resolveDir: root },
    nodePaths: [join(root, "node_modules")],
    platform: "browser",
    write: false,
    bundle: true,
    minify: true,
    jsx: "automatic",
    metafile: true,
    define: { "process.env.NODE_ENV": '"production"' },
    plugins: [
      {
        name: "layout",
        setup(b) {
          b.onResolve({ filter: /^generated:layout$/ }, () => ({
            path: "layout",
            namespace: "guest",
          }));
          b.onLoad({ filter: /.*/, namespace: "guest" }, () => ({
            contents: source,
            loader: "tsx",
            resolveDir: root,
          }));
          b.onResolve({ filter: /.*/, namespace: "guest" }, (args) => {
            if (!allowed.has(args.path))
              throw Error("Dependency not permitted");
          });
        },
      },
    ],
  });
  const js = result.outputFiles[0].text;
  if (/<\/script/i.test(js) || Buffer.byteLength(js) > 1024 * 1024)
    throw Error("Unsafe bundle");
  const html = `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title></title></head><body><div id="app"></div><script>${js}</script></body></html>`;
  const dependencies = {};
  for (const name of [
    "react",
    "react-dom",
    "@veyndo/ui-headless",
    "@veyndo/ui-patterns",
  ]) {
    dependencies[name] = JSON.parse(
      await readFile(join(root, "node_modules", name, "package.json"), "utf8"),
    ).version;
  }
  const hashes = {};
  for (const file of Object.keys(result.metafile.inputs).sort()) {
    if (file.startsWith("guest:") || file === "<stdin>") continue;
    hashes[file] = digest(await readFile(resolve(root, file)));
  }
  const manifest = {
    version: 1,
    directionId,
    profileId: surface.profileId,
    profileVersion: surface.profileVersion,
    channel: surface.channel,
    bindings,
    dependencies,
    dependencyDigest: digest(JSON.stringify(hashes)),
    sourceDigest: digest(source),
    artifactDigest: digest(html),
  };
  return {
    profileId: surface.profileId,
    brandName,
    directionId,
    html,
    source,
    manifest,
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [file, direction, out, manual] = process.argv.slice(2);
  if (!out)
    throw Error("experience PLAN.json DIRECTION OUTPUT.json [LAYOUT.tsx]");
  const artifact = await buildExperience(
    JSON.parse(await readFile(file, "utf8")),
    direction,
    manual ? await readFile(manual, "utf8") : undefined,
  );
  await writeFile(out, JSON.stringify(artifact), { flag: "wx" });
  console.log(artifact.manifest.artifactDigest);
}
