"""Generate typed operation contracts from the compiled canonical registry."""
import argparse,json,re,subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]

def identifier(name):return ''.join(x.capitalize() for x in re.split('[^a-zA-Z0-9]',name))
def ts(schema):
    if 'const' in schema:return json.dumps(schema['const'])
    if 'enum' in schema:return ' | '.join(json.dumps(v) for v in schema['enum']) or 'never'
    kind=schema.get('type')
    if isinstance(kind,list):return ' | '.join(ts({**schema,'type':t}) for t in kind)
    if kind=='null':return 'null'
    if kind in ['integer','number']:return 'number'
    if kind=='boolean':return 'boolean'
    if kind=='string':return 'string'
    if kind=='array':return 'Array<'+ts(schema.get('items',{}))+'>'
    if kind=='object' and not schema.get('properties') and isinstance(schema.get('additionalProperties'), dict):
        return 'Record<string, '+ts(schema['additionalProperties'])+'>'
    if kind=='object' and schema.get('properties'):
        required=schema.get('required',[])
        props='; '.join(json.dumps(k)+('' if k in required else '?')+': '+ts(v) for k,v in schema['properties'].items())
        # Intersect open records with JSON so typed optional properties also nest safely.
        return '{ '+props+' }'+('' if schema.get('additionalProperties') is False else ' & Record<string, JsonValue>')
    return 'JsonValue'

class Wit:
    def __init__(self):self.types=[];self.names=set()
    def type(self,schema,name):
        kind=schema.get('type')
        if isinstance(kind,list):
            rest=[k for k in kind if k!='null']
            if len(rest)==1 and len(rest)<len(kind):return 'option<'+self.type({**schema,'type':rest[0]},name)+'>'
            return 'string' # Explicit canonical JSON for unrepresentable JSON unions.
        if kind in ['integer','number','boolean','string']:return {'integer':'s64','number':'f64','boolean':'bool','string':'string'}[kind]
        if kind=='array':return 'list<'+self.type(schema.get('items',{}),name+'-item')+'>'
        if kind=='object' and schema.get('properties'):
            if name in self.names:raise ValueError('Colliding WIT type '+name)
            self.names.add(name);required=schema.get('required',[]);fields=[]
            for k,v in schema['properties'].items():
                key=re.sub(r'([a-z0-9])([A-Z])',r'\1-\2',k).replace('_','-').lower()
                typ=self.type(v,name+'-'+key)
                if k not in required:typ='option<'+typ+'>'
                fields.append('    %'+key+': '+typ+',')
            self.types.append('  record '+name+' {\n'+'\n'.join(fields)+'\n  }');return name
        return 'string' # JSON object without declared fields is an explicitly opaque JSON string.

# The typed operations graph: every operation carries complete facts (components/core/src/operation_facts.rs).
FACT_VALUES={'audience':{'shopper','merchant'},'risk':{'low','medium','high'},
    'reversibility':{'reversible','compensatable','irreversible'},'cost':{'free','standard','batch','provider','model'}}
EFFECTS={'email','payment','externalCall','modelCall','publication','backgroundJob','event'}
def check_facts(ops):
    """Refuse an operation without complete typed facts, or with edges to operations that do not exist."""
    names={o['name'] for o in ops}
    for o in ops:
        name=o['name'];f=o.get('facts')
        if not isinstance(f,dict):raise ValueError(name+': typed facts missing')
        if f.get('audience') not in FACT_VALUES['audience'] or f.get('risk') not in FACT_VALUES['risk']:raise ValueError(name+': audience or risk missing')
        rev=f.get('reversibility') or {}
        if rev.get('kind') not in FACT_VALUES['reversibility']:raise ValueError(name+': reversibility missing')
        if rev.get('kind')=='compensatable' and rev.get('by') not in names:raise ValueError(name+': compensation is no operation')
        if o.get('cost') not in FACT_VALUES['cost'] or not isinstance(o.get('requiresApproval'),bool):raise ValueError(name+': cost or approval missing')
        if not isinstance(f.get('permissions'),list) or not isinstance(f.get('writes'),bool):raise ValueError(name+': permissions or writes missing')
        data=f.get('data') or {}
        if not all(isinstance(data.get(k),bool) for k in ('pii','money','stock')) or not isinstance(data.get('entities'),list):raise ValueError(name+': affected data missing')
        if not set(f.get('effects',[None]))<=EFFECTS:raise ValueError(name+': unknown side effect')
        if not set(f.get('requires',[]))<=names:raise ValueError(name+': required operation does not exist')
        if o['readOnly'] and f['writes']:raise ValueError(name+': read-only operation declares writes')
        if rev['kind']=='irreversible' and f['writes'] and not o['requiresApproval']:raise ValueError(name+': irreversible change without approval')
def facts_negative_controls(ops):
    import copy
    def rejects(mutate):
        broken=copy.deepcopy(ops);mutate(broken)
        try:check_facts(broken)
        except ValueError:return True
        return False
    first=next(i for i,o in enumerate(ops) if o['facts']['writes'])
    controls=[lambda b:b[0].pop('facts'),lambda b:b[0]['facts'].pop('risk'),
        lambda b:b[first]['facts'].update(reversibility={'kind':'compensatable','by':'no.such.operation'}),
        lambda b:b[0]['facts'].update(requires=['no.such.operation']),lambda b:b[0]['facts']['data'].pop('pii'),
        lambda b:b[0].update(cost='cheap'),lambda b:b[0]['facts'].update(effects=['teleport']),
        lambda b:b[first].update(readOnly=True),
        lambda b:(b[first]['facts'].update(reversibility={'kind':'irreversible'}),b[first].update(requiresApproval=False))]
    assert all(rejects(c) for c in controls),'Operation facts gate accepted a broken registry'

def check_task_contracts(ops):
    """Refuse an untyped modular operation, including a catch-all object with no required fields."""
    for op in ops:
        if not op['name'].startswith('commerce.'):
            continue
        for direction in ('inputSchema', 'outputSchema'):
            schema = op.get(direction) or {}
            fields = schema.get('properties') or {}
            required = schema.get('required') or []
            if (schema.get('type') != 'object' or not fields
                    or (direction == 'outputSchema' and not required)
                    or any(key not in fields or 'type' not in fields[key] for key in required)):
                raise ValueError(f"{op['name']}: missing concrete {direction}")


def outputs():
    registry=json.loads(subprocess.check_output([str(ROOT/'target/debug/veyndo'),'--operation-contracts'],cwd=ROOT))
    ops=registry['operations'];assert len(ops)>100 and len({o['name'] for o in ops})==len(ops)
    check_facts(ops);facts_negative_controls(ops)
    check_task_contracts(ops)
    sample = next(o for o in ops if o['name'] == 'commerce.tasks.plan')
    for invalid in [None, {'type':'object'}, {'type':'object','properties':{'id':{'type':'string'}}}]:
        try:
            check_task_contracts([{**sample, 'outputSchema':invalid}])
        except ValueError:
            continue
        raise AssertionError('Accepted empty task result')
    declared_outputs={o['name']:o['outputSchema'] for o in ops if 'outputSchema' in o}
    out={};prefix='/** Generated native operation input contracts; do not edit. */\n'
    out['extensions/sdk/generated/operations.json']=json.dumps(registry,indent=2)+'\n'
    envelopes=[];w=Wit();functions=[];chunks=[]
    for index in range(0,len(ops),12):
        group=ops[index:index+12];part=str(index//12)
        body='export interface Inputs'+part+' {\n'+''.join('  '+json.dumps(o['name'])+': '+ts(o['inputSchema'])+';\n' for o in group)+'}\n'
        # A chunk without open JSON fields imports nothing, so the type check sees no unused import.
        text=prefix+'/** Native input DTOs; opaque JSON fields remain explicit. */\n'+('import type { JsonValue } from "./value";\n' if 'JsonValue' in body else '')+body
        out['frontend/src/kit/api/generated/operations/inputs-'+part+'.ts']=text;chunks.append(part)
    out['frontend/src/kit/api/generated/operations/value.ts']=prefix+'/** JSON values for deliberately open operation fields. */\nexport type JsonValue = null | boolean | number | string | JsonValue[] | { [key: string]: JsonValue };\n'
    out['frontend/src/kit/api/generated/operations/index.ts']=prefix+'/** The registry determines operation names, requests and declared results. */\n'+''.join('import type { Inputs'+n+' } from "./inputs-'+n+'";\n' for n in chunks)+'export type OperationInputs = '+' & '.join('Inputs'+n for n in chunks)+';\nexport type OperationName = keyof OperationInputs;\nexport type OperationCall<N extends OperationName> = { name: N; arguments: OperationInputs[N] };\n'
    declarations=''.join('  '+json.dumps(name)+': '+ts(schema)+';\n' for name,schema in declared_outputs.items())
    if 'JsonValue' in declarations:
        out['frontend/src/kit/api/generated/operations/index.ts']+='import type { JsonValue } from "./value";\n'
    out['frontend/src/kit/api/generated/operations/index.ts']+='export interface OperationOutputs {\n'+declarations+'}\n'
    for o in ops:
        name=o['name'].replace('.','-').replace('_','-');typ=w.type(o['inputSchema'],name+'-input')
        functions.append('  '+name+': func(input: '+typ+') -> result<string, string>;')
        envelopes.append({'type':'object','required':['jsonrpc','id','method','params'],'additionalProperties':False,'properties':{'jsonrpc':{'const':'2.0'},'id':{'type':['string','integer']},'method':{'const':'tools/call'},'params':{'type':'object','required':['name','arguments'],'additionalProperties':False,'properties':{'name':{'const':o['name']},'arguments':o['inputSchema']}}}})
    out['extensions/sdk/generated/operations.wit']='// Generated typed input ABI. Undeclared JSON fields and results are canonical JSON strings.\npackage veyndo:operations@1.0.0;\ninterface inputs {\n'+'\n'.join(w.types+functions)+'\n}\n'
    if declared_outputs:
        results=Wit();bindings=[];typed_functions=[]
        for operation,schema in declared_outputs.items():
            name=operation.replace('.','-').replace('_','-')
            bindings.append(name+'-input')
            typ=results.type(schema,name+'-output')
            typed_functions.append('  '+name+': func(input: '+name+'-input) -> result<'+typ+', string>;')
        out['extensions/sdk/generated/operations.wit']+='\ninterface typed-results {\n  use inputs.{'+', '.join(bindings)+'};\n'+'\n'.join(results.types+typed_functions)+'\n}\n'
    api={'openapi':'3.1.0','info':{'title':'Veyndo native MCP operations','version':'1.0.0'},'paths':{'/mcp':{'post':{'operationId':'nativeToolsCall','description':'Native operation input contracts. tools/list and full MCP negotiation remain documented separately. Authorization is current per operation.','security':[{'bearerAuth':[]}],'requestBody':{'required':True,'content':{'application/json':{'schema':{'oneOf':envelopes}}}},'responses':{'200':{'description':'MCP JSON-RPC result or operation error. Declared schemas describe structuredContent by tool name.'},'401':{'description':'Missing or invalid identity'},'403':{'description':'Current access denied'}}}}},'components':{'securitySchemes':{'bearerAuth':{'type':'http','scheme':'bearer'}}}}
    api['paths']['/mcp']['post']['x-veyndo-operation-outputs']=declared_outputs
    out['extensions/sdk/generated/openapi.json']=json.dumps(api,indent=2)+'\n'
    script="import prettier from 'prettier';let input='';for await(const c of process.stdin)input+=c;const values=JSON.parse(input);for(const [name,text] of Object.entries(values))if(name.endsWith('.ts'))values[name]=await prettier.format(text,{parser:'typescript'});process.stdout.write(JSON.stringify(values));"
    return json.loads(subprocess.check_output(['node','--input-type=module','-e',script],input=json.dumps(out).encode(),cwd=ROOT/'frontend'))

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--check',action='store_true');args=parser.parse_args()
    for name,text in outputs().items():
        path=ROOT/name
        if args.check:assert path.exists() and path.read_text()==text,'Generated contract drift: '+name
        else:path.parent.mkdir(parents=True,exist_ok=True);path.write_text(text)
    if args.check:
        import sys
        subprocess.run([sys.executable, ROOT/'scripts/testing/project_profiles.py'], cwd=ROOT, check=True)
    print('PASS compiled registry -> typed facts (negative controls rejected), TS/WIT inputs and declared outputs, and OpenAPI')
if __name__=='__main__':main()
