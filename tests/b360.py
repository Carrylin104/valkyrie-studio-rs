"""B360-only gallery, frames, guard rails and persistence. No USB or live profiles.
python -B tests/b360.py path/to/exe [optional_frame_directory] [--ui]
The optional UI pass uses the local Playwright Chromium browser.
"""
import io
import sys
import tempfile
from pathlib import Path

from PIL import Image

UI = '--ui' in sys.argv
if UI:
    sys.argv.remove('--ui')
from smoke import start, OUT
from preview_perf import read_frame


def check(api):
    initial = api.post('config', vk03_mode='clock', vk03_rotate=270,
                       b360_wallpaper_fx='static', b360_wallpaper_hud=False,
                       b360_brightness=1.0)['config']
    stock = [w for w in api.fetch('wallpapers')['items'] if w['id'].startswith('b360_')]
    assert len(stock) == len({item['id'] for item in stock}) == 21
    assert sum(w['id'].startswith('b360_m_') for w in stock) == 8
    seen = set()
    api.wait(lambda s: s['telemetry']['samples'] > 1)
    for w in stock:
        name = w['id']
        before = api.state()['config']
        thumb = api.fetch('wallpapers/' + name + '/thumb')
        assert Image.open(io.BytesIO(thumb)).size == (320, 240)
        for target in ['vk03', 'both']:
            try:
                api.post('wallpapers/apply', target=target, id=name)
            except ValueError:
                pass
            else:
                raise AssertionError((target, name))
        assert api.state()['config'] == before
        assert api.post('config', vk03_wallpaper=name)['config'] == before
        actual = api.post('wallpapers/apply', target='b360', id=name)['config']
        assert actual == dict(initial, b360_wallpaper=name, b360_mode='wallpaper')
        frame = api.frame('b360', name)
        assert frame.size == (320, 240)
        assert min(hi-lo for lo, hi in frame.getextrema()) >= 45, name
        assert frame.tobytes() not in seen, name
        seen.add(frame.tobytes())
    print('PASS 4 prints, 9 illustrations, 8 meters, 21 thumbnails, native frames, VK03 and dual-target guards')
    api.post('wallpapers/apply', id='b360_m_overview', target='b360')
    with api.client.get(api.host+'stream/b360', stream=True, timeout=5) as response:
        response.raise_for_status()
        first = read_frame(response)
        second = read_frame(response)
        assert first != second or second != read_frame(response), 'Meter was cached as a static image'
    api.lib('favorite', id='b360_cat')
    api.lib('favorite', id='b360_m_overview')
    print('PASS static FX does not freeze the live meter')


def ui_check(api):
    from playwright.sync_api import sync_playwright
    previous = api.post('config', b360_mode='clock', b360_wallpaper_fx='ambient', b360_wallpaper_hud=True)['config']
    errors = []
    with sync_playwright() as p:
        browser = p.chromium.launch(headless=True)
        page = browser.new_page(viewport={'width': 1340, 'height': 1030})
        page.set_default_timeout(8000)
        page.on('pageerror', lambda error: errors.append(str(error)))
        page.goto(api.host.removesuffix('api/'), wait_until='domcontentloaded')
        def click(act, item=None):
            sel = f'[data-act="{act}"]' + (f'[data-id="{item}"]' if item is not None else '')
            page.locator(sel).first.click()
        page.locator('#nav [data-id="collection"].selected').wait_for()
        click('nav', 'cooler')
        assert page.locator('#cooler .cooler-item').count() == 21
        click('cooler-filter', 'print')
        assert page.locator('#cooler .cooler-item').count() == 4
        click('cooler-apply', 'b360_print_snow')
        page.locator('.in-service [data-id="b360_print_snow"].cooler-apply').wait_for()
        assert api.state()['config'] == dict(previous, b360_mode='wallpaper', b360_wallpaper='b360_print_snow',
                                              b360_wallpaper_fx='static', b360_wallpaper_hud=False)
        click('cooler-undo')
        page.locator('[data-act="cooler-undo"]').wait_for(state='detached')
        assert api.state()['config'] == previous
        click('cooler-filter', 'art')
        assert page.locator('#cooler .cooler-item').count() == 9
        page.locator('.cooler-item img').evaluate_all(
            "imgs => Promise.all(imgs.map(i=>{ i.loading='eager';return i.decode(); }))")
        if OUT:
            page.screenshot(path=str(OUT/'b360-gallery.png'))
        click('cooler-apply', 'b360_neon')
        page.locator('.in-service [data-id="b360_neon"].cooler-apply').wait_for()
        assert api.state()['config'] == dict(previous, b360_mode='wallpaper', b360_wallpaper='b360_neon')
        click('cooler-undo')
        page.locator('[data-act="cooler-undo"]').wait_for(state='detached')
        assert api.state()['config'] == previous
        click('cooler-filter', 'dial')
        assert page.locator('#cooler .cooler-item').count() == 8
        page.locator('.cooler-item img').evaluate_all(
            "imgs => Promise.all(imgs.map(i=>{ i.loading='eager';return i.decode(); }))")
        if OUT:
            page.set_viewport_size({'width': 1340, 'height': 820})
            page.locator('#toast').wait_for(state='hidden')
            page.screenshot(path=str(OUT/'b360-dashboard.png'))
        click('cooler-apply', 'b360_m_net')
        page.locator('.in-service [data-id="b360_m_net"].cooler-apply').wait_for()
        click('wp-favorite', 'b360_m_net')
        page.locator('.cooler-like[data-id="b360_m_net"][aria-pressed="true"]').wait_for()
        click('cooler-filter','fav')
        assert page.locator('#cooler .cooler-item').count() == 3
        assert api.state()['config'] == dict(previous, b360_mode='wallpaper', b360_wallpaper='b360_m_net')
        for width in (1280, 1024, 768, 412):
            page.set_viewport_size({'width':width, 'height':780})
            assert page.locator('#cooler').evaluate('el=>el.scrollWidth<=el.clientWidth+1'), width
        page.set_viewport_size({'width':1240, 'height':850})
        click('nav','themes')
        assert page.locator('#gallery .art-tile').count() == 23
        assert not page.locator('#gallery [data-id^="b360_"]').count()
        assert not errors, errors
        browser.close()
    print('PASS UI: filters, actual clicks, current indicator, restore, favorites, 4 widths, shared gallery')


def main():
    with tempfile.TemporaryDirectory(prefix='vds-b360-') as root:
        with start(Path(root)) as (a, _):
            check(a)
        with start(Path(root)) as (a, _):
            assert set(a.fetch('library')['book']['favorites']) == {'b360_cat', 'b360_m_overview'}
            assert a.state()['config']['b360_wallpaper'] == 'b360_m_overview'
            print('PASS favorites and last selection survived restart')
            if UI:
                ui_check(a)


if __name__ == '__main__':
    main()
