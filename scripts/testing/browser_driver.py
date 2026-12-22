"""Finds the Node binary and Playwright module that every browser check runs with."""
import os
import pathlib


def browser_driver():
    """`BROWSER_NODE` and `BROWSER_MODULE` win; otherwise the pinned Playwright package brings both."""
    node, module = os.environ.get('BROWSER_NODE'), os.environ.get('BROWSER_MODULE')
    if node and module:
        return node, module
    try:
        import playwright
    except ImportError:
        raise SystemExit('Browser checks need the pinned driver: python3 -m pip install -r scripts/testing/requirements.txt '
                         'and python3 -m playwright install chromium-headless-shell')
    driver = pathlib.Path(playwright.__file__).parent / 'driver'
    return str(driver / 'node'), str(driver / 'package' / 'index.mjs')
