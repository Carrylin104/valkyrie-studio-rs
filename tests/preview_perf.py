"""Software-only dual preview regression. Usage: python -B tests/preview_perf.py path/to/exe [--baseline]"""
from contextlib import ExitStack
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter, sleep
import io, sys
from PIL import Image
baseline_mode = '--baseline' in sys.argv
sys.argv[2:] = []
from smoke import start

roles = ('vk03', 'b360')
def read_frame(r):
    stream = r.raw
    while True:
        line = stream.readline()
        assert line, 'preview ended unexpectedly'
        if line.startswith(b'--frame'):
            break
    lengths = []
    while (line := stream.readline()) not in (b'\r\n', b'\n'):
        assert line
        if line.lower().startswith(b'content-length:'):
            lengths.append(int(line.split(b':')[1]))
    return stream.read(lengths[0])

def main():
    baseline = baseline_mode
    with TemporaryDirectory(prefix='vds-preview-') as tmp, start(Path(tmp)) as (api, proc):
        def stats():
            return api.state()['health']
        def test_static():
            api.post('config', **{f'{r}_{k}':v for r in roles for k,v in
                dict(mode='wallpaper',wallpaper='aurora_camp',wallpaper_fx='static',
                     wallpaper_hud=False,brightness=1.0).items()})
        print('version', api.state()['version'])
        test_static()
        api.frame('vk03')
        api.frame('b360')
        sleep(.4)
        with ExitStack() as stack:
            streams = []
            for r in roles:
                t = perf_counter()
                resp = stack.enter_context(api.client.get(api.host+'stream/'+r, stream=True, timeout=4))
                resp.raise_for_status()
                first = read_frame(resp)
                print(r, 'first frame ms', round((perf_counter()-t)*1000, 1))
                assert Image.open(io.BytesIO(first)).size == ((960,360) if r=='vk03' else (320,240))
                streams.append((resp,first))
            before = stats()
            sleep(4.25)
            after = stats()
            delta = [after[k]-before[k] for k in ('renders','previews')]
            print('4.25s static render / JPEG delta', delta)
            if not baseline:
                assert delta == [0,0]
                assert after['static_reuses'] - before['static_reuses'] >= 8
            for resp, first in streams:
                for _ in range(4):
                    assert read_frame(resp)==first
            api.post('config', vk03_brightness=.25)
            assert read_frame(streams[0][0])!=streams[0][1]
            api.post('config', vk03_wallpaper_hud=True,b360_wallpaper_hud=True)
            sleep(.3)
            a=stats()
            sleep(1.2)
            assert stats()['renders']>=a['renders']+2
            api.post('config', vk03_wallpaper_fx='ambient',b360_wallpaper_fx='ambient',vk03_fps=12,b360_fps=12)
            sleep(.3)
            a=stats()
            sleep(2)
            b=stats()
            print('2s dynamic render / JPEG delta', [b[k]-a[k] for k in ('renders','previews')])
            assert b['renders']-a['renders']>=44 and b['previews']-a['previews']>=44
        api.wait(lambda s:s['health']['subscribers']==[0,0])
        sleep(.3)
        a=stats()
        sleep(.5)
        assert stats()['renders']==a['renders']
        test_static()
        times=[]
        for i in range(8):
            sleep(.14)
            t=perf_counter()
            with api.client.get(api.host+'stream/'+roles[i%2],stream=True,timeout=4) as resp:
                assert read_frame(resp)
                times.append(round((perf_counter()-t)*1000,1))
            api.wait(lambda s:s['health']['subscribers']==[0,0])
        print('resubscribe ms',times)
        print('PASS preview, brightness, HUD, animation, idle and reconnect')
if __name__=='__main__':
    main()
