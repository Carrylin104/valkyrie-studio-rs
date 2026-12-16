'use strict';

// Theme cards describe layouts only. None of the preview controls send screen changes.
const showcase = (() => {
    const kinds = {
        all: ['全部主题','collection'], paper: ['实用壁纸','layout'], utility: ['实用工具','rules'], clock: ['时钟','miniClock'], monitor: ['硬件监控','monitor'],
        music: ['音乐','waveform'], motion: ['动态景观','motion'], local: ['我的主题','layout']
    };
    const palettes = {
        iris: ['星雾紫', 'dark'], frost: ['冰川蓝', 'dark'], lagoon: ['深海青', 'dark'],
        rose: ['晚樱粉', 'dark'], pearl: ['纸白', 'light'], mist: ['薄荷白', 'light']
    };
    const preview = $('theme-preview');
    const picker = $('skin-dialog');
    const reduced = matchMedia('(prefers-reduced-motion: reduce)');
    let builtin = [], undo = null, deadline = 0;
    let allThemes = [], featured = [], pool = [], focus = 0;
    let category = 'all', onlyLiked = false, keyword = '', sort = 'default';
    let activeId = '', scope = 'both', paused = false, applied = '', tryingSkin = '';
    let timer = 0, generation = 0, pendingRequest = null, committing = false, savingSkin = false;
    // Scene JSON can have a different property order from Rust's typed layouts.
    const stable = value => JSON.stringify(value, (_,v)=> v && typeof v==='object' && !Array.isArray(v)
        ? Object.fromEntries(Object.keys(v).sort().map(k=>[k,v[k]])) : v);
    const eq = (a,b) => a===b || stable(a)===stable(b);
    const urls = new Map();
    const byId = id => allThemes.find(theme => theme.id === id);
    const selected = () => byId(activeId);
    const liked = id => (book.theme_likes || []).includes(id);
    const artwork = entry => entry.source ? art({vk03_mode:'layout',vk03_layout:entry.vk03}) : ['ocean','orbit'].includes(entry.id)
        ? '/api/theme/' + entry.id : '/api/artwork/' + encodeURIComponent(entry.id);
    const likeButton = entry => {
        const label = (liked(entry.id) ? '取消收藏 ' : '收藏 ') + entry.title;
        return '<button type="button" class="fave" data-act="th-like" data-id="' + esc(entry.id) +
            '" title="' + esc(label) + '" aria-label="' + esc(label) + '" aria-pressed="' + liked(entry.id) + '">' +
            icon('heart',18) + '</button>';
    };
    async function load() {
        const data = await api('showcase');
        builtin = data.items;
        allThemes = builtin;
        featured = allThemes.filter(item => item.featured);
        if (!featured.length) featured = allThemes.slice(0,1);
    }
    function init() {
        $('theme-query').oninput = ev => {
            keyword = ev.target.value.trim().toLocaleLowerCase();
            filterChanged();
        };
        $('theme-order').onchange = ev => {sort = ev.target.value; filterChanged();};
        $('topic-list').innerHTML = Object.entries(kinds)
            .map(([id, pair]) => btn('th-category', pair[0], id, 'topic')).join('');
        $('try-target').innerHTML = [['both','双屏'],['vk03','VK03'],['b360','B360']]
            .map(([key,title]) => btn('th-scope',title,key)).join('');
        preview.addEventListener('close', () => {
            if (preview.open) return;
            stopPreview();
            activeId = '';
            for (const role of roles) $('try-' + role).removeAttribute('src');
        });
        preview.addEventListener('cancel', ev => { if (committing) ev.preventDefault(); });
        picker.addEventListener('cancel', ev => { if (savingSkin) ev.preventDefault(); });
        picker.addEventListener('close', () => {
            if (picker.open) return;
            tryingSkin = '';
            syncSkin();
        });
        document.addEventListener('visibilitychange', onVisibility);
        document.addEventListener('keydown', ev => {
            if (exited || !ready || ev.defaultPrevented || ev.isComposing || $('modal').open) return;
            if (preview.open && !committing) {
                if (ev.key === 'ArrowRight' || ev.key === 'ArrowLeft') {
                    ev.preventDefault();
                    stepPreview(ev.key === 'ArrowRight' ? 1 : -1);
                }
                return;
            }
            if (document.querySelector('dialog[open]') || view !== 'collection') return;
            if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === 'k') {
                ev.preventDefault();
                $('theme-query').focus();
                $('theme-query').select();
            }
        });
    }
    function syncMine() {
        const mine = book.scenes.filter(s=>s.id!=='night' &&
            s.settings?.vk03_mode==='layout' && s.settings?.b360_mode==='layout' &&
            s.settings.vk03_layout && s.settings.b360_layout).map(s=>({
                id:'local:'+s.id,source:s.id,title:s.name,category:'local',
                description:'从「我的场景」保存的双屏布局，应用时沿用当前设备设置。',
                vk03:s.settings.vk03_layout,b360:s.settings.b360_layout
            }));
        const changed = !eq(mine,allThemes.slice(builtin.length));
        allThemes=builtin.concat(mine);
        if (preview.open && !selected()) preview.close();
        return changed;
    }
    function open() {
        syncMine();
        $('theme-query').value = keyword;
        $('theme-order').value = sort;
        drawFeature();
        grid();
        syncApplied();
    }
    function drawFeature() {
        const item = featured[focus];
        if (!item) return;
        const el = $('feature');
        el.dataset.theme = item.id;
        const active = document.activeElement?.dataset?.act;
        const hadFocus = el.contains(document.activeElement);
        el.innerHTML =
            '<div class="feature-controls">' +
            btn('th-turn','','prev','ghost','left','上一款推荐') +
            btn('th-turn','','next','ghost','right','下一款推荐') + '</div>' +
            '<button class="suggestion" data-act="th-preview" data-id="' + esc(item.id) +
            '" title="预览 ' + esc(item.title) + '"><img alt="" src="' + artwork(item) + '">' +
            '<b>' + esc(item.title) + '</b><span>' + esc(item.subtitle) + '</span></button>' +
            '<div class="feature-buttons">' +
            (item.category === 'paper' && paperLabels[item.id] ? btn('th-paper',paperLabels[item.id],item.id,'ghost') : likeButton(item)) +
            btn('th-preview','预览',item.id) +
            btn('th-quick','应用双屏',item.id,'feature-apply accent','dual') + '</div>';
        if (hadFocus && active === 'th-turn') {
            el.querySelector('[data-id="' + lastDirection + '"]')?.focus({preventScroll:true});
        }
        syncApplied();
    }
    let lastDirection = 'next';
    function filterChanged() {
        grid();
        $('section').scrollTop = 0;
        $('main').scrollTop = 0;
    }
    function matches() {
        const query = keyword.split(/\s+/).filter(Boolean);
        const rows = allThemes.filter(item => {
            if (category !== 'all' && item.category !== category) return false;
            if (onlyLiked && !liked(item.id)) return false;
            const wp = wallpapers.find(x => x.id === item.id);
            const terms = [item.title,item.subtitle,item.description,kinds[item.category][0],wp?.name,wp?.tag,
                item.id, item.featured ? '精选推荐' : ''].join(' ').toLocaleLowerCase();
            return query.every(word => terms.includes(word));
        });
        if (sort === 'name') return rows.sort((a,b)=>a.title.localeCompare(b.title,'zh-CN'));
        if (sort === 'liked') return rows.sort((a,b)=> Number(liked(b.id))-Number(liked(a.id)));
        // The first screen gives the featured illustration space, without repeating it in row one.
        if (!keyword && !onlyLiked && category === 'all' && rows.length > 3) rows.push(rows.shift());
        return rows;
    }
    function tile(item) {
        const kind = kinds[item.category];
        return '<article class="theme-tile" data-entry="' + esc(item.id) + '">' +
            '<button type="button" class="theme-card" data-act="th-preview" data-id="' + esc(item.id) +
            '" aria-label="预览 ' + esc(item.title) + '">' +
            '<span class="cover"><img alt="" loading="lazy" draggable="false" src="' + artwork(item) + '">' +
            '<span class="used">' + icon('check',14) + '使用中</span>' +
            '<span class="inspect">' + icon('eye',18) + '双屏预览</span></span>' +
            '<span class="theme-caption"><b>' + esc(item.title) + '</b><span>' + icon(kind[1],15) + esc(kind[0]) +
            '</span></span></button>' + likeButton(item) + '</article>';
    }
    function grid() {
        const rows = matches();
        const simple = !keyword && category === 'all' && !onlyLiked;
        show('feature',simple);
        show('displays',simple);
        if (simple) refreshDisplays();
        for (const b of all('#topic-list button')) b.setAttribute('aria-pressed', String(b.dataset.id === category));
        const filter = $('theme-actions').querySelector('.only-liked');
        filter.setAttribute('aria-pressed', String(onlyLiked));
        let markup = rows.map(tile).join('');
        if (!rows.length) {
            const noLikes = onlyLiked && !allThemes.some(item=>liked(item.id));
            markup = '<div class="collection-empty">' + icon(noLikes?'heart':'search',35) +
                '<h3>' + (noLikes?'还没有收藏主题':category==='local' && !keyword && !onlyLiked?'还没有保存双屏布局':'没有找到匹配的主题') + '</h3><p>' +
                (noLikes?'点击主题封面上的心形按钮，下次就能在这里找到它。':category==='local' && !keyword && !onlyLiked?'在双屏预览中点「存为场景」，就能在这里找到它。':'换个关键词，或清除当前分类和收藏筛选。') +
                '</p>' + btn('th-clear','查看全部主题','','accent') + '</div>';
        }
        html('collection-grid', markup);
        text('collect-status', '找到 ' + rows.length + ' 套主题');
        syncApplied();
    }
    function refreshDisplays() {
        if (view !== 'collection' || (document.hidden && !window.__CHECK_GRAPHICS__) || nativeHidden || preview.open || picker.open || $('modal').open) return;
        const region = $('displays').getBoundingClientRect();
        if (!region.width || region.bottom <= $('section').getBoundingClientRect().top) return;
        for (const role of roles) {
            const layout = cfg[role + '_layout'];
            const paper = cfg[role + '_mode'] === 'layout' && layout?.background === 'wallpaper'
                && wallpapers.find(item => item.id === layout.wallpaper);
            text('current-' + role, paper ? paper.name.split(' · ')[0] : sceneMode(cfg,role));
            const img = $('home-' + role);
            const now = Date.now();
            if (img.complete && now - Number(img.dataset.last || 0) > 800) {
                img.dataset.last = now;
                img.src = '/api/snapshot/' + role + '?t=' + now;
            }
        }
    }
    function clearUndo() {
        undo = null;
        clearTimeout(deadline);
        show('undo-theme',false);
    }
    function syncApplied() {
        if (undo && undo.revision!==st.health.config_revision) clearUndo();
        if (!cfg.vk03_layout) return;
        // Match actual layouts so a manual edit, a rule or a restored setting updates the badge.
        const match = cfg.vk03_mode === 'layout' && cfg.b360_mode === 'layout'
            ? allThemes.find(t=>eq(t.vk03,cfg.vk03_layout) && eq(t.b360,cfg.b360_layout)) : null;
        applied = match?.id || '';
        for (const el of all('.theme-tile')) {
            const on = el.dataset.entry === applied;
            el.classList.toggle('active-theme', on);
            const entry = byId(el.dataset.entry);
            el.querySelector('.theme-card')?.setAttribute('aria-label','预览 ' + entry.title + (on?'，使用中':''));
        }
        const primary = $('feature')?.querySelector('.feature-apply');
        if (primary) {
            const on = primary.dataset.id === applied;
            if (primary.dataset.on !== String(on)) {
                primary.dataset.on = String(on);
                primary.innerHTML = icon(on?'check':'dual',18) + (on?'查看当前双屏':'应用双屏');
            }
        }
        if (preview.open) syncScope();
    }
    function syncLikes() {
        if (syncMine() || onlyLiked || sort === 'liked') grid();
        for (const el of all('button.fave')) {
            const id = el.dataset.id;
            const label = (liked(id)?'取消收藏 ':'收藏 ') + byId(id)?.title;
            el.title = label;
            el.setAttribute('aria-label',label);
            el.setAttribute('aria-pressed',String(liked(id)));
        }
    }

    function openPreview(id, source) {
        const entry = byId(id);
        if (!entry || committing) return;
        pool = source === 'hero' ? featured : matches();
        if (!pool.some(x => x.id === id)) pool = allThemes;
        scope = 'both';
        paused = reduced.matches;
        present(entry);
    }
    function present(entry) {
        stopPreview();
        activeId = entry.id;
        text('try-title', entry.title);
        text('try-desc', entry.description);
        show('try-edit-paper',!!paperLabels[entry.id]);
        text('try-edit-paper',paperLabels[entry.id]||'编辑内容');
        $('try-fav').innerHTML = likeButton(entry);
        for (const role of roles) $('try-' + role).removeAttribute('src');
        $('try-prev').disabled = $('try-next').disabled = pool.length < 2;
        text('try-notice','正在生成双屏预览');
        show('try-notice',true);
        if (!preview.open) preview.showModal();
        syncScope();
        renderPair(true);
    }
    function stepPreview(delta) {
        if (pool.length < 2 || committing) return;
        const i = pool.findIndex(x=>x.id === activeId);
        present(pool[(i+delta+pool.length)%pool.length]);
    }
    function syncScope() {
        const t = selected();
        if (!t) return;
        const rs = targetRoles(scope);
        for (const el of all('#try-target button')) {
            const on = el.dataset.id === scope;
            el.setAttribute('aria-pressed', String(on));
            el.classList.toggle('selected',on);
        }
        for (const r of roles) $('try-' + r).closest('.try-side').classList.toggle('unselected', !rs.includes(r));
        const active = rs.every(r => cfg[r+'_mode'] === 'layout' && eq(cfg[r+'_layout'],t[r]));
        const dialogBtn = $('try-commit');
        dialogBtn.disabled = active || committing;
        text('try-commit',active?'已应用':scope==='both'?'应用双屏':'应用到 '+scope.toUpperCase());
        html('try-motion',icon(paused?'play':'pause',15)+(paused?'继续预览':'暂停预览'));
        const label = st.isolated ? '独立预览只更新预览配置。' : rs.every(r=>st.hardware[r+'_connected']) ?
            '预览不会改变当前画面。' : '未连接的屏幕会在接管后显示所选主题。';
        text('try-state', label+(scope==='both'?'应用时保留亮度、方向和帧率。':'另一块屏幕保持原样。'));
    }
    function stopPreview() {
        generation++;
        clearTimeout(timer);
        pendingRequest?.abort();
        pendingRequest = null;
        for (const url of urls.values()) URL.revokeObjectURL(url);
        urls.clear();
    }
    function onVisibility() {
        if (!preview.open) return;
        if (document.hidden || nativeHidden) {
            clearTimeout(timer);
            generation++;
            pendingRequest?.abort();
            pendingRequest = null;
        }
        else if (!paused || !$('try-vk03').getAttribute('src')) renderPair(true);
    }
    async function renderPair(force = false) {
        if (pendingRequest || !preview.open || nativeHidden || document.hidden || (paused && !force)) return;
        clearTimeout(timer);
        const entry = selected(), currentGeneration = generation;
        if (!entry) return;
        const controller = new AbortController();
        pendingRequest = controller;
        try {
            const blobs = await Promise.all(roles.map(async r=>{
                const res = await fetch('/api/layout/'+r,{
                    method:'POST', headers:{'Content-Type':'application/json','X-Studio':'4'},
                    body:JSON.stringify(entry[r]), cache:'no-store', signal:controller.signal
                });
                if (!res.ok || !res.headers.get('content-type')?.startsWith('image/')) throw Error('双屏预览暂时不可用');
                return res.blob();
            }));
            if (currentGeneration !== generation || !preview.open) return;
            for (const [i,r] of roles.entries()) {
                const previous = urls.get(r);
                const url = URL.createObjectURL(blobs[i]);
                urls.set(r,url);
                $('try-'+r).src = url;
                if (previous) URL.revokeObjectURL(previous);
            }
            show('try-notice',false);
        } catch (err) {
            if (currentGeneration !== generation || controller.signal.aborted) return;
            paused = true;
            syncScope();
            text('try-notice','预览加载失败，点击「继续预览」重试');
            show('try-notice',true);
        } finally {
            if (pendingRequest === controller) pendingRequest = null;
            if (currentGeneration === generation && !paused && preview.open && !document.hidden && !nativeHidden) {
                const live = roles.some(r=>entry[r].background !== 'wallpaper' || entry[r].elements.some(e=>e.kind==='bars'));
                timer = setTimeout(()=>renderPair(),live?170:1000);
            }
        }
    }
    const recipe = (item,target) => {
        const p = {};
        for (const r of targetRoles(target)) {
            p[r+'_mode'] = 'layout';
            p[r+'_layout'] = item[r];
        }
        return p;
    };
    async function applyTheme(item,target,fromDialog) {
        if (committing || !item) return;
        committing = true;
        if (preview.open) {
            for (const b of all('button',preview)) b.disabled = true;
        }
        try {
            const previous={selected_scene:cfg.selected_scene || ''};
            const changes={...recipe(item,target),selected_scene:''};
            for(const k of Object.keys(changes)) previous[k]=cfg[k];
            await patch(changes);
            syncApplied();
            if (fromDialog) preview.close();
            const caption = st.isolated ? '独立预览已更新' : (target === 'both'?'双屏':target.toUpperCase()) + '已应用';
            clearUndo();
            if (view==='collection' && Object.keys(changes).every(k=>eq(cfg[k],changes[k]))) {
                undo={previous,revision:st.health.config_revision};
                text('undo-copy',caption+'「'+item.title+'」');
                show('undo-theme',true);
                deadline=setTimeout(clearUndo,9000);
            } else toast(caption+'「'+item.title+'」');
        } catch (e) {
            if (!preview.open) throw e;
            text('try-state',e.message);
        } finally {
            committing = false;
            for (const b of all('button',preview)) b.disabled = false;
            if (preview.open) {
                $('try-prev').disabled = $('try-next').disabled = pool.length < 2;
                syncScope();
            }
        }
    }
    function saveScene(item) {
        const names = new Set(book.scenes.map(s=>s.name));
        let n=1, name=item.title;
        while (names.has(name)) name=item.title+' '+(++n);
        dialog('存为场景',sceneNameInput(name)+'<p>加入「我的场景」后，可以为这套双屏布局设置自动切换规则。当前画面保持不变。</p>',
            '保存场景',async()=>{
                await lib('import',{name:$('scene-name').value.trim(),format:'valkyrie-theme-1',
                    settings:recipe(item,'both')},'已加入「我的主题」和「我的场景」');
                category='local'; onlyLiked=false; keyword='';
                $('theme-query').value=''; filterChanged();
            });
    }

    function setSkin(skin) {
        const id = Object.hasOwn(palettes,skin) ? skin : 'pearl';
        document.documentElement.dataset.skin = id;
        document.documentElement.dataset.tone = palettes[id][1];
        $('skin-button').title = '界面外观 · ' + palettes[id][0];
    }
    function syncSkin() {
        if (!picker.open) setSkin(book.appearance);
    }
    function pickSkin(id) {
        if (!Object.hasOwn(palettes,id)) return;
        tryingSkin = id;
        setSkin(id);
        for (const b of all('button.swatch',picker)) b.setAttribute('aria-pressed',String(id===b.dataset.id));
        show('skin-error',false);
    }
    function openSkin() {
        $('skin-swatches').innerHTML = Object.entries(palettes).map(([id,[title,tone]]) =>
            '<button type="button" class="swatch" data-skin="'+id+'" data-tone="'+tone+'" data-act="th-skin" data-id="'+id+'">' +
            '<span class="mini-shell" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span>' +
            '<span class="swatch-name">'+icon(tone==='light'?'sun':'moon',15)+title+'<span>'+icon('check',15)+'</span></span></button>'
        ).join('');
        pickSkin(document.documentElement.dataset.skin || 'pearl');
        picker.showModal();
    }
    async function finishSkin() {
        savingSkin = true;
        for (const b of all('button',picker)) b.disabled = true;
        try {
            if (tryingSkin !== book.appearance) await lib('appearance',{id:tryingSkin});
            picker.close();
            syncSkin();
            toast('已切换至「'+palettes[document.documentElement.dataset.skin][0]+'」');
        } catch (err) {
            show('skin-error',true);
            text('skin-error',err.message);
        } finally {
            savingSkin = false;
            for (const b of all('button',picker)) b.disabled = false;
        }
    }
    async function act(action,id,el) {
        switch(action) {
            case 'undo': {
                if (!undo || committing) return;
                const snapshot=undo;
                committing=true;
                try {
                    await refresh();
                    if(undo!==snapshot || failed || snapshot.revision!==st.health.config_revision)
                        return toast('画面已变化，未撤销');
                    clearUndo();
                    await patch(snapshot.previous,'已恢复之前的画面');
                } finally { committing=false; }
                break;
            }
            case 'paper': await editPaper(id || activeId); break;
            case 'category': category=id; filterChanged(); break;
            case 'filter-liked': onlyLiked=!onlyLiked; filterChanged(); break;
            case 'clear':
                category='all'; onlyLiked=false; keyword=''; sort='default';
                $('theme-query').value='';
                $('theme-order').value=sort;
                filterChanged();
                break;
            case 'turn':
                lastDirection = id;
                focus=(focus+(id==='next'?1:-1)+featured.length)%featured.length;
                drawFeature();
                break;
            case 'like':
                try {await lib('theme_like',{id});}
                catch(err){ if (preview.open) text('try-state',err.message); else throw err; }
                break;
            case 'quick':
                if (id===applied) nav('scenes');
                else await applyTheme(byId(id),'both',false);
                break;
            case 'preview': openPreview(id,el.closest('#feature')?'hero':'grid'); break;
            case 'close': preview.close(); break;
            case 'prev': stepPreview(-1); break;
            case 'next': stepPreview(1); break;
            case 'scope': scope=id; syncScope(); break;
            case 'motion':
                paused=!paused;
                clearTimeout(timer);
                syncScope();
                if(!paused) renderPair();
                break;
            case 'commit': await applyTheme(selected(),scope,true); break;
            case 'design': {
                const chosen=selected();
                const draft={role:scope==='b360'?'b360':'vk03'};
                for(const r of targetRoles(scope)) draft[r]=chosen[r];
                preview.close();
                nav('layout',false,draft);
                break;
            }
            case 'save': {
                const chosen=selected();
                preview.close();
                saveScene(chosen);
                break;
            }
            case 'appearance': openSkin(); break;
            case 'skin': pickSkin(id); break;
            case 'default-skin': pickSkin('pearl'); break;
            case 'reset-skin': picker.close(); syncSkin(); break;
            case 'apply-skin': await finishSkin(); break;
        }
    }
    function refreshPaper() {
        if (view==='collection') {drawFeature(); grid();}
        for(const el of all('img[src^="/api/artwork/paper_"],img[src^="/api/wallpapers/paper_"]')) {
            el.src=el.src.split('?')[0]+'?saved='+Date.now();
        }
        if (preview.open) {stopPreview();renderPair(true);}
    }
    return {init,load,open,act,refreshDisplays,syncSkin,syncLikes,syncApplied,onVisibility,refreshPaper};
})();
