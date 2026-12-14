"""Generate 3 shareable themes via the running controller, then import each into a clean profile.
Usage: python tests/example_themes.py [EXE] [image_folder] [theme_folder]
"""
import json
import sys
import time
import tempfile
from pathlib import Path
import smoke

THEMES = Path(sys.argv[3]).resolve() if len(sys.argv) > 3 else smoke.ROOT/'examples'
CYAN = '#87ede5'
BLUE = '#8dcfff'
CREAM = '#ffdfad'
WHITE = '#f9fbff'
VIOLET = '#dac4ff'

def layer(kind,x,y,w,h,size=30,color=WHITE,**opts):
    return dict(kind=kind,x=x,y=y,w=w,h=h,size=size,color=color,**opts)

def make(bg,shade,*layers):
    is_scene = bg in ['ocean','orbit','solid']
    return dict(background=bg if is_scene else 'wallpaper',
                wallpaper='aurora_camp' if is_scene else bg,shade=shade,elements=layers)

def layouts():
    yield ('harbor','暮色港湾',
        make('twilight_harbor',30,
            layer('line',52,55,52,7, color=CREAM),
            layer('text',118,39,328,38,24,CREAM,text='H A R B O R    /    0 1',align='left',font='mono'),
            layer('time',42,79,481,170,193,align='left'),
            layer('date',51,245,360,58,33,CREAM,align='left'),
            layer('button',755,267,159,56,24,text='调暗 / 恢复',action='dim:toggle',bg='#120d23',alpha=68,radius=14)),
        make('twilight_harbor',44,
            layer('ring',61,4,198,198,43,CREAM),
            layer('power',45,173,230,50,29,WHITE)))
    yield ('station','星轨监控',
        make('orbit',15,
            layer('text',47,28,345,36,23,VIOLET,text='O R B I T   /   0 2',align='left',font='mono'),
            layer('time',40,69,301,115,127,WHITE,align='left'),
            layer('date',46,180,282,46,27,VIOLET,align='left'),
            layer('ram',48,270,180,55,29,WHITE,alpha=64,bg='#141129'),
            layer('download',244,270,208,55,29,VIOLET,alpha=64,bg='#141129'),
            layer('box',592,33,329,294,color='#0e0b20',opacity=79,radius=24),
            layer('cpu',620,46,247,49,32,CYAN,align='left'),
            layer('cpu_graph',620,104,272,54,color=CYAN),
            layer('line',620,175,272,6,color=VIOLET,opacity=17),
            layer('gpu',620,193,249,48,32,CREAM,align='left'),
            layer('gpu_graph',620,250,272,54,color=CREAM)),
        make('orbit',28,
            layer('ring',71,0,178,178,43,CREAM),
            layer('vram',20,171,280,48,29,WHITE,alpha=60,bg='#120f26')))
    yield ('tide','潮声唱片',
        make('biolum_shore',30,
            layer('cover',40,40,280,280,color=CYAN,alpha=78,bg='#0c1b28',radius=20),
            layer('text',364,30,330,38,22,CYAN,text='T I D E   /   0 3',align='left',font='mono'),
            layer('time',706,27,199,44,38,WHITE,align='right'),
            layer('track',360,78,550,78,62,align='left'),
            layer('artist',364,154,536,50,34,CYAN,align='left'),
            layer('bars',365,203,540,43,color=CYAN),
            layer('button',365,270,158,55,24,text='上一首',action='media:prev',alpha=77,bg='#091b2b',radius=14),
            layer('button',539,270,188,55,24,'#092032',text='播放 / 暂停',action='media:play_pause',alpha=94,bg=CYAN,radius=14),
            layer('button',743,270,162,55,24,text='下一首',action='media:next',alpha=77,bg='#091b2b',radius=14)),
        make('biolum_shore',32,
            layer('time',16,30,288,84,102),
            layer('lyrics',13,115,294,50,27,CYAN),
            layer('bars',33,155,254,50,color=CYAN)))

def generate():
    THEMES.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='vds-examples-') as td, smoke.start(Path(td)) as (a,_):
        for tag,name,vk,b in layouts():
            a.post('config',vk03_mode='layout',b360_mode='layout',vk03_layout=vk,b360_layout=b,
                vk03_fps=18,b360_fps=18,vk03_brightness=1,b360_brightness=1)
            sid = a.lib('save',name=name)['id']
            theme=a.lib('export',id=sid)
            assert not theme['artwork']
            dest=THEMES/(name+'.vds.json')
            dest.write_text(json.dumps(theme,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
    with tempfile.TemporaryDirectory(prefix='vds-restore-') as td, smoke.start(Path(td)) as (a,_):
        # Leave time for the first measurements to arrive in the graph.
        time.sleep(2.1)
        for tag,name,*_ in layouts():
            theme=json.loads((THEMES/(name+'.vds.json')).read_text(encoding='utf-8'))
            imported=a.lib('import',**theme)['id']
            cfg=a.lib('apply',id=imported)['config']
            for k,v in theme['settings'].items():
                assert cfg[k]==v, (k,cfg[k],v)
            for r in ['vk03','b360']:
                a.frame(r,tag)
            assert theme==a.lib('export',id=imported)
            print('PASS round trip',name, flush=True)

if __name__=='__main__':
    generate()
