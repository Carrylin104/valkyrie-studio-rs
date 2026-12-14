"""Run the hidden WebView2 integration test in an isolated profile. No screen or system control."""
import os, pathlib, subprocess, sys, tempfile, time
from pathlib import Path
home=Path(__file__).resolve().parent.parent
exe=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else home/'target/release/ValkyrieDualStudio.exe'
with tempfile.TemporaryDirectory(prefix='vds-check-',ignore_cleanup_errors=True) as data:
    res=subprocess.run([str(exe),'--check-ui','--port','0'],env={**os.environ,'VALKYRIE_DATA_DIR':data},
        cwd=exe.parent, timeout=32,creationflags=subprocess.CREATE_NO_WINDOW)
    renderer=Path(data)/'renderer.txt'
    print('Renderer:', renderer.read_text(encoding='utf8') if renderer.exists() else 'no report')
    assert renderer.exists()
    name=renderer.read_text(encoding='utf8').lower()
    assert 'nvidia' not in name and 'geforce' not in name
    path=Path(data)/'ui-test.txt'
    msg=path.read_text(encoding='utf-8') if path.exists() else 'window initialization did not complete'
    print('WebView2 self-check:',msg,'exit',res.returncode)
    assert res.returncode==0 and msg=='OK'
