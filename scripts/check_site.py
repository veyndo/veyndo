#!/usr/bin/env python3
"""Check the generated documentation's links and discovery metadata."""
import html
import json
import hashlib
import re
from html.parser import HTMLParser
from pathlib import Path
from tempfile import TemporaryDirectory
from site_markdown import sources, destination, render
from urllib.parse import unquote, urlsplit
from xml.etree import ElementTree

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / '.site'


class Page(HTMLParser):
    def __init__(self):
        super().__init__()
        self.links, self.ids, self.h1 = [], set(), 0
        self.metas, self.canonical = {}, None
        self.elements = []

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        self.elements.append((tag, attrs))
        if 'id' in attrs:
            assert attrs['id'] not in self.ids, 'Duplicate id'
            self.ids.add(attrs['id'])
        self.h1 += tag == 'h1'
        for attr in ('href', 'src', 'poster'):
            if attr in attrs:
                self.links.append(attrs[attr])
        if tag == 'meta':
            self.metas[attrs.get('name', attrs.get('property'))] = attrs.get('content')
        if tag == 'link' and attrs.get('rel') == 'canonical':
            self.canonical = attrs['href']


def fences(text):
    """Language and first line of every fenced code block of a Markdown source."""
    lines, found, mark = text.splitlines(), [], None
    for line, following in zip(lines, lines[1:] + ['']):
        fence = re.match(r'(`{3,}|~{3,})([\w#.+-]*)', line)
        if mark is None and fence:
            mark = fence[1]
            if fence[2]:
                found.append((fence[2], '' if following.startswith(mark) else following))
        elif mark is not None and line.strip() == mark:
            mark = None
    return found


def published_fences(page):
    """The same of a rendered page."""
    return [(language, html.unescape(code).split('\n')[0])
            for language, code in re.findall(r'<pre><code class="language-([^"]+)">(.*?)</code></pre>', page, re.S)]


def check_fences():
    """The renderer keeps every line of a code block and reads only the first word behind the fence."""
    with TemporaryDirectory() as folder:
        sample = Path(folder) / 'sample.md'
        sample.write_text('# Sample\n\n```sh\nfirst\nsecond\n```\n\n```rust,ignore\nfirst\nsecond\n```\n')
        content = render(sample, None, set())[1]
    for language in ('sh', 'rust'):
        assert f'<pre><code class="language-{language}">first\nsecond\n</code></pre>' in content, (
            language, 'A code block lost a line or its language')


def check():
    check_fences()
    from build_site import component_catalog, stylesheet
    styles = stylesheet()
    assert (SITE / 'style.css').read_text() == styles, 'Marketing stylesheet bundle drift'
    assert (SITE / 'docs/assets/ui/site.css').read_text() == styles, 'Handbook stylesheet bundle drift'
    for asset in SITE.rglob('*'):
        assert not {'.git', '.github'}.intersection(asset.relative_to(SITE).parts), (
            asset, 'GitHub Pages artifact upload excludes this directory')
    pages = {}
    titles, canonicals = set(), set()
    for file in SITE.rglob('*.html'):
        source = file.read_text()
        page = Page()
        page.feed(source)
        pages[file.relative_to(SITE).as_posix()] = page
        assert page.h1 == 1, (file, 'Expected one h1')
        language = re.search(r'<html lang="(en|de)">', source)
        assert language, file
        title = re.search(r'<title>(.*?)</title>', source).group(1)
        assert title and title not in titles, file
        titles.add(title)
        assert page.metas.get('description'), file
        assert page.metas.get('robots') == 'index,follow', file
        assert page.metas.get('og:image') and page.metas.get('twitter:card'), file
        assert page.canonical and page.canonical not in canonicals, file
        canonicals.add(page.canonical)
        schema = re.search(r'<script type="application/ld\+json">(.*?)</script>', source, re.S)
        structured = json.loads(schema.group(1))
        assert structured['url'] == page.canonical and structured['inLanguage'] == language[1], file
    links = 0
    for name, page in pages.items():
        for link in page.links:
            url = urlsplit(link)
            if url.scheme or url.netloc:
                if (url.netloc in {'www.veyndo.ai', 'veyndo.ai'}
                        and url.path.startswith('/docs/assets/showcase/')):
                    asset = SITE / unquote(url.path).lstrip('/')
                    assert asset.is_file(), (name, link, 'Missing public showcase asset')
                continue
            target = ((SITE / name).parent / unquote(url.path)).resolve() if url.path else SITE / name
            assert target.is_relative_to(SITE), (name, link, 'Link escapes site')
            assert target.is_file(), (name, link, 'Missing local target')
            if url.fragment and target.suffix == '.html':
                assert unquote(url.fragment) in pages[target.relative_to(SITE).as_posix()].ids, (name, link, 'Missing anchor')
            links += 1
    sitemap = ElementTree.parse(SITE / 'sitemap.xml')
    sitemap_urls = {x.text for x in sitemap.findall('.//{*}loc')}
    assert sitemap_urls == canonicals, 'Sitemap and canonical URLs differ'
    assert (SITE / 'llms.txt').is_file()
    catalog = json.loads((SITE / 'docs/components.json').read_text())
    assert catalog == component_catalog(), 'Published component catalog drift'
    rows = list(catalog['public_releases'].values()) + list(catalog['hosted_profile']['components'].values())
    for row in rows:
        guide = urlsplit(row['guide'])
        local = guide.path.lstrip('/')
        assert guide.scheme == 'https' and guide.netloc == 'www.veyndo.ai', row['guide']
        assert not guide.query and local in pages, row['guide']
        assert not guide.fragment or guide.fragment in pages[local].ids, row['guide']
    manifest = json.loads((SITE / 'docs/manifest.json').read_text())
    expected = {source.as_posix(): destination(source).as_posix() for source in sources()}
    assert {row['source']: row['url'] for row in manifest} == expected, 'Markdown publication inventory drift'
    assert all(url in pages for url in expected.values()), 'Missing rendered Markdown'
    for source, url in expected.items():
        assert fences((ROOT / source).read_text()) == published_fences((SITE / url).read_text()), (
            source, 'A code block of the page starts with another line than its source')
    search = json.loads((SITE / 'docs/search.json').read_text())
    assert {row['source']: row['url'] for row in search} == expected, 'Search inventory drift'
    assert all(row['text'] for row in search), 'Empty searchable document'
    for row in search:
        language = row['language']
        assert ('div', {'lang': language}) in pages[row['url']].elements
        label = 'german' if language == 'de' else 'english'
        assert ('span', {'data-docs-copy': label}) in pages[row['url']].elements
    navigation = json.loads((SITE / 'docs/assets/ui/docs-navigation.json').read_text())
    copy = json.loads((SITE / 'docs/assets/ui/docs-copy.json').read_text())
    assert set(copy) == {'en', 'de', 'fr', 'es'}
    assert all(set(words) == set(copy['en']) and all(words.values()) for words in copy.values()), 'Handbook locale drift'
    curated = [source for group in navigation['groups'] for source in group['sources']]
    assert len(curated) == len(set(curated)) and set(curated) <= set(expected), 'Curated reading path drift'
    for group in navigation['groups']:
        assert set(group['title']) == set(group['description']) == set(copy)
        assert 'chapter-' + group['id'] in pages['docs/index.html'].ids
    for name, page in pages.items():
        if name.startswith('docs/'):
            assert page.canonical == 'https://veyndo.ai/' + name, 'Handbook canonical left the website'
            assert any(tag == 'select' and attrs.get('id') == 'docs-language' for tag, attrs in page.elements)
            assert any(link.endswith('/docs.js') or link == 'docs.js' for link in page.links), (name, 'Missing shared navigation script')
    for group in navigation['groups']:
        for index, source in enumerate(group['sources']):
            article = (SITE / expected[source]).read_text()
            assert 'aria-current="page"' in article, 'Active chapter absent'
            for neighbor in group['sources'][max(0,index-1):index+2]:
                assert Path(expected[neighbor]).name in article, 'Reading sequence absent'
    architecture = (SITE / 'docs/production-architecture.html').read_text()
    diagrams = sum(1 for page in pages.values() for tag, attrs in page.elements
                   if tag == 'code' and 'language-mermaid' in attrs.get('class', '').split())
    assert diagrams > 0, 'Expected actual Mermaid sources in the handbook'
    assert (SITE / 'docs/assets/ui/docs-diagrams.js').is_file(), 'Missing Mermaid renderer'
    vendor = json.loads((ROOT / 'site/vendor/mermaid.json').read_text())
    bundle = SITE / 'docs/assets/ui/vendor' / vendor['file']
    assert bundle.is_file(), 'Missing self-hosted Mermaid bundle'
    assert hashlib.sha256(bundle.read_bytes()).hexdigest() == vendor['sha256'], 'Mermaid bundle drift'
    assert (bundle.parent / 'mermaid-LICENSE.txt').is_file(), 'Missing Mermaid attribution'
    renderer = (SITE / 'docs/assets/ui/docs-diagrams.js').read_text()
    assert vendor['file'] in renderer, 'Mermaid loader and pinned distribution differ'
    assert 'docs-diagrams.js' in (SITE / 'docs/assets/ui/docs.js').read_text(), 'Diagram renderer is disconnected'
    for name in ['system', 'checkout', 'security', 'intelligence']:
        diagram = SITE / f'docs/assets/architecture/{name}.svg'
        assert diagram.is_file(), ('Missing rendered architecture diagram', name)
        xml = ElementTree.parse(diagram).getroot()
        assert xml.find('{*}title') is not None and xml.find('{*}desc') is not None
        assert f'assets/architecture/{name}.svg' in architecture
    assert 'DATABASE_RUNTIME_URL' in architecture and 'DB_RLS_REQUIRED' in architecture

    showcase = json.loads((ROOT / 'docs/assets/showcase/manifest.json').read_text())
    tours = json.loads((ROOT / 'docs/assets/showcase/tours.json').read_text())
    elements = pages['index.html'].elements
    tabs = [a for tag, a in elements if a.get('role') == 'tab']
    panels = [a for tag, a in elements if a.get('role') == 'tabpanel']
    videos = [a for tag, a in elements if tag == 'video']
    tracks = [a for tag, a in elements if tag == 'track']
    films = json.loads((ROOT / 'docs/assets/showcase/product-films-20261102/manifest.json').read_text())
    archive_count = len(showcase['clips']) + len(tours['clips'])
    assert len(tabs) == len(panels) == archive_count
    assert len(videos) == len(tracks) == archive_count + len(films)
    assert {a['aria-controls'] for a in tabs} == {a['id'] for a in panels}
    assert {a['aria-labelledby'] for a in panels} == {a['id'] for a in tabs}
    assert all('autoplay' not in a and 'controls' in a and a.get('preload') == 'none' for a in videos)
    for film in films:
        folder = SITE / 'docs/assets/showcase/product-films-20261102'
        file = folder / (film['name'] + '.mp4')
        assert hashlib.sha256(file.read_bytes()).hexdigest() == film['sha256']
        assert file.stat().st_size == film['sizeBytes']
        assert film['fastStart'] and film['fullDecode'] == 'passed'
        assert film['codec'] == 'h264' and film['pixelFormat'] == 'yuv420p'
        assert film['audioStreams'] == 0 and film['captureWindow'] == '2026-11-02'
        assert (folder / (film['name'] + '.en.vtt')).read_text().startswith('WEBVTT\n')
        subtitle = folder / (film['name'] + '.en.srt')
        public_path = subtitle.relative_to(SITE)
        assert subtitle.read_bytes() == (ROOT / public_path).read_bytes(), public_path
        assert public_path.relative_to('docs').as_posix() in pages['docs/video-tours.html'].links, (
            public_path, 'Film guide must link to the same-origin subtitle download')
    for key, row in (showcase['clips'] | tours['clips']).items():
        file = SITE / f'docs/assets/showcase/{key}.mp4'
        assert hashlib.sha256(file.read_bytes()).hexdigest() == row['sha256'], key
        assert file.stat().st_size == row['bytes'] and row['source'], key
        caption = SITE / f'docs/assets/showcase/{key}.vtt'
        source = caption.read_text()
        assert source.startswith('WEBVTT\n') and '-->' in source, key
        times = re.findall(r'(\d{2}):(\d{2}):(\d{2})\.(\d{3})', source)
        seconds = [int(h)*3600 + int(m)*60 + int(s) + int(ms)/1000 for h,m,s,ms in times]
        assert all(a <= b for a,b in zip(seconds, seconds[1:])), key
        assert seconds[-1] <= row['durationSeconds'] + .001, key
    for key, row in tours['clips'].items():
        assert row['audio'] is False and row['language'] == 'en'
        assert row['width'] == 1920 and row['height'] == 1080 and row['fps'] == 30
        assert all(0 <= chapter['start'] < row['durationSeconds'] for chapter in row['chapters'])
        chapter_buttons = [a for tag, a in elements if a.get('data-video') == f'tour-video-{key}']
        assert [int(a['data-seek']) for a in chapter_buttons] == [c['start'] for c in row['chapters']]
        assert row['boundary'] and row['sourceCommit'] and row['capturedAt']
    for name, row in showcase['screenshots'].items():
        assert hashlib.sha256((SITE / 'docs/assets/showcase' / name).read_bytes()).hexdigest() == row['sha256'], name

    # API reference: generated pages, one Try-it panel per admitted browser read, the playground config value.
    from api_reference import render as reference_pages
    reference = reference_pages()
    assert all(destination(Path(name)).as_posix() in pages for name in reference), 'Missing API reference page'
    reads = json.loads((ROOT / 'contracts/browser-reads.json').read_text())['reads']
    panels = [(attrs['data-method'], attrs['data-path']) for name, page in pages.items() if name.startswith('docs/reference/')
              for tag, attrs in page.elements if 'docs-try' in attrs.get('class', '').split()]
    assert sorted(panels) == sorted((r['method'], r['path']) for r in reads), 'Try-it panels and browser reads differ'
    playground = json.loads((SITE / 'docs/assets/ui/playground.json').read_text())
    assert playground == json.loads((ROOT / 'site/playground.json').read_text()), 'Playground config drift'
    assert isinstance(playground['demoShop'], str) and playground['apiBase'].startswith('https://'), 'Playground config shape'
    assert playground['createShop'].startswith('https://'), 'Create-shop path must be a public URL'
    assert 'docs-try.js' in (SITE / 'docs/assets/ui/docs.js').read_text(), 'Try-it panels are disconnected'
    assert (SITE / 'docs/assets/ui/docs-try.js').is_file(), 'Missing Try-it script'
    print(f'PASS: {len(pages)} pages, all {len(expected)} Markdown sources, {links} local links/assets, '
          'unique titles, metadata, JSON-LD, full-text search and sitemap')


if __name__ == '__main__':
    check()
