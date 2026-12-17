"""Explicit full-source inventory and reviewed adapter locks, not proof coverage claims."""
import hashlib,json,re
from extract import kernel_source,KERNEL_FILES
from layout import check_layout
STATUSES={'unproved','extracted-policy','reviewed-binding','conformance-driver'}

def digest(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def current_sources(root):return {str(p.relative_to(root)):p for p in sorted([*(root/'src').rglob('*.rs'),*(root/'crates').rglob('*.rs'),*(root/'components').rglob('*.rs'),*(root/'extensions').rglob('*.rs')])}
def inputs(root):
    files=[*(root/'reference').glob('automation-*.json'),root/'Cargo.toml',root/'components.lock.json',root/'extensions/apps/marketplaces/Cargo.toml',root/'extensions/apps/marketplaces/Cargo.lock',root/'extensions/apps/marketplaces/Dockerfile',root/'extensions/services/app-storage/Cargo.toml',root/'extensions/services/app-storage/model/Cargo.toml',root/'extensions/services/app-storage/Cargo.lock',root/'extensions/services/app-storage/tests/schema.sql',*(root/'crates').glob('*/Cargo.toml'),root/'Cargo.lock',*(root/'src').rglob('*.sql'),*(root/'src/ucp').glob('*.json'),*(root/'components').glob('*/migrations/*.sql'),*(root/'extensions/services/connectors/migrations').glob('*.sql'),*(root/'fixtures').glob('*.json'),
           root/'extensions/sdk/host-exchange-v1.json',root/'extensions/sdk/native-asset-actions.json',root/'frontend/package.json',root/'frontend/package-lock.json',root/'frontend/scripts/precompress.mjs',root/'deploy/Dockerfile',
           root/'proof/Commerce/Claims.lean',root/'proof/domain-inventory.json',*(root/'proof/Commerce/Claims').glob('*.lean'),root/'proof/lakefile.toml',root/'proof/lean-toolchain',
           root/'scripts/formal.py',*(root/'scripts/formal').glob('*.py'),root/'.github/workflows/verify.yml',
           *(root/'crates/cognition/prompts').glob('*'),*(root/'crates/cognition/evals').glob('*.json'),root/'scripts/testing/prompt_governance.py']
    files.append(root/'crates/automation/reference/automation-registry.json')
    files.extend([root/'src/migrations/history.sha256', root/'scripts/components.py', root/'components.json', root/'src/project/catalog.json', root/'scripts/module_contracts.py', root/'crates/modules/src/pricing.sha256'])
    return {str(p.relative_to(root)):p for p in sorted(files)}
def check(root,manifest):
    check_layout(root,manifest)
    actual=current_sources(root);recorded=manifest['sources']
    if set(actual)!=set(recorded):raise ValueError('Unclassified/removed Rust source: '+str(set(actual)^set(recorded)))
    for name,path in actual.items():
        row=recorded[name]
        if row['status'] not in STATUSES:raise ValueError('Unknown verification status')
        if row['sha256']!=digest(path):raise ValueError('Source needs explicit verification review: '+name)
    dependencies=inputs(root)
    if set(dependencies)!=set(manifest.get('inputs',{})):raise ValueError('Unclassified schema/build/proof input')
    for name,path in dependencies.items():
        if manifest['inputs'][name]['sha256']!=digest(path):raise ValueError('Schema/build/proof input needs explicit review: '+name)
    kernel=kernel_source(root)
    for fn,row in manifest['policies'].items():
        if not re.search(r'pub fn '+re.escape(fn)+r'\(',kernel):raise ValueError('Policy removed: '+fn)
        for binding in row['bindings']:
            text=(root/binding).read_text()
            # Reviewed whole-file hash above prevents unnoticed bypasses. This is
            # a connection-presence guard, not a proof of all surrounding Rust.
            if not re.search(r'(?:verified_kernel|crate::verified_kernel)::'+re.escape(fn)+r'\(',text):
                raise ValueError('Production policy disconnected: '+fn+' in '+binding)
        if not row['bindings'] or not row['theorems']:raise ValueError('Policy lacks binding/property')
    return {'rustModules':len(actual),'extractedPolicyModules':sum(x['status']=='extracted-policy'for x in recorded.values()),
            'reviewedBindingModules':sum(x['status']=='reviewed-binding'for x in recorded.values()),
            'unprovedModules':sum(x['status']=='unproved'for x in recorded.values()),
            'reviewedSchemaBuildProofInputs':len(dependencies),'entireCoreProved':False}

def record(root,manifest,reason):
    if not reason.strip():raise ValueError('Explicit review reason required')
    binding_files={b for row in manifest['policies'].values()for b in row['bindings']}
    old=manifest.get('sources',{});rows={}
    for name,path in current_sources(root).items():
        status='extracted-policy'if name in KERNEL_FILES else'reviewed-binding'if name in binding_files else'conformance-driver'if name=='src/bin/verified_kernel/main.rs' or name.startswith('src/bin/verified_kernel/')else'unproved'
        rows[name]={'status':status,'sha256':digest(path),'review':reason if old.get(name,{}).get('sha256')!=digest(path) else old[name]['review']}
    manifest['sources']=rows
    prior=manifest.get('inputs',{})
    manifest['inputs']={name:{'sha256':digest(path),'review':reason if prior.get(name,{}).get('sha256')!=digest(path) else prior[name]['review']}for name,path in inputs(root).items()}
    (root/'proof/manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
