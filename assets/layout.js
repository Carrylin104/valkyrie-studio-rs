'use strict';
// Changes stay in memory until the user applies the layout. Preview requests do not alter hardware.
const editor = (() => {
    const names = { time: '时钟', seconds: '时分秒', date: '日期', calendar:'本月日历', focus_timer:'专注倒计时', focus_status:'专注状态', net_graph:'下载曲线', disk_free:'系统盘空间', uptime:'开机时长', text: '自定义文字', image: '图片', cpu: 'CPU 负载', gpu: 'GPU 负载', ram: '内存', temp: '显卡温度', cpu_temp: 'CPU 温度', power: '显卡功耗', vram: '显存', download: '下载速度', upload: '上传速度', cpu_graph: 'CPU 曲线', gpu_graph: 'GPU 曲线', ring: '温度环', cpu_ring: '负载环', track: '曲名', lyrics: '同步歌词', artist: '歌手', cover: '专辑封面', bars: '音乐频谱', button: '触控按钮', box: '色块', line: '分隔线' };
    const bgChoices = { wallpaper: '静态壁纸', ambient: '动态壁纸', solid: '纯色', ocean: '潮汐漫游', orbit: '星轨巡航' };
    let active = false, role = 'vk03', drafts = {}, original = {}, index = -1, history = [], future = [], snap = true, drag = null, pending = 0, dirtyFrame = false, inFlight = false, previousURL = '', generation = 0;
    const dims = () => role === 'vk03' ? [960, 360] : [320, 240];
    const spec = () => drafts[role];
    const items = () => spec().elements;
    const el = () => items()[index];
    const changed = r => !!drafts[r] && !eq(drafts[r], original[r]);
    const dirty = () => roles.some(changed);
    const state = () => structuredClone({ role, drafts, index });
    const input = (id, value, type = 'number', extra = '') => '<input id="ed-' + id + '" type="' + type + '" value="' + esc(value) + '" ' + extra + '>';
    const key = (name, label, val, type = 'number', extra = '') => field(label, input(name, val, type, 'data-prop="' + name + '" ' + extra));
    function open(seed = null) {
        if (active)
            return;
        active = true;
        index = -1;
        history = [];
        future = [];
        if (seed) role = seed.role === 'b360' ? 'b360' : 'vk03';
        for (const k of roles) {
            original[k] = structuredClone(cfg[k + '_layout']);
            drafts[k] = structuredClone(seed?.[k] || original[k]);
        }
        $('layout').innerHTML = '<div class="layout-top spread wrap"><div class="row wrap">' + segments('ed-roles', { vk03: 'VK03 机箱屏', b360: 'B360 水冷屏' }, 'ed-role') +
            '<span id="ed-dim" class="muted"></span></div><div class="row wrap"><span class="muted" id="ed-state"></span>' + btn('ed-undo', '', '', 'ghost', 'undo', '撤销 Ctrl+Z') + btn('ed-redo', '', '', 'ghost', 'redo', '重做 Ctrl+Y') +
            btn('ed-both', '应用双屏') + btn('ed-apply', '应用到 VK03', '', 'primary', 'check') + '</div></div>' +
            '<div class="editor-grid"><div class="studio-left"><div class="group editor-tools"><div class="row wrap">' +
            btn('ed-add', '添加组件', '', 'accent', 'plus') + btn('ed-background', '背景', '', 'ghost', 'themes') + btn('ed-image', '插入图片', '', 'ghost', 'upload', '导入图片、透明 PNG 或小型 GIF') +
            '<div class="grow"></div>' + toggle('ed-snap', '吸附', snap) + btn('ed-reset', '还原', '', 'ghost', 'undo') + '</div></div>' +
            '<div class="workspace"><div id="board"><img alt="布局预览" id="ed-image" draggable="false"><div id="handles"></div><i class="guide x" hidden></i><i class="guide y" hidden></i></div><div id="ed-wait">正在绘制预览</div></div>' +
            '<div class="spread wrap layers-head"><h3>图层 <span class="muted" id="count"></span></h3><span class="muted">拖动定位，右下角缩放，方向键微调</span></div><div id="layers"></div></div>' +
            '<section id="inspector" class="group stack"></section></div>';
        $('ed-snap').onchange = e => snap = e.target.checked;
        $('board').onpointerdown = pointerDown;
        $('board').onpointermove = pointerMove;
        $('board').onpointerup = pointerUp;
        $('board').onpointercancel = pointerUp;
        $('inspector').oninput = e => edit(e.target, false);
        $('inspector').onchange = e => edit(e.target, true);
        paint();
    }
    function exit() {
        active = false;
        generation++;
        clearTimeout(pending);
        dirtyFrame = false;
        if (previousURL)
            URL.revokeObjectURL(previousURL);
        previousURL = '';
        $('layout').innerHTML = '';
        drafts = {};
        original = {};
        drag = null;
    }
    function snapshot() {
        history.push(state());
        if (history.length > 60)
            history.shift();
        future = [];
    }
    function restore(backward) {
        const source = backward ? history : future, target = backward ? future : history;
        if (!source.length)
            return;
        target.push(state());
        const s = source.pop();
        role = s.role;
        drafts = s.drafts;
        index = s.index;
        paint();
    }
    function marks() {
        if (!active)
            return;
        for (const b of all('#ed-roles button')) {
            b.classList.toggle('selected', role === b.dataset.id);
            b.classList.toggle('dirty', changed(b.dataset.id));
        }
        $('layout').querySelector('[data-act="ed-undo"]').disabled = !history.length;
        $('layout').querySelector('[data-act="ed-redo"]').disabled = !future.length;
        $('layout').querySelector('[data-act="ed-apply"]').innerHTML = icon('check') + '应用到 ' + role.toUpperCase();
        text('ed-state', dirty() ? '有未应用修改' : cfg[role + '_mode'] === 'layout' ? '正在显示此布局' : '编辑预览');
        text('ed-dim', dims().join(' × '));
        text('count', items().length + ' / 32');
    }
    function sync() {
        if (!active)
            return;
        marks();
        if (!drag && document.activeElement?.closest('#inspector') == null) {
            for (const r of roles) {
                if (!changed(r) && !eq(original[r], cfg[r + '_layout'])) {
                    original[r] = structuredClone(cfg[r + '_layout']);
                    drafts[r] = structuredClone(original[r]);
                    if (r === role) {
                        index = -1;
                        paint();
                    }
                }
            }
        }
    }
    function paint() {
        if (!active)
            return;
        generation++;
        $('board').className = role;
        if (index >= items().length)
            index = items().length - 1;
        drawHandles();
        layers();
        inspect();
        marks();
        request();
    }
    function request() {
        if (!active || nativeHidden || document.hidden)
            return;
        dirtyFrame = true;
        clearTimeout(pending);
        pending = setTimeout(drawFrame, 22);
    }
    async function drawFrame() {
        if (!active || inFlight || nativeHidden || document.hidden)
            return;
        inFlight = true;
        dirtyFrame = false;
        const token = generation, r = role;
        try {
            const img = await api('layout/' + r, spec());
            if (!active || token !== generation || r !== role)
                return;
            const url = URL.createObjectURL(img);
            $('ed-image').src = url;
            if (previousURL)
                URL.revokeObjectURL(previousURL);
            previousURL = url;
            show('ed-wait', false);
        }
        catch (e) {
            if (active) {
                show('ed-wait', true);
                text('ed-wait', '预览失败，正在重试');
            }
        }
        finally {
            inFlight = false;
            if (active && !nativeHidden && !document.hidden) {
                clearTimeout(pending);
                const dynamic = ['ambient', 'ocean', 'orbit'].includes(spec().background) || items().some(v => !v.hidden && (v.kind === 'bars' || v.kind === 'image' && wallpapers.some(w => w.id === v.image && w.animated)));
                pending = setTimeout(drawFrame, dirtyFrame ? 20 : dynamic ? 120 : 1000);
            }
        }
    }
    function position(e) {
        const [w, h] = dims();
        return 'left:' + 100 * e.x / w + '%;top:' + 100 * e.y / h + '%;width:' + 100 * e.w / w + '%;height:' + 100 * e.h / h + '%';
    }
    function drawHandles() {
        $('handles').innerHTML = items().map((e, i) => e.hidden ? '' : '<div data-idx="' + i + '" style="' + position(e) + '" class="handle ' + (index === i ? 'picked ' : '') + (e.locked ? 'locked' : '') + '" title="' + esc(names[e.kind]) + '">' +
            (index === i && !e.locked ? '<i class="corner"></i>' : '') + '</div>').join('');
    }
    function layers() {
        $('layers').innerHTML = items().map((e, i) => '<div class="layer ' + (index === i ? 'chosen' : '') + '">' +
            btn('ed-select', e.text || names[e.kind], i, 'layer-label', e.kind === 'image' ? 'themes' : e.kind === 'time' ? 'rules' : 'layout') +
            btn('ed-hide', '', i, 'ghost', e.hidden ? 'hidden' : 'eye', e.hidden ? '显示' : '隐藏') + btn('ed-lock', '', i, 'ghost', e.locked ? 'lock' : 'unlock', e.locked ? '解锁' : '锁定') + '</div>').reverse().join('') || empty('点击「添加组件」放置第一个图层。');
    }
    function inspect() {
        const e = el(), s = spec();
        if (!e) {
            $('inspector').innerHTML = '<div class="spread"><h3>画布背景</h3>' + btn('ed-clear', '清空组件', '', 'ghost danger-text') + '</div>' +
                field('背景类型', sel('ed-background', bgChoices, s.background, '背景类型', 'data-bg="background"')) +
                (['wallpaper', 'ambient'].includes(s.background) ? field('选择壁纸', sel('ed-wallpaper', wpOptions(), s.wallpaper, '背景壁纸', 'data-bg="wallpaper"')) +
                    btn('ed-import-bg', '导入本地图片', '', '', 'upload') : s.background === 'solid' ? field('背景色', input('color', s.color, 'color', 'data-bg="color"')) : '') +
                field('压暗背景', '<div class="row">' + input('shade', s.shade, 'range', 'min="0" max="100" data-bg="shade"') + '<output id="ed-shade-out">' + s.shade + '%</output></div>') +
                '<p class="help">预览尺寸与实体屏一致。修改只保留在编辑区，应用后才会改变屏幕。</p>';
            return;
        }
        const clickable = e.kind === 'button';
        const image = e.kind === 'image';
        const graphic = ['image', 'cover', 'bars', 'cpu_graph', 'gpu_graph','net_graph','calendar', 'line', 'box'].includes(e.kind);
        const ab = (k, n, i) => btn('ed-align', '', k, 'ghost', i, n);
        const actions = Object.fromEntries(Object.entries(deckTypes).filter(([k]) => k.startsWith('media:') || k.startsWith('scene:') || ['mode:next', 'pomodoro:toggle','pomodoro:reset', 'dim:toggle'].includes(k)));
        $('inspector').innerHTML = '<div class="spread"><h3>' + names[e.kind] + '</h3><div class="row">' + btn('ed-lock', '', index, 'ghost', e.locked ? 'lock' : 'unlock', e.locked ? '解锁' : '锁定') + btn('ed-copy', '', '', 'ghost', 'copy', '复制组件') + btn('ed-delete', '', '', 'ghost danger-text', 'trash', '删除组件') + '</div></div>' +
            (e.locked ? '<p>此图层已锁定，解锁后可修改。</p>' : '') +
            '<fieldset class="stack" ' + (e.locked ? 'disabled' : '') + '>' +
            (e.kind === 'text' || clickable ? key('text', '显示文字', e.text, 'text', 'maxlength="100"') : '') +
            (clickable ? field('触控动作', sel('ed-action', actions, e.action, '触控动作', 'data-prop="action"')) : '') +
            (image ? field('图片', sel('ed-image-id', wpOptions(), e.image, '显示图片', 'data-prop="image"')) + field('适配方式', sel('ed-fit', { contain: '完整显示', cover: '居中裁剪', stretch: '拉伸' }, e.fit, '适配方式', 'data-prop="fit"')) : '') +
            '<div class="grid2 units">' + key('x', '横向 X', e.x) + key('y', '纵向 Y', e.y) + key('w', '宽度', e.w) + key('h', '高度', e.h) + '</div>' +
            '<div class="row align-tools">' + ab('left', '贴左边', 'left') + ab('right', '贴右边', 'right') + btn('ed-align', '水平居中', 'center-x', 'mini') + btn('ed-align', '垂直居中', 'center-y', 'mini') + '</div>' +
            (!graphic ? '<div class="grid2">' + key('size', '字号', e.size) + field('字体', sel('ed-font', { tech: '科技体', cn: '雅黑', mono: '等宽体' }, e.font, '字体', 'data-prop="font"')) + '</div>' + field('对齐', sel('ed-align', { left: '左对齐', center: '居中', right: '右对齐' }, e.align, '文字对齐', 'data-prop="align"')) : '') +
            '<div class="grid2">' + (!image && e.kind !== 'cover' ? key('color', '前景色', e.color, 'color') : '') + key('opacity', '前景不透明度 %', e.opacity) + '</div>' +
            '<div class="grid2">' + key('bg', '底色', e.bg, 'color') + key('alpha', '底色不透明度 %', e.alpha) + '</div>' + key('radius', '圆角', e.radius) +
            '<div class="row wrap">' + btn('ed-front', '上移一层', '', 'mini', 'up') + btn('ed-back', '下移一层', '', 'mini', 'down') + '</div></fieldset>';
    }
    const clamp = (n, min, max) => Math.max(min, Math.min(max, Math.round(n)));
    function limit(e) {
        const [w, h] = dims();
        e.w = clamp(e.w, 12, w);
        e.h = clamp(e.h, 6, h);
        e.x = clamp(e.x, 0, w - e.w);
        e.y = clamp(e.y, 0, h - e.h);
        e.size = clamp(e.size, 8, 320);
        e.alpha = clamp(e.alpha, 0, 100);
        e.opacity = clamp(e.opacity, 0, 100);
        e.radius = clamp(e.radius, 0, 180);
    }
    function edit(inputEl, done) {
        const { bg, prop } = inputEl.dataset;
        const key = bg || prop;
        if (!key)
            return;
        const target = bg ? spec() : el();
        if (!target || target.locked)
            return;
        if (inputEl.type === 'number' && inputEl.value === '') {
            if (done)
                inputEl.value = target[key];
            return;
        }
        const value = ['number', 'range'].includes(inputEl.type) ? Number(inputEl.value) : inputEl.value;
        if (value !== target[key]) {
            if (!inputEl.dataset.touched) {
                snapshot();
                inputEl.dataset.touched = '1';
            }
            target[key] = value;
            if (!bg) {
                limit(target);
                drawHandles();
                layers();
            }
            else if (bg === 'shade')
                text('ed-shade-out', value + '%');
            request();
            marks();
        }
        if (done) {
            delete inputEl.dataset.touched;
            if (bg === 'background')
                inspect();
            else if (prop) {
                for (const f of all('[data-prop]'))
                    f.value = target[f.dataset.prop];
            }
        }
    }
    function pick(i) {
        index = i;
        drawHandles();
        layers();
        inspect();
        marks();
    }
    function pointerDown(ev) {
        if (ev.button !== 0)
            return;
        const hit = ev.target.closest('[data-idx]');
        if (!hit) {
            pick(-1);
            return;
        }
        const resizing = !!ev.target.closest('.corner');
        pick(+hit.dataset.idx);
        if (el().locked)
            return;
        const rect = $('board').getBoundingClientRect();
        $('board').setPointerCapture(ev.pointerId);
        drag = { x: ev.clientX, y: ev.clientY, rect, e: { ...el() }, resizing, moved: false };
        ev.preventDefault();
    }
    function pointerMove(ev) {
        if (!drag)
            return;
        const e = el();
        if (!e)
            return;
        const [w, h] = dims(), dx = Math.round((ev.clientX - drag.x) * w / drag.rect.width), dy = Math.round((ev.clientY - drag.y) * h / drag.rect.height);
        if (!drag.moved && dx === 0 && dy === 0)
            return;
        if (!drag.moved) {
            snapshot();
            drag.moved = true;
        }
        const round = n => snap && !ev.altKey ? Math.round(n / 4) * 4 : n;
        if (drag.resizing) {
            e.w = Math.min(w - e.x, round(drag.e.w + dx));
            e.h = Math.min(h - e.y, round(drag.e.h + dy));
        }
        else {
            e.x = round(drag.e.x + dx);
            e.y = round(drag.e.y + dy);
            for (const [k, size, max] of [['x', 'w', w], ['y', 'h', h]]) {
                const guide = $('board').querySelector('.guide.' + k);
                const near = snap && !ev.altKey && Math.abs(e[k] + e[size] / 2 - max / 2) < 6;
                if (near)
                    e[k] = (max - e[size]) / 2;
                guide.hidden = !near;
            }
        }
        limit(e);
        const box = $('handles').querySelector('.picked');
        if (box)
            box.style.cssText = position(e);
        for (const k of ['x', 'y', 'w', 'h'])
            $('ed-' + k).value = e[k];
        marks();
        request();
    }
    function pointerUp() { drag = null; all('.guide').forEach(g => g.hidden = true); request(); }
    function add(kind, extra = {}) {
        if (items().length >= 32)
            throw Error('每块屏最多 32 个组件');
        const [w, h] = dims(), k = role === 'vk03' ? 1 : .62;
        let [width, height, size] = ({ time: [300, 118, 117], seconds: [348, 100, 88], date: [280, 54, 34], calendar:[395,310,30], focus_timer:[300,112,120], focus_status:[288,57,30],net_graph:[330,96,28], disk_free:[326,57,28],uptime:[320,57,27], text: [210, 64, 40], image: [240, 130, 20], ring: [170, 170, 39], cpu_ring: [170, 170, 39], bars: [300, 78, 20], cover: [150, 150, 22], line: [220, 7, 12], box: [200, 100, 24], button: [170, 70, 30] })[kind] || [235, 64, 34];
        const e = { kind, x: Math.round((w - width * k) / 2), y: Math.round((h - height * k) / 2), w: Math.round(width * k), h: Math.round(height * k), size: Math.round(size * k), radius: 10, alpha: kind === 'button' ? 86 : kind === 'calendar' ? 78 : 0, color: kind === 'box' ? '#5adcff' : '#ffffff', bg: '#071221', opacity: 100, align: 'center', font: 'tech', fit: 'contain', locked: false, hidden: false, text: kind === 'text' ? '自定义文字' : kind === 'button' ? '播放 / 暂停' : '', action: 'media:play_pause', image: spec().wallpaper, ...extra };
        limit(e);
        snapshot();
        items().push(e);
        index = items().length - 1;
        paint();
    }
    function addImage(id, target) {
        if (!active)
            return;
        if (target === 'background') {
            snapshot();
            spec().background = 'wallpaper';
            spec().wallpaper = id;
            index = -1;
            paint();
        }
        else
            add('image', { image: id });
    }
    async function apply(both) {
        const rs = both ? roles : [role];
        const p = {selected_scene: ''};
        for (const r of rs) {
            p[r + '_mode'] = 'layout';
            p[r + '_layout'] = structuredClone(drafts[r]);
        }
        await patch(p);
        for (const r of rs) {
            original[r] = structuredClone(cfg[r + '_layout']);
            drafts[r] = structuredClone(original[r]);
        }
        paint();
        toast(both ? '双屏布局已应用' : '已应用到 ' + role.toUpperCase());
    }
    function remove() {
        if (!el() || el().locked)
            return;
        snapshot();
        items().splice(index, 1);
        index = Math.min(index, items().length - 1);
        paint();
    }
    function action(a, id) {
        if (!active)
            return;
        const e = el();
        const list = items();
        switch (a) {
            case 'role':
                if (role !== id) {
                    role = id;
                    index = -1;
                    paint();
                }
                break;
            case 'apply': return apply(false);
            case 'both': return apply(true);
            case 'undo':
                restore(true);
                break;
            case 'redo':
                restore(false);
                break;
            case 'background':
                pick(-1);
                break;
            case 'image':
            case 'import-bg':
                wpImportFor = a === 'image' ? 'image' : 'background';
                $('wp-file').click();
                break;
            case 'add':
                dialog('添加组件', '<div class="widget-chooser">' + Object.entries(names).filter(([k]) => role === 'vk03' || k !== 'button').map(([k, label]) => btn('ed-place', label, k)).join('') + '</div>', '', null);
                break;
            case 'place':
                $('modal').close();
                add(id);
                break;
            case 'select':
                pick(+id);
                break;
            case 'copy':
                if (e)
                    add(e.kind, { ...e, x: e.x + 12, y: e.y + 12, locked: false, hidden: false });
                break;
            case 'delete':
                remove();
                break;
            case 'hide':
            case 'lock': {
                snapshot();
                const k = a === 'lock' ? 'locked' : 'hidden';
                list[+id][k] = !list[+id][k];
                index = +id;
                paint();
                break;
            }
            case 'front':
            case 'back': {
                if (!e || e.locked)
                    break;
                const next = index + (a === 'front' ? 1 : -1);
                if (next < 0 || next >= list.length)
                    break;
                snapshot();
                [list[index], list[next]] = [list[next], list[index]];
                index = next;
                paint();
                break;
            }
            case 'align': {
                if (!e || e.locked)
                    break;
                const [w, h] = dims();
                snapshot();
                if (id === 'center-y')
                    e.y = Math.round((h - e.h) / 2);
                else
                    e.x = id === 'left' ? 0 : id === 'right' ? w - e.w : Math.round((w - e.w) / 2);
                paint();
                break;
            }
            case 'reset':
                snapshot();
                drafts[role] = structuredClone(cfg[role + '_layout']);
                index = -1;
                paint();
                break;
            case 'clear':
                confirmAction('清空画布上的组件', '保留背景。清空后也可以使用撤销恢复。', '清空', () => { snapshot(); spec().elements = []; index = -1; paint(); }, true);
                break;
        }
    }
    document.addEventListener('keydown', ev => {
        if (!active || document.querySelector('dialog[open]') || ev.target.closest('input,select,textarea'))
            return;
        const k = ev.key.toLowerCase();
        if (ev.ctrlKey && (k === 'z' || k === 'y')) {
            ev.preventDefault();
            restore(k === 'z' && !ev.shiftKey);
            return;
        }
        if (ev.key === 'Escape') {
            pick(-1);
            return;
        }
        const e = el();
        if (!e || e.locked)
            return;
        if (k === 'delete' || k === 'backspace') {
            ev.preventDefault();
            remove();
            return;
        }
        if (ev.ctrlKey && k === 'd') {
            ev.preventDefault();
            action('copy');
            return;
        }
        if (k.startsWith('arrow')) {
            ev.preventDefault();
            snapshot();
            const step = ev.shiftKey ? 10 : 1;
            if (k === 'arrowleft')
                e.x -= step;
            if (k === 'arrowright')
                e.x += step;
            if (k === 'arrowup')
                e.y -= step;
            if (k === 'arrowdown')
                e.y += step;
            limit(e);
            paint();
        }
    });
    return { open, exit, request, action, sync, addImage, get dirty() { return dirty(); } };
})();
