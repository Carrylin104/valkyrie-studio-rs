'use strict';
const $ = id => document.getElementById(id);
const all = (sel, root = document) => [...root.querySelectorAll(sel)];
const esc = text => String(text ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const eq = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const roles = ['vk03', 'b360'];
const paths = {
    collection: 'M3 4a1 1 0 0 1 1-1h5a1 1 0 0 1 1 1v6H3ZM14 3h6a1 1 0 0 1 1 1v6h-7zM3 14h7v7H4a1 1 0 0 1-1-1ZM17.5 13l1.18 3.32L22 17.5l-3.32 1.18L17.5 22l-1.18-3.32L13 17.5l3.32-1.18Z',
    palette: 'M12 3a9 9 0 1 0 0 18h.9c1.5 0 2-1.6 1.2-2.7-1.1-1.5-.2-3.3 1.6-3.3h2.1C20 15 21 13.5 21 11.6 21 6.8 17 3 12 3ZM6.8 11a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0m3-4a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0m5.2 1a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0M7.6 16a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0',
    order:'M4 5h11M4 11h8M4 17h5M18 8v12m-3-3 3 3 3-3',
    import:'M4 8a2 2 0 0 1 2-2h3l2 2h7a2 2 0 0 1 2 2v9H4ZM12 2v12m-3-3 3 3 3-3',
    sparkle:'M10 3c.6 5.9 1.9 7.3 8 8-6.1.7-7.4 2.1-8 8-.6-5.9-1.9-7.3-8-8 6.1-.7 7.4-2.1 8-8ZM18 3v4m-2-2h4m-2 11v5m-2.5-2.5h5',
    dual:'M16 15H3V5h16v6M7 19h6M10 15v4m6-6h6v7h-6Z',
    miniClock:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM12 7v5l4 2',
    waveform:'M3 10v4m4-8v12m5-15v18m5-14v10m4-7v4',
    motion:'M4 12c1.5-3.3 3.8-4.3 8 0s6.5 3.3 8 0M4 7c1.5-3.3 3.8-4.3 8 0s6.5 3.3 8 0M4 17c1.5-3.3 3.8-4.3 8 0s6.5 3.3 8 0',
    scenes: "M4 4h16v11H4zM1.5 8v10h16M8 21h13V10M10 7l4 2.5-4 2.5z",
    cooler: "M4 4h16v14H4z M8 21h8 M6 13l3-4 3 4 3-6 3 3",
    themes: "M3 4h18v16H3z M3 16l5-5 4 4 3-3 6 6 M16 8h.01",
    layout: "M3 3h18v18H3z M3 10h18 M14 10v11 M7 6.5h3",
    modes: "M12 2l2.3 7.7L22 12l-7.7 2.3L12 22l-2.3-7.7L2 12l7.7-2.3zM4 2v4M2 4h4",
    player: "M4 3h16v18H4zM4 7h16M8 3 6 7m7-4-2 4m7-4-2 4M10 11l5 3-5 3z",
    monitor: "M2 12h5l3-9 4 18 3-9h5",
    deck: "M5 3h4v4H5zM15 3h4v4h-4zM5 12h4v4H5zM15 12h4v4h-4z M6 21h12",
    rules: "M5 8a8 8 0 0 1 14-1l2 3m0-6v6h-6M19 16a8 8 0 0 1-14 1l-2-3m0 6v-6h6 M12 8v4l2 1",
    devices: "M5 5h14v14H5zM9 9h6v6H9zM9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3m14-6h3m-3 6h3",
    power: "M12 2v10M6.5 5a9 9 0 1 0 11 0",
    moon: "M20.7 14A9 9 0 0 1 10 3.3 9 9 0 1 0 20.7 14Z",
    sun: "M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1 1m12 12 1 1M5 19l1-1M18 6l1-1",
    plus: "M12 4v16M4 12h16", close: "M5 5l14 14M5 19 19 5", menu: "M4 6h16M4 12h16M4 18h16",
    fold: "m5 14 7-7 7 7", unfold: "m5 9 7 7 7-7", check: "m4 12 5 5L20 6",
    upload: "M4 15v5h16v-5M12 15V3m-5 5 5-5 5 5", download: "M4 15v5h16v-5M12 3v12m-5-5 5 5 5-5",
    heart: "M12 21 4 13C-2 6 6 0 12 7c6-7 14-1 8 6Z",
    play: "M6 4 20 12 6 20z", pause: "M8 5v14M16 5v14", next: "M4 5l11 7-11 7zM19 5v14", prev: "M20 5 9 12l11 7zM5 5v14",
    more: "M5 12h.2m6.7 0h.2m6.7 0h.2", edit: "M4 20l4-1 13-13-3-3L5 16zM14 6l4 4",
    trash: "M3 6h18M9 6V3h6v3m3 0-1 15H7L6 6m4 4v7m4-7v7",
    copy: "M8 8h13v13H8zM16 5V3H3v13h2",
    lock: "M5 10h14v11H5zM8 10V7a4 4 0 1 1 8 0v3M12 14v3",
    unlock: "M5 10h14v11H5zM8 10V7a4 4 0 1 1 8 0M12 14v3",
    eye: "M2 12Q12-3 22 12 12 27 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
    hidden: "M3 3l18 18M9 6Q16 4 22 12l-3 4M6 7l-4 5Q8 20 15 18",
    undo: "M3 11l5-5M3 11l5 5M3 11h12q6 0 6 7", redo: "M21 11l-5-5M21 11l-5 5M21 11H9q-6 0-6 7",
    folder: "M2 6V4h8l2 3h10v13H2zM2 10h20",
    gear: "M5 5h14M5 12h14M5 19h14 M9 3v4m6 3v4M8 17v4",
    left: "m15 5-7 7 7 7", right: "m9 5 7 7-7 7", up: "M12 20V4m-7 7 7-7 7 7", down: "M12 4v16m-7-7 7 7 7-7",
    sound: "M3 9h5l5-5v16l-5-5H3zM16 9q3 3 0 6M19 6q6 6 0 12",
    chip: "M2 5h20v13H2zM8 21h8M12 18v3", search: "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0M15 15l6 6"
};
const icon = (name, size = 17) => '<svg aria-hidden="true" width="' + size + '" height="' + size + '" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="' + (name === 'more' ? 3.6 : 1.8) + '" stroke-linecap="round" stroke-linejoin="round"><path d="' + (paths[name] || paths.chip) + '"/></svg>';
const btn = (action, text, id = '', cls = '', ico = '', tip = '') => '<button type="button" data-act="' + action + '" data-id="' + esc(id) + '" class="' + cls + (text ? '' : ' icon') + '"' + (tip ? ' title="' + esc(tip) + '" aria-label="' + esc(tip) + '"' : '') + '>' + (ico ? icon(ico) : '') + esc(text) + '</button>';
const options = (items, value) => Object.entries(items).map(([k, n]) => '<option value="' + esc(k) + '"' + (String(value) === k ? ' selected' : '') + '>' + esc(n) + '</option>').join('');
const sel = (id, items, val, title, attr = '') => '<select id="' + id + '" aria-label="' + esc(title) + '" ' + attr + '>' + options(items, val) + '</select>';
const field = (label, html) => '<label class="field"><span>' + esc(label) + '</span>' + html + '</label>';
const toggle = (id, label, checked, attr = '') => '<label class="toggle"><input type="checkbox" id="' + id + '" ' + (checked ? 'checked ' : '') + attr + '><i></i><span>' + esc(label) + '</span></label>';
const head = (title, info = '', actions = '') => '<div class="heading spread"><div><h2>' + esc(title) + '</h2>' + (info ? '<p>' + esc(info) + '</p>' : '') + '</div><div class="row wrap">' + actions + '</div></div>';
const text = (id, v) => { if ($(id) && $(id).textContent !== String(v))
    $(id).textContent = v; };
const html = (id, v) => { const el = $(id); if (el && el._render !== v) {
    el.innerHTML = v;
    el._render = v;
} };
const show = (id, ok) => { $(id).hidden = !ok; };
const val = (id, v) => { const el = $(id); if (el && (document.activeElement !== el || el.tagName === 'SELECT') && el.value !== String(v))
    el.value = v; };
const check = (id, v) => { if ($(id))
    $(id).checked = !!v; };
const dot = ok => '<i class="dot ' + (ok ? 'on' : '') + '"></i>';
const empty = s => '<div class="empty">' + esc(s) + '</div>';
const safeColor = s => /^#[a-f0-9]{6}$/i.test(s) ? s : '#65d6ff';
const pad = n => String(n).padStart(2, '0');
const timer = n => pad(Math.floor(n / 60)) + ':' + pad(Math.floor(n % 60));
const rolesText = { both: '双屏', vk03: 'VK03', b360: 'B360' };
const views = { collection: '主题中心', scenes: '我的场景', cooler: 'B360 专区', themes: '双屏壁纸', layout: '布局设计', modes: '创意模式', player: '媒体播放', monitor: '硬件监控', deck: '触控与镜像', rules: '自动切换', devices: '设备与校准' };
const modeList = {
    vk03: { wallpaper: '动态壁纸', panorama: '跨屏动画', layout: '自由布局', music: '音乐台', clock: '翻页时钟', deck: '触控面板', video: '视频播放', mirror: '桌面镜像', pet: '像素猫', dino: '恐龙跑酷', matrix: '数字雨', testcard: '校准卡' },
    b360: { wallpaper: '动态壁纸', panorama: '跨屏动画', layout: '自由布局', music: '旋转黑胶', clock: '番茄进度环', deck: '温控仪表', video: '视频播放', mirror: '桌面镜像', pet: '桌宠心率', dino: '街机计分', matrix: '数字雨', testcard: '校准卡' }
};
const themeName = { ocean: '潮汐漫游', orbit: '星轨巡航' };
let cfg = {}, st = {}, book = { scenes: [], rules: [], favorites: [], gallery_order: [] }, revision = 0, wallpapers = [], media = [], view = 'collection', ready = false;
let filter = 'all', search = '', surface = 'both', sorted = 'custom', nativeHidden = false, foldOverride = null, stageVisible = true;
let toastTimer, dialogAction, pollId = 0, failed = 0, refreshing = false, refreshQueued = false;
let exited = false;
const browserApp = new URLSearchParams(location.search).get('app') === 'browser';
const desktop = !!window.__VALKYRIE_DESKTOP__ || browserApp;
function toast(s, bad = false) {
    if (exited) return;
    clearTimeout(toastTimer);
    text('toast', s);
    $('toast').classList.toggle('bad', bad);
    show('toast', true);
    toastTimer = setTimeout(() => show('toast', false), bad ? 5500 : 2600);
}
const fail = e => toast(e.message || String(e), true);
async function api(path, data, method) {
    const form = data instanceof FormData;
    const opts = { method: method || (data === undefined ? 'GET' : 'POST'), cache: 'no-store', headers: { 'X-Studio': '4' } };
    if (data !== undefined) {
        opts.body = form ? data : JSON.stringify(data);
        if (!form)
            opts.headers['Content-Type'] = 'application/json';
    }
    const res = await fetch('/api/' + path, opts);
    if (res.ok && res.headers.get('content-type')?.includes('image/'))
        return res.blob();
    const out = await res.json().catch(() => null);
    if (!res.ok || !out || out.ok === false)
        throw new Error(out?.detail || out?.message || (res.status === 413 ? '文件过大' : '操作失败，请检查控制台连接'));
    return out;
}
function dialog(title, body, go, cb, danger = false) {
    text('dialog-title', title);
    $('dialog-body').innerHTML = body;
    show('dialog-error', false);
    show('dialog-actions', !!go);
    $('dialog-submit').className = danger ? 'danger' : 'primary';
    text('dialog-submit', go || '');
    dialogAction = cb;
    if (!$('modal').open)
        $('modal').showModal();
    const input = $('dialog-body').querySelector('input:not([type=checkbox]):not([type=color])');
    input?.focus();
    if (input?.type === 'text')
        input.select();
}
function confirmAction(title, content, go, cb, danger = false) {
    dialog(title, '<p>' + esc(content) + '</p>', go, cb, danger);
}
$('dialog-form').addEventListener('submit', async (ev) => {
    ev.preventDefault();
    if (!dialogAction || $('dialog-submit').disabled)
        return;
    const fn = dialogAction, submit = $('dialog-submit'), modal = $('modal');
    submit.disabled = true;
    try {
        if (await fn() !== false && dialogAction === fn && modal.open)
            modal.close();
    }
    catch (e) {
        text('dialog-error', e.message || String(e));
        show('dialog-error', true);
    }
    finally {
        submit.disabled = false;
    }
});
function initStage() {
    $('stage').innerHTML = roles.map((role, i) => '<div class="screen ' + role + '"><div class="screen-h spread"><div class="row"><b>' + role.toUpperCase() + '</b><span>' + (i ? '水冷屏' : '机箱触控屏') + '</span><span class="resolution">' + (i ? '320 × 240' : '960 × 360') + '</span></div><span class="sync" id="sync-' + role + '"></span></div>' +
        '<div class="bezel"><div class="preview" id="preview-' + role + '" ' + (i ? '' : 'role="button" tabindex="0" aria-label="点击模拟 VK03 触控" title="点击模拟触控，左右滑动切场景，上下滑动调亮度"') + '><img id="live-' + role + '" draggable="false" alt="' + role.toUpperCase() + ' 预览"><div class="no-signal" id="wait-' + role + '">正在准备画面</div></div></div>' +
        '<div class="screen-f row">' + sel(role + '-mode', modeList[role], 'wallpaper', role.toUpperCase() + ' 显示模式', 'data-role="' + role + '"') +
        '<label class="light row">' + icon('sun', 15) + '<input type="range" min="10" max="100" aria-label="' + role.toUpperCase() + ' 亮度" id="' + role + '-br"><output id="' + role + '-v">100%</output></label>' +
        btn('screen-settings', '', role, 'ghost', 'gear', role.toUpperCase() + ' 显示设置') + '</div></div>').join('');
    roles.forEach(r => {
        const img = $('live-' + r);
        img.onload = () => show('wait-' + r, false);
        img.onerror = () => { if (!img.hasAttribute('src'))
            return; text('wait-' + r, '正在重连'); show('wait-' + r, true); setTimeout(() => { if (stageVisible && img.hasAttribute('src'))
            img.src = '/api/stream/' + r + '?t=' + Date.now(); }, 1500); };
        $(r + '-br').oninput = ev => text(r + '-v', ev.target.value + '%');
        $(r + '-br').onchange = ev => patch({ [r + '_brightness']: +ev.target.value / 100 }).catch(fail);
        $(r + '-mode').onchange = ev => {
            const mode = ev.target.value;
            if (mode === 'mirror') {
                ev.target.value = cfg[r + '_mode'];
                nav('deck');
                return;
            }
            if (mode === 'video' && !cfg[r + '_media']) {
                ev.target.value = cfg[r + '_mode'];
                nav('player');
                $('play-target').value = r;
                return;
            }
            patch({ [r + '_mode']: mode }).catch(fail);
        };
    });
    const vk = $('preview-vk03');
    let start = null;
    vk.onpointerdown = e => { if (e.button !== 0)
        return; vk.setPointerCapture(e.pointerId); start = [e.clientX, e.clientY, performance.now()]; };
    vk.onpointercancel = () => start = null;
    vk.onpointerup = e => {
        if (!start)
            return;
        const [x, y, t] = start;
        start = null;
        const rect = vk.getBoundingClientRect(), dx = (e.clientX - x) / rect.width, dy = (e.clientY - y) / rect.height;
        const g = cfg.gestures ? (Math.abs(dx) > .15 && Math.abs(dx) > Math.abs(dy) * .72 ? (dx < 0 ? 'left' : 'right') : Math.abs(dy) > .23 ? (dy < 0 ? 'up' : 'down') : performance.now() - t >= 800 ? 'hold' : '') : '';
        if (!g && (Math.abs(dx) > .08 || Math.abs(dy) > .14))
            return;
        actTouch((x - rect.left) / rect.width, (y - rect.top) / rect.height, g);
    };
    vk.onkeydown = e => { if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        actTouch(.5, .5);
    } };
}
async function actTouch(x, y, gesture) {
    try {
        const r = await api(gesture ? 'gesture/' + gesture : 'touch', { x, y });
        if (r.last_action)
            toast('触控响应 · ' + r.last_action);
        await refresh();
    }
    catch (e) {
        fail(e);
    }
}
function autoFold() { return ['cooler', 'layout', 'devices', 'monitor', 'rules', 'deck'].includes(view); }
function streams() {
    if (exited) return;
    const hidden = nativeHidden || document.hidden;
    const folded = view === 'collection' || view === 'layout' || (foldOverride ?? autoFold());
    stageVisible = !hidden && !folded;
    show('stage', !folded);
    show('top-actions', view !== 'layout' && view !== 'collection');
    show('collection-tools', view === 'collection');
    html('fold', icon(folded ? 'unfold' : 'fold') + (folded ? '展开预览' : '收起预览'));
    for (const role of roles) {
        const el = $('live-' + role);
        if (!el)
            continue;
        if (!stageVisible) {
            el.removeAttribute('src');
            show('wait-' + role, true);
        }
        else if (!el.hasAttribute('src')) {
            el.src = '/api/stream/' + role;
        }
    }
    if (view === 'layout' && !hidden)
        editor.request();
}
window.setNativeHidden = hidden => { nativeHidden = hidden; streams(); showcase.onVisibility(); if (!hidden)
    refresh(); };
document.addEventListener('visibilitychange', () => { streams(); if (!document.hidden)
    refresh(); });
function screenSettings(r) {
    const upper = r.toUpperCase();
    const fps = Object.fromEntries([...new Set([5, 10, 12, 15, 18, 20, 22, 24, 25, 30, cfg[r + '_fps']])].sort((a, b) => a - b).map(n => [n, n + ' FPS']));
    dialog(upper + ' 显示设置', '<div class="grid2">' + field('旋转方向', sel('rot', { 0: '0°', 90: '90°', 180: '180°', 270: '270°' }, cfg[r + '_rotate'], '旋转方向')) + field('动态画面帧率上限', sel('fps', fps, cfg[r + '_fps'], '帧率')) + '</div><p>静态壁纸和时钟会自动降低刷新率。旋转只影响实体屏幕。</p>' + (cfg[r + '_mode'] === 'panorama' ? field('跨屏动画', sel('pano', themeName, cfg[r + '_panorama'], '主题')) : ''), '应用', () => patch({ [r + '_rotate']: +$('rot').value, [r + '_fps']: +$('fps').value, ...($('pano') ? { [r + '_panorama']: $('pano').value } : {}) }, '已更新 ' + upper));
}
let refreshWaiters = [], paperMinute = 0;
async function refresh() {
    if (exited) return;
    if (refreshing) {
        refreshQueued = true;
        return new Promise(resolve => refreshWaiters.push(resolve));
    }
    refreshing = true;
    try {
        const data = await api('status?light=1' + (view === 'modes' ? '&audio=1' : ''));
        if (exited) return;
        if (!data.config)
            throw new Error('设备状态不可用');
        const changed = st.health?.config_revision !== data.health.config_revision;
        const minute=Math.floor(Date.now()/60000);
        if(ready && (st.desk_revision!==data.desk_revision || minute!==paperMinute)) {
            for(const img of all('img[src^="/api/artwork/paper_"],img[src^="/api/wallpapers/paper_"]')) {
                if(img.getBoundingClientRect().width) img.src=img.src.split('?')[0]+'?v='+minute+'-'+data.desk_revision;
            }
        }
        paperMinute=minute;
        st = data;
        cfg = st.config;
        failed = 0;
        if (!ready) {
            await Promise.all([loadLibrary(), loadWallpapers(), showcase.load()]);
            ready = true;
            showcase.syncSkin();
            nav('collection');
            if (window.__VALKYRIE_DESKTOP__) {
                if (window.__CHECK_GRAPHICS__) {
                    const cards=all('.theme-tile[data-entry^="paper_"]');
                    if(cards.length!==6 || !$('feature').querySelector('[data-act="th-paper"]')) throw Error('实用壁纸加载失败');
                    await Promise.all(cards.map(el=>{const img=el.querySelector('img'); img.loading='eager';return img.decode();}));
                    const screens = all('#displays img');
                    await Promise.all(screens.map(img => img.decode()));
                    if (screens.length !== 2 || screens[0].naturalWidth !== 960 || screens[1].naturalWidth !== 320)
                        throw Error('首页双屏预览加载失败');
                    await editPaper('paper_tasks');
                    if(!$('desk-task-2') || !$('modal').open) throw Error('清单编辑器加载失败');
                    $('modal').close();
                    await editPaper('paper_water');
                    if(!$('tool-ml') || !$('paper-output').textContent) throw Error('饮水记录加载失败');
                    $('modal').close();
                    await editPaper('paper_timer');
                    if(!$('tool-minutes') || !$('tool-toggle')) throw Error('快捷计时加载失败');
                    $('modal').close();
                    nav('cooler');
                    const tiles = all('.cooler-item img');
                    if (tiles.length !== 21 || all('.cooler-item img[data-dial]').length !== 8)
                        throw Error('B360 专区加载失败');
                    await Promise.all(tiles.map(img => { img.loading = 'eager'; return img.decode(); }));
                    if (tiles.some(img => img.naturalWidth !== 320 || img.naturalHeight !== 240))
                        throw Error('B360 预览尺寸错误');
                    nav('collection');
                    let renderer = 'unavailable';
                    try {
                        const gl = document.createElement('canvas').getContext('webgl2');
                        const info = gl?.getExtension('WEBGL_debug_renderer_info');
                        if (info) renderer = gl.getParameter(info.UNMASKED_RENDERER_WEBGL);
                    } catch (_) {}
                    window.ipc?.postMessage('renderer=' + renderer);
                }
                window.ipc?.postMessage('studio-ready');
            }
        }
        else if (st.scene_status.revision !== revision)
            await loadLibrary();
        updateCommon();
        if (changed)
            syncControls();
        updatePane(changed);
    }
    catch (e) {
        if (exited) return;
        failed++;
        if (failed >= 2 || !ready) {
            show('alert', true);
            text('alert', '控制台暂时无法连接，正在重试。' + e.message);
        }
    }
    finally {
        refreshing = false;
        if (refreshQueued) {
            refreshQueued = false;
            const waiters = refreshWaiters;
            refreshWaiters = [];
            refresh().finally(() => waiters.forEach(fn => fn()));
        }
    }
}
function poll() {
    clearTimeout(pollId);
    if (exited) return;
    if (!ready || !document.hidden && !nativeHidden)
        refresh();
    pollId = setTimeout(poll, view === 'monitor' || view === 'modes' || view === 'devices' ? 1100 : 2000);
}
async function loadLibrary() {
    const { book: items, revision: rev } = await api('library');
    if (rev >= revision) {
        book = items;
        revision = rev;
        if (ready)
            renderLibraryViews();
    }
}
async function loadWallpapers() { wallpapers = (await api('wallpapers')).items || []; }
async function lib(op, params = {}, msg = '') {
    const out = await api('library', { op, ...params });
    if (op === 'export')
        return out;
    if (out.config)
        cfg = out.config;
    if (op === 'import')
        await loadWallpapers();
    if (op !== 'apply')
        await loadLibrary();
    await refresh();
    if (msg)
        toast(msg);
    return out;
}
async function patch(p, msg) {
    const out = await api('config', p);
    cfg = out.config;
    await refresh();
    if (st.health?.save_error)
        throw new Error(st.health.save_error);
    if (msg)
        toast(msg);
}
async function preset(id) {
    const out = await api('preset/' + id, {});
    cfg = out.config;
    await refresh();
    toast(st.hardware.vk03_connected || st.hardware.b360_connected ? '已应用双屏模式' : '双屏预览已更新');
}
function updateCommon() {
    const hw = st.hardware, t = st.telemetry, ss = st.scene_status;
    const count = Number(hw.vk03_connected) + Number(hw.b360_connected);
    const label = st.isolated ? '独立预览' : count === 2 ? '双屏在线' : count === 1 ? '单屏在线' : !cfg.hardware_enabled ? '仅预览' : hw.mythcool_running ? '官方控制中' : '等待设备';
    html('connection', dot(count > 0) + label + icon('right', 13));
    const err = st.health.save_error || ss.message || hw.last_error;
    const banner = err ? esc(err) : !st.isolated && hw.mythcool_running && cfg.hardware_enabled && view !== 'devices' ? 'Myth.Cool 正在运行，退出后自动接管。' + btn('nav', '设备管理', 'devices', 'link') : '';
    show('alert', !!banner);
    html('alert', banner);
    html('dim', icon(cfg.dim_restore ? 'sun' : 'moon') + (cfg.dim_restore ? '恢复亮度' : '夜间调暗'));
    $('dim').classList.toggle('active', !!cfg.dim_restore);
    html('dock-devices', roles.map(r => '<div class="spread"><span class="row">' + dot(hw[r + '_connected']) + r.toUpperCase() + '</span><span>' + (hw[r + '_connected'] ? hw[r + '_fps_actual'].toFixed(1) + ' FPS' : '预览') + '</span></div>').join(''));
    const temp = t.gpu_temp > 0 ? t.gpu_temp + '°' : '—';
    html('dock-stats', '<div>CPU<b>' + Math.round(t.cpu_pct) + '%</b></div><div>GPU<b class="' + (t.gpu_temp >= t.warn_temp ? 'hot' : '') + '">' + temp + '</b></div><div>内存<b>' + Math.round(t.ram_pct) + '%</b></div>');
    for (const r of roles) {
        const name = cfg[r + '_mode'];
        const s = name === 'panorama' ? themeName[cfg[r + '_panorama']] : name === 'video' && st.video[r]?.error ? '播放异常' : r === 'vk03' && st.touch.available ? '触控在线' : '';
        text('sync-' + r, s || '');
    }
}
function syncControls() {
    for (const r of roles) {
        const level = Math.round(cfg[r + '_brightness'] * 100);
        val(r + '-mode', cfg[r + '_mode']);
        val(r + '-br', level);
        if (document.activeElement !== $(r + '-br'))
            text(r + '-v', level + '%');
        check('wp-hud-' + r, cfg[r + '_wallpaper_hud']);
        check('video-hud-' + r, cfg[r + '_video_hud']);
    }
    check('gestures', cfg.gestures);
    check('sensors', cfg.extra_sensors);
    val('temp-limit', cfg.warn_temp);
    for (const k of ['swap_xy', 'invert_x', 'invert_y'])
        check(k, cfg['touch_' + k]);
    for (const b of all('[data-act="skin"]'))
        b.classList.toggle('selected', cfg.music_skin === b.dataset.id);
    if (view === 'themes')
        syncWallpaperFx();
}
function updatePane(changed) {
    if (view === 'collection') {
        if (changed) showcase.syncApplied();
        showcase.refreshDisplays();
    }
    if (view === 'scenes')
        renderScenes();
    if (view === 'cooler') {
        if (changed) renderCooler();
        else refreshDials();
    }
    if (view === 'themes' && changed)
        renderGallery();
    if (view === 'modes')
        updateModeInfo();
    if (view === 'monitor')
        monitorReadings();
    if (view === 'devices')
        deviceReadings();
    if (view === 'rules')
        ruleReadings();
    if (view === 'player')
        playerReadings();
    if (view === 'layout')
        editor.sync();
}
function renderLibraryViews() {
    showcase.syncSkin();
    if (view === 'collection') showcase.syncLikes();
    if (view === 'scenes')
        renderScenes();
    if (view === 'rules')
        renderRules();
    if (view === 'cooler') renderCooler();
    if (view === 'themes')
        renderGallery();
}
function nav(next, confirmed = false, seed = null) {
    if (!views[next] || !ready)
        return;
    if (view === 'deck' && next !== 'deck' && deckDirty && !confirmed) {
        confirmAction('按键还未保存', '离开后将放弃对快捷键的修改。', '放弃并离开', () => nav(next, true), true);
        return;
    }
    if (view === 'layout' && view !== next && editor.dirty && !confirmed) {
        confirmAction('布局还未应用', '离开会丢弃这次未应用的修改。', '放弃并离开', () => nav(next, true), true);
        return;
    }
    if (view === 'layout' && next !== 'layout')
        editor.exit();
    if (next !== view)
        foldOverride = null;
    view = next;
    document.body.dataset.view = view;
    document.body.classList.remove('nav-open');
    text('title', views[view]);
    all('.pane').forEach(p => p.hidden = p.id !== view);
    all('#nav button').forEach(b => { b.classList.toggle('selected', b.dataset.id === view); b.setAttribute('aria-current', b.dataset.id === view ? 'page' : 'false'); });
    $('section').scrollTop = 0;
    $('main').scrollTop = 0;
    streams();
    switch (view) {
        case 'collection':
            showcase.open();
            break;
        case 'scenes':
            renderScenes();
            break;
        case 'cooler':
            renderCooler();
            break;
        case 'themes':
            renderThemes();
            break;
        case 'modes':
            renderModes();
            break;
        case 'layout':
            editor.open(seed);
            break;
        case 'player':
            renderPlayer();
            break;
        case 'monitor':
            renderMonitor();
            break;
        case 'rules':
            renderRules();
            break;
        case 'deck':
            renderDeck();
            break;
        case 'devices':
            renderDevices();
            break;
    }
    updateCommon();
    syncControls();
    updatePane(false);
}
function currentScene(s) { return Object.entries(s.settings).every(([k, v]) => eq(cfg[k], v)); }
function sceneMode(c, r) {
    const m = c[r + '_mode'];
    return m === 'panorama' ? themeName[c[r + '_panorama']] || '跨屏动画' : m === 'wallpaper' ? (wallpapers.find(w => w.id === c[r + '_wallpaper'])?.name || '壁纸').split(' · ')[0] : modeList[r][m] || '自定义';
}
const wpURL = id => '/api/wallpapers/' + encodeURIComponent(id) + '/thumb';
function art(c) {
    const mode = c.vk03_mode;
    if (mode === 'wallpaper')
        return wpURL(c.vk03_wallpaper);
    if (mode === 'panorama')
        return '/api/theme/' + encodeURIComponent(c.vk03_panorama);
    if (mode === 'layout' && ['ambient', 'wallpaper'].includes(c.vk03_layout?.background))
        return wpURL(c.vk03_layout.wallpaper);
    if (mode === 'layout' && ['ocean', 'orbit'].includes(c.vk03_layout?.background))
        return '/api/theme/' + c.vk03_layout.background;
    if (['mirror', 'video'].includes(mode))
        return '';
    return '/api/theme/' + encodeURIComponent(mode);
}
function renderScenes() {
    const status = st.scene_status;
    const live = book.rules.find(r => r.id === status.active);
    const sub = live ? '自动规则正在运行' : status.suspended ? '已手动接管本次场景' : book.enabled ? '自动切换已开启' : '自动切换已关闭';
    const chosen = book.scenes.find(s => s.id === cfg.selected_scene && currentScene(s)) || book.scenes.find(currentScene);
    let v = head('场景库', null, btn('nav', sub, 'rules', 'ghost' + (book.enabled ? ' enabled' : ''), 'rules') + btn('import-scene', '导入主题', '', '', 'download'));
    if (!book.scenes.length)
        v += empty('调整两块屏幕后，点击右上角「保存当前场景」。');
    v += '<div class="scene-list">' + book.scenes.map(s => {
        const selected = chosen === s;
        const src = art(s.settings);
        return '<article class="scene ' + (selected ? 'current' : '') + '"><button class="scene-cover" data-act="apply-scene" data-id="' + esc(s.id) + '" aria-label="应用 ' + esc(s.name) + '">' +
            (src ? '<img loading="lazy" src="' + esc(src) + '" alt="">' : icon(s.settings.vk03_mode === 'video' ? 'player' : 'chip', 27)) + '</button>' +
            '<div class="scene-name"><b title="' + esc(s.name) + '">' + esc(s.name) + '</b><div class="pair"><span>VK03</span> ' + esc(sceneMode(s.settings, 'vk03')) + ' <i></i> <span>B360</span> ' + esc(sceneMode(s.settings, 'b360')) + '</div></div>' +
            btn('apply-scene', selected ? '使用中' : '应用', s.id, selected ? 'link' : 'apply', selected ? 'check' : '') +
            btn('scene-menu', '', s.id, 'ghost', 'more', '管理 ' + s.name) + '</article>';
    }).join('') + '</div>';
    html('scenes', v);
}
const sceneNameInput = name => field('场景名称', '<input type="text" id="scene-name" maxlength="28" required placeholder="输入场景名称" value="' + esc(name) + '">');
function sceneDialog(s, mode = 'save', shared = null) {
    const fill = s?.name ?? '';
    const desc = mode === 'import' ? '导入后需要手动应用场景。主题内附的图片会加入画廊，本机快捷指令保持不变。' : mode === 'save' ? '保留当前画面、亮度、布局和触控按键。设备接管与校准设置保持独立。' : '';
    dialog(mode === 'rename' ? '重命名场景' : mode === 'import' ? '导入双屏主题' : '保存当前场景', sceneNameInput(fill) + (desc ? '<p>' + desc + '</p>' : ''), mode === 'import' ? '导入' : '保存', async () => {
        const name = $('scene-name').value.trim();
        await lib(mode, { ...(shared ? { settings: shared.settings, format: shared.format, artwork: shared.artwork ?? {} } : {}), name, id: s?.id || '' }, mode === 'import' ? '已导入场景' : '场景已保存');
        if (view === 'collection' && mode === 'import') nav('scenes');
    });
}
function sceneMenu(id) {
    const s = book.scenes.find(v => v.id === id);
    if (!s)
        return;
    dialog(s.name, '<div class="menu-list">' + [
        ['rename-scene', '重命名', 'edit'], ['replace-scene', '用当前双屏设置覆盖', 'copy'], ['export-scene', '导出共享主题', 'upload'], ['scene-up', '上移', 'up'], ['scene-down', '下移', 'down'], ['delete-scene', '删除场景', 'trash']
    ].map(([a, l, k]) => btn(a, l, id, a === 'delete-scene' ? 'danger-text' : 'ghost', k)).join('') + '</div>', '', null);
}
async function exportScene(id, include_art) {
    if (desktop) {
        const r = await api('native/export', { id, include_art });
        if (r.saved)
            toast('主题文件已导出');
    }
    else {
        const data = await lib('export', { id, include_art });
        const file = data.name.replace(/[<>:"/\\|?*]/g, '_') + '.vds.json';
        const url = URL.createObjectURL(new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' }));
        const a = document.createElement('a');
        a.download = file;
        a.href = url;
        a.click();
        setTimeout(() => URL.revokeObjectURL(url), 5000);
        toast('已生成主题文件');
    }
}
$('scene-file').onchange = async (e) => {
    const file = e.target.files[0];
    e.target.value = '';
    if (!file)
        return;
    try {
        if (file.size > 13 * 1024 * 1024)
            throw Error('主题文件上限为 13 MB');
        const s = JSON.parse(await file.text());
        if (s?.format !== 'valkyrie-theme-1')
            throw Error('请选择 Valkyrie Studio 导出的主题文件');
        sceneDialog({ name: typeof s.name === 'string' ? s.name : '' }, 'import', s);
    }
    catch (err) {
        fail(err);
    }
};
const fx = { ambient: '动态粒子', audio: '音乐律动', kenburns: '缓慢漫游', static: '纯净静态' };
const segments = (id, items, act) => '<div id="' + id + '" class="segments">' + Object.entries(items).map(([k, v]) => btn(act, v, k)).join('') + '</div>';
// The shared gallery and layout editor only contain material that fits either panel.
const coolerOnly = w => w.builtin && w.id.startsWith('b360_');
const isDial = w => w.id.startsWith('b360_m_');
const isPrint = w => w.id.startsWith('b360_print_');
const sharedWallpapers = () => wallpapers.filter(w => !coolerOnly(w));
const wpOptions = () => Object.fromEntries(sharedWallpapers().map(w => [w.id, w.name]));
let coolerFilter = 'all', coolerUndo = null, coolerBusy = false;
function coolerState(c) {
    return { b360_mode: c.b360_mode, b360_wallpaper: c.b360_wallpaper,
        b360_wallpaper_fx: c.b360_wallpaper_fx, b360_wallpaper_hud: c.b360_wallpaper_hud };
}
function renderCooler() {
    const list = wallpapers.filter(coolerOnly);
    const current = cfg.b360_mode === 'wallpaper' ? cfg.b360_wallpaper : '';
    const liked = w => book.favorites.includes(w.id);
    const filters = { all: '全部', dial: '表盘', print: '版画', art: '插画', fav: '已收藏' };
    const canUndo = coolerUndo && current === coolerUndo.id;
    const buttons = Object.entries(filters).map(([id, label]) =>
        '<button type="button" data-act="cooler-filter" data-id="' + id +
        '" class="' + (id === coolerFilter ? 'selected' : '') + '" aria-pressed="' +
        (id === coolerFilter) + '">' + label + '</button>').join('');
    const toolbar = '<div class="cooler-bar spread wrap"><div class="segments" role="group" aria-label="B360 分类">' +
        buttons + '</div><div class="row wrap"><span class="muted">仅应用到 B360</span>' +
        (canUndo ? btn('cooler-undo','恢复上一款','','accent','undo') : '') + '</div></div>';
    function card(w) {
        const active = current === w.id;
        const name = esc(w.name), id = esc(w.id);
        const favorite = liked(w), dial = isDial(w);
        return '<article class="cooler-item' + (active ? ' in-service' : '') + '">' +
            '<button class="cooler-apply" type="button" data-act="cooler-apply" data-id="' + id +
            '" aria-pressed="' + active + '" aria-label="' + (active ? 'B360 正在显示：' : '仅应用到 B360：') + name + '">' +
            '<img' + (dial ? ' data-dial' : '') + ' width="320" height="240" alt="" loading="lazy" src="' +
            esc(wpURL(w.id)) + '"><span class="cooler-caption"><b>' + name + '</b>' +
            (active ? '<span>' + icon('check',15) + ' 使用中</span>' : '') +
            '</span></button><button class="icon ghost cooler-like" data-act="wp-favorite" data-id="' +
            id + '" type="button" title="' + (favorite ? '取消收藏' : '收藏') +
            '" aria-pressed="' + favorite + '" aria-label="收藏' + name + '">' + icon('heart',18) + '</button>' +
            (dial ? '<p>' + esc(w.tag) + '</p>' : '') + '</article>';
    }
    function section(kind, title, hint) {
        if (!['all', 'fav', kind].includes(coolerFilter)) return '';
        const cards = list.filter(w => {
            const category = isDial(w) ? 'dial' : isPrint(w) ? 'print' : 'art';
            return category === kind && (coolerFilter !== 'fav' || liked(w));
        });
        if (!cards.length) return '';
        return '<section class="cooler-band"><div class="spread wrap"><h2>' + title +
            '</h2><p>' + hint + '</p></div><div class="cooler-grid">' +
            cards.map(card).join('') + '</div></section>';
    }
    const focus = $('cooler').contains(document.activeElement) ? document.activeElement.dataset : null;
    const content = section('dial', '实时表盘', '缺失的读数显示为 --') +
        section('print', '风景版画', '默认静态显示，关闭角标') +
        section('art', '插画', '沿用当前动效与角标设置');
    html('cooler', toolbar + (content || empty('还没有收藏。点击名称旁的心形图标即可收藏。')));
    if (focus?.act) {
        const target = all('#cooler button').find(b => b.dataset.act === focus.act && b.dataset.id === focus.id);
        (target || $('cooler').querySelector('[aria-pressed="true"]'))?.focus({ preventScroll: true });
    }
}
function refreshDials() {
    if (document.hidden || nativeHidden || view !== 'cooler') return;
    const top = $('section').getBoundingClientRect().top;
    for (const img of all('#cooler img[data-dial]')) {
        const r = img.getBoundingClientRect();
        if (r.width && r.bottom > top && r.top < window.innerHeight && img.complete)
            img.src = img.src.split('?')[0] + '?t=' + Date.now();
    }
}
async function changeCooler(id) {
    if (coolerBusy) return;
    coolerBusy = true;
    try {
        const before = coolerState((await api('status?light=1')).config);
        if (id) {
            const item = wallpapers.find(w => coolerOnly(w) && w.id === id);
            if (!item || before.b360_mode === 'wallpaper' && before.b360_wallpaper === id) return;
            const settings = isPrint(item) ? { fx: 'static', hud: false } : {};
            const result = await api('wallpapers/apply', { id, target: 'b360', ...settings });
            cfg = result.config;
            coolerUndo = { id, before };
        } else {
            if (!coolerUndo || before.b360_mode !== 'wallpaper' || before.b360_wallpaper !== coolerUndo.id) {
                await refresh();
                throw Error('小屏内容已经改变，未执行恢复。');
            }
            cfg = (await api('config', coolerUndo.before)).config;
            coolerUndo = null;
        }
        await refresh();
        if (st.health?.save_error) throw Error(st.health.save_error);
        if (view === 'cooler') renderCooler();
        toast(id ? '已应用到 B360' : '已恢复 B360 上一款');
    } finally {
        coolerBusy = false;
    }
}

function renderThemes() {
    $('themes').innerHTML = head('壁纸画廊', '', btn('nav', 'B360 专区', 'cooler', 'accent', 'cooler') + btn('wp-import', '导入图片', '', '', 'upload')) +
        '<div class="group stack"><div class="spread wrap"><div class="row wrap">' + sel('wp-target', rolesText, surface, '应用到') + segments('fx', fx, 'fx') + '</div><div class="row wrap">' + roles.map(r => toggle('wp-hud-' + r, r.toUpperCase() + ' 角标', cfg[r + '_wallpaper_hud'], 'data-key="' + r + '_wallpaper_hud"')).join('') + '</div></div>' +
        '<div class="spread wrap"><div class="row">' + segments('wp-source', { all: '全部', paper:'实用壁纸', fav: '收藏', custom: '本地' }, 'wp-filter') + '<span id="wp-count" class="muted"></span></div><div class="row">' +
        field('', '<input type="search" id="wp-search" placeholder="搜索名称或风格" value="' + esc(search) + '" aria-label="搜索壁纸">') +
        sel('wp-sort', { custom: '我的排序', name: '名称', category: '风格' }, sorted, '排序') + '</div></div></div><div id="gallery" class="gallery"></div>';
    $('wp-search').oninput = e => { search = e.target.value; renderGallery(); };
    $('wp-sort').onchange = e => { sorted = e.target.value; renderGallery(); };
    $('wp-target').onchange = e => { surface = e.target.value; syncWallpaperFx(); };
    renderGallery();
}
const targetRoles = t => t === 'both' ? roles : [t];
function syncWallpaperFx() {
    const selection = targetRoles(surface);
    for (const b of all('#fx button'))
        b.classList.toggle('selected', selection.every(r => b.dataset.id === cfg[r + '_wallpaper_fx']));
}
function orderedWallpapers() {
    const ranks = new Map(book.gallery_order.map((k, i) => [k, i]));
    return sharedWallpapers().sort((a, b) => (ranks.get(a.id) ?? 99999) - (ranks.get(b.id) ?? 99999));
}
function renderGallery() {
    if (!$('gallery'))
        return;
    all('#wp-source button').forEach(b => b.classList.toggle('selected', b.dataset.id === filter));
    const items = orderedWallpapers().filter(w => (filter === 'all' || filter === 'paper' && w.id.startsWith('paper_') || filter === 'fav' && book.favorites.includes(w.id) || filter === 'custom' && !w.builtin) &&
        (w.name + ' ' + w.tag).toLowerCase().includes(search.trim().toLowerCase()));
    if (sorted !== 'custom')
        items.sort((a, b) => (sorted === 'name' ? a.name : a.tag).localeCompare(sorted === 'name' ? b.name : b.tag, 'zh'));
    text('wp-count', items.length + ' 张');
    html('gallery', items.map(w => {
        const active = roles.filter(r => cfg[r + '_mode'] === 'wallpaper' && cfg[r + '_wallpaper'] === w.id ||
            w.id.startsWith('paper_') && cfg[r+'_mode']==='layout' && cfg[r+'_layout'].background==='wallpaper' && cfg[r+'_layout'].wallpaper===w.id);
        const fav = book.favorites.includes(w.id);
        return '<article class="art-tile ' + (w.id.startsWith('paper_')?'paper-tile ':'') + (active.length ? 'current' : '') + '"><div class="art">' +
            '<button type="button" class="tile-photo" data-act="wp-apply" data-id="' + esc(w.id) + '" title="应用 ' + esc(w.name) + '"><img loading="lazy" draggable="false" alt="' + esc(w.name) + '" src="' + esc(wpURL(w.id)) + '"></button>' +
            '<span class="tag">' + esc(active.length ? (active.length === 2 ? '双屏使用中' : active[0].toUpperCase() + ' 使用中') : w.tag) + '</span>' +
            btn('wp-favorite', '', w.id, 'heart' + (fav ? ' loved' : ''), 'heart', fav ? '取消收藏' : '收藏壁纸') + '</div>' +
            '<div class="tile-foot"><div class="spread"><b title="' + esc(w.name) + '">' + esc(w.name) + '</b>' +
            (paperLabels[w.id]? btn('wp-paper',paperLabels[w.id],w.id,'mini accent'):'') +
            (sorted === 'custom' ? btn('wp-top', '', w.id, 'ghost', 'up', '将这张壁纸置顶') : '') + '</div>' +
            '<div class="row">' + Object.entries(rolesText).map(([k, v]) => btn('wp-' + k, v, w.id, 'mini' + (targetRoles(k).every(r => active.includes(r)) ? ' selected' : ''))).join('') + '</div></div></article>';
    }).join('') || empty(filter === 'fav' ? '点击壁纸右上角的心形图标即可收藏。' : '没有符合条件的壁纸。'));
}
async function openDeskTool(id){
    const water=id==='paper_water';
    const initial=(await api('paper-tools',{})).info;
    const trigger=(action,label,cls='')=>'<button type="button" data-command="'+action+'" class="'+cls+'">'+label+'</button>';
    const num=(name,value,min,max)=>'<input id="tool-'+name+'" type="number" value="'+value+'" min="'+min+'" max="'+max+'" step="1" required>';
    const body='<section id="paper-control" class="stack"><strong id="paper-output"></strong><p id="paper-state"></p>'+
        '<div class="meter"><i id="paper-fill"></i></div>'+
        (water?'<div class="row">'+trigger('add','记一杯','primary')+trigger('undo','撤销上一杯')+'</div>'+
            '<div class="grid2">'+field('每日目标（杯）',num('goal',initial.goal,1,30))+field('每杯容量（毫升）',num('ml',initial.ml,10,2000))+'</div>'+
            '<p>记录立即生效，午夜自动归零。新容量保存后仅用于之后的记录。</p>':
            '<div class="row">'+[3,5,10,15].map(n=>trigger(String(n),n+' 分钟')).join('')+'</div>'+
            '<div class="row"><button type="button" class="primary" id="tool-toggle" data-command="toggle"></button>'+trigger('reset','重置')+'</div>'+
            field('自定义时长（1 到 99 分钟）',num('minutes',initial.minutes,1,99))+
            '<p>选择预设会立即重新计时。到时屏幕变色，不响铃。此计时器和番茄钟各自独立。</p>')+'</section>';
    dialog(paperLabels[id],body,water?'保存设置':'开始自定计时',async()=>{
        const payload=water?{op:'settings',goal:+$('tool-goal').value,ml:+$('tool-ml').value}:
            {op:'start',minutes:+$('tool-minutes').value};
        await api('paper-tools',payload);
        showcase.refreshPaper();
        toast(water?'饮水设置已保存':'计时已开始');
    });
    const root=$('paper-control');
    const live=()=>root.isConnected && $('modal').open;
    let busy=false,rev=initial.revision;
    const draw=v=>{
        if(!live() || v.revision<rev)return;
        rev=v.revision;
        text('paper-output',water?v.total+' mL':timer(v.left));
        text('paper-state',water?'今日 '+v.count+' / '+v.goal+' 杯，当前每杯 '+v.ml+' mL':v.state+' · '+v.minutes+' 分钟');
        $('paper-fill').style.width=(100*Math.min(1,water?v.count/v.goal:v.left/(60*v.minutes)))+'%';
        if(water)root.querySelector('[data-command="undo"]').disabled=!v.count;
        else text('tool-toggle',v.toggle);
    };
    draw(initial);
    root.addEventListener('click',async event=>{
        const key=event.target.closest('button[data-command]')?.dataset.command;
        if(!key||busy)return;
        busy=true;show('dialog-error',false);
        try{
            const data=(await api('paper-tools',Number(key)?{op:'start',minutes:Number(key)}:{op:key})).info;
            draw(data);
            if(live() && !water)$('tool-minutes').value=data.minutes;
            showcase.refreshPaper();
        }catch(e){if(live()){text('dialog-error',e.message);show('dialog-error',true);}}
        finally{busy=false;}
    });
    const pollTool=setInterval(async()=>{
        if(!live()){clearInterval(pollTool);return;}
        if(busy||nativeHidden||document.hidden)return;
        try{draw((await api('paper-tools',{})).info);}catch(_){}
    },water?2000:600);
    $('modal').addEventListener('close',()=>clearInterval(pollTool),{once:true});
}
const paperLabels={paper_water:'饮水记录',paper_timer:'计时控制',paper_tasks:'编辑清单',paper_days:'设置日期',paper_shift:'设置作息'};
async function editPaper(id) {
    if(!paperLabels[id]) return;
    if(id==='paper_water'||id==='paper_timer')return openDeskTool(id);
    const {value:d}=await api('desk',{});
    let body;
    if(id==='paper_tasks'){
        body='<p>最多 3 件事。勾选代表完成，留空即可移除。清单跨日保留。</p>'+
            d.tasks.map((task,i)=>'<div class="paper-task">'+
            '<input type="checkbox" aria-label="第 '+(i+1)+' 项已完成" id="desk-checked-'+i+'" '+(d.done[i]?'checked':'')+'>'+
            '<input type="text" maxlength="20" aria-label="第 '+(i+1)+' 项内容" id="desk-task-'+i+'" placeholder="第 '+(i+1)+' 件事" value="'+esc(task)+'"></div>').join('');
    }else if(id==='paper_days'){
        body=field('事件名称','<input required type="text" id="desk-event" maxlength="16" value="'+esc(d.title)+'">')+
            field('目标日期','<input required type="date" id="desk-date" min="0001-01-01" max="9999-12-31" value="'+esc(d.date)+'">')+
            '<p>按本地日期计算。选择过去的日期，可以记录已经过去多少天。</p>';
    }else{
        body='<div class="grid2">'+field('上班时间','<input type="time" id="desk-start" required value="'+esc(d.start)+'">')+
            field('下班时间','<input type="time" id="desk-end" required value="'+esc(d.end)+'">')+
            '</div><p>每天重复。结束时间早于开始时间时，按跨午夜计算。</p>';
    }
    dialog(paperLabels[id],body+'<p class="muted">保存在本机，使用此壁纸的屏幕会同步更新。导出主题不包含这些内容。</p>', '保存内容',async()=>{
        if(id==='paper_tasks'){
            d.tasks=d.tasks.map((_,i)=>$('desk-task-'+i).value.trim());
            d.done=d.done.map((_,i)=>!!d.tasks[i] && $('desk-checked-'+i).checked);
        }else if(id==='paper_days'){
            d.title=$('desk-event').value.trim();
            d.date=$('desk-date').value;
        }else{
            d.start=$('desk-start').value;
            d.end=$('desk-end').value;
        }
        await api('desk',{value:d});
        if(view==='themes') renderGallery();
        showcase.refreshPaper();
        toast('壁纸内容已保存');
    });
    if(id==='paper_tasks') d.tasks.forEach((task,i)=>{
        $('desk-task-'+i).oninput=ev=>{
            if (ev.target.value.trim()!==task) $('desk-checked-'+i).checked=false;
        };
    });
}
async function setFX(value) {
    await patch(Object.fromEntries(targetRoles(surface).map(r => [r + '_wallpaper_fx', value])), '已调整' + rolesText[surface] + '壁纸动效');
}
async function applyWP(id, target) {
    await api('wallpapers/apply', { id, target });
    await refresh();
    toast('已应用到 ' + rolesText[target]);
}
let wpImportFor = 'gallery';
$('wp-file').onchange = async (e) => {
    const file = e.target.files[0];
    e.target.value = '';
    if (!file)
        return;
    try {
        if (file.size > 32 * 1024 * 1024)
            throw Error('图片上限为 32 MB');
        const fd = new FormData();
        fd.append('file', file);
        fd.append('target', wpImportFor === 'gallery' ? surface : 'library');
        const data = await api('wallpapers/upload', fd);
        await loadWallpapers();
        if (wpImportFor === 'gallery') {
            filter = 'all';
            search = '';
            renderThemes();
            await refresh();
        }
        else
            editor.addImage(data.id, wpImportFor);
        toast('已导入 ' + data.name);
    }
    catch (err) {
        fail(err);
    }
};
const modeCards = [
    ['ocean', '潮汐漫游', '鱼群游过机箱屏，进入水冷屏'],
    ['orbit', '星轨巡航', '同一片星空，跨屏划过的流星'],
    ['music', '音乐台与唱片', '触控切歌，同步显示专辑封面'],
    ['clock', '专注时光', '翻页时钟与番茄进度环'],
    ['deck', '触控面板', '六个快捷键搭配温控仪表'],
    ['pet', '像素猫', '触摸互动，跟随负载改变表情'],
    ['dino', '恐龙跑酷', '轻触跳跃，水冷屏显示得分'],
    ['matrix', '数字雨', '代码雨与实时硬件数据'],
    ['testcard', '屏幕测试卡', '核对方向、色彩和实际帧率'],
    ['video_gauge', '影院与温控', '机箱屏播放视频，水冷屏显示温度']
];
function renderModes() {
    $('modes').innerHTML = head('联动模式', '选择一组画面，同时切换两块屏幕。') + '<div class="gallery modes">' + modeCards.map(([id, n, d]) => '<button data-act="preset" data-id="' + id + '" class="mode-tile"><div class="art">' + (id === 'video_gauge' ? '<div class="cinema">' + icon('player', 38) + '</div>' : '<img loading="lazy" src="/api/theme/' + id + '" alt="">') + '<span class="in-use">' + icon('check') + '</span></div><div class="tile-foot"><b>' + n + '</b><p>' + d + '</p></div></button>').join('') + '</div><div class="grid2 panels">' +
        '<section class="group stack">' + head('音乐控制') + segments('skin', { bars: '柱状', mirror: '镜像', wave: '波形', lyrics: '歌词' }, 'skin') + '<p id="track"></p><div class="row wrap">' + btn('lrc', '导入当前曲目的 LRC', '', 'mini', 'upload') + '<span id="lyric-state" class="muted"></span></div><div class="row wrap">' +
        [['prev', '上一首', 'prev'], ['play_pause', '播放或暂停', 'play'], ['next', '下一首', 'next'], ['mute', '静音', 'sound'], ['vol_down', '音量降低', 'down'], ['vol_up', '音量升高', 'up']].map(([k, n, i]) => btn('media-key', '', k, '', i, n)).join('') + '</div></section>' +
        '<section class="group stack">' + head('专注计时') + '<div class="row"><strong class="time" id="pomo-time">25:00</strong><span id="pomo-info"></span></div><div class="row wrap"><button data-act="pomo" data-id="toggle" id="pomo-toggle">开始</button>' +
        btn('pomo', '重置', 'reset') + btn('pomo', '切换时长', 'duration') + '</div></section></div>';
}
function updateModeInfo() {
    const p = st.pomodoro, a = st.audio;
    text('lyric-state', a.has_lyrics ? '已关联本地歌词' : '需播放器提供曲名和进度');
    text('track', (a.active && a.title ? (a.title + (a.artist ? ' · ' + a.artist : '')) : '当前没有播放曲目') + '  /  ' + (a.wasapi_live ? '实时频谱' : '待机律动'));
    text('pomo-time', timer(p.remaining_sec));
    text('pomo-info', p.work_minutes + ' 分钟 · 已完成 ' + p.sessions_done + ' 次');
    text('pomo-toggle', p.running ? '暂停' : p.finished ? '再来一次' : p.remaining_sec < p.work_minutes * 60 ? '继续' : '开始');
    for (const b of all('.mode-tile')) {
        const id = b.dataset.id;
        const active = themeName[id] ? roles.every(r => cfg[r + '_mode'] === 'panorama' && cfg[r + '_panorama'] === id) :
            id === 'video_gauge' ? cfg.vk03_mode === 'video' && cfg.b360_mode === 'deck' : roles.every(r => cfg[r + '_mode'] === id);
        b.classList.toggle('current', active);
    }
}
function renderPlayer() {
    const deps = st.health.dependencies;
    const details = [['ffmpeg', 'FFmpeg 视频'], ['ffprobe', 'FFprobe 信息'], ['ytdlp', 'yt-dlp 网页链接']].map(([k, v]) => '<span class="row">' + dot(deps[k]) + v + (deps[k] ? '' : '未找到') + '</span>').join('');
    $('player').innerHTML = head('媒体投屏', '', desktop ? btn('pick', '选择本地文件', '', '', 'folder') : '') +
        '<div class="group stack"><div class="row wrap player-controls">' + sel('play-target', { vk03: '机箱屏 VK03', b360: '水冷屏 B360', both: '双屏同时播放' }, 'vk03', '播放目标') +
        sel('fit', { blurpad: '模糊补边', cover: '铺满裁剪', stretch: '拉伸填满' }, cfg.vk03_fit, '显示方式') +
        sel('speed', { '0.5': '0.5 倍速', 1: '原速', '1.5': '1.5 倍速', 2: '2 倍速' }, cfg.vk03_speed, '播放速度') +
        sel('loop', { one: '单曲循环', playlist: '媒体库轮播' }, cfg.vk03_loop_mode, '循环方式') + roles.map(r => toggle('video-hud-' + r, r.toUpperCase() + ' 角标', cfg[r + '_video_hud'], 'data-key="' + r + '_video_hud"')).join('') + '</div>' +
        '<button id="drop" data-act="media-import">' + icon('upload', 25) + '拖入或选择视频、动图和图片<span>单个文件小于 512 MB，导入后播放第一项</span></button>' +
        '<div class="row"><input class="grow" id="media-url" aria-label="媒体路径或直链" placeholder="粘贴本地路径、视频链接或 RTSP 地址">' + btn('play-url', '立即投屏', '', 'primary', 'play') + '</div>' +
        '<div class="deps row wrap">' + details + '</div>' + (!deps.ffmpeg || !deps.ytdlp ? '<p>将缺少的工具放在程序旁的 tools 文件夹，或加入 PATH 后重启。静态图片无需 FFmpeg。</p>' : '') + '</div>' +
        '<div id="now-playing"></div>' + head('本地媒体库', '', btn('rescan', '刷新', '', 'ghost', 'rules')) + '<div class="rows" id="media-rows"></div>';
    const dz = $('drop');
    dz.ondragover = e => { e.preventDefault(); dz.classList.add('drag'); };
    dz.ondragleave = () => dz.classList.remove('drag');
    dz.ondrop = e => { e.preventDefault(); dz.classList.remove('drag'); uploadMedia([...e.dataTransfer.files]).catch(fail); };
    $('media-url').onkeydown = e => { if (e.key === 'Enter')
        playMedia($('media-url').value).catch(fail); };
    $('play-target').onchange = () => { const role = $('play-target').value === 'b360' ? 'b360' : 'vk03'; for (const k of ['fit', 'speed', 'loop'])
        $(k).value = cfg[role + '_' + (k === 'loop' ? 'loop_mode' : k)]; };
    scanMedia().catch(fail);
}
function playerReadings() {
    html('now-playing', roles.map(r => {
        const item = st.video[r];
        if (cfg[r + '_mode'] !== 'video')
            return '';
        return '<div class="media-row"><div class="grow"><b>' + r.toUpperCase() + ' · ' + esc(item.name || '请选择文件') + '</b><p class="' + (item.error ? 'hot' : '') + '">' + esc(item.error || (item.paused ? '暂停' : item.frames ? '播放中' : '等待画面') + (item.duration ? '  ' + timer(item.elapsed) + ' / ' + timer(item.duration) : '')) + '</p></div>' +
            (item.source && !item.error ? btn('pause', item.paused ? '继续' : '暂停', r, '', item.paused ? 'play' : 'pause') : '') + btn('stop-video', '停止', r) + '</div>';
    }).join(''));
}
async function scanMedia() {
    if (!$('media-rows'))
        return;
    html('media-rows', empty('正在读取媒体库…'));
    media = (await api('media')).items;
    html('media-rows', media.map((m, i) => '<div class="media-row"><span class="media-badge">' + esc(m.ext.toUpperCase()) + '</span><div class="grow"><b title="' + esc(m.path) + '">' + esc(m.name) + '</b><p>' + m.size_mb + ' MB' + (m.width ? ' · ' + m.width + ' × ' + m.height : '') + (m.duration ? ' · ' + timer(m.duration) : '') + '</p></div>' +
        btn('play-vk03', 'VK03', i, 'mini') + btn('play-b360', 'B360', i, 'mini') + btn('play-both', '双屏', i, 'mini') + btn('remove-media', '', i, 'ghost danger-text', 'trash', '移除 ' + m.name) + '</div>').join('') || empty('媒体库为空，拖入素材即可开始。'));
}
const playOptions = target => ({ target: target || $('play-target').value, fit_mode: $('fit').value, speed: +$('speed').value, loop_mode: $('loop').value });
async function playMedia(source, target) {
    if (!source?.trim())
        throw Error('请选择文件或粘贴地址');
    const req = { ...playOptions(target), source: source.trim() };
    if (!st.health.dependencies.ffmpeg && !/\.(png|jpe?g|webp|bmp)$/i.test(req.source))
        throw Error('未找到 FFmpeg，请先安装视频解码器');
    const out = await api('play', req);
    if (view === 'player' && !stageVisible) {
        foldOverride = false;
        streams();
    }
    await refresh();
    const bad = targetRoles(req.target).find(r => out[r]?.error);
    if (bad)
        throw Error(out[bad].error);
    toast('已发送到 ' + rolesText[req.target] + '，正在准备画面');
}
async function uploadMedia(files) {
    if (!files.length)
        return;
    const opts = playOptions();
    let i = 0;
    try {
        for (const file of files) {
            if (file.size >= 512 * 1024 * 1024)
                throw Error('文件过大，请改用本地路径播放');
            toast('正在导入 ' + (i + 1) + ' / ' + files.length);
            const fd = new FormData();
            fd.append('file', file);
            for (const [k, v] of Object.entries(opts))
                fd.append(k, v);
            fd.append('autoplay', i === 0 ? 'true' : 'false');
            await api('upload', fd);
            i++;
        }
        if (view === 'player' && !stageVisible) {
            foldOverride = false;
            streams();
        }
        toast('已导入 ' + i + ' 个文件');
    }
    finally {
        await scanMedia();
        await refresh();
    }
}
$('media-file').onchange = ev => { const files = [...ev.target.files]; ev.target.value = ''; uploadMedia(files).catch(fail); };
function renderMonitor() {
    $('monitor').innerHTML = head('实时负载', '曲线保留最近 60 个采样点，每秒更新一次。', '<span id="source-badge" class="pill"></span>') +
        '<div class="grid2" id="charts"></div>' + head('温度与传感器') +
        '<div class="group stack"><div class="spread wrap"><div class="row wrap">' + toggle('sensors', '读取 LibreHardwareMonitor', cfg.extra_sensors, 'data-key="extra_sensors" ' + (st.isolated ? 'disabled' : '')) + '<span id="extra-status" class="muted"></span></div>' +
        '<label class="row">显卡高温提醒 <input class="short" id="temp-limit" type="number" min="50" max="110" value="' + cfg.warn_temp + '"> °C</label></div>' +
        '<div id="sensor-data" class="metrics"></div><p>可选数据来自本机 LibreHardwareMonitor 的 8085 端口。需在该程序中启用本地 Web 服务。' + (st.isolated ? '独立预览模式不会连接此服务。' : '未提供的读数显示为横线。') + '</p></div>';
    $('temp-limit').onchange = e => { if (e.target.reportValidity())
        patch({ warn_temp: +e.target.value }).catch(fail); };
}
function chart(data, color, samples) {
    const start = Math.max(0, 60 - samples);
    const pts = data.slice(start).map((v, i) => ((i + start) * 400 / 59).toFixed(1) + ',' + (82 - Math.min(100, Math.max(0, v)) * .78).toFixed(1)).join(' ');
    return '<svg class="trend" viewBox="0 0 400 86" preserveAspectRatio="none" aria-hidden="true"><path d="M0 4H400M0 43H400M0 82H400" stroke="#344157" stroke-dasharray="3 5"/>' +
        (pts ? '<polygon points="' + (start * 400 / 59) + ',82 ' + pts + ' 400,82" fill="' + color + '" fill-opacity=".1"/><polyline points="' + pts + '" fill="none" stroke="' + color + '" stroke-width="2" vector-effect="non-scaling-stroke" stroke-linejoin="round"/>' : '') + '</svg>';
}
function monitorReadings() {
    const t = st.telemetry;
    const fmt = (n, unit = '') => n === null || n === undefined ? '—' : Number(n.toFixed(1)) + unit;
    const speed = n => n > 1024 ? fmt(n / 1024, ' MB/s') : fmt(n, ' KB/s');
    const hot = t.gpu_temp >= t.warn_temp;
    text('source-badge', hot ? '显卡温度已达提醒值' : t.gpu_available ? '显卡数据 · ' + t.gpu_source : '显卡数据不可用');
    $('source-badge').classList.toggle('hot', hot);
    const cards = [
        ['处理器', t.cpu_name || 'CPU', Math.round(t.cpu_pct) + '%', t.cpu_history, '#66d5ff', t.cpu_cores + ' 线程 · ' + t.cpu_freq_ghz.toFixed(2) + ' GHz'],
        ['核显', t.gpu_name || '未检测到受支持的核显', t.gpu_available ? t.gpu_util + '%' : '—', t.gpu_history, '#aa9aff', '显存 ' + (t.gpu_mem_total ? fmt(t.gpu_mem_used / 1024) + ' / ' + fmt(t.gpu_mem_total / 1024, ' GB') : '—')],
        ['物理内存', t.ram_used_gb.toFixed(1) + ' / ' + t.ram_total_gb.toFixed(1) + ' GB', Math.round(t.ram_pct) + '%', t.ram_history, '#76dfbe', '可用约 ' + fmt(t.ram_total_gb - t.ram_used_gb, ' GB')],
        ['核显温度', t.gpu_source, t.gpu_temp ? t.gpu_temp + '°C' : '—', t.gpu_temp_history, hot ? '#ff8474' : '#ffb275', '提醒阈值 ' + cfg.warn_temp + '°C']
    ];
    html('charts', cards.map(([name, info, v, data, col, desc]) => '<article class="group"><div class="spread"><div><b>' + name + '</b><p>' + esc(info) + '</p></div><strong class="reading" style="color:' + col + '">' + v + '</strong></div>' + chart(data, col, t.samples) + '<p>' + esc(desc) + '</p></article>').join(''));
    const e = t.extra;
    text('extra-status', !cfg.extra_sensors ? '未启用' : t.extra_ready ? '本地数据已连接' : '未收到数据');
    html('sensor-data', [['系统盘可用', t.system_free_gib==null?'—':t.system_free_gib.toFixed(1)+' GiB'], ['开机时长', Math.floor(t.uptime_seconds/3600)+'时 '+Math.floor(t.uptime_seconds/60)%60+'分'], ['网络下载', speed(t.net_down_kbps)], ['网络上传', speed(t.net_up_kbps)], ['CPU 温度', fmt(e.cpu_temp, '°C')], ['CPU 功耗', fmt(e.cpu_power, ' W')], ['CPU 风扇', fmt(e.cpu_fan, ' RPM')], ['水泵', fmt(e.pump_rpm, ' RPM')], ['硬盘最高温度', fmt(e.disk_temp, '°C')], ['核显温度', t.gpu_temp ? t.gpu_temp + '°C' : '—']].map(([k, v]) => '<div><span>' + k + '</span><b>' + v + '</b></div>').join(''));
}
const deckTypes = {
    'media:play_pause': '播放或暂停', 'media:next': '下一首', 'media:prev': '上一首', 'media:mute': '静音', 'media:vol_up': '提高音量', 'media:vol_down': '降低音量',
    'dim:toggle': '夜间调暗', 'scene:next': '下一个场景', 'scene:prev': '上一个场景', 'mode:next': '下一个模式', 'pomodoro:toggle': '番茄钟开始或暂停', 'pomodoro:reset': '番茄钟重置',
    'mode:wallpaper': '切到壁纸', 'mode:music': '切到音乐台', 'mode:clock': '切到时钟', 'mode:layout': '切到自由布局', 'mode:video': '切到视频', 'mode:pet': '切到像素猫',
    'hotkey:': '键盘快捷键', 'app:': '打开应用', 'url:': '打开网址', 'custom': '高级指令'
};
const deckIcons = { play_pause: '播放', next: '下一首', mute: '静音', video: '视频', music: '音符', pet: '猫咪' };
let deckDirty = false;
function renderDeck() {
    deckDirty = false;
    $('deck').innerHTML = head('触控快捷键', '配置机箱屏右侧的六个按键。', btn('save-deck', '保存并显示到 VK03', '', 'primary', 'check')) +
        '<div id="keys" class="keys"></div>' + head('屏幕镜像', '窗口模式抓取屏幕上对应区域，遮挡的内容也会显示。', btn('desktop-scan', '刷新窗口', '', 'ghost', 'rules')) +
        '<div class="group stack"><div class="row wrap">' + sel('monitor-pick', {}, 1, '显示器') + '<select class="grow" id="window-pick" aria-label="指定窗口"></select></div>' +
        '<div class="row wrap"><span>自定义区域</span>' + ['X', 'Y', '宽度', '高度'].map((k, i) => '<input id="region-' + i + '" class="short" type="number" placeholder="' + k + '" aria-label="' + k + '">').join('') + '</div>' +
        '<div class="row wrap">' + btn('mirror', '镜像到 VK03', 'vk03') + btn('mirror', '镜像到 B360', 'b360') + '<span class="muted">' + (st.isolated ? '独立预览模式不读取桌面内容。' : '指定窗口优先，区域留空将使用选中的显示器。') + '</span></div></div>';
    $('keys').oninput = () => deckDirty = true;
    $('keys').onchange = () => deckDirty = true;
    $('keys').innerHTML = cfg.deck_tiles.map((t, i) => {
        const type = Object.hasOwn(deckTypes, t.action) ? t.action : ['hotkey:', 'app:', 'url:'].find(p => t.action.startsWith(p)) || 'custom';
        const param = type === 'custom' ? t.action : t.action.slice(type.length);
        return '<div class="key group stack"><div class="spread"><b>按键 ' + (i + 1) + '</b><input type="color" id="kc' + i + '" aria-label="按键颜色" value="' + safeColor(t.color) + '"></div>' +
            '<div class="row"><input type="text" id="kn' + i + '" class="grow" maxlength="6" aria-label="按键名称" value="' + esc(t.title) + '">' + sel('ki' + i, deckIcons, t.icon, '按键图标') + '</div>' +
            sel('kt' + i, deckTypes, type, '按键动作', 'class="key-type" data-slot="' + i + '"') +
            '<div id="param' + i + '" class="row"><input class="grow" aria-label="操作参数" id="kp' + i + '" value="' + esc(param) + '">' + (desktop ? btn('pick-app', '', i, 'ghost', 'folder', '选择应用程序') : '') + '</div></div>';
    }).join('');
    for (let i = 0; i < 6; i++) {
        setKeyType(i, false);
        $('kt' + i).onchange = () => setKeyType(i, true);
        $('kp' + i).onkeydown = e => {
            if ($('kt' + i).value !== 'hotkey:' || e.key === 'Tab')
                return;
            e.preventDefault();
            if (['Alt', 'Shift', 'Control', 'Meta'].includes(e.key))
                return;
            const key = e.key.toLowerCase().replace('arrow', '').replace('escape', 'esc').replace(' ', 'space');
            if (/^(?:[a-z0-9]|f(?:[1-9]|1[0-2])|space|enter|esc|left|right|up|down|printscreen)$/.test(key)) {
                deckDirty = true;
                e.target.value = [e.ctrlKey ? 'ctrl' : null, e.shiftKey ? 'shift' : null, e.altKey ? 'alt' : null, e.metaKey ? 'win' : null, key].filter(Boolean).join('+');
            }
        };
    }
    scanDesktop().catch(fail);
}
function setKeyType(i, clear) {
    const type = $('kt' + i).value, input = $('kp' + i);
    show('param' + i, type.endsWith(':') || type === 'custom');
    if (clear)
        input.value = '';
    input.placeholder = { 'hotkey:': '按下快捷键或粘贴组合', 'url:': 'https://…', 'app:': '应用路径' }[type] || '输入完整指令';
    const picker = $('param' + i).querySelector('button');
    if (picker)
        picker.hidden = type !== 'app:';
}
async function saveDeck() {
    const deck_tiles = Array.from({ length: 6 }, (_, i) => {
        const type = $('kt' + i).value, param = $('kp' + i).value.trim(), title = $('kn' + i).value.trim();
        if (!title || ((type === 'custom' || type.endsWith(':')) && !param))
            throw Error('请补全按键 ' + (i + 1) + ' 的名称和参数');
        if (type === 'url:' && !/^https?:\/\//i.test(param))
            throw Error('请填写完整网址');
        return { title, icon: $('ki' + i).value, color: $('kc' + i).value, action: type === 'custom' ? param : type + (type.endsWith(':') ? param : '') };
    });
    await patch({ deck_tiles, vk03_mode: 'deck' }, '六个按键已更新');
    deckDirty = false;
    foldOverride = false;
    streams();
}
async function scanDesktop() {
    const d = await api('desktop');
    const m = $('monitor-pick'), w = $('window-pick');
    if (!m)
        return;
    const oldM = m.value || '1', oldW = w.value || '0';
    m.innerHTML = options(Object.fromEntries(d.monitors.map(v => [v.index, v.label])), oldM) || '<option value="1">未连接</option>';
    w.innerHTML = options({ 0: '不指定窗口', ...Object.fromEntries(d.windows.map(v => [v.hwnd, v.title])) }, oldW);
}
async function startMirror(r) {
    if (st.isolated)
        throw Error('独立预览模式不抓取桌面');
    const vals = [0, 1, 2, 3].map(i => $('region-' + i).value);
    const area = vals.some(Boolean) ? vals.map(Number) : [];
    if (area.length && (area[2] < 40 || area[3] < 40 || area[2] * area[3] > 40000000 || !area.every(Number.isInteger)))
        throw Error('宽高至少 40 像素，区域最多 4000 万像素');
    const hw = Number($('window-pick').value || 0);
    await patch({ [r + '_mode']: 'mirror', [r + '_mirror_hwnd']: hw, [r + '_mirror_monitor']: Number($('monitor-pick').value), [r + '_mirror_region']: hw ? [] : area }, '已切换至桌面镜像');
    foldOverride = false;
    streams();
}
function renderRules() {
    $('rules').innerHTML = head('场景规则', '多条规则同时满足时，优先使用排在前面的规则。', toggle('rule-enable', '启用自动切换', book.enabled) + btn('rule-add', '新建规则', '', 'primary', 'plus')) +
        '<div id="rule-state" class="note"></div><div class="rows">' + (book.rules.map((r, i) => {
        const scene = book.scenes.find(s => s.id === r.scene);
        const condition = r.kind === 'time' ? timer(r.start) + ' 到 ' + (r.end < r.start ? '次日 ' : '') + timer(r.end) : r.kind === 'app' ? r.app + ' 位于前台' : r.kind === 'temp' ? '显卡温度达到 ' + r.threshold + '°C' : '系统媒体正在播放';
        return '<div class="rule-row" data-rule="' + esc(r.id) + '">' + toggle('rule-' + i, '', r.enabled, 'data-rule-id="' + esc(r.id) + '" aria-label="启用第 ' + (i + 1) + ' 条规则"') +
            '<div class="grow"><b>' + esc(condition) + '</b><p>切换至 ' + esc(scene?.name || '未找到场景') + '</p></div><span class="rule-active"></span>' +
            btn('rule-up', '', r.id, 'ghost', 'up', '提高优先级') + btn('rule-down', '', r.id, 'ghost', 'down', '降低优先级') +
            btn('rule-edit', '', r.id, 'ghost', 'edit', '修改规则') + btn('rule-delete', '', r.id, 'ghost danger-text', 'trash', '删除规则') + '</div>';
    }).join('') || empty('还没有规则。可以让电脑在深夜自动切换到「晚安」。')) + '</div>' +
        '<div class="group stack"><h3>切换方式</h3><p>条件结束后恢复原来的双屏画面。手动修改画面会暂停当前规则，等条件发生变化后再继续自动切换。</p><p>前台程序按进程文件名匹配。媒体规则使用 Windows 媒体会话。显卡温度下降到阈值以下 3°C 后退出高温场景。</p></div>';
    $('rule-enable').onchange = e => lib('enabled', { enabled: e.target.checked }).catch(fail);
    ruleReadings();
}
function ruleReadings() {
    const s = st.scene_status;
    const txt = !book.enabled ? '当前为手动模式' : s.suspended ? '已手动接管当前时段' : s.active ? '已按规则切换场景' : '正在等待条件满足';
    html('rule-state', dot(book.enabled) + txt + (st.isolated ? '。独立预览模式不读取前台程序和媒体会话。' : ''));
    for (const row of all('.rule-row'))
        row.querySelector('.rule-active').textContent = row.dataset.rule === s.active ? '生效中' : row.dataset.rule === s.suspended ? '已暂停' : '';
}
function editRule(rule) {
    if (!book.scenes.length)
        throw Error('请先保存一个场景');
    const r = rule || { scene: book.scenes[0].id, kind: 'time', start: 1320, end: 420, threshold: 78, app: '', enabled: true };
    const sceneOpts = Object.fromEntries(book.scenes.map(s => [s.id, s.name]));
    const minute = id => $(id).value.split(':').map(Number).reduce((a, v) => 60 * a + v, 0);
    dialog(rule ? '编辑规则' : '新建规则', field('触发条件', sel('rule-kind', { time: '每天的时间段', app: '指定程序位于前台', music: '系统媒体播放', temp: '显卡达到指定温度' }, r.kind, '触发条件')) +
        '<div id="time-fields" class="grid2">' + field('开始', '<input type="time" id="from" value="' + timer(r.start) + '">') + field('结束', '<input type="time" id="until" value="' + timer(r.end) + '">') + '</div>' +
        '<div id="app-field">' + field('程序文件名', '<input id="app-name" type="text" value="' + esc(r.app) + '" placeholder="例如 blender.exe">') + '</div>' +
        '<div id="temp-field">' + field('温度阈值 °C', '<input type="number" min="40" max="110" value="' + r.threshold + '" id="threshold">') + '</div>' +
        field('应用场景', sel('rule-scene', sceneOpts, r.scene, '应用场景')) +
        '<p>保存后按列表优先级匹配。请在规则页打开「启用自动切换」。</p>', '保存规则', async () => {
        const item = { ...r, scene: $('rule-scene').value, kind: $('rule-kind').value, start: minute('from'), end: minute('until'), threshold: +$('threshold').value, app: $('app-name').value.trim() };
        if (item.kind === 'time' && (!$('from').value || !$('until').value))
            throw Error('请填写开始和结束时间');
        await lib('rule', { rule: item }, '规则已保存');
    });
    const fields = () => { const k = $('rule-kind').value; show('time-fields', k === 'time'); show('app-field', k === 'app'); show('temp-field', k === 'temp'); };
    $('rule-kind').onchange = fields;
    fields();
}
function renderDevices() {
    $('devices').innerHTML = head('设备连接', '', btn('refresh', '刷新', '', 'ghost', 'rules')) +
        '<div class="group stack"><div id="hardware-state"></div><div id="device-cards" class="grid2"></div>' +
        '<div class="row wrap" id="hardware-actions">' + btn('hw-resume', '接管双屏', '', 'primary', 'chip') + btn('hw-release', '仅预览') + btn('hw-official', '释放并切回官方') + btn('hw-force', '强制退出 Myth.Cool', '', 'danger-text') + '</div></div>' +
        head('机箱屏触控', '轻触实屏或预览区进行测试。') +
        '<div class="group stack"><div class="spread wrap">' + toggle('gestures', '启用手势', cfg.gestures, 'data-key="gestures"') + btn('calibrate', '引导校准', '', '', 'gear') + '</div>' +
        '<p>左右滑动切换场景，上下滑动调节双屏亮度，长按 0.8 秒切换夜间亮度。关闭手势后按下即响应。</p>' +
        '<div class="row wrap">' + [['swap_xy', '交换 X / Y'], ['invert_x', '翻转 X'], ['invert_y', '翻转 Y']].map(([k, n]) => toggle(k, n, cfg['touch_' + k], 'data-key="touch_' + k + '"')).join('') + '</div>' +
        '<details><summary>触控诊断</summary><div class="stack telemetry" id="touch-state"></div></details></div>' +
        head('程序与数据') + '<div class="group stack"><div class="spread wrap"><span>Valkyrie Dual Studio ' + esc(st.version) + '</span><div class="row">' + btn('swap', '交换未识别的屏幕') + (desktop ? btn('open-data', '数据目录', '', '', 'folder') : '') + '</div></div>' +
        '<p id="engine-info"></p><p>关闭窗口后，程序仍在后台运行。使用左下角的电源键退出并释放屏幕。</p></div>';
    for (const b of all('#hardware-actions button'))
        b.disabled = st.isolated;
    deviceReadings();
}
function deviceReadings() {
    const h = st.hardware, t = st.touch;
    html('hardware-state', '<b>' + esc(h.message) + '</b>' + (h.last_error ? '<p class="hot">' + esc(h.last_error) + '</p>' : '') + (h.mythcool_running ? '<p>建议先从系统托盘退出 Myth.Cool，避免中断未保存的设置。</p>' : ''));
    html('device-cards', roles.map((r, i) => '<div class="device-row"><div class="spread"><b>' + dot(h[r + '_connected']) + r.toUpperCase() + ' ' + (i ? '水冷屏' : '机箱屏') + '</b>' + btn('screen-settings', '', r, 'ghost', 'gear', '显示设置') + '</div><p>' +
        (h[r + '_connected'] ? h[r + '_fps_actual'].toFixed(1) + ' FPS · ' + esc(h[r + '_sn']) : '未接管') + '</p><p>方向 ' + cfg[r + '_rotate'] + '° · 帧率上限 ' + cfg[r + '_fps'] + ' FPS</p></div>').join(''));
    const force = $('hardware-actions').querySelector('[data-act="hw-force"]');
    force.hidden = !h.mythcool_running;
    html('touch-state', '<p>' + esc(t.status) + '</p><p>映射坐标 ' + esc(t.last_xy.join(', ')) + '　原始坐标 ' + t.last_raw_x + ', ' + t.last_raw_y + '</p><p>最近操作 ' + esc(t.last_action || '无') + '　HID ' + esc(t.last_raw_hex || '—') + '</p>');
    text('engine-info', '当前预览连接 ' + st.health.subscribers.join(' / ') + '　已渲染 ' + st.health.renders + ' 帧　预览编码 ' + st.health.previews + ' 帧　静态复用 ' + st.health.static_reuses + ' 帧');
}
async function hardware(action) {
    const data = await api('hardware/' + action, {});
    await refresh();
    toast(data.message);
}
let calibrationTimer;
async function calibration() {
    if (!st.touch.available)
        throw Error('请先接管 VK03 并确认触控在线。也可以使用下方的手动翻转开关。');
    await api('calibration/start', {});
    dialog('三点触控校准', '<div id="cal-status"></div><p>请依次轻触机箱屏上的圆心。测试期间不会执行快捷键，按 Esc 可随时退出。</p>', '应用校准', async () => {
        await api('calibration/apply', {});
        await refresh();
        toast('触控方向已保存');
    });
    $('dialog-submit').disabled = true;
    const update = async () => {
        const d = await api('calibration/status');
        if (!$('modal').open)
            return;
        text('cal-status', d.message);
        $('dialog-submit').disabled = !d.ready;
        if (!d.active && !d.ready) {
            $('modal').close();
            toast(d.message, true);
        }
    };
    await update();
    calibrationTimer = setInterval(() => update().catch(fail), 350);
    $('modal').addEventListener('close', () => {
        clearInterval(calibrationTimer);
        submit.disabled = false;
        api('calibration/cancel', {}).catch(() => { });
    }, { once: true });
}
async function action(b) {
    const { act: a, id } = b.dataset;
    if (a.startsWith('th-')) return showcase.act(a.slice(3), id, b);
    if (a.startsWith('ed-'))
        return editor.action(a.slice(3), id);
    const scene = book.scenes.find(s => s.id === id);
    switch (a) {
        case 'nav-toggle':
            document.body.classList.toggle('nav-open');
            break;
        case 'nav':
            if (id === view) {
                document.body.classList.remove('nav-open');
                return;
            }
            nav(id);
            break;
        case 'cancel':
            $('modal').close();
            break;
        case 'fold':
            foldOverride = !$('stage').hidden;
            streams();
            break;
        case 'screen-settings':
            screenSettings(id);
            break;
        case 'dim': {
            const r = await api('hardware/dim_toggle', {});
            await refresh();
            toast(r.config.dim_restore ? '已调暗双屏' : '已恢复两块屏幕原来的亮度');
            break;
        }
        case 'refresh':
            await refresh();
            toast('设备状态已刷新');
            break;
        case 'save':
            sceneDialog();
            break;
        case 'apply-scene':
            await lib('apply', { id }, '已切换到「' + scene.name + '」');
            break;
        case 'scene-menu':
            sceneMenu(id);
            break;
        case 'rename-scene':
            sceneDialog(scene, 'rename');
            break;
        case 'replace-scene':
            confirmAction('更新「' + scene.name + '」', '将用当前双屏设置替换这个场景。', '更新场景', () => lib('replace', { id }, '已更新场景'));
            break;
        case 'delete-scene':
            confirmAction('删除「' + scene.name + '」', '只移除场景记录，保留素材和当前画面。', '删除', () => lib('delete', { id }, '已删除场景'), true);
            break;
        case 'scene-up':
        case 'scene-down':
            await lib('move', { id, delta: a === 'scene-up' ? -1 : 1 });
            $('modal').close();
            break;
        case 'export-scene':
            dialog('导出共享主题', '<p>导出双屏画面和可见图层。默认用内置壁纸替代自定义图片。快捷指令、本机媒体路径、歌词和隐藏图层不会导出。</p>' + toggle('share-art', '包含自定义原图', false) + '<p>原图可能带有位置等元数据。最多 16 张，合计不超过 8 MB。</p>', '继续导出', () => exportScene(id, $('share-art').checked));
            break;
        case 'import-scene':
            $('scene-file').click();
            break;
        case 'wp-paper': await editPaper(id); break;
        case 'cooler-filter':
            coolerFilter = id;
            renderCooler();
            $('section').scrollTop = 0;
            break;
        case 'cooler-apply':
            await changeCooler(id);
            break;
        case 'cooler-undo':
            await changeCooler(null);
            break;
        case 'wp-filter':
            filter = id;
            renderGallery();
            break;
        case 'wp-favorite':
            await lib('favorite', { id });
            break;
        case 'wp-top':
            await lib('gallery_order', { ids: [id, ...orderedWallpapers().map(w => w.id).filter(v => v !== id)] }, '壁纸已置顶');
            break;
        case 'wp-import':
            wpImportFor = 'gallery';
            $('wp-file').click();
            break;
        case 'wp-apply':
        case 'wp-both':
        case 'wp-vk03':
        case 'wp-b360':
            await applyWP(id, a === 'wp-apply' ? surface : a.slice(3));
            break;
        case 'fx':
            await setFX(id);
            break;
        case 'preset':
            if (id === 'video_gauge' && !cfg.vk03_media) {
                await patch({ b360_mode: 'deck' });
                nav('player');
                toast('水冷屏已显示温控，请选择机箱屏视频');
                break;
            }
            await preset(id);
            break;
        case 'skin':
            await patch({ music_skin: id }, '已更新频谱样式');
            break;
        case 'lrc':
            if (!st.audio.active)
                throw Error('请先用系统播放器播放歌曲，再导入对应的 LRC');
            $('lrc-file').dataset.title = st.audio.title;
            $('lrc-file').dataset.artist = st.audio.artist;
            $('lrc-file').click();
            break;
        case 'media-key':
            await api('media_key/' + id, {});
            break;
        case 'pomo':
            await api('pomodoro/' + id, {});
            await refresh();
            break;
        case 'media-import':
            $('media-file').click();
            break;
        case 'play-url':
            await playMedia($('media-url').value);
            break;
        case 'play-vk03':
        case 'play-b360':
        case 'play-both':
            await playMedia(media[+id].path, a.slice(5));
            break;
        case 'rescan':
            await scanMedia();
            break;
        case 'pause':
            await api('video/' + id + '/pause', {});
            await refresh();
            break;
        case 'stop-video':
            await patch({ [id + '_mode']: 'wallpaper' }, '已停止并恢复壁纸');
            break;
        case 'remove-media': {
            const file = media[+id];
            confirmAction('从媒体库移除', '「' + file.name + '」会移入数据目录的 media / 已移除 文件夹，正在播放的画面将停止。', '移除', async () => {
                const r = await api('media/' + encodeURIComponent(file.name), undefined, 'DELETE');
                await scanMedia();
                await refresh();
                toast(r.message);
            }, true);
            break;
        }
        case 'pick': {
            const r = await api('native/pick_media', {});
            if (r.path) {
                $('media-url').value = r.path;
                await playMedia(r.path);
            }
            break;
        }
        case 'pick-app': {
            const r = await api('native/pick_app', {});
            if (r.path) {
                $('kp' + id).value = r.path;
                deckDirty = true;
            }
            break;
        }
        case 'save-deck':
            await saveDeck();
            break;
        case 'desktop-scan':
            await scanDesktop();
            toast('窗口列表已刷新');
            break;
        case 'mirror':
            await startMirror(id);
            break;
        case 'rule-add':
            editRule();
            break;
        case 'rule-edit':
            editRule(book.rules.find(r => r.id === id));
            break;
        case 'rule-up':
        case 'rule-down':
            await lib('rule_move', { id, delta: a === 'rule-up' ? -1 : 1 });
            break;
        case 'rule-delete':
            confirmAction('删除这条规则', '场景本身会保留。', '删除规则', () => lib('rule_delete', { id }), true);
            break;
        case 'hw-force':
            confirmAction('强制退出 Myth.Cool', 'Windows 会请求管理员授权并强制结束官方程序及其子进程，未保存的设置可能丢失。建议优先从托盘正常退出。', '请求授权', () => hardware('close_mythcool'), true);
            break;
        case 'hw-resume':
            await hardware('resume');
            break;
        case 'hw-release':
            await patch({ hardware_enabled: false }, '已释放屏幕');
            break;
        case 'hw-official':
            await hardware('switch_mythcool');
            break;
        case 'swap':
            confirmAction('交换未识别的屏幕', '将重新连接设备，并反转没有识别到面板型号的屏幕分配顺序。', '重新连接', () => patch({ swap_panels: !cfg.swap_panels }));
            break;
        case 'calibrate':
            await calibration();
            break;
        case 'open-data':
            await api('native/data', {});
            break;
        case 'quit':
            confirmAction('退出工作台', (view === 'layout' && editor.dirty ? '未应用的布局会丢失。' : view === 'deck' && deckDirty ? '未保存的快捷键会丢失。' : '') + '退出会停止播放并释放双屏。希望保持画面时，直接关闭窗口即可。', '退出', async () => {
                await api('native/quit', {});
                if (browserApp) {
                    nativeHidden = true;
                    clearTimeout(pollId);
                    streams();
                    exited = true;
                    if (view === 'layout') editor.exit();
                    clearTimeout(toastTimer);
                    show('toast', false);
                    show('rail', false);
                    show('main', false);
                    show('finished', true);
                    document.body.classList.remove('nav-open');
                    document.title = '已退出工作台 · Valkyrie Studio';
                }
            });
            break;
    }
}
document.addEventListener('keydown', ev => { if (ev.key === 'Escape') document.body.classList.remove('nav-open'); });
document.addEventListener('click', ev => {
    const b = ev.target.closest('[data-act]');
    if (!b || b.disabled || b.dataset.busy)
        return;
    b.dataset.busy = '1';
    action(b).catch(fail).finally(() => delete b.dataset.busy);
});
document.addEventListener('change', ev => {
    const el = ev.target;
    if (el.dataset.key)
        patch({ [el.dataset.key]: el.checked }).catch(e => { el.checked = !el.checked; fail(e); });
    if (el.dataset.ruleId)
        lib('rule_toggle', { id: el.dataset.ruleId }).catch(e => { el.checked = !el.checked; fail(e); });
});
window.addEventListener('DOMContentLoaded', () => {
    document.body.classList.toggle('desktop', desktop);
    all('[data-icon]').forEach(b => b.innerHTML = icon(b.dataset.icon));
    $('nav').innerHTML = Object.entries(views).map(([id, label]) => (['modes','deck'].includes(id) ? '<hr>' : '') + btn('nav', label, id, 'nav-item', id)).join('');
    initStage();
    showcase.init();
    poll();
});
$('lrc-file').onchange = async (ev) => {
    const el = ev.target, file = el.files[0];
    el.value = '';
    if (!file)
        return;
    try {
        if (file.size > 524288)
            throw Error('歌词文件不能超过 512 KB');
        await api('lyrics', { title: el.dataset.title, artist: el.dataset.artist, text: await file.text() });
        await patch({ music_skin: 'lyrics', vk03_mode: 'music' }, '歌词已关联到当前曲目');
    }
    catch (e) {
        fail(e);
    }
};
