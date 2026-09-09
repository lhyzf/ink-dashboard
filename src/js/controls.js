// 控制面板渲染：屏幕、布局、定时、动画、比例、峰谷、设置文件
import { SCREENS, CHART_ITEMS, TEXT_ITEMS, ITEM_LABELS, LAYOUT_DEFAULT_KEY } from './constants.js';
import {
    settings, currentScreenIndex, isTransitioning,
    activeSourceId, activeSourceName, cachedDiskList, ifaceList,
} from './state.js';
import {
    fmtGB, parseTime, isTimeInRange, cloneLayoutSlots, diskKey, findDisk, moduleArg,
} from './format.js';
import { $ } from './dom.js';
import { applyScale, resolvedLayout, syncPanelSlotsAlias, mutableLayout, saveSettings } from './settings.js';
import { reinitAllCharts, renderAllSlots, removeModuleFromSlot, addModuleToSlot, diskLabel, firstActiveIface } from './modules.js';
import { switchScreen } from './screens.js';

// === 屏幕 ===
function renderScreenBtns() {
    const container = $('screen-btns');
    container.innerHTML = '';
    SCREENS.forEach((scr, i) => {
        const btn = document.createElement('button');
        btn.className = 'screen-btn' + (i === currentScreenIndex ? ' active' : '');
        btn.textContent = scr.name;
        btn.addEventListener('click', () => switchScreen(i));
        container.appendChild(btn);
    });
}

function renderDefaultScreenSelect() {
    const sel = $('default-screen-select');
    sel.innerHTML = '';
    SCREENS.forEach((scr) => {
        const opt = document.createElement('option');
        opt.value = scr.id;
        opt.textContent = scr.name;
        if (scr.id === settings.defaultScreen) opt.selected = true;
        sel.appendChild(opt);
    });
    sel.onchange = () => {
        settings.defaultScreen = sel.value;
        saveSettings();
    };
}

// === 动画 ===
function renderAnimType() {
    const sel = $('anim-type');
    if (!sel) return;
    sel.innerHTML = '';
    [
        { value: 'stripe', label: '条纹' },
        { value: 'flicker', label: '闪烁' },
    ].forEach((t) => {
        const opt = document.createElement('option');
        opt.value = t.value;
        opt.textContent = t.label;
        if (t.value === settings.animType) opt.selected = true;
        sel.appendChild(opt);
    });
    sel.onchange = () => {
        settings.animType = sel.value;
        saveSettings();
        renderAnimTypeUI();
    };
    renderAnimTypeUI();
}

function bindNumberInput(id, get, set, min) {
    const input = $(id);
    if (!input) return;
    input.value = get();
    input.onchange = () => {
        const v = parseInt(input.value, 10);
        if (v >= min) { set(v); saveSettings(); }
    };
}

function renderAnimTypeUI() {
    const isStripe = settings.animType === 'stripe';
    const stripeWrap = $('anim-duration-wrap');
    const flickerWrap = $('anim-flicker-wrap');
    if (stripeWrap) stripeWrap.style.display = isStripe ? '' : 'none';
    if (flickerWrap) flickerWrap.style.display = isStripe ? 'none' : '';

    if (isStripe) {
        bindNumberInput('anim-duration',
            () => settings.animConfig.stripe.duration,
            (v) => { settings.animConfig.stripe.duration = v; }, 100);
        bindNumberInput('stripe-bar-width',
            () => settings.animConfig.stripe.barWidth,
            (v) => { settings.animConfig.stripe.barWidth = v; }, 50);
        bindNumberInput('stripe-repeats',
            () => settings.animConfig.stripe.stripeRepeats,
            (v) => { settings.animConfig.stripe.stripeRepeats = v; }, 1);
    } else {
        bindNumberInput('flicker-duration',
            () => settings.animConfig.flicker.duration,
            (v) => { settings.animConfig.flicker.duration = v; }, 100);
        bindNumberInput('flicker-cycles',
            () => settings.animConfig.flicker.cycles,
            (v) => { settings.animConfig.flicker.cycles = v; }, 1);
    }
}

// === 显示比例 ===
function renderDisplayRatio() {
    const inputW = $('ratio-w');
    const inputH = $('ratio-h');
    inputW.value = settings.displayRatioW || 16;
    inputH.value = settings.displayRatioH || 9;
    const onChange = () => {
        const w = parseInt(inputW.value, 10);
        const h = parseInt(inputH.value, 10);
        if (w > 0 && h > 0) {
            settings.displayRatioW = w;
            settings.displayRatioH = h;
            saveSettings();
            applyScale();
            setTimeout(() => { reinitAllCharts(); }, 50);
        }
    };
    inputW.onchange = onChange;
    inputH.onchange = onChange;
}

// === 峰谷时段 ===
function renderPeakRanges() {
    const container = $('peak-list');
    container.innerHTML = '';
    settings.peakRanges.forEach((item, idx) => {
        const div = document.createElement('div');
        div.className = 'peak-item';

        const startInput = document.createElement('input');
        startInput.type = 'time';
        startInput.value = item.start;
        startInput.onchange = () => {
            settings.peakRanges[idx].start = startInput.value;
            saveSettings();
        };

        const sep = document.createElement('span');
        sep.textContent = '→';
        sep.style.color = '#999';
        sep.style.fontSize = '11px';

        const endInput = document.createElement('input');
        endInput.type = 'time';
        endInput.value = item.end;
        endInput.onchange = () => {
            settings.peakRanges[idx].end = endInput.value;
            saveSettings();
        };

        const removeBtn = document.createElement('span');
        removeBtn.className = 'remove-btn';
        removeBtn.textContent = '×';
        removeBtn.addEventListener('click', () => {
            settings.peakRanges.splice(idx, 1);
            saveSettings();
            renderPeakRanges();
        });

        div.appendChild(startInput);
        div.appendChild(sep);
        div.appendChild(endInput);
        div.appendChild(removeBtn);
        container.appendChild(div);
    });
}

// === 槽位模块编辑 ===
function buildRemoveBtn(sid, modId) {
    const btn = document.createElement('span');
    btn.className = 'remove-btn';
    btn.textContent = '×';
    btn.addEventListener('click', () => removeModuleFromSlot(sid, modId));
    return btn;
}

function setupSlotControl(slotIdx, _modeChanging) {
    const container = $('slot-modules-' + slotIdx);
    const flowContainer = $('add-module-flow-' + slotIdx);
    if (!container || !flowContainer) return;

    const modeSelect = $('slot-mode-' + slotIdx);
    function getMode() {
        if (slotIdx === 0) return 'text';
        return modeSelect ? modeSelect.value : 'text';
    }

    if (modeSelect && !_modeChanging) {
        const currentModules = settings.panelSlots[slotIdx].modules;
        const hasChart = currentModules.length === 1 && currentModules[0].split(':')[0].endsWith('-chart');
        modeSelect.value = hasChart ? 'chart' : 'text';
    }
    if (modeSelect && !modeSelect._bound) {
        modeSelect._bound = true;
        modeSelect.addEventListener('change', () => {
            const newMode = modeSelect.value;
            mutableLayout(); // 共享默认布局 → 派生当前源副本
            if (newMode === 'chart') {
                settings.panelSlots[slotIdx].modules = ['cpu-chart'];
            } else {
                settings.panelSlots[slotIdx].modules = [];
            }
            saveSettings();
            setupSlotControl(slotIdx, true);
            renderAllSlots();
        });
    }

    container.innerHTML = '';
    const isChart = getMode() === 'chart';
    const ITEMS = isChart ? CHART_ITEMS : TEXT_ITEMS;
    const suffix = isChart ? '-chart' : '-text';

    function buildModuleSelect(moduleId, modIdx) {
        const baseId = moduleId.split(':')[0];
        const item = baseId.replace(suffix, '');

        const sel = document.createElement('select');
        sel.className = 'slot-module-select';

        ITEMS.forEach((it) => {
            const opt = document.createElement('option');
            opt.value = it;
            opt.textContent = ITEM_LABELS[it];
            if (it === item) opt.selected = true;
            sel.appendChild(opt);
        });

        sel.addEventListener('change', () => {
            const newItem = sel.value;
            let newId = newItem + suffix;
            if (newItem === 'net') {
                const existing = moduleArg(moduleId) || (ifaceList.length > 0 ? ifaceList[0].name : '');
                if (!existing) { sel.value = item; return; }
                newId = newItem + suffix + ':' + existing;
            }
            if (newItem === 'disk') {
                const disks = cachedDiskList || [];
                const existingDisk = baseId === 'disk-text' ? moduleArg(moduleId) : '';
                const current = existingDisk && disks.find((d) => diskKey(d, disks) === existingDisk);
                const disk = current || disks[0];
                if (!disk) { sel.value = item; return; }
                newId = 'disk-text:' + diskKey(disk, disks);
            }
            mutableLayout(); // 共享默认布局 → 派生当前源副本
            const mods = settings.panelSlots[slotIdx].modules;
            if (isChart) {
                settings.panelSlots[slotIdx].modules = [newId];
            } else {
                mods[modIdx] = newId;
            }
            saveSettings();
            renderAllSlots();
            setupSlotControl(slotIdx, true);
        });

        // 网络模块：附加接口选择
        if (item === 'net') {
            const ifaceSel = document.createElement('select');
            ifaceSel.className = 'slot-module-select';
            const currentIface = moduleArg(moduleId) || firstActiveIface();
            (ifaceList || []).forEach((ifc) => {
                const opt = document.createElement('option');
                opt.value = ifc.name;
                opt.textContent = ifc.display + ' (' + ifc.name + ')';
                if (ifc.name === currentIface) opt.selected = true;
                ifaceSel.appendChild(opt);
            });
            const ifaceFound = (ifaceList || []).some((ifc) => ifc.name === currentIface);
            if (currentIface && !ifaceFound) {
                const missOpt = document.createElement('option');
                missOpt.value = '';
                missOpt.disabled = true;
                missOpt.textContent = currentIface + ' (该设备不可用)';
                ifaceSel.appendChild(missOpt);
            }
            ifaceSel.addEventListener('change', () => {
                mutableLayout();
                const mods = settings.panelSlots[slotIdx].modules;
                const newId = item + suffix + ':' + ifaceSel.value;
                if (isChart) {
                    settings.panelSlots[slotIdx].modules = [newId];
                } else {
                    mods[modIdx] = newId;
                }
                saveSettings();
                renderAllSlots();
                setupSlotControl(slotIdx, true);
            });
            const wrap = document.createElement('div');
            wrap.className = 'slot-module-item';
            wrap.appendChild(sel);
            wrap.appendChild(ifaceSel);
            if (!isChart) {
                const spacer = document.createElement('span');
                spacer.style.flex = '1';
                wrap.appendChild(spacer);
                wrap.appendChild(buildRemoveBtn(slotIdx, moduleId));
            }
            return wrap;
        }

        // 磁盘模块：附加装载点选择（同名磁盘按装载点区分）
        if (item === 'disk' && !isChart) {
            const diskSel = document.createElement('select');
            diskSel.className = 'slot-module-select';
            const currentDisk = moduleArg(moduleId) || '';
            const disks = cachedDiskList || [];
            // 旧配置里存的是纯名称；重名时按名称回退到第一个匹配，避免误显示"该设备不可用"
            const currentDiskFound = findDisk(disks, currentDisk);
            const effectiveKey = currentDiskFound ? diskKey(currentDiskFound, disks) : currentDisk;

            if (disks.length === 0) {
                const opt = document.createElement('option');
                opt.value = '';
                opt.textContent = currentDisk || '等待数据...';
                opt.disabled = true;
                diskSel.appendChild(opt);
            }
            disks.forEach((d) => {
                const key = diskKey(d, disks);
                const opt = document.createElement('option');
                opt.value = key;
                opt.textContent = diskLabel(d);
                if (key === effectiveKey) opt.selected = true;
                diskSel.appendChild(opt);
            });
            if (currentDisk && !currentDiskFound) {
                const missOpt = document.createElement('option');
                missOpt.value = '';
                missOpt.disabled = true;
                missOpt.textContent = currentDisk + ' (该设备不可用)';
                diskSel.appendChild(missOpt);
            }
            diskSel.addEventListener('change', () => {
                if (!diskSel.value) return;
                mutableLayout();
                const mods = settings.panelSlots[slotIdx].modules;
                mods[modIdx] = 'disk-text:' + diskSel.value;
                saveSettings();
                renderAllSlots();
                setupSlotControl(slotIdx, true);
            });
            const wrap = document.createElement('div');
            wrap.className = 'slot-module-item';
            wrap.appendChild(sel);
            wrap.appendChild(diskSel);
            const spacer = document.createElement('span');
            spacer.style.flex = '1';
            wrap.appendChild(spacer);
            wrap.appendChild(buildRemoveBtn(slotIdx, moduleId));
            return wrap;
        }

        const wrap = document.createElement('div');
        wrap.className = 'slot-module-item';
        wrap.appendChild(sel);
        if (!isChart) {
            const spacer = document.createElement('span');
            spacer.style.flex = '1';
            wrap.appendChild(spacer);
            wrap.appendChild(buildRemoveBtn(slotIdx, moduleId));
        }
        return wrap;
    }

    settings.panelSlots[slotIdx].modules.forEach((moduleId, modIdx) => {
        const el = buildModuleSelect(moduleId, modIdx);
        if (!isChart) {
            el.style.cursor = 'grab';
            el.addEventListener('pointerdown', (e) => {
                if (e.target.tagName === 'SELECT') return;
                e.preventDefault();
                const startY = e.clientY;
                let dragged = false;
                let clone = null;
                const origIdx = modIdx;

                function onMove(ev) {
                    const dy = ev.clientY - startY;
                    if (!dragged && Math.abs(dy) < 5) return;
                    if (!dragged) {
                        dragged = true;
                        el.style.opacity = '0.3';
                        clone = el.cloneNode(true);
                        clone.style.position = 'fixed';
                        clone.style.width = el.offsetWidth + 'px';
                        clone.style.opacity = '0.8';
                        clone.style.pointerEvents = 'none';
                        clone.style.zIndex = '10000';
                        document.body.appendChild(clone);
                    }
                    if (clone) {
                        clone.style.left = (ev.clientX - el.offsetWidth / 2) + 'px';
                        clone.style.top = (ev.clientY - 10) + 'px';
                    }
                    const items = container.querySelectorAll('.slot-module-item');
                    items.forEach((el2) => { el2.style.borderTop = ''; el2.style.borderBottom = ''; });
                    const target = document.elementFromPoint(ev.clientX, ev.clientY);
                    if (target && target.classList.contains('slot-module-item') && target !== el) {
                        const rect = target.getBoundingClientRect();
                        if (ev.clientY < rect.top + rect.height / 2) {
                            target.style.borderTop = '2px solid #888';
                        } else {
                            target.style.borderBottom = '2px solid #888';
                        }
                    }
                }

                function onUp(ev) {
                    document.removeEventListener('pointermove', onMove);
                    document.removeEventListener('pointerup', onUp);
                    if (clone) { document.body.removeChild(clone); }
                    el.style.opacity = '';
                    if (!dragged) return;
                    const items = container.querySelectorAll('.slot-module-item');
                    items.forEach((el2) => { el2.style.borderTop = ''; el2.style.borderBottom = ''; });
                    let target = document.elementFromPoint(ev.clientX, ev.clientY);
                    if (!target) return;
                    while (target && !target.classList.contains('slot-module-item') && target !== container) {
                        target = target.parentElement;
                    }
                    if (!target || target === el || !target.classList.contains('slot-module-item')) return;
                    const allItems = Array.from(container.querySelectorAll('.slot-module-item'));
                    let toIdx = allItems.indexOf(target);
                    if (toIdx < 0) return;
                    const rect = target.getBoundingClientRect();
                    if (ev.clientY >= rect.top + rect.height / 2) toIdx += 1;
                    mutableLayout(); // 共享默认布局 → 派生当前源副本
                    const mods = settings.panelSlots[slotIdx].modules;
                    const moved = mods.splice(origIdx, 1)[0];
                    if (toIdx > origIdx) toIdx--;
                    mods.splice(toIdx, 0, moved);
                    saveSettings();
                    renderAllSlots();
                    setupSlotControl(slotIdx, true);
                }
                document.addEventListener('pointermove', onMove);
                document.addEventListener('pointerup', onUp);
            });
        }
        container.appendChild(el);
    });

    flowContainer.innerHTML = '';
    if (!isChart) {
        const addBtn = document.createElement('button');
        addBtn.className = 'ctrl-btn slot-add-btn';
        addBtn.textContent = '+';
        flowContainer.appendChild(addBtn);

        addBtn.addEventListener('click', () => {
            const existing = settings.panelSlots[slotIdx].modules.map((m) => m.split(':')[0]);
            let newItem = null;
            TEXT_ITEMS.forEach((it) => {
                if (!newItem && existing.indexOf(it + '-text') < 0) newItem = it;
            });
            if (!newItem) return;
            let moduleId = newItem + '-text';
            if (newItem === 'net') {
                const iface = ifaceList.length > 0 ? ifaceList[0].name : '';
                if (!iface) return;
                moduleId = 'net-text:' + iface;
            } else if (newItem === 'disk') {
                const disks = cachedDiskList || [];
                const disk = disks[0];
                if (!disk) return;
                moduleId = 'disk-text:' + diskKey(disk, disks);
            }
            addModuleToSlot(slotIdx, moduleId);
            setupSlotControl(slotIdx, true);
        });
    }
    renderLayoutState();
}

export function renderSlotControls() {
    for (let i = 0; i < 4; i++) setupSlotControl(i);
    renderLayoutState();
}

// === 每源布局状态 ===
export function renderLayoutState() {
    const row = $('layout-state-row');
    if (!row) return;
    const sourceTitle = $('layout-modal-source');
    if (sourceTitle) sourceTitle.textContent = activeSourceName || '本地';
    row.innerHTML = '';
    const r = resolvedLayout(activeSourceId);

    const txt = document.createElement('span');
    txt.className = 'layout-state-text';
    if (r.shared) {
        txt.textContent = '布局：所有源共享默认模板（改动会先作用于当前源）';
    } else {
        txt.textContent = '布局：当前源 "' + activeSourceName + '" 独立（与其他源互不影响）';
    }
    row.appendChild(txt);

    if (!r.shared) {
        const btnShare = document.createElement('button');
        btnShare.className = 'ctrl-btn layout-state-btn';
        btnShare.textContent = '设为所有源默认';
        btnShare.title = '复制当前源布局为共享默认模板，供其余未定制源回退使用';
        btnShare.addEventListener('click', () => shareActiveLayoutToAll());
        row.appendChild(btnShare);

        const btnReset = document.createElement('button');
        btnReset.className = 'ctrl-btn layout-state-btn';
        btnReset.textContent = '恢复默认';
        btnReset.title = '删除当前源的定制，回退到共享默认模板';
        btnReset.addEventListener('click', () => resetActiveLayoutToDefault());
        row.appendChild(btnReset);
    }
}

function shareActiveLayoutToAll() {
    const r = resolvedLayout(activeSourceId);
    if (r.shared) return;
    if (!settings.layouts) settings.layouts = {};
    settings.layouts[LAYOUT_DEFAULT_KEY] = { slots: cloneLayoutSlots(r.slots) };
    delete settings.layouts[activeSourceId];
    syncPanelSlotsAlias();
    saveSettings();
    renderAllSlots();
    renderSlotControls();
}

function resetActiveLayoutToDefault() {
    if (!settings.layouts) settings.layouts = {};
    delete settings.layouts[activeSourceId];
    syncPanelSlotsAlias();
    saveSettings();
    renderAllSlots();
    renderSlotControls();
}

// === 定时切换（时间段制）===
function getScreenForCurrentTime() {
    if (!settings.scheduleEnabled || settings.schedule.length === 0) {
        return settings.defaultScreen;
    }
    const now = new Date();
    const nowTime = { h: now.getHours(), m: now.getMinutes() };

    for (let j = 0; j < settings.schedule.length; j++) {
        const item = settings.schedule[j];
        if (isTimeInRange(nowTime, parseTime(item.start), parseTime(item.end))) {
            return item.screen;
        }
    }
    return settings.defaultScreen;
}

let scheduleCheckTimer = null;
let lastScheduleMinute = -1;

export function startScheduleChecker() {
    if (scheduleCheckTimer) {
        clearInterval(scheduleCheckTimer);
        scheduleCheckTimer = null;
    }
    lastScheduleMinute = -1;
    if (!settings.scheduleEnabled || settings.schedule.length === 0) return;

    scheduleCheckTimer = setInterval(() => {
        const now = new Date();
        const currentMinute = now.getHours() * 60 + now.getMinutes();
        if (currentMinute !== lastScheduleMinute) {
            lastScheduleMinute = currentMinute;
            checkAndSwitchBySchedule();
        }
    }, 1000);

    checkAndSwitchBySchedule();
}

function checkAndSwitchBySchedule() {
    const targetScreenId = getScreenForCurrentTime();
    const targetIdx = SCREENS.findIndex((s) => s.id === targetScreenId);
    if (targetIdx >= 0 && targetIdx !== currentScreenIndex && !isTransitioning) {
        switchScreen(targetIdx);
    }
}

function renderScheduleList() {
    const container = $('schedule-list');
    container.innerHTML = '';
    settings.schedule.forEach((item, idx) => {
        const div = document.createElement('div');
        div.className = 'schedule-item';

        const sel = document.createElement('select');
        SCREENS.forEach((scr) => {
            const opt = document.createElement('option');
            opt.value = scr.id;
            opt.textContent = scr.name;
            if (scr.id === item.screen) opt.selected = true;
            sel.appendChild(opt);
        });
        sel.onchange = () => {
            settings.schedule[idx].screen = sel.value;
            saveSettings();
            startScheduleChecker();
        };

        const startInput = document.createElement('input');
        startInput.type = 'time';
        startInput.value = item.start;
        startInput.title = '开始时间';
        startInput.onchange = () => {
            settings.schedule[idx].start = startInput.value;
            saveSettings();
            startScheduleChecker();
        };

        const sep = document.createElement('span');
        sep.textContent = '→';
        sep.style.color = '#999';
        sep.style.fontSize = '11px';

        const endInput = document.createElement('input');
        endInput.type = 'time';
        endInput.value = item.end;
        endInput.title = '结束时间';
        endInput.onchange = () => {
            settings.schedule[idx].end = endInput.value;
            saveSettings();
            startScheduleChecker();
        };

        const removeBtn = document.createElement('span');
        removeBtn.className = 'remove-btn';
        removeBtn.textContent = '×';
        removeBtn.addEventListener('click', () => {
            settings.schedule.splice(idx, 1);
            saveSettings();
            renderScheduleList();
            startScheduleChecker();
        });

        div.appendChild(sel);
        div.appendChild(startInput);
        div.appendChild(sep);
        div.appendChild(endInput);
        div.appendChild(removeBtn);
        container.appendChild(div);
    });

    const checkbox = $('schedule-enabled');
    checkbox.checked = settings.scheduleEnabled;
    checkbox.onchange = () => {
        settings.scheduleEnabled = checkbox.checked;
        saveSettings();
        startScheduleChecker();
    };
}

// === 浮层 ===
// 面板布局（监控项）与模型设置（余额/峰谷）均为次要设置，收进全屏浮层，
// 控制条只保留全局设置。浮层位于 canvas 外、fixed 全屏，与动画图层同层级。
function bindModal(openBtnId, modalId, onOpen) {
    const modal = $(modalId);
    const close = () => modal.classList.remove('open');
    $(openBtnId).addEventListener('click', (e) => {
        e.stopPropagation();
        if (onOpen) onOpen();
        modal.classList.add('open');
    });
    modal.querySelector('.modal-close').addEventListener('click', close);
    modal.querySelector('.modal-backdrop').addEventListener('click', close);
    return close;
}

const closeLayoutModal = bindModal('open-layout-modal-btn', 'layout-modal', renderSlotControls);
const closeModelModal = bindModal('open-model-modal-btn', 'model-modal');

document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
        closeLayoutModal();
        closeModelModal();
    }
});

// 配置文件夹入口：固定在控制条最前（与屏幕按钮上下排列），路径放 tooltip
function renderSettingsDir() {
    const btn = $('open-settings-dir-btn');
    if (!btn || btn._bound) return;
    btn._bound = true;
    btn.addEventListener('click', async () => {
        if (!window.__TAURI__?.core) return;
        try {
            await window.__TAURI__.core.invoke('open_settings_dir');
        } catch (e) {
            console.warn('打开配置文件夹失败:', e);
        }
    });
    if (!window.__TAURI__?.core) return;
    window.__TAURI__.core.invoke('get_settings_dir_path')
        .then((p) => {
            if (typeof p === 'string' && p) btn.title = '配置目录：' + p;
        })
        .catch(() => {});
}

export function updateControlUI() {
    renderScreenBtns();
    renderDefaultScreenSelect();
    renderAnimType();
    renderDisplayRatio();
    renderPeakRanges();
    renderScheduleList();
    renderSlotControls();
    renderSettingsDir();
}

$('add-schedule-btn').addEventListener('click', () => {
    settings.schedule.push({
        screen: SCREENS[1].id,
        start: '22:00',
        end: '08:00',
    });
    saveSettings();
    renderScheduleList();
    startScheduleChecker();
});

$('add-peak-btn').addEventListener('click', () => {
    settings.peakRanges.push({ start: '09:00', end: '12:00' });
    saveSettings();
    renderPeakRanges();
});
