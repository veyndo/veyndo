from playwright.sync_api import sync_playwright
from pathlib import Path
with sync_playwright() as pw:
 b=pw.chromium.launch()
 for name,w,h in [('rental',1100,700),('studio',620,703),('mobile',390,844)]:
  p=b.new_page(viewport=dict(width=w,height=h),device_scale_factor=1.5)
  p.on('pageerror',lambda e: print(str(e)[:150]))
  p.route('**/store-api/**',lambda r:r.fulfill(json={'models':[{'id':i,'parameters':{'fulfilmentMode':'loan_and_return' if i=='rental' else 'deliver'}} for i in ['physical-goods','rental','subscription','usage-billing']],'pool':{'totalCapacity':4},'entitlements':[]}))
  p.goto('http://localhost:5328/preview.html?'+name,wait_until='networkidle')
  print(p.locator('body').inner_text()[:280])
  if name=="studio":
   p.get_by_text("TaskSpec-Plan erzeugen",exact=True).click()
   p.get_by_text("orders.manage_obligations",exact=True).first.wait_for()
  if name=='rental':
   p.get_by_text("physical-goods",exact=True).click()
   p.screenshot(path="docs/assets/readme/v4-sale.png")
   p.get_by_text("rental",exact=True).first.click()
  p.screenshot(path='docs/assets/readme/v4-'+name+'.png')
  p.close()
