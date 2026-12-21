from playwright.sync_api import sync_playwright
from pathlib import Path
with sync_playwright() as pw:
 b=pw.chromium.launch()
 for name,w,h in [('rental',1100,780),('studio',1320,830),('mobile',390,844)]:
  p=b.new_page(viewport=dict(width=w,height=h),device_scale_factor=1.5)
  p.on('pageerror',lambda e: print(str(e)[:150]))
  p.route('**/store-api/**',lambda r:r.fulfill(json={'models':[{'id':i,'parameters':{'fulfilmentMode':'loan_and_return' if i=='rental' else 'deliver'}} for i in ['physical-goods','rental','subscription','usage-billing']],'pool':{'totalCapacity':4},'entitlements':[]}))
  p.goto('http://localhost:5328/preview.html?'+name,wait_until='networkidle')
  print(p.locator('body').inner_text()[:280])
  p.screenshot(path='docs/assets/readme/v4-'+name+'.png')
  p.close()
