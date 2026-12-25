#!/usr/bin/env python3
"""Build marketing pages and the complete Markdown documentation for GitHub Pages."""
import html
import hashlib
import json
import shutil
import os
import re
from pathlib import Path
from html.parser import HTMLParser
from urllib.parse import urlsplit, unquote

from composition_release import GIT_SHA, LOCK, unique_keys, validate
from site_markdown import build_documents
from site_navigation import shell, words

ROOT = Path(__file__).resolve().parents[1]
DEST = ROOT / '.site'
BASE = 'https://veyndo.github.io/veyndo/'
REPO = 'https://github.com/veyndo/veyndo'


def profile_buttons():
    """Keep the homepage tied to the same declarations as the host."""
    profiles = {item['id']: item for item in (
        json.loads(path.read_text()) for path in (ROOT / 'crates/host/profiles').glob('*.json')
    )}
    labels = [
        ('physical-goods', 'Physical goods'), ('digital-access', 'Digital access'),
        ('booking-capacity', 'Booking'), ('services', 'Services'), ('rental', 'Rental'),
        ('subscription', 'Subscription'), ('membership-access', 'Membership'),
        ('usage-billing', 'Usage billing'), ('b2b-contract', 'B2B contract'),
        ('negotiated-deal', 'Negotiated deal'), ('marketplace', 'Marketplace'),
        ('combined-messdienst', 'Metering bundle'),
    ]
    if set(profiles) != {key for key, _ in labels}:
        raise ValueError('Update homepage models and projections for changed host profiles')
    buttons = []
    for number, (key, name) in enumerate(labels, 2):
        capabilities = html.escape(json.dumps(profiles[key]['capabilities']), quote=True)
        params = html.escape(json.dumps(profiles[key].get('parameters', {}), sort_keys=True), quote=True)
        buttons.append(f'<button data-params="{params}" data-model="{key}" data-number="{number}" data-caps="{capabilities}" '
                       f'aria-pressed="false"><small>D{number:02}</small>{name}</button>')
    return '\n'.join(buttons)


def component_catalog():
    """Publish release and pilot identities without exposing internal service addresses."""
    source = json.loads((ROOT / 'site/component-releases.json').read_text(), object_pairs_hook=unique_keys)
    lock = json.loads(LOCK.read_text(), object_pairs_hook=unique_keys)
    validate(lock)
    guides = source['hosted_guides']
    assert guides.keys() == lock['components'].keys(), 'Hosted component catalog does not match its release lock'
    releases = source['public_releases']
    assert releases.keys() == {'veyndo', 'sdk', 'apps', 'marketplaces'}, 'Unclassified public component'
    for name, row in releases.items():
        assert row.keys() == {'tag', 'commit', 'prerelease', 'guide'}, name
        assert GIT_SHA.fullmatch(row['commit']) and re.fullmatch(r'v\d+\.\d+\.\d+', row['tag']), name
        assert isinstance(row['prerelease'], bool), name
    return {
        'version': 1,
        'public_releases_checked_at': source['checked_at'],
        'public_releases': {
            name: {**row, 'guide': f"https://www.veyndo.ai/{row['guide']}",
                   'release': f"https://github.com/veyndo/{name}/releases/tag/{row['tag']}"}
            for name, row in releases.items()
        },
        'hosted_profile': {
            'name': lock['profile'],
            'lock': f'{REPO}/blob/main/deploy/composition.lock.json',
            'components': {
                name: {'commit': row['commit'], 'image_digest': row['digest'],
                       'guide': f"https://www.veyndo.ai/{guides[name]}"}
                for name, row in lock['components'].items()
            },
        },
    }


def stylesheet():
    """Flatten the explicit CSS module order into one asset without changing its cascade."""
    entry = (ROOT / 'site/style.css').read_text()
    body = re.sub(r'/\*.*?\*/', '', entry, flags=re.S)
    names = re.findall(r'@import url\("styles/([a-z-]+\.css)"\);', body)
    remainder = re.sub(r'@import url\("styles/[a-z-]+\.css"\);', '', body)
    assert names and not remainder.strip(), 'Stylesheet entry only declares ordered local modules'
    folder = ROOT / 'site/styles'
    assert len(names) == len(set(names)), 'Duplicate stylesheet module'
    assert set(names) == {p.name for p in folder.glob('*.css')}, 'Unregistered stylesheet module'
    parts = []
    for name in names:
        path = folder / name
        assert path.resolve().is_relative_to(folder.resolve()), 'Stylesheet module escapes its owner'
        text = path.read_text()
        assert re.match(r'/\* [^\n]+ \*/\n', text) and len(text.splitlines()) <= 320, (name, 'Document and split stylesheet responsibility')
        assert not re.search(r'@(?:import|charset)\b', text, re.I), 'Nested stylesheet imports/charsets are not supported'
        assert not re.search(r'url\(', text, re.I), 'Asset URLs require explicit bundle-relative resolution'
        parts.append(text)
    return ''.join(parts)


def copy_page_media(page, document):
    """Marketing media must not depend on incidental links in the README."""
    class Media(HTMLParser):
        def handle_starttag(self, tag, attrs):
            for name, value in attrs:
                if name not in {'src', 'poster', 'href'} or not value:
                    continue
                url = urlsplit(value)
                if url.scheme or url.netloc:
                    continue
                source = (ROOT / page.parent / unquote(url.path)).resolve()
                if not source.is_relative_to(ROOT) or source.suffix.lower() not in {'.jpg', '.jpeg', '.png', '.webp', '.svg', '.gif', '.mp4', '.webm', '.vtt', '.pdf'}:
                    continue
                if not source.is_file():
                    if (DEST / source.relative_to(ROOT)).is_file():
                        continue
                    raise ValueError(f'{page}: missing marketing media: {value}')
                output = DEST / source.relative_to(ROOT)
                output.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source, output)
    Media().feed(document)


def evidence_fields():
    before = json.loads((ROOT / 'docs/assets/benchmark-before.json').read_text())
    after = json.loads((ROOT / 'docs/assets/benchmark-after.json').read_text())
    demos = json.loads((ROOT / 'docs/assets/demos.json').read_text())
    old = {row['key']: row for row in before['summaries']}
    new = {row['key']: row for row in after['summaries']}
    assert old.keys() == new.keys(), 'Benchmark workloads must match'
    assert all(old[k]['requests'] == new[k]['requests'] for k in new), 'Request counts must match'
    assert not any(row['errors'] for row in after['summaries']), 'Do not promote failed benchmark runs'
    fields = {key + '_duration': str(round(value['durationSeconds'])) + ' sec'
              for key, value in demos['clips'].items()}
    showcase = json.loads((ROOT / 'docs/assets/showcase/manifest.json').read_text())
    fields.update({key.replace('-', '_') + '_showcase_duration':
                   str(round(value['durationSeconds'])) + ' sec'
                   for key, value in showcase['clips'].items()})
    catalog = new['catalog-1000/c16']
    fields.update(catalog_rps=f"{catalog['medianRequestsPerSecond']:,.0f}",
                  catalog_p95=f"{catalog['medianP95Ms']:.1f}",
                  cart_p95=f"{new['cart-20-lines-in-1000-catalog/c16']['medianP95Ms']:.1f}",
                  checkout_p95=f"{new['durable-checkout-in-1000-catalog/c16']['medianP95Ms']:.1f}",
                  measured_requests=str(sum(row['requests'] for row in new.values())),
                  persisted_orders=str(after['persistedUniqueOrdersIncludingWarmup']),
                  benchmark_date=html.escape(after['recordedAt'][:10]))
    labels = {'catalog-6': '6-product catalog', 'catalog-1000': '1,000-product catalog',
              'cart-20-lines-in-1000-catalog': '20-line cart / 1,000 products',
              'durable-checkout-in-1000-catalog': 'Durable checkout / 1,000 products'}
    fields['benchmark_rows'] = ''.join(
        '<tr><th scope="row">' + labels[row['scenario']] + '</th><td>' + str(row['concurrency']) +
        f"</td><td>{old[key]['medianP95Ms']:.1f} → <strong>{row['medianP95Ms']:.1f}</strong></td>" +
        f"<td>{old[key]['medianRequestsPerSecond']:.1f} → <strong>{row['medianRequestsPerSecond']:.1f}</strong></td>" +
        f"<td>{row['errors']} / {row['requests']}</td></tr>"
        for key, row in new.items())
    lower = json.loads((ROOT / 'docs/assets/benchmark-million.json').read_text())
    million = json.loads((ROOT / 'docs/assets/benchmark-million-500.json').read_text())
    assert million['catalogSizes']['large'] == 1000000
    assert million['arrivalRatePerSecond'] == 500
    assert not any(row['errors'] for row in million['summaries']), 'Do not promote failed million-product runs'
    rows = {row['scenario']: row for row in million['summaries']}
    fields.update(million_catalog_p95=f"{rows['catalog-page-50-in-1000000']['medianP95Ms']:.1f}",
                  million_cart_p95=f"{rows['cart-20-lines-in-1000000-catalog']['medianP95Ms']:.1f}",
                  million_checkout_p95=f"{rows['durable-checkout-in-1000000-catalog']['medianP95Ms']:.1f}",
                  million_requests=str(sum(row['requests'] for row in rows.values())),
                  million_orders=str(million['persistedUniqueOrdersIncludingWarmup']))
    labels = {'catalog-page-50-in-6':'6-product shop / catalog page',
              'catalog-page-50-in-1000000':'1M products / 50-product page',
              'product-detail-in-1000000':'1M products / product detail',
              'localized-search-in-1000000':'1M products / localized SKU search',
              'common-term-search-in-1000000':'1M products / common-term search',
              'cart-20-lines-in-1000000-catalog':'1M products / 20-line cart',
              'durable-checkout-in-1000000-catalog':'1M products / durable checkout'}
    def render_rows(rows):
        return ''.join(
        '<tr><th scope="row">' + labels[row['scenario']] + '</th>' +
        f"<td>{row['medianP50Ms']:.1f}</td><td><strong>{row['medianP95Ms']:.1f}</strong></td>" +
        f"<td>{row['medianP99Ms']:.1f}</td><td>{row['medianRequestsPerSecond']:.1f}</td>" +
        f"<td>{row['errors']} / {row['requests']}</td></tr>" for row in rows)
    fields['million_rows'] = render_rows(rows.values())
    assert not any(row['errors'] for row in lower['summaries'])
    fields['million_100_rows'] = render_rows(lower['summaries'])
    return fields


def build():
    evidence = evidence_fields()
    pages = json.loads((ROOT / 'site/pages.json').read_text())
    template = (ROOT / 'site/template.html').read_text()
    if DEST.exists():
        shutil.rmtree(DEST)
    (DEST / 'assets').mkdir(parents=True)
    shutil.copyfile(ROOT / 'site/favicon.svg', DEST / 'favicon.svg')
    for asset in ['showcase.css', 'showcase.js']:
        shutil.copyfile(ROOT / 'site' / asset, DEST / asset)
    for asset in (ROOT / 'docs/assets').iterdir():
        if asset.is_file():
            shutil.copyfile(asset, DEST / 'assets' / asset.name)
    # Linked media is copied from the pages that use it. Retain the source
    # inventories and downloadable projects at their established URLs.
    showcase = ROOT / 'docs/assets/showcase'
    screenshots = json.loads((showcase / 'manifest.json').read_text())['screenshots']
    for asset in sorted({*showcase.rglob('*.json'), *showcase.rglob('*.zip'),
                         *(showcase / name for name in screenshots)}):
        output = DEST / asset.relative_to(ROOT)
        output.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(asset, output)
    shutil.copytree(ROOT / 'docs/brand', DEST / 'docs/brand')
    urls = []

    def write_page(path, title, description, content, language="en"):
        filename = path.as_posix()
        url = BASE + ('' if filename == 'index.html' else filename)
        if filename.startswith('docs/'):
            url = 'https://veyndo.ai/' + filename
        if filename == 'docs/index.html':
            title, description = words()['pageTitle'], words()['intro']
        schema = {
            '@context': 'https://schema.org',
            '@type': 'SoftwareSourceCode' if filename == 'index.html' else 'TechArticle',
            'name': title, 'description': description, 'url': url, 'inLanguage': language,
        }
        if filename == 'index.html':
            schema.update(codeRepository=REPO, programmingLanguage=['Rust', 'TypeScript'],
                          license=REPO + '/blob/main/LICENSE')
        else:
            schema.update(headline=title, author={'@type': 'Person', 'name': 'Stefan Hamann'})
        prefix = '' if path.parent == Path('.') else os.path.relpath('.', path.parent) + '/'
        header, footer = shell(prefix, filename.startswith('docs/'))
        fields = {
            'site_header': header, 'site_footer': footer,
            'language': language, 'og_locale': {'en': 'en_US', 'de': 'de_DE'}[language],
            'skip_attrs': 'data-docs-copy="skip"' if filename.startswith('docs/') else '',
            'title': html.escape(title),
            'description': html.escape(description, quote=True),
            'canonical': url,
            'image': BASE + ('docs/assets/screens/combined-offer.jpg' if filename == 'index.html'
                             else 'docs/assets/architecture/business.svg'),
            'schema': json.dumps(schema, ensure_ascii=False).replace('<', '\\u003c'),
            'content': content,
            'root': '' if path.parent == Path('.') else os.path.relpath('.', path.parent) + '/',
            'body_class': 'docs-site docs-home' if filename == 'docs/index.html' else 'docs-site' if filename.startswith('docs/') else '',
            'main_styles': 'docs/assets/ui/site.css' if filename.startswith('docs/') else 'style.css',
            'favicon': 'docs/assets/ui/favicon.svg' if filename.startswith('docs/') else 'favicon.svg',
            'page_assets': ('<link rel="stylesheet" href="showcase.css" />'
                            '<script src="showcase.js" defer></script>') if filename == 'index.html' else (
                                '<link rel="stylesheet" href="' + os.path.relpath('docs/assets/ui/docs.css',path.parent) + '" />'
                                '<script src="' + os.path.relpath('docs/assets/ui/docs.js',path.parent) + '" defer></script>'
                            ) if filename.startswith('docs/') else '',
        }
        # Substitute only the shell: code examples in a guide may contain {{literal}}.
        document = re.sub(r'\{\{(\w+)\}\}', lambda match: fields[match[1]], template)
        if not filename.startswith('docs/'):
            copy_page_media(path, document)
        output = DEST / path
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(document)
        urls.append(url)

    evidence["profile_buttons"] = profile_buttons()
    for page in pages:
        content = (ROOT / 'site/pages' / page['file']).read_text()
        content = re.sub(r'\{\{(\w+)\}\}', lambda match: evidence[match[1]], content)
        write_page(Path(page['file']), page['title'], page['description'], content)
    documents = build_documents(DEST, write_page)
    (DEST / 'docs/components.json').write_text(json.dumps(component_catalog(), indent=2) + '\n')
    # Finish shared styles after page-specific assets have been copied. Marketing
    # and handbook use identical bytes at their existing URLs, with no import waterfall.
    styles = stylesheet()
    for path in [DEST / 'style.css', DEST / 'docs/assets/ui/site.css']:
        path.write_text(styles)
    # Pin the original browser distribution: no CDN, package install or network at build/read time.
    vendor = ROOT / 'site/vendor'
    mermaid = json.loads((vendor / 'mermaid.json').read_text())
    assert hashlib.sha256((vendor / mermaid['file']).read_bytes()).hexdigest() == mermaid['sha256'], 'Mermaid bundle drift'
    shutil.copytree(vendor, DEST / 'docs/assets/ui/vendor')
    shutil.copyfile(ROOT / 'site/docs-diagrams.js', DEST / 'docs/assets/ui/docs-diagrams.js')
    shutil.copytree(ROOT / 'site/fonts', DEST / 'docs/assets/ui/fonts')
    (DEST / 'sitemap.xml').write_text(
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n' +
        ''.join('<url><loc>' + html.escape(url) + '</loc></url>\n' for url in urls) + '</urlset>\n')
    shutil.copyfile(ROOT / 'site/llms.txt', DEST / 'llms.txt')
    (DEST / '.nojekyll').touch()
    print(f'Built {len(urls)} pages ({documents} Markdown documents) in {DEST}')


if __name__ == '__main__':
    build()
