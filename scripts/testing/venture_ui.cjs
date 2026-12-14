// Test the offline demo, generated workflows and exported native source against independent fixture records.
const {JSDOM}=require('../../frontend/node_modules/jsdom');
const fs=require('node:fs'), assert=require('node:assert/strict'), path=require('node:path');
const root=path.join(__dirname,'../..');
let exported;
const {window:w}=new JSDOM(fs.readFileSync(path.join(root,'docs/venture-demo.html'),'utf8'),{
 runScripts:'dangerously',beforeParse(w){
  w.scrollTo=()=>{};w.structuredClone=structuredClone;
  w.URL.createObjectURL=x=>{exported=x;return 'blob:example'};
  w.Blob=Blob;w.URL.revokeObjectURL=()=>{};w.HTMLAnchorElement.prototype.click=()=>{};
 }});
const doc=w.document,el=s=>doc.querySelector(s),all=s=>[...doc.querySelectorAll(s)];
const click=(a,k)=>el('[data-act="'+a+'"]'+(k===undefined?'':'[data-key="'+k+'"]')).click();
const select=(id,v)=>{el('#'+id).value=v;el('#'+id).dispatchEvent(new w.Event(id==='query'?'input':'change',{bubbles:true}))};
(async()=>{
 for(const lang of [1,2,3,0]){
  select('lang',lang);
  assert.equal(all('.card').length,3);
  assert.equal(el('.tag').closest('article'),el('.card'));
 }
 for(let r=0;r<2;r++){
  click('round',r);
  select('scenario','scarce');assert.equal(el('.tag').closest('article'),all('.card')[2]);
  select('scenario','baseline');assert.equal(el('.tag').closest('article'),el('.card'));
  click('portfolio');
  const whole=JSON.parse(await exported.text());
  if(process.argv[2+r])assert.deepEqual(whole,JSON.parse(fs.readFileSync(path.join(process.argv[2+r],'selected.json'))));
  for(const [i,name] of ['store','lease','resale'].entries()){
   click('open',i);select('group','table');click('next');assert.equal(all('.tile').length,9);
   select('group','');select('query','AT0499');assert.equal(all('.tile').length,1);click('select',499);
   el('#amount').value=23456;click('edit');
   const revision=JSON.parse(await exported.text());
   assert.equal(revision.catalogue[499].terms[name].priceMinor,23456);
   click('source');const src=JSON.parse(await exported.text());
   assert.equal(src.offers.at(-1).id,'atelier_0499');assert.equal(src.appendOffers,true);
   const payload=JSON.parse(el('#data').textContent).rounds[r].branches[i];
   if(process.argv[2+r])assert.deepEqual(src,JSON.parse(fs.readFileSync(path.join(process.argv[2+r],String(payload.tier),name+'_024.json'))));
   for(let j=0;j<20&&el('[data-act="step"]');j++)click('step');
   assert.ok(all('.history li').length>=5);assert.equal(el('[data-act="step"]'),null);
   click('reset');assert.equal(el('.history'),null);click('back')
  }
 }
 console.log('PASS 4 locales, scenario reversal, two rounds, 500th SKU, workflow, reset and package export');
 w.close();
})().catch(e=>{console.error(e);process.exitCode=1;w.close()})
