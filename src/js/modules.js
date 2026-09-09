// 面板模块：模块创建、槽位渲染、数据源切换、数据渲染
import { MODULE_DEFS, MAX_POINTS } from './constants.js';
import {
    settings, setActiveSourceId, setActiveSourceName, setLastDataTime,
    setGpuModel, setIfaceList, setCachedDiskList, setChartInstances, setNetHistoryMap,
    activeSourceId, gpuModel, ifaceList, cachedDiskList, chartInstances, netHistoryMap,
    cpuHistory, gpuHistory, memHistory,
} from './state.js';
import { fmtGB, fmtBytesUnit, dotColor, diskKey, findDisk } from './format.js';
import { initChart, drawChart, drawNetChart, disposeCharts } from './charts.js';
import { dom, displaySlotEl, slotContentEl, openPopup, $ } from './dom.js';
import { saveSettings, syncPanelSlotsAlias, mutableLayout } from './settings.js';
import { renderSlotControls } from './controls.js';

document.addEventListener('click', () => {
    document.querySelectorAll('.popup').forEach((p) => p.classList.remove('open'));
});

// === 模块构建 ===
function createChartModule(moduleId) {
    const def = MODULE_DEFS[moduleId];
    const wrapper = document.createElement('div');
    wrapper.className = 'chart-module';
    wrapper.setAttribute('data-module', moduleId);

    if (moduleId.split(':')[0] === 'net-chart') {
        const ifaceName = moduleId.split(':')[1] || (ifaceList.length > 0 ? ifaceList[0].name : '');
        if (!moduleId.includes(':') && ifaceName) {
            wrapper.setAttribute('data-module', 'net-chart:' + ifaceName);
        }
        wrapper.innerHTML =
            '<div class="box-title" style="padding:16px 18px 0">NETWORK <span class="box-value" data-role="value">--</span></div>' +
            '<canvas class="chart-canvas" data-role="canvas"></canvas>' +
            '<div class="box-info" data-role="info" style="padding:0 18px 12px">' + (ifaceName || '--') + '</div>';
    } else {
        wrapper.innerHTML =
            '<div class="box-title" style="padding:16px 18px 0">' + def.title + ' <span class="box-value" data-role="value">--</span></div>' +
            '<canvas class="chart-canvas" data-role="canvas"></canvas>' +
            '<div class="box-info" data-role="info" style="padding:0 18px 12px">--</div>';
    }

    return wrapper;
}

function createTextModule(moduleId, slotIdx) {
    const baseId = moduleId.split(':')[0];
    const wrapper = document.createElement('div');
    wrapper.className = 'text-module';
    wrapper.setAttribute('data-module', moduleId);

    const removeBtn = document.createElement('span');
    removeBtn.className = 'module-remove';
    removeBtn.textContent = '×';
    removeBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        removeModuleFromSlot(slotIdx, moduleId);
    });
    wrapper.appendChild(removeBtn);

    let html = '';
    if (baseId === 'cpu-text') {
        html =
            '<div class="box-title">CPU</div>' +
            '<div class="box-value" data-role="value">0%</div>' +
            '<div class="bar-track"><div class="bar-fill" data-role="bar"></div></div>' +
            '<div class="box-info" data-role="info">--</div>';
    } else if (baseId === 'gpu-text') {
        html =
            '<div class="box-title">GPU</div>' +
            '<div class="box-value" data-role="value">--</div>' +
            '<div class="bar-track"><div class="bar-fill" data-role="bar"></div></div>' +
            '<div class="box-info" data-role="info">--</div>';
    } else if (baseId === 'mem-text') {
        html =
            '<div class="box-title">MEMORY</div>' +
            '<div class="box-value" data-role="value">-- / -- GB</div>' +
            '<div class="bar-track"><div class="bar-fill" data-role="bar"></div></div>' +
            '<div class="box-info" data-role="info">--</div>';
    } else if (baseId === 'disk-text') {
        const diskName = moduleId.split(':')[1] || '';
        html =
            '<div class="box-title">DISK</div>' +
            '<div class="box-value" data-role="value">-- / -- GB</div>' +
            '<div class="bar-track"><div class="bar-fill" data-role="bar"></div></div>' +
            '<div class="box-info" data-role="info">' + diskName + '</div>';
    } else if (baseId === 'net-text') {
        const ifaceName = moduleId.split(':')[1] || '--';
        const ifaceInfo = ifaceList.find((ifc) => ifc.name === ifaceName);
        const displayName = ifaceInfo ? ifaceInfo.display + ' (' + ifaceInfo.name + ')' : ifaceName;
        html =
            '<div class="box-title">NETWORK</div>' +
            '<div class="net-speed-display">' +
                '<div class="up"><span class="label">↑ UP</span><span class="ns-up">0 KB/s</span></div>' +
                '<div class="down"><span class="label">↓ DN</span><span class="ns-dn">0 KB/s</span></div>' +
            '</div>' +
            '<div class="box-info" data-role="info">' + displayName + '</div>';
    }

    if (html) wrapper.insertAdjacentHTML('beforeend', html);
    return wrapper;
}

export function firstActiveIface() {
    for (let i = 0; i < ifaceList.length; i++) {
        if ((ifaceList[i].upload || 0) > 0 || (ifaceList[i].download || 0) > 0) {
            return ifaceList[i].name;
        }
    }
    return ifaceList.length > 0 ? ifaceList[0].name : '';
}

function resolveNetModuleId(moduleId) {
    const baseId = moduleId.split(':')[0];
    if ((baseId === 'net-chart' || baseId === 'net-text') && !moduleId.includes(':')) {
        const defaultIface = firstActiveIface();
        if (defaultIface) return baseId + ':' + defaultIface;
    }
    return moduleId;
}

// === 槽位渲染 ===
function renderSlot(slotIndex) {
    if (!settings.panelSlots) syncPanelSlotsAlias();
    let config = settings.panelSlots[slotIndex];
    const slotEl = displaySlotEl(slotIndex);
    if (!slotEl) return;

    // 共享默认模板上的裸 net 模块：有接口可解析时先派生当前源副本，避免把别的源写进默认
    const needsResolve = config.modules.some((m) => {
        const b = m.split(':')[0];
        return (b === 'net-chart' || b === 'net-text') && m.indexOf(':') < 0;
    });
    if (needsResolve && firstActiveIface()) {
        mutableLayout();
        config = settings.panelSlots[slotIndex];
    }
    let fixed = false;
    config.modules = config.modules.map((m) => {
        const resolved = resolveNetModuleId(m);
        if (resolved !== m) fixed = true;
        return resolved;
    });
    if (fixed) saveSettings();

    if (slotIndex === 0) {
        const scrollEl = $('slot-scroll-0');
        if (!scrollEl) return;
        disposeCharts(scrollEl);
        scrollEl.innerHTML = '';

        slotEl.classList.add('slot-text');
        slotEl.classList.remove('slot-chart');

        config.modules.forEach((moduleId, idx) => {
            const el = createTextModule(moduleId, slotIndex);
            el.setAttribute('data-idx', idx);
            scrollEl.appendChild(el);
        });
        return;
    }

    disposeCharts(slotEl);
    slotEl.innerHTML = '';

    const hasChart = config.modules.length === 1 && config.modules[0].split(':')[0].endsWith('-chart');
    slotEl.classList.toggle('slot-chart', hasChart);
    slotEl.classList.toggle('slot-text', !hasChart);

    config.modules.forEach((moduleId, idx) => {
        const def = MODULE_DEFS[moduleId.split(':')[0]];
        if (!def) return;

        if (def.type === 'chart') {
            const el = createChartModule(moduleId);
            el.setAttribute('data-idx', idx);
            slotEl.appendChild(el);
            const cv = el.querySelector('[data-role="canvas"]');
            if (cv) {
                chartInstances[slotIndex + ':' + moduleId] = initChart(cv);
            }
        } else {
            const el = createTextModule(moduleId, slotIndex);
            el.setAttribute('data-idx', idx);
            slotEl.appendChild(el);
        }
    });
}

export function renderAllSlots() {
    for (let i = 0; i < 4; i++) renderSlot(i);
}

export function reinitAllCharts() {
    document.querySelectorAll('.chart-module').forEach((el) => {
        const moduleId = el.getAttribute('data-module');
        const cv = el.querySelector('[data-role="canvas"]');
        if (cv) {
            const slotEl = el.closest('.slot-box');
            const slotIdx = slotEl ? parseInt(slotEl.getAttribute('data-slot'), 10) : 0;
            chartInstances[slotIdx + ':' + moduleId] = initChart(cv);
        }
    });
}

// 找出所有匹配 moduleId 的图表实例（key 形如 "1:net-chart:en0"）
function findCharts(moduleId) {
    const results = [];
    for (const key in chartInstances) {
        if (key.split(':').slice(1).join(':') === moduleId) results.push(chartInstances[key]);
    }
    return results;
}

// === 槽位增删 ===
export function addModuleToSlot(slotIdx, moduleId) {
    mutableLayout(); // 共享默认布局 → 派生当前源副本后再写入
    const slot = settings.panelSlots[slotIdx];
    const baseId = moduleId.split(':')[0];
    const def = MODULE_DEFS[baseId];
    if (!def) return;

    if (def.type === 'chart') {
        slot.modules = [moduleId];
        for (let i = 0; i < 4; i++) {
            if (i !== slotIdx) {
                settings.panelSlots[i].modules = settings.panelSlots[i].modules
                    .filter((m) => m.split(':')[0] !== baseId);
            }
        }
    } else {
        slot.modules = slot.modules.filter((m) => !m.split(':')[0].endsWith('-chart'));
        slot.modules.push(moduleId);
    }

    saveSettings();
    renderAllSlots();
    renderSlotControls();
}

export function removeModuleFromSlot(slotIdx, moduleId) {
    mutableLayout(); // 共享默认布局 → 派生当前源副本后再写入
    const slot = settings.panelSlots[slotIdx];
    slot.modules = slot.modules.filter((m) => m !== moduleId);
    saveSettings();
    renderAllSlots();
    renderSlotControls();
}

// === 数据源切换 ===
async function refreshSourceList() {
    if (!window.__TAURI__?.core) return;
    try {
        const [list, receiver] = await Promise.all([
            window.__TAURI__.core.invoke('get_sources'),
            window.__TAURI__.core.invoke('get_receiver_status').catch(() => null),
        ]);
        renderSourcePopup(list, receiver);
    } catch (e) { /* 忽略 */ }
}

function renderSourcePopup(list, receiver) {
    const popup = dom.sourcePopup;
    popup.innerHTML = '';

    // 监听端口失败时给出不可选中的提示，说明只能使用本地数据
    if (receiver && receiver.ready === false) {
        const warn = document.createElement('div');
        warn.className = 'popup-item popup-item-disabled';
        warn.textContent = `监听端口 ${receiver.port} 失败，仅本地可用`;
        if (receiver.error) warn.title = receiver.error;
        warn.addEventListener('click', (e) => e.stopPropagation());
        popup.appendChild(warn);
    }

    const sorted = (list || []).slice().sort((a, b) => {
        if (a.id === '__local__') return -1;
        if (b.id === '__local__') return 1;
        return 0;
    });
    sorted.forEach((src, i) => {
        if (i === 1) {
            const hr = document.createElement('div');
            hr.className = 'popup-divider';
            popup.appendChild(hr);
        }
        const div = document.createElement('div');
        div.className = 'popup-item' + (src.id === activeSourceId ? ' active' : '');
        const dot = document.createElement('span');
        dot.className = 'item-dot';
        dot.style.background = src.last_seen ? dotColor(src.last_seen * 1000) : '#ccc';
        div.appendChild(dot);
        div.appendChild(document.createTextNode(src.name));
        div.addEventListener('click', async (e) => {
            e.stopPropagation();
            popup.classList.remove('open');
            await switchSource(src.id, src.name);
        });
        popup.appendChild(div);
    });
}

export async function switchSource(id, name) {
    setActiveSourceId(id);
    setActiveSourceName(name);
    dom.sourceName.textContent = name;
    setLastDataTime(Date.now());
    dom.sourceDot.style.background = dotColor(Date.now());
    settings.activeSourceId = id;
    settings.activeSourceName = name;
    saveSettings();

    cpuHistory.length = 0;
    gpuHistory.length = 0;
    memHistory.length = 0;
    setNetHistoryMap({});
    setGpuModel('--');
    setIfaceList([]);
    setCachedDiskList([]);

    // 每源布局：别名指向新源生效布局并重建面板
    syncPanelSlotsAlias();
    setChartInstances({});
    renderAllSlots();
    renderSlotControls();

    if (window.__TAURI__?.core) {
        await window.__TAURI__.core.invoke('set_active_source', { sourceId: id });
        const info = await window.__TAURI__.core.invoke('get_source_info', { sourceId: id });
        if (info) updateUI(info);
    }
}

dom.sourceSelector.addEventListener('click', (e) => {
    e.stopPropagation();
    refreshSourceList();
    openPopup(dom.sourcePopup, dom.sourceSelector, 'down');
});

// === 渲染入口 ===
export function updateUI(info) {
    setLastDataTime(Date.now());
    dom.sourceDot.style.background = dotColor(Date.now());

    dom.offlineOverlay.classList.remove('visible');

    if (info.disk_list?.length) {
        const wasEmpty = cachedDiskList.length === 0;
        setCachedDiskList(info.disk_list);
        if (wasEmpty) renderSlotControls();
    }

    if (info.network_list?.length) {
        const wasIfaceEmpty = ifaceList.length === 0;
        setIfaceList(info.network_list);
        if (wasIfaceEmpty) renderSlotControls();
    }

    // --- CPU ---
    if (info.cpu_usage?.length) {
        const avg = info.cpu_usage.reduce((a, b) => a + b, 0) / info.cpu_usage.length;
        cpuHistory.push(avg);
        if (cpuHistory.length > MAX_POINTS) cpuHistory.shift();

        const cpuCharts = findCharts('cpu-chart');
        document.querySelectorAll('[data-module="cpu-chart"]').forEach((el) => {
            const valEl = el.querySelector('[data-role="value"]');
            if (valEl) valEl.textContent = avg.toFixed(1) + '%';
        });
        // 图表实例与模块解耦，只需按实例数绘制一次
        cpuCharts.forEach((c) => drawChart(c, cpuHistory, '#888'));

        document.querySelectorAll('[data-module="cpu-text"]').forEach((el) => {
            const valEl = el.querySelector('[data-role="value"]');
            if (valEl) valEl.textContent = avg.toFixed(1) + '%';
            const bar = el.querySelector('[data-role="bar"]');
            if (bar) bar.style.width = avg.toFixed(1) + '%';
        });
    }
    const cpuInfoText = info.cpu_model + ' · ' + info.cpu_cores + ' cores';
    document.querySelectorAll('[data-module="cpu-chart"] [data-role="info"],.text-module[data-module="cpu-text"] [data-role="info"]')
        .forEach((el) => { el.textContent = cpuInfoText; });

    // --- GPU ---
    if (info.gpu_model) setGpuModel(info.gpu_model);
    const gv = info.gpu_usage || 0;
    gpuHistory.push(gv);
    if (gpuHistory.length > MAX_POINTS) gpuHistory.shift();

    const gpuCharts = findCharts('gpu-chart');
    document.querySelectorAll('[data-module="gpu-chart"]').forEach((el) => {
        const valEl = el.querySelector('[data-role="value"]');
        if (valEl) valEl.textContent = Math.round(gv) + '%';
    });
    gpuCharts.forEach((c) => drawChart(c, gpuHistory, '#888'));

    document.querySelectorAll('[data-module="gpu-text"]').forEach((el) => {
        const valEl = el.querySelector('[data-role="value"]');
        if (valEl) valEl.textContent = Math.round(gv) + '%';
        const bar = el.querySelector('[data-role="bar"]');
        if (bar) bar.style.width = Math.round(gv) + '%';
    });

    document.querySelectorAll('[data-module="gpu-chart"] [data-role="info"],.text-module[data-module="gpu-text"] [data-role="info"]')
        .forEach((el) => { el.textContent = gpuModel; });

    // --- Memory ---
    if (info.memory_total > 0) {
        const pct = (info.memory_used / info.memory_total * 100);
        memHistory.push(pct);
        if (memHistory.length > MAX_POINTS) memHistory.shift();

        const memCharts = findCharts('mem-chart');
        document.querySelectorAll('[data-module="mem-chart"]').forEach((el) => {
            const valEl = el.querySelector('[data-role="value"]');
            if (valEl) valEl.textContent = fmtGB(info.memory_used) + '/' + fmtGB(info.memory_total) + 'GB';
        });
        memCharts.forEach((c) => drawChart(c, memHistory, '#888'));

        document.querySelectorAll('[data-module="mem-chart"] [data-role="info"]').forEach((el) => {
            el.textContent = fmtGB(info.memory_free) + 'GB free';
        });

        document.querySelectorAll('[data-module="mem-text"]').forEach((el) => {
            const valEl = el.querySelector('[data-role="value"]');
            if (valEl) valEl.textContent = fmtGB(info.memory_used) + ' / ' + fmtGB(info.memory_total) + ' GB';
            const bar = el.querySelector('[data-role="bar"]');
            if (bar) bar.style.width = pct.toFixed(1) + '%';
            const infoEl = el.querySelector('[data-role="info"]');
            if (infoEl) infoEl.textContent = pct.toFixed(1) + '% used · ' + fmtGB(info.memory_free) + ' GB free';
        });
    }

    // --- Disk ---
    // 存在缺磁盘名的模块且数据可用 → 若处于共享默认布局需先派生当前源副本（自动分配只落当前源）
    if (info.disk_list && info.disk_list.length) {
        if (!settings.panelSlots) syncPanelSlotsAlias();
        let diskNeedFork = false;
        for (let si0 = 0; si0 < 4 && !diskNeedFork; si0++) {
            const mm0 = settings.panelSlots[si0].modules;
            for (let mi0 = 0; mi0 < mm0.length; mi0++) {
                if (mm0[mi0].split(':')[0] === 'disk-text' && mm0[mi0].indexOf(':') < 0) {
                    diskNeedFork = true; break;
                }
            }
        }
        if (diskNeedFork) mutableLayout();
    }

    for (let si = 0; si < 4; si++) {
        const sMods = settings.panelSlots[si].modules;
        const slotEl = slotContentEl(si);
        if (!slotEl) continue;
        for (let mi = 0; mi < sMods.length; mi++) {
            const moduleId = sMods[mi];
            if (moduleId.split(':')[0] !== 'disk-text') continue;
            const el = slotEl.querySelector('[data-idx="' + mi + '"]');
            if (!el) continue;
            let diskKeyName = moduleId.split(':')[1] || '';
            if (info.disk_list?.length) {
                if (!diskKeyName) {
                    diskKeyName = diskKey(info.disk_list[0], info.disk_list);
                    settings.panelSlots[si].modules[mi] = 'disk-text:' + diskKeyName;
                    saveSettings();
                }
                const disk = findDisk(info.disk_list, diskKeyName);
                if (!disk) {
                    const missEl = el.querySelector('[data-role="info"]');
                    if (missEl) missEl.textContent = diskKeyName + ' · 该设备不可用';
                    continue;
                }
                const diskPct = disk.total > 0 ? (disk.used / disk.total * 100).toFixed(1) : '0';
                const valEl = el.querySelector('[data-role="value"]');
                if (valEl) valEl.textContent = fmtGB(disk.used) + ' / ' + fmtGB(disk.total) + ' GB';
                const bar = el.querySelector('[data-role="bar"]');
                if (bar) bar.style.width = diskPct + '%';
                const infoEl = el.querySelector('[data-role="info"]');
                // 同名磁盘可能存在多个装载点，一并展示以区分
                if (infoEl) infoEl.textContent = diskLabel(disk) + ' · ' + diskPct + '% used';
            } else if (info.disk_total > 0) {
                const diskPct = (info.disk_used / info.disk_total * 100).toFixed(1);
                const valEl = el.querySelector('[data-role="value"]');
                if (valEl) valEl.textContent = fmtGB(info.disk_used) + ' / ' + fmtGB(info.disk_total) + ' GB';
                const bar = el.querySelector('[data-role="bar"]');
                if (bar) bar.style.width = diskPct + '%';
                const infoEl = el.querySelector('[data-role="info"]');
                if (infoEl) infoEl.textContent = info.disk_name + ' · ' + diskPct + '% used';
            }
        }
    }

    // --- Network per-net-chart ---
    document.querySelectorAll('[data-module^="net-chart:"]').forEach((el) => {
        const moduleId = el.getAttribute('data-module');
        const ifaceName = moduleId.split(':')[1];
        const iface = ifaceList.find((i) => i.name === ifaceName) || { upload: 0, download: 0, display: ifaceName };

        if (!netHistoryMap[ifaceName]) netHistoryMap[ifaceName] = { up: [], dn: [] };
        const hist = netHistoryMap[ifaceName];
        hist.up.push(iface.upload || 0);
        hist.dn.push(iface.download || 0);
        if (hist.up.length > MAX_POINTS) hist.up.shift();
        if (hist.dn.length > MAX_POINTS) hist.dn.shift();

        let chart = null;
        const slotEl = el.closest('.slot-box');
        const slotIdx = slotEl ? slotEl.getAttribute('data-slot') : '';
        if (slotIdx !== '') chart = chartInstances[slotIdx + ':' + moduleId];
        if (chart) drawNetChart(chart, hist.up, hist.dn);

        const valEl = el.querySelector('[data-role="value"]');
        if (valEl) {
            const dv = fmtBytesUnit(iface.download);
            const uv = fmtBytesUnit(iface.upload);
            valEl.textContent = '↓' + dv[0] + dv[1] + '/s ↑' + uv[0] + uv[1] + '/s';
        }
        const infoEl = el.querySelector('[data-role="info"]');
        if (infoEl) infoEl.textContent = iface.display + ' (' + iface.name + ')';
    });

    document.querySelectorAll('[data-module^="net-text:"]').forEach((el) => {
        const moduleId = el.getAttribute('data-module');
        const ifaceName = moduleId.split(':')[1];
        const iface = ifaceList.find((i) => i.name === ifaceName) || { upload: 0, download: 0, display: ifaceName };

        const upEl = el.querySelector('.ns-up');
        const dnEl = el.querySelector('.ns-dn');
        if (upEl) { const uv = fmtBytesUnit(iface.upload); upEl.textContent = uv[0] + ' ' + uv[1] + '/s'; }
        if (dnEl) { const dv = fmtBytesUnit(iface.download); dnEl.textContent = dv[0] + ' ' + dv[1] + '/s'; }

        const ifaceEl = el.querySelector('[data-role="iface-name"]');
        if (ifaceEl) ifaceEl.textContent = iface.display + ' (' + iface.name + ')';
    });
}

// 磁盘显示名：重名时补上装载点（Windows 下为盘符）
export function diskLabel(disk) {
    const mount = disk.mount_point || '';
    return mount ? `${disk.name} (${mount})` : disk.name;
}
