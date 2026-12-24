#!/usr/bin/env python3
"""Retakes the pictures of the handbook from the running application, so that they show what this checkout does.

An installation of its own (`testing/installation.py`) gets one fictional shop per tour. Most are Nord Atelier, a fashion shop with
the demo catalogue; one is Rheinwerk, a workshop that rents machines, bills their use and works with partners. Each is filled
over the HTTP API (`testing/handbook/<tour>.py`). A browser then opens the real screens in English
(`testing/handbook_pictures.mjs`, `testing/handbook/<tour>.mjs`) and saves them as `docs/assets/screens/<name>.jpg`, or as a
GIF where a tour takes several frames, together with `manifest.json`: the commit, the size and the checksum of each picture.
Nothing leaves the machine; no model or provider account is used, answers of a model come from recordings.

    python3 scripts/handbook_pictures.py                      every picture
    python3 scripts/handbook_pictures.py --tour selling       the pictures of one tour
    python3 scripts/handbook_pictures.py --only orders goals  single pictures
    python3 scripts/handbook_pictures.py --keep FILE          leaves the installation running until Ctrl+C
    python3 scripts/handbook_pictures.py --with FILE          takes pictures from such a running installation

It needs the built server and frontend, a PostgreSQL container (`TEST_DB_CONTAINER`, `DATABASE_URL`), Qdrant, the browser
driver of `scripts/testing/requirements.txt`, `ffmpeg` for the GIFs and a `TMPDIR` that Docker can mount, because the tour of App Studio
compiles a rule in a container. The handbook refers to a picture by its file name; a page and its caption change in the same commit
as the picture.
"""
import argparse
import hashlib
import importlib
import json
import os
import pathlib
import secrets
import signal
import struct
import subprocess
import tempfile

from shop_move_screens import public
from testing.app_studio_server import runner
from testing.business_files import Publisher
from testing.handbook.answers import Answers
from testing.runtime import ROOT, browser_driver, require_fresh_binary

SCREENS = ROOT / 'docs/assets/screens'
TOURS = ('catalogue', 'selling', 'settings', 'design', 'motion', 'apps', 'intelligence', 'rheinwerk', 'platform')


def installation(answers, folder, name):
    """One host behind HTTPS whose model is a recording, and which knows the key of one publisher of signed files."""
    os.environ['GLASS_QA_SIGNING_KEY'] = secrets.token_hex(32)
    publisher = Publisher('studio-fjord', '2026')
    host = public(name, '51' * 32, folder, DEMO_CATALOG='fashion', OLLAMA_URL=answers.url, INFERENCE_ALLOW_LOOPBACK='true',
                  APP_PUBLISHERS=json.dumps({publisher.name: {publisher.key_id: publisher.public}}))
    host.publisher = publisher
    return host


def open_shops(host, answers, tours):
    """Fills the shop of each tour. Those that start with the fashion catalogue come first, because the server decides that when it starts."""
    modules = {tour: importlib.import_module(f'testing.handbook.{tour}') for tour in tours}
    shops = {}
    for catalogue in (True, False):
        chosen = [tour for tour in tours if modules[tour].CATALOGUE is catalogue]
        if chosen:
            if catalogue:
                # The marker tells the start not to wait for the built-in demo shops, which nobody needs here.
                host.sql("INSERT INTO public.commerce_migrations(version,checksum) VALUES('demo-v1','bounded-built-in-fixtures')")
            host.stop()
            host.start(SEED_DEMO=str(catalogue).lower())
            shops.update({tour: modules[tour].open_shop(host, answers) for tour in chosen})
    return shops


def photograph(fixture, only):
    """Runs the browser with the fixture in a private file; the passwords in it are generated and never printed."""
    node, module = browser_driver()
    with tempfile.TemporaryDirectory() as folder:
        private, frames = pathlib.Path(folder) / 'fixture.json', pathlib.Path(folder) / 'frames'
        with open(os.open(private, os.O_CREAT | os.O_WRONLY, 0o600), 'w') as handle:
            json.dump(fixture, handle)
        frames.mkdir()
        try:
            subprocess.run([node, str(ROOT / 'scripts/testing/handbook_pictures.mjs')], cwd=ROOT, check=True, env={
                **os.environ, 'BROWSER_MODULE': module, 'PICTURE_FIXTURE': str(private), 'PICTURE_ONLY': ','.join(only),
                'PICTURE_FOLDER': str(SCREENS), 'PICTURE_FRAMES': str(frames)})
        finally:
            films(frames)


def films(frames):
    """Turns the frames of each sequence into one GIF; every frame stays long enough to read it."""
    for taken in sorted(frames.iterdir()):
        subprocess.run(['ffmpeg', '-y', '-loglevel', 'error', '-framerate', '1/2.5', '-i', str(taken / '%02d.jpg'), '-filter_complex',
                        'scale=1080:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128[p];[b][p]paletteuse=dither=none',
                        str(SCREENS / f'{taken.name}.gif')], check=True)


def dimensions(picture):
    """Width and height from the header of a GIF or the frame header of a JPEG."""
    data, at = picture.read_bytes(), 2
    if data[:3] == b'GIF':
        return list(struct.unpack('<HH', data[6:10]))
    while data[at + 1] not in (0xC0, 0xC2):
        at += 2 + struct.unpack('>H', data[at + 2:at + 4])[0]
    height, width = struct.unpack('>HH', data[at + 5:at + 9])
    return [width, height]


def manifest():
    """What the folder holds and which commit it was taken from."""
    commit = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()
    pictures = {picture.name: {'size': dimensions(picture), 'sha256': hashlib.sha256(picture.read_bytes()).hexdigest()}
                for picture in sorted(SCREENS.iterdir()) if picture.suffix in ('.jpg', '.gif')}
    known = SCREENS / 'manifest.json'
    earlier = json.loads(known.read_text())['pictures'] if known.exists() else {}
    for name, row in pictures.items():
        same = earlier.get(name, {}).get('sha256') == row['sha256']
        row['commit'] = earlier[name]['commit'] if same else commit
    known.write_text(json.dumps({'data': 'Fictional shops, people and orders in a local installation', 'pictures': pictures}, indent=2) + '\n')
    print(f'{len(pictures)} pictures in {SCREENS.relative_to(ROOT)}')


def main():
    options = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    options.add_argument('--tour', choices=TOURS, action='append', help='only the pictures of this shop')
    options.add_argument('--only', nargs='+', default=[], help='only the pictures with these names')
    options.add_argument('--keep', metavar='FIXTURE', help='leave the installation running and write how to reach it to this private file')
    options.add_argument('--with', dest='running', metavar='FIXTURE', help='use the installation another call keeps running')
    chosen = options.parse_args()
    if chosen.running:
        fixture = json.loads(pathlib.Path(chosen.running).read_text())
        photograph({**fixture, 'tours': [tour for tour in fixture['tours'] if tour in (chosen.tour or TOURS)]}, chosen.only)
        return manifest()
    require_fresh_binary()
    SCREENS.mkdir(parents=True, exist_ok=True)
    # A stopped run removes its database and its roles as well.
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    answers = Answers()
    with tempfile.TemporaryDirectory() as folder:
        host = installation(answers, folder, '_'.join(['pictures', *(chosen.tour or [])[:1]]))
        try:
            host.install()
            tours = chosen.tour or TOURS
            shops = open_shops(host, answers, tours)
            fixture = {'base': host.front.origin, 'tours': list(tours), 'shops': shops, 'operator': host.operator_login}
            with runner(host.base):
                if chosen.keep:
                    with open(os.open(chosen.keep, os.O_CREAT | os.O_WRONLY | os.O_TRUNC, 0o600), 'w') as handle:
                        json.dump(fixture, handle)
                    print(f'Running at {host.front.origin}', flush=True)
                    signal.pause()
                photograph(fixture, chosen.only)
            manifest()
        finally:
            host.remove()
            host.front.close()
            answers.close()


if __name__ == '__main__':
    pathlib.Path(ROOT / 'artifacts').mkdir(exist_ok=True)
    main()
