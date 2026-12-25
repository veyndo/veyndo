"""Publishes the file that comes with a digital article, as a merchant uploads it."""
import json
import urllib.request
import uuid


def publish(base, headers, sku, text):
    """The ID of a public text file at the product; without one the shop takes no order of a digital article."""
    boundary, title = 'download-' + uuid.uuid4().hex, json.dumps(dict.fromkeys(('en', 'de', 'fr', 'es'), 'Guide'))
    field = lambda name, value, more='': f'--{boundary}\r\nContent-Disposition: form-data; name="{name}"{more}\r\n\r\n{value}\r\n'
    body = field('title', title) + field('kind', 'download') + field('file', text, '; filename="guide.txt"\r\nContent-Type: text/plain') + f'--{boundary}--\r\n'

    def send(path, content, kind, method):
        request = urllib.request.Request(base + path, data=content.encode(), headers={**headers, 'Content-Type': kind}, method=method)
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)
    asset = send(f'/api/merchant/products/{sku}/assets', body, 'multipart/form-data; boundary=' + boundary, 'POST')
    send('/api/merchant/assets/' + asset['id'], json.dumps({'public': True, 'digest': asset['digest']}), 'application/json', 'PUT')
    return asset['id']
