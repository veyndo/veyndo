"""Prove the verification gate rejects representative broken policies and stale/disconnected source bindings."""
import copy,json,os,pathlib,re,subprocess,tempfile
from extract import Parser,generated,kernel_source
from registry import check
from axioms import source_check,dependency_check
from layout_tests import controls
import domain_inventory

MUTANTS=[
 ("decision_admissible", "context &&", "true &&"),
 ("decision_admissible", "versions &&", "true &&"),
 ("decision_admissible", "identical &&", "true &&"),
 ("decision_admissible", "complete &&", "true &&"),
 ("decision_admissible", "&& satisfied", "&& true"),
 ("delegation_admissible", "contained &&", "true &&"),
 ("delegation_admissible", "reserved <= ceiling", "true"),
 ("delegation_admissible", "requested <= ceiling.saturating_sub(reserved)", "requested <= ceiling"),
 ("planning_request_admissible", "read_only || planning_post", "true"),
 ("planning_request_admissible", "read_only || planning_post", "read_only"),
 ("agent_preview_admissible", "active &&", "true &&"),
 ("agent_preview_admissible", "personal &&", "true &&"),
 ("agent_preview_admissible", "same_owner &&", "true &&"),
 ("agent_preview_admissible", "&& current", "&& true"),
 ("agent_preview_admissible", "!private_preview ||", "true ||"),
 ("job_completion_admissible", "!cancel_requested || !succeeded", "true"),
 ("source_activation_admissible", "!imported || !active || reviewed", "true"),
 ("native_lifecycle_admissible", "native &&", "true &&"),
 ("native_lifecycle_admissible", "&& rights &&", "&& true &&"),
 ("native_lifecycle_admissible", "&& guards", "&& true"),
 ("app_submission_admissible","private_inbox &&","true &&"),
 ("app_submission_admissible","&& live_scope","&& true"),
 ("app_submission_admissible","&& current_cart","&& true"),
 ("admin_payment_admissible","!is_admin || manual || simulated","true"),
 ("carrier_booking_admissible","is_open &&","true &&"),
 ("carrier_booking_admissible","!closed &&","true &&"),
 ("carrier_booking_admissible","!labelled &&","true &&"),
 ("carrier_booking_admissible","!occupied || same","true"),
 ("delivery_split_admissible","is_open &&","true &&"),
 ("delivery_split_admissible","!terminal &&","true &&"),
 ("delivery_split_admissible","moving > 0","true"),
 ("delivery_split_admissible","moving < available","true"),
 ("auth_factor_admissible", "!required || verified", "true"),
 ("external_amount_admissible", "gross <= 1000000000000", "true"),
 ("external_amount_admissible", "tax <= gross", "true"),
 ("external_amount_admissible", "rate <= 100000", "true"),
 ("external_amount_admissible", "rate != 0 || tax == 0", "true"),
 ("external_paid_total_admissible", "paid &&", "true &&"),
 ("external_paid_total_admissible", "calculated > 0", "true"),
 ("external_paid_total_admissible", "calculated == declared", "true"),
 ("b2b_budget_admissible","spent <= limit","true"),
 ("b2b_budget_admissible","requested <= limit.saturating_sub(spent)","true"),
 ("b2b_approval_admissible","different &&","true &&"),
 ("b2b_approval_admissible","&& authorized","&& true"),
 ("pos_cash_admissible","authorized &&","true &&"),
 ("pos_cash_admissible","total <= tender","true"),
 ("pos_cash_admissible","&& reviewed","&& true"),
 ("pos_cash_admissible","tender <= 1000000000000","true"),
 ("experiment_result_admissible","final_look &&","true &&"),
 ("experiment_result_admissible","&& enough_units","&& true"),
 ("experiment_result_admissible","&& positive_bound","&& true"),
 ("ai_price_admissible","minimum <= price","true"),
 ("ai_price_admissible","&& margin","&& true"),
 ("ai_autonomy_admissible","enabled &&","true &&"),
 ("ai_autonomy_admissible","&& daily_budget","&& true"),
 ("claim_render_admissible","confirmed &&","true &&"),
 ("claim_render_admissible","&& current_source","&& true"),
 ("persistent_key_admissible","personal &&","true &&"),
 ("persistent_key_admissible","&& administrator","&& true"),
 ("app_callback_admissible","capability &&","true &&"),
 ("app_callback_admissible","&& current_role","&& true"),
 ("app_package_authorized","pinned || bundled","true"),
 ("app_surface_admissible","current_package &&","true &&"),
 ("app_surface_admissible","&& allowed_action","&& true"),
 ("wasm_resources_admissible","elements <= 10000","true"),
 ("wasm_resources_admissible","pages <= 16","true"),
 ("native_asset_bypass","&& !hosted","&& true"),
 ("native_asset_bypass","native_asset &&","true &&"),
 ("channel_access_admissible","!is_private || merchant","true"),
 ("channel_access_admissible","preview && !mutating","preview"),
 ("channel_access_admissible","active &&","true &&"),
 ("currency_context_admissible","enabled &&","true &&"),
 ("currency_context_admissible","&& fresh","&& true"),
 ("app_service_transport_admissible","clean_url &&","true &&"),
 ("app_service_transport_admissible","loopback || private_origin","true"),
 ("notification_retry_admissible","rate_limited &&","true &&"),
 ("notification_retry_admissible","attempts < 8","true"),
 ("consent_admissible","current &&","true &&"),
 ("consent_admissible","fresh &&","true &&"),
 ("consent_admissible","&& chosen","&& true"),
 ("legal_checkout_admissible","accepted &&","true &&"),
 ("legal_checkout_admissible","!digital || immediate","true"),
 ("payment_transition_admissible","current <= 10 && next <= 10","true"),
 ("payment_transition_admissible","next > current","true"),
 ("resource_quota_admissible","limit > 0","true"),
 ("resource_quota_admissible","limit <= 1000000","true"),
 ("currency_scale_admissible","scale <= 6","true"),
 ("reservation_release_admissible","authorized && void_confirmed","authorized || void_confirmed"),
 ("reservation_release_admissible","uncaptured ||","true ||"),
 ("shop_request_admissible","paused && read_only","paused || read_only"),
 ("shop_request_admissible","settlement ||","true ||"),
 ("checkout_review_admissible","expected_total == actual_total","true"),
 ("checkout_review_admissible","revision_matches &&","true &&"),
 ("checkout_review_admissible","&& methods_confirmed","&& true"),
 ("app_review_admissible","distinct &&","true &&"),
 ("app_review_admissible","&& not_future","&& true"),
 ("app_review_admissible","age <= 86400","age <= 86401"),
 ("app_tool_admissible","enabled &&","true &&"),
 ("app_tool_admissible","&& authorized","&& true"),
 ("app_configuration_release_admissible","!extension || product || company","true"),
 ("app_configuration_release_admissible","!operational &&","true &&"),
 ("app_core_reference_admissible","product || private_data","true"),
 ("customer_group_net","configured &&","true &&"),
 ("customer_group_net","&& business","&& true"),
 ("destination_tax_admissible","condition","true"),
 ("destination_tax_admissible","country","true"),
 ("destination_tax_admissible","state","true"),
 ("destination_tax_admissible","postal","true"),
 ("destination_tax_admissible","date","true"),

 ("rule_xor_count","hits == 1","hits <= 1"),
 ("flow_delay_admissible","seconds <= 2592000","true"),
 ("app_read_admissible","!mutating","true"),
 ("platform_admissible","personal &&","true &&"),
 ("platform_admissible","granted &&","true &&"),
 ("app_flow_admissible","!read_only","true"),
 ('rule_authenticated','customer_present == required','true'),
 ('rule_boolean_comparison','neq && !equal','neq && equal'),
 ('discount_cap','total.min(requested)','requested'),
 ('stock_admissible','quantity <= stock','quantity >= stock'),
 ('reservation_admissible','requested <= ordered.saturating_sub(held)','requested <= ordered'),
 ('reservation_admissible','held <= ordered &&','true &&'),
 ('reservation_admissible','requested > 0','true'),
 ('refund_admissible','requested <= captured.saturating_sub(refunded)','true'),
 ('capture_admissible','requested <= authorized.saturating_sub(captured).saturating_sub(reserved)','true'),
 ('capture_admissible','requested > 0','true'),
 ('revision_admissible','current == expected','true'),
 ('replay_admissible','same_cart &&','true &&'),
 ('scope_admissible','authenticated &&','true &&'),
 ('scope_admissible','known_scope &&','true &&'),
 ('scope_admissible','!explicit && default_grant','explicit && default_grant'),
 ('order_edit_admissible','!terminal','true'),
 ('order_transition_admissible','edge_listed &&','true &&'),
 ('order_transition_admissible','&& target_listed','&& true'),
 ('order_transition_admissible','&& !source_terminal','&& true'),
 ('completion_admissible','payment_ready && deliveries_ready','payment_ready || deliveries_ready'),
 ('cancellation_admissible','!external_payment','true'),
 ('manual_payment_admissible','!external_payment','true'),
 ('download_admissible','!order_blocked','true'),
 ('checkout_contact_admissible','billing_present','true'),
 ('receipt_admissible','expected == received','true'),
 ('amount_sum','left.saturating_add(right)','left'),
 ('net_amount','gross.saturating_sub(tax)','gross'),
 ('line_total','unit.saturating_mul(quantity)','unit.saturating_add(quantity)'),
 ('line_total','unit.saturating_mul(quantity)','unit'),
 ('rounded_quotient','denominator.max(1) / 2','0'),
 ('rounded_quotient','denominator.max(1) / 2','denominator.max(1)'),
 ('offer_honoured','!expired &&','true &&'),
 ('offer_honoured','&& same_total','&& true'),
 ('offer_honoured','&& same_revision','&& true'),
 ('sovereign_request_admissible','own_provider && self_hosted','own_provider || self_hosted'),
 ('sovereign_request_admissible','!sovereign ||','sovereign ||'),
 ('merchant_scope_admissible','&& same_shop','&& true'),
 ('merchant_scope_admissible','has_credential &&','true &&'),
 ('workspace_length_admissible','length.saturating_sub(48) == 0','true'),
 ('workspace_length_admissible','length >= 2','length >= 1'),
]

def mutated(source,name,old,new):
    pattern=re.compile(r'(pub fn '+name+r'\([^{}]*\) -> (?:bool|u64) \{)([^{}]*)(\})')
    match=pattern.search(source)
    if not match:raise ValueError('Mutation target missing: '+name)
    body=re.sub(r'\s+',' ',match.group(2))
    if old not in body:raise ValueError('Mutation expression missing: '+name)
    return source[:match.start(2)]+body.replace(old,new,1)+source[match.end(2):]

def proof_failures(root):
    source=kernel_source(root)
    manifest=json.loads((root/'proof/manifest.json').read_text())
    claims=list((root/'proof/Commerce/Claims').glob('*.lean'))
    owners={name: [file for file in claims if any(re.search(r'\btheorem '+re.escape(theorem)+r'\b',file.read_text()) for theorem in row['theorems'])] for name,row in manifest['policies'].items()}
    if any(not files for files in owners.values()):raise ValueError('Policy has no domain proof module')
    toolchain=(root/'proof/lean-toolchain').read_text().strip()
    with tempfile.TemporaryDirectory(prefix='commerce-proof-mutations-')as temp:
        path=pathlib.Path(temp);(path/'Commerce/Claims').mkdir(parents=True);env={**os.environ,'LEAN_PATH':str(path)}
        for claim in claims:
            (path/'Commerce/Claims'/claim.name).write_text(claim.read_text())
        def compile_model(text,selected):
            model=path/'Commerce/Generated.lean';model.write_text(generated(Parser(text).parse()))
            run=subprocess.run(['elan','run',toolchain,'lean','Commerce/Generated.lean','-o','Commerce/Generated.olean'],cwd=path,env=env,capture_output=True,text=True)
            if run.returncode:raise ValueError('Mutation model could not compile: '+run.stdout+run.stderr)
            for claim in selected:
                result=subprocess.run(['elan','run',toolchain,'lean','Commerce/Claims/'+claim.name],cwd=path,env=env,capture_output=True,text=True)
                if result.returncode:return result
            return result
        baseline=compile_model(source,claims)
        if baseline.returncode:raise ValueError('Negative-control baseline failed: '+baseline.stdout+baseline.stderr)
        rejecting=[(f.name, re.sub(r'\s+',' ',re.search(r'pub fn '+f.name+r'\([^{}]*\) -> (?:bool|u64) \{([^{}]*)\}',source).group(1)).strip(), 'false' if f.result=='bool' else '0') for f in Parser(source).parse()]
        for name,old,new in [*MUTANTS,*rejecting]:
            # Each independent domain imports Generated directly. Run every
            # module owning this policy's registered claims against the mutant.
            result=compile_model(mutated(source,name,old,new),owners[name])
            if result.returncode==0:raise ValueError('Lean accepted broken policy '+name+': '+new)
            if not any(s in result.stdout for s in ['unsolved goals','Type mismatch','type mismatch','omega could not prove','Tactic `rfl` failed']):
                raise ValueError('Mutation failed for infrastructure rather than a property: '+result.stdout+result.stderr)
    return len(MUTANTS)+len(rejecting)

def closed_grammar():
    bad=['x + 1','x - 1','x * 2','x / x','x / 0','x / x.max(0)','x % 2','x.wrapping_add(1)','x as u64','if true { x } else { 0 }','{ x }',
         'std::cmp::min(x,1)','unsafe { x }','panic!("x")','0.5','18446744073709551616','let y = x; y','return x;']
    for body in bad:
        try:Parser('pub fn rejected(x: u64) -> u64 { '+body+' }').parse()
        except ValueError:continue
        raise ValueError('Unsupported Rust expression accepted: '+body)
    return len(bad)

def registry_failures(root):
    manifest=json.loads((root/'proof/manifest.json').read_text());name=next(iter(manifest['sources']))
    stale=copy.deepcopy(manifest);stale['sources'][name]['sha256']='0'*64
    unclassified=copy.deepcopy(manifest);del unclassified['sources'][name]
    disconnected=copy.deepcopy(manifest);disconnected['policies']['discount_cap']['bindings']=['src/lib.rs']
    for model in [stale,unclassified,disconnected]:
        try:check(root,model)
        except ValueError:continue
        raise ValueError('Broken source inventory accepted')
    return 3

def axiom_failures():
    for shortcut in ['sorry','admit','axiom invented : False','native_decide','unsafe def unchecked := true']:
        try:source_check(shortcut)
        except ValueError:continue
        raise ValueError('Proof shortcut accepted: '+shortcut)
    for axiom in ['sorryAx','Lean.ofReduceBool','inventedAssumption']:
        try:dependency_check("'CommerceKernel.check' depends on axioms: [propext, "+axiom+"]",['check'])
        except ValueError:continue
        raise ValueError('Transitive axiom accepted: '+axiom)
    try:dependency_check('', ['missing'])
    except ValueError:pass
    else:raise ValueError('Missing theorem audit accepted')
    return 9

def run(root):
    result={'brokenPoliciesRejectedByLean':proof_failures(root),'unsupportedSyntaxRejected':closed_grammar(),
            'staleUnclassifiedDisconnectedBindingsRejected':registry_failures(root),
            'proofShortcutsUnexpectedAxiomsMissingAuditsRejected':axiom_failures(),
            'domainInventoryThirdStatesRejected':domain_inventory.controls(root,set(json.loads((root/'proof/manifest.json').read_text())['policies'])),'baselineAccepted':True,'proofAndModuleLayoutBypassesRejected':controls(root)}
    report=root/'artifacts/formal-mutations.json';report.parent.mkdir(parents=True,exist_ok=True);report.write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps(result,indent=2));return result
if __name__=='__main__':run(pathlib.Path(__file__).resolve().parents[2])
