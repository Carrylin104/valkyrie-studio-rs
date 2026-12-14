"""Local software-only regression test. Requires Python, requests, Pillow, psutil."""
from pathlib import Path
import base64, time, os, socket, subprocess, tempfile, sys, json, io
from datetime import datetime
import requests, psutil
from PIL import Image
from contextlib import contextmanager
ROOT = Path(__file__).resolve().parent.parent
EXE = Path(sys.argv[1]).resolve() if len(sys.argv)>1 else ROOT/'target/release/ValkyrieDualStudio.exe'
OUT = Path(sys.argv[2]).resolve() if len(sys.argv)>2 else None
if OUT: OUT.mkdir(parents=True, exist_ok=True)

class Studio:
    def __init__(self,port):
        self.client=requests.Session()
        self.client.trust_env=False
        self.client.headers['X-Studio']='4'
        self.host=f'http://127.0.0.1:{port}/api/'
    def fetch(self,path,**kwargs):
        r=self.client.request('GET' if not kwargs else 'POST',self.host+path,timeout=14,**kwargs)
        r.raise_for_status()
        if 'image/' in r.headers.get('Content-Type',''):return r.content
        v=r.json()
        if v.get('ok') is False:raise ValueError(v)
        return v
    def state(self):return self.fetch('status?light=1')
    def post(self,path,**data):return self.fetch(path,json=data)
    def lib(self,op,**data):return self.post('library',op=op,**data)
    def frame(self,role,tag=None,data=None):
        raw=self.fetch('snapshot/'+role) if data is None else self.fetch('layout/'+role,json=data)
        im=Image.open(io.BytesIO(raw));im.load()
        assert im.size==((960,360) if role=='vk03' else (320,240))
        if OUT and tag:(OUT/(tag+'-'+role+'.jpg')).write_bytes(raw)
        return im
    def wait(self,pred,timeout=6):
        deadline=time.monotonic()+timeout
        while True:
            s=self.state()
            if pred(s):return s
            if time.monotonic()>deadline:raise AssertionError(('timeout', s['video'],s['health']))
            time.sleep(.12)

@contextmanager
def start(tmp):
    with socket.socket() as reserve:
        reserve.bind(('127.0.0.1',0))
        port=reserve.getsockname()[1]
    api=Studio(port)
    proc=subprocess.Popen([str(EXE),'--headless','--preview-only','--port',str(port)],
        cwd=EXE.parent,creationflags=subprocess.CREATE_NO_WINDOW,env={**os.environ,'VALKYRIE_DATA_DIR':str(tmp)})
    connected=False
    try:
        for _ in range(100):
            if proc.poll() is not None:raise RuntimeError(f'engine exited {proc.returncode}')
            try:
                state=api.state()
                assert state['isolated'] and not state['config']['hardware_enabled']
                connected=True
                break
            except requests.ConnectionError:time.sleep(.05)
        assert connected
        yield api,psutil.Process(proc.pid)
    finally:
        if connected:
            try:api.post('native/quit')
            except Exception:pass
        try:proc.wait(timeout=4)
        except subprocess.TimeoutExpired:
            proc.terminate();proc.wait()
        api.client.close()

def run(tmp):
    legacy=tmp/'config/studio_config.json'
    legacy.parent.mkdir(parents=True)
    before=json.dumps(dict(vk03_brightness=.84,b360_brightness=.51,vk03_wallpaper='aurora_camp'))
    legacy.write_text(before)
    catalog=tmp/'wallpapers/catalog.json'
    catalog.parent.mkdir(parents=True)
    catalog.write_text('[{"legacy":true}]',encoding='utf8')
    with start(tmp) as (a,p):
        init=a.state()
        print('Version',init['version'],'dependencies',init['health']['dependencies'])
        assert round(init['config']['vk03_brightness'],2)==.84 and round(init['config']['b360_brightness'],2)==.51
        assert catalog.read_text(encoding='utf8')=='[{"legacy":true}]'
        print('PASS legacy config and wallpaper catalog')
        assert a.client.get(a.host+'status?light=1',headers={'Origin':'https://example.invalid'},timeout=4).status_code==403
        assert a.client.post(a.host+'config',headers={'X-Studio':None},json={},timeout=4).status_code==403
        assert a.post('config',hardware_enabled=True)['config']['hardware_enabled'] is False
        assert a.post('config',extra_sensors=True)['config']['extra_sensors'] is False
        print('PASS local-only and isolated controls')
        a.post('hardware/dim_toggle')
        assert round(a.state()['config']['vk03_brightness'],2)==.35
        a.post('hardware/dim_toggle')
        assert round(a.state()['config']['vk03_brightness'],2)==.84 and round(a.state()['config']['b360_brightness'],2)==.51
        print('PASS dim restore')
        for mode in ('ocean','orbit','wallpaper','clock','music','deck','pet','dino','matrix','testcard','layout','mirror'):
            a.post('preset/'+mode)
            for role in ['vk03','b360']:a.frame(role,mode)
        print('PASS 24 rendered frames')
        cfg=a.post('config',vk03_mode='layout',b360_mode='layout')['config']
        draft=cfg['vk03_layout']
        draft['elements'][0].update({'kind':'text','text':'银河 · Studio','size':82})
        a.frame('vk03','edited',draft)
        assert a.state()['config']['vk03_layout']!=draft
        a.post('config',vk03_layout=draft)
        assert a.state()['config']['vk03_layout']==draft
        print('PASS non-destructive layout preview')
        sid=a.lib('save',name="李的场景 ' & 星轨")['id']
        a.post('preset/ocean')
        a.lib('apply',id=sid)
        assert a.state()['config']['vk03_layout']==draft
        shared=a.lib('export',id=sid);shared.update(name='导出副本')
        assert 'deck_tiles' not in shared['settings'] and 'hardware_enabled' not in shared['settings']
        imported=a.lib('import',**shared)['id']
        a.lib('rename',id=imported,name='副本重命名')
        a.lib('delete',id=imported)
        now=datetime.now();minute=now.hour*60+now.minute
        a.lib('rule',rule=dict(kind='time',start=(minute-5)%1440,end=(minute+5)%1440,scene='orbit'))
        a.lib('enabled',enabled=True)
        assert a.state()['config']['vk03_mode']=='panorama'
        a.post('config',warn_temp=83)
        assert a.state()['scene_status']['active']
        persisted=json.loads((tmp/'config/studio_v44.json').read_text(encoding='utf8'))
        assert persisted['vk03_mode']=='layout' and persisted['warn_temp']==83
        a.lib('enabled',enabled=False)
        assert a.state()['config']['warn_temp']==83
        assert a.state()['config']['vk03_mode']=='layout'
        a.lib('enabled',enabled=True)
        a.post('preset/clock')
        assert a.state()['scene_status']['suspended']
        a.lib('enabled',enabled=False)
        print('PASS scenes, sharing, schedule, manual override')
        dup=a.lib('save',name='相同输出一')['id']
        second=a.lib('save',name='相同输出二')['id']
        assert a.state()['config']['selected_scene']==second
        a.post('gesture/left')
        assert a.state()['config']['selected_scene']==dup
        a.post('gesture/right')
        assert a.state()['config']['selected_scene']==second
        assert a.lib('apply',id='studio')['config']['selected_scene']=='studio'
        a.lib('delete',id=dup)
        a.lib('delete',id=second)
        print('PASS stable selection with duplicate scenes and gestures')
        wall=next((tmp/'wallpapers').glob('*_vk03.jpg')).read_bytes()
        for i in range(2):
            info=a.fetch('wallpapers/upload',files={'file':("银河' #100%.jpg",wall,'image/jpeg')},data={'target':'both'})
            assert a.state()['config']['b360_wallpaper']==info['id']
            if i:assert info['id']!=previous
            previous=info['id']
            from urllib.parse import quote
            assert a.fetch('wallpapers/'+quote(previous,safe='')+'/thumb')[:2]==b'\xff\xd8'
        custom=a.lib('save',name='本地图景')['id']
        public=a.lib('export',id=custom)
        assert not public['artwork'] and '银河' not in json.dumps(public,ensure_ascii=False)
        bundle=a.lib('export',id=custom,include_art=True)
        assert len(bundle['artwork'])==1 and base64.b64decode(next(iter(bundle['artwork'].values())))==wall
        assert '银河' not in json.dumps(bundle['settings'],ensure_ascii=False)
        bundle['name']='新的图景'
        bad=json.loads(json.dumps(bundle))
        bad['settings']['b360_wallpaper']='@art1'
        orig=set((tmp/'wallpapers/custom').iterdir())
        try:a.lib('import',**bad)
        except ValueError:pass
        else:raise AssertionError('accepted damaged artwork')
        assert set((tmp/'wallpapers/custom').iterdir())==orig
        imported=a.lib('import',**bundle)['id']
        new=a.lib('apply',id=imported)['config']
        assert new['vk03_wallpaper']!=info['id'] and new['vk03_wallpaper']==new['b360_wallpaper']
        assert new['vk03_wallpaper'].startswith('custom_')
        assert a.lib('export',id=imported,include_art=True)['artwork']==bundle['artwork']
        print('PASS opt-in image sharing, deduplication, rollback and reimport')
        a.post('wallpapers/apply',id='twilight_harbor',target='both',fx='static')
        assert a.state()['config']['vk03_wallpaper']=='twilight_harbor'
        a.post('touch',x=.4,y=.4)
        assert a.state()['config']['vk03_wallpaper']!='twilight_harbor'
        print('PASS wallpaper, Unicode, duplicate upload, touch')
        # Use the bundled image codec test as a separate rendering check. Confirm the same
        # decorative layer can be previewed on a different target without committing it.
        art=cfg['b360_layout']
        art['elements']=[dict(kind='image',image=info['id'],w=200,h=180,x=20,y=20,fit='contain')]
        a.frame('b360','art',art)
        assert a.state()['config']['b360_layout']!=art
        # A real PNG exercises the part of the transport above the framework's 2 MiB default.
        buf=io.BytesIO()
        Image.frombytes('RGB',(1024,768),os.urandom(1024*768*3)).save(buf,'PNG')
        png=buf.getvalue()
        assert len(png)>2*1024*1024
        big=a.fetch('wallpapers/upload',files={'file':("layer.png",png,'image/png')},data={'target':'both'})
        art['wallpaper']=big['id']
        art['elements'][0]['image']=big['id']
        art['elements'].append(dict(kind='image',image=info['id'],w=25,h=25,hidden=True))
        a.post('config',b360_mode='layout',b360_layout=art)
        bigtheme=a.lib('export',id=a.lib('save',name='图片布局')['id'],include_art=True)
        assert len(bigtheme['artwork'])==1
        assert len(bigtheme['settings']['b360_layout']['elements'])==1
        bigtheme['name']='图片布局 · 导入'
        decoded=a.lib('apply',id=a.lib('import',**bigtheme)['id'])['config']
        assert decoded['b360_layout']['elements'][0]['image']==decoded['vk03_wallpaper']==decoded['b360_layout']['wallpaper']
        assert decoded['vk03_wallpaper']!=big['id']
        print('PASS multi-megabyte PNG and image layer bundle')
        print('PASS image layer preview')
        samples=a.fetch('media')['items']
        assert len(samples)==2
        for i in range(2):
            media=a.fetch('upload',files={'file':("test-星' #.jpg",wall,'image/jpeg')},data={'autoplay':'false'})
            if i:assert first!=media['name']
            first=media['name']
        a.post('play',target='both',source=media['path'])
        a.frame('b360','single-snapshot')
        assert a.state()['video']['b360']['frames']>=1
        assert not list((tmp/'media').glob('*.partial'))
        with a.client.get(a.host+'stream/vk03',stream=True,timeout=6) as r:
            reader=r.iter_content(1024)
            assert b'--frame' in next(reader)
            a.wait(lambda s:s['video']['vk03']['frames']>=1)
            a.frame('vk03','photo')
            if a.state()['health']['dependencies']['ffmpeg']:
                for item in samples+samples[:1]:
                    a.post('play',target='vk03',source=item['path'],fit_mode='blurpad')
                    a.wait(lambda s:s['video']['vk03']['frames']>=3)
                a.post('video/vk03/pause')
                assert a.state()['video']['vk03']['paused']
                a.post('video/vk03/pause')
                a.post('preset/clock')
                assert not a.state()['video']['vk03']['playing']
                print('PASS ffmpeg switch, pause and shutdown')
            else:a.post('preset/clock')
        a.wait(lambda s:s['health']['subscribers']==[0,0])
        a.post('preset/ocean')
        a.client.delete(a.host+'media/'+quote(first,safe=''),timeout=10).raise_for_status()
        assert not Path(media['path']).is_file()
        assert len(list((tmp/'media/已移除').glob('*')))==1
        print('PASS local media library and recoverable removal')
        prev=a.state()['health'];idle=p.cpu_percent(interval=1.6);now=a.state()
        print('GPU',now['telemetry']['gpu_source'],'idle CPU % (one logical CPU)',idle,'render delta',now['health']['renders']-prev['renders'],'jpeg delta',now['health']['previews']-prev['previews'])
        assert prev['renders']==now['health']['renders'] and prev['previews']==now['health']['previews']
        assert not [child for child in p.children() if child.name().lower()=='ffmpeg.exe']
        a.lib('apply',id=sid)
        print('PASS idle render / JPEG / decoder checks')
        a.post('pomodoro/toggle')
        a.wait(lambda s:s['pomodoro']['remaining_sec']<=1499)
        a.post('pomodoro/reset')
        assert a.state()['pomodoro']['remaining_sec']==1500
        print('PASS idle pomodoro progression')
    with start(tmp) as (a,p):
        assert a.state()['config']['vk03_layout']==draft
        assert any(s['id']==sid for s in a.fetch('library')['book']['scenes'])
        assert before==legacy.read_text()
        print('PASS relaunch and original configuration intact')
if __name__=='__main__':
    with tempfile.TemporaryDirectory(prefix='vds-local-') as td:
        run(Path(td))
