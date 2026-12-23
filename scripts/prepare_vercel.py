#!/usr/bin/env python3
"""Render same-origin Vercel API proxy configuration; no credentials, deployments or account changes."""
import argparse
import json
import re
import urllib.parse
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ROUTES = ROOT / 'frontend/src/kit/api/generated/routes.ts'
# Pictures come from the server's own build; it names no route for them.
PICTURES = '/media'
# Answers for one person, one shop or one credential: nothing between the browser and the server keeps them.
PRIVATE = ('api', 'store-api', 'v1', 'graphql', 'mcp', 'onx', 'ucp', 'oauth')


def served():
    """Every path the server answers itself: the generated route list, and the constants that name a path in its sources
    for the routes and aliases that are not written out where they are mounted."""
    listed = re.findall(r'^\s*"[A-Z]+ (/[^"]*)":', ROUTES.read_text(), re.M)
    named = [path for file in (ROOT / 'src').rglob('*.rs')
             for path in re.findall(r'const \w+: &(?:\'static )?str\s*=\s*"(/[^"]*)"', file.read_text())]
    return sorted({*listed, *named, PICTURES})


def prefixes():
    """The first part of every served path. The server owns everything below it; all other paths are the interface's."""
    return sorted({'/' + path.split('/')[1] for path in served()})


def configuration(origin):
    rewrites = []
    for prefix in prefixes():
        rewrites.append({'source': prefix, 'destination': origin + prefix})
        rewrites.append({'source': prefix + '/:path*', 'destination': origin + prefix + '/:path*'})
    rewrites.append({'source': '/:path*', 'destination': '/index.html'})
    private = {'source': '/(' + '|'.join(PRIVATE) + ')(.*)', 'headers': [{'key': 'Cache-Control', 'value': 'private, no-store'}]}
    return {'$schema': 'https://openapi.vercel.sh/vercel.json', 'framework': 'vite', 'buildCommand': 'npm run build',
            'outputDirectory': 'dist', 'rewrites': rewrites, 'headers': [private]}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--backend', required=True)
    parser.add_argument('--output', default='frontend/vercel.json')
    args = parser.parse_args()
    url = urllib.parse.urlparse(args.backend)
    if url.scheme != 'https' or not url.hostname or url.username or url.password or url.query or url.fragment or url.path not in ('', '/'):
        parser.error('Backend must be an HTTPS origin without credentials/path/query')
    origin = args.backend.rstrip('/')
    file = Path(args.output)
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text(json.dumps(configuration(origin), indent=2) + '\n')
    print('Prepared', file, 'with same-origin API proxy to', origin)


if __name__ == '__main__':
    main()
