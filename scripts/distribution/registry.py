"""Prove that everybody can load a published image: ask the registry for it without any stored credential."""
import json
import re
import urllib.error
import urllib.parse
import urllib.request

ACCEPT = ', '.join(('application/vnd.oci.image.index.v1+json', 'application/vnd.docker.distribution.manifest.list.v2+json',
                    'application/vnd.oci.image.manifest.v1+json', 'application/vnd.docker.distribution.manifest.v2+json'))


class SignInRequired(ValueError):
    """The registry serves the image only to signed-in accounts."""


def get(url, headers=None):
    # No proxy credentials, netrc or Docker configuration takes part: an unknown reader has none of them either.
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    try:
        with opener.open(urllib.request.Request(url, headers=headers or {}), timeout=30) as answer:
            return answer.status, dict(answer.headers), answer.read(8 * 1024 * 1024)
    except urllib.error.HTTPError as error:
        with error:
            return error.code, dict(error.headers), error.read(65536)


def split(reference):
    match = re.fullmatch(r'([\w.-]+(?::\d+)?)/([a-z0-9._/-]+)(?::([\w.-]+)|@(sha256:[0-9a-f]{64}))', reference)
    if not match:
        raise ValueError(f'{reference} is not registry/owner/image:tag')
    return match[1], match[2], match[3] or match[4]


def anonymous_headers(answer, reference):
    """The token the registry hands to a reader without an account."""
    challenge = next((value for name, value in answer.items() if name.lower() == 'www-authenticate'), '')
    fields = dict(re.findall(r'(\w+)="([^"]*)"', challenge))
    if not challenge.lower().startswith('bearer') or 'realm' not in fields:
        raise SignInRequired(f'{reference} can only be loaded after signing in')
    query = urllib.parse.urlencode({name: fields[name] for name in ('service', 'scope') if name in fields})
    status, _, body = get(f'{fields["realm"]}?{query}')
    token = (json.loads(body) if status == 200 else {}).get('token')
    if not token:
        raise SignInRequired(f'{reference} can only be loaded after signing in (the registry refuses an anonymous token)')
    return {'Authorization': f'Bearer {token}'}


def anonymous_image(reference, platforms=('linux/amd64',)):
    """Read the manifest of every platform without signing in; returns the image digest per platform. Layers share the visibility of their package."""
    registry, repository, tag = split(reference)
    scheme = 'http' if registry.split(':')[0] in ('127.0.0.1', 'localhost') else 'https'
    base = f'{scheme}://{registry}/v2/{repository}'
    headers = {}

    def read(path):
        nonlocal headers
        status, answer, body = get(f'{base}/{path}', {'Accept': ACCEPT, **headers})
        if status == 401 and not headers:
            headers = anonymous_headers(answer, reference)
            status, answer, body = get(f'{base}/{path}', {'Accept': ACCEPT, **headers})
        if status in (401, 403):
            raise SignInRequired(f'{reference} can only be loaded after signing in')
        if status != 200:
            raise ValueError(f'{reference}: the registry answers {status} for {path}')
        return json.loads(body)

    manifest = read(f'manifests/{tag}')
    found = {}
    if 'manifests' in manifest:
        for row in manifest['manifests']:
            platform = '/'.join((row.get('platform', {}).get('os', ''), row.get('platform', {}).get('architecture', '')))
            if platform in platforms:
                found[platform] = read(f'manifests/{row["digest"]}')
    else:
        config = read(f'blobs/{manifest["config"]["digest"]}')
        found[f'{config.get("os")}/{config.get("architecture")}'] = manifest
    missing = [platform for platform in platforms if platform not in found]
    if missing:
        raise ValueError(f'{reference} has no image for {", ".join(missing)}')
    return {platform: found[platform]['config']['digest'] for platform in platforms}


def check(names):
    """Every published name, all failures together, so one run shows the complete state."""
    failed = []
    for reference in names:
        try:
            digests = anonymous_image(reference)
        except (ValueError, OSError) as error:
            failed.append(str(error))
            continue
        print(f'PASS {reference} loads without signing in: ' + ', '.join(f'{k} {v}' for k, v in digests.items()))
    if failed:
        raise SignInRequired('\n'.join(failed) + '\nThe owner of the packages has to set their visibility to public '
                             '(package settings of the registry). No code change replaces that step.')
