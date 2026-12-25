"""Curated reading paths, first page, header and footer of the handbook; Markdown remains authoritative."""
import html
import json
from functools import cache
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WEBSITE = 'https://veyndo.ai'
START = 'https://start.veyndo.ai/start'
REPO = 'https://github.com/veyndo/veyndo'
# The entries of the website's own header, in its order. Full addresses: the handbook is also read on its own.
WEBSITE_MENU = [('navExamples', '/#beispiele'), ('navBusiness', '/business'), ('navFeatures', '/features'),
                ('navAi', '/ai'), ('navDesigner', '/designer'), ('navDevelopers', '/developers')]
# Three people come here. Each gets the article that is the best first step, and a second one.
# The overview is the one start written in German; docs.js sends German readers there.
ENTRANCES = [('own', {'href': 'start-here.html', 'data_href_de': 'platform-overview.html'},
              'modular-business-models.html#publish-one-offer-from-several-models-in-studio'),
             ('build', {'href': 'build-your-first-app.html'}, 'reference/README.html'),
             ('run', {'href': 'deployment.html'}, 'architecture.html')]
SHOWN = 8


@cache
def words():
    """English interface text stands in the markup; docs.js replaces it by the reader's language."""
    return json.loads((ROOT / 'site/docs-copy.json').read_text())['en']


def say(key, tag='span', **attributes):
    count = attributes.get('data_count')
    text = words()[key].replace('{count}', str(count))
    attrs = ''.join(f' {k.rstrip("_").replace("_", "-")}="{html.escape(str(v), quote=True)}"' for k, v in attributes.items())
    return f'<{tag}{attrs} data-docs-copy="{key}">{html.escape(text)}</{tag}>'


def catalogue():
    data = json.loads((ROOT / 'site/docs-navigation.json').read_text())
    seen = set()
    for group in data['groups']:
        assert group['id'] not in seen, 'Duplicate reading path'
        seen.add(group['id'])
        assert set(group['title']) == {'en', 'de', 'fr', 'es'}
        for source in group['sources']:
            assert (ROOT / source).is_file(), f'Missing curated document: {source}'
    return data


def link(record, prefix, label=None, **attributes):
    attrs = ''.join(f' {k.replace("_", "-")}="{html.escape(str(v), quote=True)}"'
                    for k, v in attributes.items())
    return f'<a href="{prefix}{record["url"]}" lang="{record["language"]}"{attrs}>{html.escape(label or record["title"])}</a>'


def sidebar(source, prefix, records, toc):
    data = catalogue()
    lookup = {r['source']: r for r in records}
    groups = []
    active = None
    for group in data['groups']:
        selected = source in group['sources']
        if selected:
            active = group
        rows = ''.join('<li>' + link(lookup[s], prefix, aria_current='page' if s == source else 'false') + '</li>'
                       for s in group['sources'])
        groups.append(f'<details class="docs-nav-group"{" open" if selected else ""}>'
                      f'<summary data-group-title="{group["id"]}">{html.escape(group["title"]["en"])}</summary>'
                      f'<ul>{rows}</ul></details>')
    return ('<aside class="docs-sidebar"><details class="docs-menu" open>' + say('browse', 'summary') +
            '<nav aria-label="Chapters" data-docs-label="chapters">' + ''.join(groups) + '</nav></details>'
            '<div class="docs-page-toc">' + say('onPage', 'p') + toc + '</div></aside>'), active


def onward(source, prefix, records, group):
    if not group:
        return ''
    lookup = {r['source']: r for r in records}
    position = group['sources'].index(source)
    buttons = []
    for key, offset in [('previous', -1), ('next', 1)]:
        index = position + offset
        if 0 <= index < len(group['sources']):
            buttons.append('<div>' + say(key, 'small') + link(lookup[group['sources'][index]], prefix) + '</div>')
    return '<nav class="docs-onward" aria-label="Continue reading">' + ''.join(buttons) + '</nav>'


def hub(records):
    data = catalogue()
    lookup = {r['source']: r for r in records}
    chapters = []
    selected = set()
    for group in data['groups']:
        selected.update(group['sources'])
        rows = ['<li>' + link(lookup[s], '../') + '</li>' for s in group['sources']]
        # A long chapter shows its first articles; one or two more would not be worth a click.
        cut = SHOWN if len(rows) > SHOWN + 2 else len(rows)
        rest = ('<details>' + say('more', 'summary', data_count=len(rows) - cut) +
                f'<ul>{"".join(rows[cut:])}</ul></details>') if rows[cut:] else ''
        chapters.append(f'<section class="docs-chapter" id="chapter-{group["id"]}"><div>'
                        f'<h2 data-group-title="{group["id"]}">{html.escape(group["title"]["en"])}</h2>'
                        f'<p data-group-description="{group["id"]}">{html.escape(group["description"]["en"])}</p></div>'
                        f'<div><ul>{"".join(rows[:cut])}</ul>{rest}</div></section>')
    archive = ''.join('<li>' + link(r, '../') + '<small>' + html.escape(r['source']) + '</small></li>'
                      for r in records if r['source'] not in selected)
    entrances = ''.join(
        f'<section class="docs-entrance docs-entrance-{key}">' + say(key + 'Title', 'h2') + say(key + 'Text', 'p') +
        '<p class="docs-act">' + say(key + 'Link', 'a', class_='docs-button', **first) +
        say(key + 'More', 'a', class_='docs-more', href=second) + '</p></section>'
        for key, first, second in ENTRANCES)
    return ('<div class="docs-index"><section class="docs-found"><p id="docs-count" role="status"></p>'
            '<div id="docs-results"></div></section>'
            '<div id="docs-directory"><section class="docs-hero">' + say('title', 'h1') + say('intro', 'p', class_='docs-lead') +
            '<div class="docs-entrances">' + entrances + '</div>'
            '<p class="docs-language-note">' + say('prototype', 'a', href='status.html') + ' ' + say('sourceLanguage') +
            ' <a href="platform-overview.html" lang="de">Überblick auf Deutsch</a></p></section>'
            '<div class="docs-chapters">' + ''.join(chapters) + '</div>'
            '<details class="docs-reference">' + say('reference', 'summary') + say('referenceNote', 'p') +
            '<ul class="docs-list">' + archive + '</ul></details></div></div>')


def chrome(prefix):
    """The bar above every handbook page: the way back to the first page and the search, which that page answers."""
    return (f'<form class="docs-bar" role="search" action="{prefix}docs/index.html">' +
            say('handbook', 'a', href=prefix + 'docs/index.html') + say('search', 'label', class_='sr-only', for_='docs-search') +
            '<span class="docs-search-wrap"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="10" cy="10" r="6.5"/><path d="M15 15l6 6"/></svg>'
            f'<input id="docs-search" name="q" type="search" placeholder="{html.escape(words()["placeholder"])}" autocomplete="off" />' +
            say('searchButton', 'button', type='submit') + '</span></form>')


def shell(prefix, docs):
    """Header and footer. Handbook pages wear those of the website; the older project pages keep their plain ones."""
    handbook = prefix + 'docs/index.html'
    entries = [(key, WEBSITE + path, {}) for key, path in WEBSITE_MENU] + [
        ('handbook', handbook, {'aria_current': 'true'} if docs else {}), ('github', REPO, {})]
    text = words()
    if not docs:
        header = (f'<header class="header wrap"><a class="brand" href="{WEBSITE}/"><img class="brand-wordmark" '
                  f'src="{prefix}docs/brand/veyndo-logo-dark.svg?v=blue-20261014" alt="VEYNDO" /></a><nav aria-label="Main navigation">' +
                  ''.join(f'<a href="{href}">{html.escape(text[key])}</a>' for key, href, _ in entries) + '</nav></header>')
        footer = (f'<footer class="wrap footer"><span>{html.escape(text["footClaim"])}</span> '
                  f'<a href="{prefix}docs/licensing.html">Sustainable Use License</a>'
                  f'<div><a href="{prefix}docs/repository/CONTRIBUTING.html">{text["contribute"]}</a>'
                  f'<a href="{prefix}docs/security.html">{text["security"]}</a></div>'
                  f'<p><a href="{prefix}docs/status.html">{html.escape(text["prototype"])}</a></p></footer>')
        return header, footer
    languages = [('en', 'English'), ('de', 'Deutsch'), ('fr', 'Français'), ('es', 'Español')]
    header = (f'<header class="docs-top"><a class="docs-logo" href="{WEBSITE}/" aria-label="{text["navHome"]}" data-docs-label="navHome">'
              f'<img src="{prefix}docs/assets/ui/brand.svg?v=blue-20261014" alt="VEYNDO" width="157" height="29" /></a>' +
              say('menu', 'button', type='button', class_='docs-menu-button', popovertarget='docs-nav') +
              f'<div class="docs-nav" id="docs-nav" popover><nav aria-label="{text["navLabel"]}" data-docs-label="navLabel">' +
              ''.join(say(key, 'a', href=href, **extra) for key, href, extra in entries) + '</nav>'
              '<label class="docs-locale">' + say('language', class_='sr-only') + '<select id="docs-language" autocomplete="off">' +
              ''.join(f'<option value="{code}" lang="{code}">{name}</option>' for code, name in languages) + '</select></label>' +
              say('navStart', 'a', class_='docs-button', href=START) + '</div></header>')
    columns = [
        ('Veyndo', [(key, href) for key, href, _ in entries[:len(WEBSITE_MENU)]]),
        ('handbook', [('firstSteps', prefix + 'docs/start-here.html'), ('firstTour', prefix + 'docs/first-tour.html'),
                      ('apiReference', prefix + 'docs/reference/README.html'), ('architecture', prefix + 'docs/architecture.html')]),
        ('footProject', [('status', prefix + 'docs/status.html'), ('roadmap', prefix + 'docs/roadmap.html'),
                         ('security', prefix + 'docs/security.html'), ('licence', prefix + 'docs/licensing.html'),
                         ('contribute', prefix + 'docs/repository/CONTRIBUTING.html'), ('github', REPO)])]
    footer = ('<footer class="docs-end"><div class="docs-end-columns"><div>' + say('footClaim', 'p') +
              say('navStart', 'a', class_='docs-button', href=START) + '</div>' +
              ''.join('<div>' + ('<h2>Veyndo</h2>' if title == 'Veyndo' else say(title, 'h2')) +
                      ''.join(say(key, 'a', href=href) for key, href in rows) + '</div>' for title, rows in columns) +
              '</div>' + say('prototype', 'p', class_='docs-end-note') + '</footer>')
    return header, footer
