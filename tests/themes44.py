"""Test the theme center and upgrade behavior using isolated disposable profiles.
Usage: python -B tests/themes44.py [EXE] [optional_frame_directory]
"""
import tempfile
import json
from pathlib import Path
from smoke import start

def exercise(root):
    config=root/'config'
    config.mkdir()
    v40=config/'studio_v4.json'
    legacy=json.dumps(dict(b360_brightness=.74,vk03_brightness=.69, vk03_fps=15,
                           vk03_rotate=180, b360_mode="wallpaper",vk03_mode='clock'))
    v40.write_text(legacy)
    (config/'studio_config.json').write_text('{"vk03_brightness":0.32}')
    old_book=config/'scenes_v4.json'
    before=json.dumps(dict(scenes=[dict(name='保留的旧场景',id='existing',
        settings={'vk03_mode':'clock','b360_mode':'clock'})],rules=[],enabled=False,
        gallery_order=[],favorites=['aurora_camp']),ensure_ascii=False)
    old_book.write_text(before,encoding='utf-8')
    with start(root) as (a,proc):
        state=a.state()
        assert state['config']['vk03_mode']=='clock'
        assert round(state['config']['vk03_brightness'],2)==.69, state['config']['vk03_brightness']
        original=a.fetch('library')['book']
        assert original['scenes'][0]['id']=='existing'
        assert not original['theme_likes'] and original['appearance']=='pearl'
        t=a.state()['telemetry']
        print('GPU',t['gpu_name'],t['gpu_temp'],'C',t['gpu_mem_used'],'/',t['gpu_mem_total'],'MiB',t['gpu_source'])
        assert 'NVIDIA' not in t['gpu_name'] and 'NVML' not in t['gpu_source']
        entries=a.fetch('showcase')['items']
        assert len(entries)==25
        assert len({item['id'] for item in entries})==len(entries)
        print('PASS independent v4 upgrade and built-in catalog')
        for item in entries:
            if item['id'] not in ('ocean','orbit'):
                assert a.fetch('artwork/'+item['id'])[:2] in (b'\xff\xd8',b'\x89P')
            for role in ['vk03','b360']:
                im=a.frame(role,item['id'],item[role])
                assert max(hi-lo for lo,hi in im.getextrema())>115
        assert a.state()['config']==state['config']
        assert a.state()['health']['subscribers']==[0,0]
        print('PASS 50 full resolution previews, no output mutation')
        stock=[w for w in a.fetch('wallpapers')['items'] if w['builtin']]
        assert len(stock)==44 and sum(w["id"].startswith("b360_") for w in stock)==21
        tools=[item for item in entries if item['category']=='utility']
        assert len(tools)==4
        papers=[item for item in entries if item['category']=='paper']
        assert len(papers)==6
        tools+=papers
        for item in tools:
            assert item['id'] in {x['id'] for x in stock}
            assert a.fetch('wallpapers/'+item['id']+'/thumb')[:2] in (b'\x89P',b'\xff\xd8')
        t=a.wait(lambda v:v['telemetry']['uptime_seconds']>0)['telemetry']
        assert t['system_free_gib'] is None or t['system_free_gib']>=0
        print('PASS wallpapers, uptime and free space',t['system_free_gib'],'GiB')
        assert a.client.get(a.host+'artwork/not-a-theme',timeout=3).status_code==404
        for name in ['iris','frost','lagoon','rose','pearl','mist','pearl']:
            a.lib('appearance',id=name)
            assert a.fetch('library')['book']['appearance']==name
        for op in ['appearance','theme_like']:
            try: a.lib(op,id='not-a-theme')
            except ValueError: pass
            else: raise AssertionError('Unexpected invalid preference accepted')
        a.lib('theme_like',id='cloud_whale')
        a.lib('theme_like',id='orbit')
        a.lib('theme_like',id='orbit')
        assert a.fetch('library')['book']['theme_likes']==['cloud_whale']
        assert a.fetch('library')['book']['favorites']==['aurora_camp']
        assert a.state()['config']==state['config']
        print('PASS six palettes and gallery/collection preference separation')
        for item in entries:
            cfg=a.post('config',selected_scene='',vk03_mode='layout',vk03_layout=item['vk03'])['config']
            assert cfg['vk03_layout']==item['vk03']
            assert cfg['b360_mode']=='wallpaper' and cfg['b360_layout']==state['config']['b360_layout']
        theme=next(e for e in entries if e['id']=='rain_study')
        cfg=a.post('config',selected_scene='',vk03_mode='layout',b360_mode='layout',
                   vk03_layout=theme['vk03'],b360_layout=theme['b360'])['config']
        for r in ['vk03','b360']:
            for attr in ['rotate','brightness','fps']:
                assert cfg[r+'_'+attr]==state['config'][r+'_'+attr]
            assert cfg[r+'_layout']==theme[r]
        assert theme['id']=='rain_study'
        a.post('touch',x=.14,y=.74)
        a.wait(lambda s:s['pomodoro']['running'] and s['pomodoro']['remaining_sec']<1500)
        a.post('touch',x=.14,y=.74)
        assert not a.state()['pomodoro']['running']
        a.post('touch',x=.30,y=.74)
        assert a.state()['pomodoro']['remaining_sec']==1500
        print('PASS tap-to-start, pause and reset from the layout')
        a.lib('save',name=theme['title'])
        mine=a.fetch('library')['book']['scenes'][0]
        assert mine['settings']['vk03_layout']==theme['vk03']
        key='local:'+mine['id']
        a.lib('theme_like',id=key)
        assert key in a.fetch('library')['book']['theme_likes']
        a.lib('delete',id=mine['id'])
        assert key not in a.fetch('library')['book']['theme_likes']
        print('PASS apply to one and both, brightness, rotation, FPS preserved')
    with start(root) as (a,proc):
        book=a.fetch('library')['book']
        assert book['theme_likes']==['cloud_whale'] and book['appearance']=='pearl'
        assert any(scene['id']=='existing' for scene in book['scenes'])
        assert a.state()['config']['vk03_layout']==theme['vk03']
        assert a.state()['config']['b360_layout']==theme['b360']
        assert old_book.read_text(encoding='utf-8')==before and v40.read_text()==legacy
        assert (config/'studio_v44.json').is_file() and (config/'scenes_v44.json').is_file()
        print('PASS preferences after restart and v4 profile unchanged')

def migrate41(root):
    config=root/'config'
    config.mkdir()
    old=config/'studio_v41.json'
    old.write_text('{"vk03_brightness":0.45,"hardware_enabled":false,"vk03_wallpaper":"cloud_whale"}')
    (config/'studio_v4.json').write_text('{"vk03_brightness":0.73}')
    settings=config/'scenes_v41.json'
    settings.write_text(json.dumps(dict(scenes=[],rules=[],enabled=False,favorites=['cloud_whale'],appearance='mist',theme_likes=['orbit'])))
    before=[p.read_bytes() for p in (old,settings)]
    with start(root) as (a,p):
        state=a.state()['config']
        assert round(state['vk03_brightness'],2)==.45 and state['vk03_wallpaper']=='cloud_whale'
        b=a.fetch('library')['book']
        assert b['appearance']=='mist' and b['theme_likes']==['orbit']
        a.lib('appearance',id='pearl')
        a.post('config',vk03_brightness=.85)
    assert before==[p.read_bytes() for p in (old,settings)]
    print('PASS 4.1 profile priority, saved appearance and rollback')

def paper_check(root):
    config=root/'config'
    config.mkdir()
    old=config/'studio_v42.json'
    old.write_text('{"vk03_brightness":0.57,"vk03_wallpaper":"summit_glow","hardware_enabled":false}')
    saved=old.read_bytes()
    (config/'studio_v41.json').write_text('{"vk03_brightness":0.33}')
    with start(root) as (a,p):
        assert round(a.state()['config']['vk03_brightness'],2)==.57
        initial=a.post('desk')['value']
        chosen=dict(initial,tasks=['带上蓝色笔记本','预订车票',''],done=[False,True,True],title='测试周年',date='2028-02-29',start='22:00',end='06:00')
        saved_d=a.post('desk',value=chosen)['value']
        assert saved_d['done']==[False,True,False]
        assert a.state()['desk_revision']==saved_d['revision']
        for invalid in [initial,dict(saved_d,date='2027-02-29'),dict(saved_d,end='22:00'),dict(saved_d,title=''),dict(saved_d,tasks=['a'*21,'',''])]:
            try:a.post('desk',value=invalid)
            except ValueError:pass
            else:raise AssertionError('accepted stale or invalid input')
        assert a.post('desk')['value']==saved_d
        papers=[t for t in a.fetch('showcase')['items'] if t['category']=='paper']
        for item in papers:
            a.post('wallpapers/apply',id=item['id'],target='both')
            for role in ['vk03','b360']:
                assert a.state()['config'][role+'_wallpaper']==item['id']
                a.frame(role)
        a.post('wallpapers/apply',id='paper_tasks',target='both')
        a.post('touch',x=.6,y=.32)
        assert a.post('desk')['value']['done']==[True,True,False]
        a.post('touch',x=.15,y=.31)
        assert a.state()['config']['vk03_wallpaper']=='paper_tasks'
        ident=a.lib('save',name='实用清单')['id']
        shared=json.dumps(a.lib('export',id=ident,include_art=True),ensure_ascii=False)
        assert '带上蓝色笔记本' not in shared and '测试周年' not in shared
        paper=next(t for t in papers if t['id']=='paper_tasks')
        a.post('config',vk03_mode='layout',vk03_layout=paper['vk03'])
        a.post('touch',x=.60,y=.55)
        assert a.post('desk')['value']['done']==[True,False,False]
    with start(root) as (a,p):
        d=a.post('desk')['value']
        assert d['done']==[True,False,False] and d['title']=='测试周年' and d['end']=='06:00'
        assert d['date']=='2028-02-29' and old.read_bytes()==saved
    print('PASS live papers, tap, no accidental cycling, validation, 4.2 migration, local content after restart and clean scene export')

def practical(root):
    import time
    config=root/'config'
    config.mkdir()
    cfg=config/'studio_v43.json'
    cfg.write_text('{"hardware_enabled":false,"vk03_brightness":0.43,"vk03_wallpaper":"paper_tasks"}')
    old=cfg.read_bytes()
    with start(root) as (a,p):
        assert round(a.state()['config']['vk03_brightness'],2)==.43
        def op(action='read',**args):return a.post('paper-tools',op=action,**args)['info']
        assert op()['total']==0
        for fields in [dict(op='settings',goal=0,ml=200),dict(op='start',minutes=100),dict(op='undo')]:
            try:a.post('paper-tools',**fields)
            except ValueError:pass
            else:raise AssertionError('Unexpected invalid entry accepted')
        a.post('wallpapers/apply',id='paper_water',target='both')
        a.post('touch',x=.55,y=.74)
        assert op()['total']==250
        op('settings',goal=6,ml=330)
        a.post('touch',x=.55,y=.74)
        assert op()['total']==580
        a.post('touch',x=.84,y=.74)
        assert op()['total']==250 and op()['count']==1
        a.post('touch',x=.12,y=.51)
        assert a.state()['config']['vk03_wallpaper']=='paper_water' and op()['count']==1
        timer=next(t for t in a.fetch('showcase')['items'] if t['id']=='paper_timer')
        a.post('config',vk03_mode='layout',vk03_layout=timer['vk03'])
        for x,m in [(.49,3),(.63,5),(.76,10),(.89,15)]:
            a.post('touch',x=x,y=.32)
            assert op()['minutes']==m and op()['state']=='计时中'
        a.post('touch',x=.59,y=.67)
        paused=op()
        assert paused['state']=='已暂停'
        time.sleep(1.1)
        assert op()['left']==paused['left']
        a.post('touch',x=.59,y=.67)
        assert op()['state']=='计时中'
        a.post('touch',x=.87,y=.67)
        assert op()['left']==900 and op()['state']=='准备开始'
        op('start',minutes=1)
        assert a.state()['pomodoro']['remaining_sec']==1500 and not a.state()['pomodoro']['running']
    time.sleep(1.1)
    with start(root) as (a,p):
        data=a.post('paper-tools')['info']
        assert 0<data['left']<60 and data['state']=='计时中'
        assert data['total']==250 and data['goal']==6 and data['ml']==330
        assert old==cfg.read_bytes()
    path=config/'paper_tools.json'
    saved=json.loads(path.read_text(encoding='utf8'))
    saved.update(day='2000-01-01',finish_ms=1)
    path.write_text(json.dumps(saved))
    with start(root) as (a,p):
        data=a.post('paper-tools')['info']
        assert data['state']=='已到时' and data['left']==0
        assert data['count']==data['total']==0 and data['goal']==6
    print('PASS 4.3 upgrade, touch actions, cup volumes, undo, preset timers, pause, reset, relaunch, expiry, midnight')

if __name__=='__main__':
    with tempfile.TemporaryDirectory(prefix='vds-tool-test-') as temp:
        practical(Path(temp))
    with tempfile.TemporaryDirectory(prefix='vds-papers-') as temp:
        paper_check(Path(temp))
    with tempfile.TemporaryDirectory(prefix='vds-v41-') as temp:
        migrate41(Path(temp))
    with tempfile.TemporaryDirectory(prefix='vds-themes-') as temp:
        exercise(Path(temp))
