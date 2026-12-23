#!/usr/bin/env python3
"""MEDIA_STORAGE=object against a local MinIO: public page images redirect to the CDN base, checked files to signed URLs after Core's checks, and an unavailable bucket falls back to streaming."""
import json
import os
import socket
import urllib.error
import urllib.request
import uuid
from testing.object_store import ObjectStore
from testing.runtime import ROOT, artifact_path, serve, stop

env = dict(os.environ)
server = log = store = None


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


raw = urllib.request.build_opener(NoRedirect)


def fetch(url, headers=None):
    """Status, headers and body of one request, without following redirects."""
    try:
        with raw.open(urllib.request.Request(url, headers=headers or {}), timeout=30) as r:
            return r.status, r.headers, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.headers, e.read()


def call(path, body=None, headers=None, method=None, expected=200):
    request = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                     headers={'Content-Type': 'application/json', **(headers or {})},
                                     method=method or ('GET' if body is None else 'POST'))
    try:
        with urllib.request.urlopen(request, timeout=30) as r:
            code, value = r.status, json.load(r)
    except urllib.error.HTTPError as e:
        code, value = e.code, json.loads(e.read() or b'null')
    assert code == expected, (path, code, value)
    return value


def upload(path, filename, mime, data, fields=()):
    boundary = uuid.uuid4().hex
    body = b''.join((f'--{boundary}\r\nContent-Disposition: form-data; name="{k}"\r\n\r\n{v}\r\n').encode() for k, v in fields)
    body += (f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="{filename}"\r\nContent-Type: {mime}\r\n\r\n').encode() + data + f'\r\n--{boundary}--\r\n'.encode()
    request = urllib.request.Request(base + path, data=body, headers={**merchant, 'Content-Type': 'multipart/form-data; boundary=' + boundary})
    with urllib.request.urlopen(request, timeout=60) as r:
        return json.load(r)


def free_port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


try:
    store = ObjectStore()
    minio = store.url
    port = free_port()
    base = f'http://127.0.0.1:{port}'
    env.update(store.settings(), MEDIA_SIGNED_URL_SECONDS='60',
               PROCESS_ROLE='http', BOOTSTRAP_MODE='serve', BASE_URL=base, BIND_ADDR=f'127.0.0.1:{port}')
    log = artifact_path('media-objects-server.log').open('w')
    server = serve(env, base, log)
    merchant = {'x-tenant': 'atelier', 'Authorization': 'Bearer ' + env['MERCHANT_TOKEN']}

    # 1. A public page image: a CDN redirect to the content-addressed object, bytes served by the bucket.
    webp = (ROOT / 'frontend/public/media/demo/fashion/bag.webp').read_bytes()
    image = upload('/api/merchant/site/media', 'bag.webp', 'image/webp', webp)
    status, headers, _ = fetch(base + image['url'], {'x-tenant': 'atelier'})
    assert status == 302, status
    location = headers['Location']
    assert location == f"{minio}/media/public/atelier/site-media/{image['digest']}", location
    assert 'public' in headers['Cache-Control']
    status, object_headers, body = fetch(location)
    assert status == 200 and body == webp and object_headers['Content-Type'] == 'image/webp', (status, object_headers)
    assert fetch(base + image['url'], {'x-tenant': 'workshop'})[0] == 404
    print('PASS public page images redirect to the CDN base; the bucket serves the exact bytes; foreign shops get 404')

    # 2. A product file: unpublished never redirects; published redirects to a signed URL after the checks.
    product = call('/store-api/product', {'limit': 1}, {'x-tenant': 'atelier'})['elements'][0]['id']
    png = (ROOT / 'frontend/public/favicon.png').read_bytes() if (ROOT / 'frontend/public/favicon.png').exists() else webp
    mime = 'image/png' if png is not webp else 'image/webp'
    title = json.dumps({locale: 'Object file' for locale in ['en', 'de', 'fr', 'es']})
    asset = upload(f'/api/merchant/products/{product}/assets', 'object-file.png', mime, png, [('kind', 'attachment'), ('title', title)])
    assert fetch(f"{base}/store-api/assets/{asset['id']}?shop=atelier")[0] == 404
    call('/api/merchant/assets/' + asset['id'], {'digest': asset['digest'], 'public': True}, merchant, 'PUT')
    status, headers, _ = fetch(f"{base}/store-api/assets/{asset['id']}?shop=atelier")
    assert status == 302 and headers['Cache-Control'] == 'private, no-store', (status, dict(headers))
    signed = headers['Location']
    assert signed.startswith(f"{minio}/media/private/atelier/assets/{asset['digest']}?") and 'X-Amz-Signature=' in signed, signed
    status, object_headers, body = fetch(signed)
    assert status == 200 and body == png, status
    assert object_headers['Content-Disposition'].startswith('attachment;'), dict(object_headers)
    assert fetch(signed.split('?')[0])[0] == 403, 'A private object must not be readable without a signature'
    assert fetch(signed[:-1] + ('0' if signed[-1] != '0' else '1'))[0] == 403, 'A tampered signature must be refused'
    again = fetch(f"{base}/store-api/assets/{asset['id']}?shop=atelier")[1]['Location']
    assert again == signed, 'Signed URLs are stable within one window so browsers and CDNs can cache them'
    assert fetch(f"{base}/store-api/assets/{asset['id']}?shop=workshop", {'x-tenant': 'workshop'})[0] == 404
    print('PASS checked product files redirect to stable signed URLs only after publication and shop checks; unsigned or tampered URLs are refused')

    # 3. The bucket is unavailable: a new file is still delivered, streamed by Core.
    store.stop()
    late = upload(f'/api/merchant/products/{product}/assets', 'late.png', mime, png, [('kind', 'attachment'), ('title', title)])
    call('/api/merchant/assets/' + late['id'], {'digest': late['digest'], 'public': True}, merchant, 'PUT')
    status, headers, body = fetch(f"{base}/store-api/assets/{late['id']}?shop=atelier")
    assert status == 200 and body == png and headers['Cache-Control'] == 'private, no-store', status
    print('PASS with object storage unavailable Core streams the file from PostgreSQL as before')
finally:
    if server:
        stop(server)
    if log:
        log.close()
    if store:
        store.close()
print('PASS object storage media delivery with CDN and signed URLs')
