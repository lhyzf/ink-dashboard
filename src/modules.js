// === 状态 ===
var gpuModel = '--';
var ifaceList = [];
var activeSourceId = '__local__';
var activeSourceName = '本地';
var lastDataTime = Date.now();
var cachedDiskList = [];

function dotColor(ts) {
    var age = (Date.now() - ts) / 1000;
    if (age <= 5) return '#4caf50';
    return '#ff9800';
}

// === Per-interface network history ===
var netHistoryMap = {};

document.addEventListener('click', function() {
    document.querySelectorAll('.popup').forEach(function(p) { p.classList.remove('open'); });
});

// === Module system ===
var MODULE_DEFS = {
    'cpu-chart':  { type: 'chart', title: 'CPU', item: 'cpu' },
    'gpu-chart':  { type: 'chart', title: 'GPU', item: 'gpu' },
    'mem-chart':  { type: 'chart', title: 'MEMORY', item: 'mem' },
    'net-chart':  { type: 'chart', title: 'NETWORK', item: 'net', needsIface: true },
    'cpu-text':   { type: 'text', title: 'CPU', item: 'cpu' },
    'gpu-text':   { type: 'text', title: 'GPU', item: 'gpu' },
    'mem-text':   { type: 'text', title: 'MEMORY', item: 'mem' },
    'disk-text':  { type: 'text', title: 'DISK', item: 'disk', needsDisk: true },
    'net-text':   { type: 'text', title: 'NETWORK', item: 'net', needsIface: true },
};

var CHART_ITEMS = ['cpu', 'gpu', 'mem', 'net'];
var TEXT_ITEMS = ['cpu', 'gpu', 'mem', 'disk', 'net'];

// BUG FIX 1: net-chart now shows speed display and interface selector above the canvas
function createChartModule(moduleId) {
    var def = MODULE_DEFS[moduleId];
    var wrapper = document.createElement('div');
    wrapper.className = 'chart-module';
    wrapper.setAttribute('data-module', moduleId);

    if (moduleId.split(':')[0] === 'net-chart') {
        var ifaceName = moduleId.split(':')[1] || (ifaceList.length > 0 ? ifaceList[0].name : '');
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
    var baseId = moduleId.split(':')[0];
    var wrapper = document.createElement('div');
    wrapper.className = 'text-module';
    wrapper.setAttribute('data-module', moduleId);

    var removeBtn = document.createElement('span');
    removeBtn.className = 'module-remove';
    removeBtn.textContent = '×';
    removeBtn.addEventListener('click', function(e) {
        e.stopPropagation();
        removeModuleFromSlot(slotIdx, moduleId);
    });
    wrapper.appendChild(removeBtn);

    var html = '';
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
        var diskName = moduleId.split(':')[1] || '';
        html =
            '<div class="box-title">DISK</div>' +
            '<div class="box-value" data-role="value">-- / -- GB</div>' +
            '<div class="bar-track"><div class="bar-fill" data-role="bar"></div></div>' +
            '<div class="box-info" data-role="info">' + diskName + '</div>';
    } else if (baseId === 'net-text') {
        var ifaceName = moduleId.split(':')[1] || '--';
        var ifaceInfo = ifaceList.find(function(ifc) { return ifc.name === ifaceName; });
        var displayName = ifaceInfo ? ifaceInfo.display + ' (' + ifaceInfo.name + ')' : ifaceName;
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

function createCompactModule(moduleId, slotIdx) {
    return createTextModule(moduleId, slotIdx);
}

function firstActiveIface() {
    for (var i = 0; i < ifaceList.length; i++) {
        if ((ifaceList[i].upload || 0) > 0 || (ifaceList[i].download || 0) > 0) {
            return ifaceList[i].name;
        }
    }
    return ifaceList.length > 0 ? ifaceList[0].name : '';
}

function resolveNetModuleId(moduleId) {
    var baseId = moduleId.split(':')[0];
    if ((baseId === 'net-chart' || baseId === 'net-text') && !moduleId.includes(':')) {
        var defaultIface = firstActiveIface();
        if (defaultIface) return baseId + ':' + defaultIface;
    }
    return moduleId;
}

function renderSlot(slotIndex) {
    if (!settings.panelSlots) syncPanelSlotsAlias();
    var config = settings.panelSlots[slotIndex];
    var slotEl = document.getElementById('slot-' + slotIndex);
    if (!slotEl) return;

    // Fix net module IDs that lack interface suffix.
    // 共享默认模板上的裸 net 模块：有接口可解析时先派生当前源副本，避免把别的源写进默认
    var needsResolve = config.modules.some(function(m) {
        var b = m.split(':')[0];
        return (b === 'net-chart' || b === 'net-text') && m.indexOf(':') < 0;
    });
    if (needsResolve && firstActiveIface()) {
        mutableLayout();
        config = settings.panelSlots[slotIndex];
    }
    var fixed = false;
    config.modules = config.modules.map(function(m) {
        var resolved = resolveNetModuleId(m);
        if (resolved !== m) fixed = true;
        return resolved;
    });
    if (fixed) saveSettings();

    if (slotIndex === 0) {
        var scrollEl = document.getElementById('slot-scroll-0');
        if (!scrollEl) return;
        scrollEl.innerHTML = '';

        slotEl.classList.add('slot-text');
        slotEl.classList.remove('slot-chart');

        config.modules.forEach(function(moduleId, idx) {
            var el = createTextModule(moduleId, slotIndex);
            el.setAttribute('data-idx', idx);
            scrollEl.appendChild(el);
        });
        return;
    }

    slotEl.innerHTML = '';

    var hasChart = config.modules.length === 1 && config.modules[0].split(':')[0].endsWith('-chart');
    slotEl.classList.toggle('slot-chart', hasChart);
    slotEl.classList.toggle('slot-text', !hasChart);

    config.modules.forEach(function(moduleId, idx) {
        var def = MODULE_DEFS[moduleId.split(':')[0]];
        if (!def) return;

        if (def.type === 'chart') {
            var el = createChartModule(moduleId);
            el.setAttribute('data-idx', idx);
            slotEl.appendChild(el);
            var cv = el.querySelector('[data-role="canvas"]');
            if (cv) {
                chartInstances[slotIndex + ':' + moduleId] = initChart(cv);
            }
        } else {
            var el = createTextModule(moduleId, slotIndex);
            el.setAttribute('data-idx', idx);
            slotEl.appendChild(el);
        }
    });

}

function renderAllSlots() {
    for (var i = 0; i < 4; i++) {
        renderSlot(i);
    }
}

// Find all text-module elements for a given moduleId across all slots.
// Returns elements in slot order; handles duplicates correctly.
function findAllModuleEls(moduleId) {
    var results = [];
    for (var s = 0; s < 4; s++) {
        var slotEl = (s === 0) ? document.getElementById('slot-scroll-0') : document.querySelector('[data-slot="' + s + '"]');
        if (!slotEl) continue;
        var els = slotEl.querySelectorAll('.text-module[data-module="' + moduleId + '"]');
        for (var j = 0; j < els.length; j++) results.push(els[j]);
    }
    return results;
}

function reinitAllCharts() {
    document.querySelectorAll('.chart-module').forEach(function(el) {
        var moduleId = el.getAttribute('data-module');
        var cv = el.querySelector('[data-role="canvas"]');
        if (cv) {
            // Find which slot this chart belongs to
            var slotEl = el.closest('.slot-box');
            var slotIdx = slotEl ? parseInt(slotEl.getAttribute('data-slot'), 10) : 0;
            chartInstances[slotIdx + ':' + moduleId] = initChart(cv);
        }
    });
}

// Find all chart instances matching a moduleId prefix (e.g. 'cpu-chart' matches '0:cpu-chart')
function findCharts(moduleId) {
    var results = [];
    for (var key in chartInstances) {
        if (key.split(':').slice(1).join(':') === moduleId) {
            results.push(chartInstances[key]);
        }
    }
    return results;
}

// === Slot settings ===
function addModuleToSlot(slotIdx, moduleId) {
    mutableLayout(); // 共享默认布局 → 派生当前源副本后再写入
    var slot = settings.panelSlots[slotIdx];
    var baseId = moduleId.split(':')[0];
    var def = MODULE_DEFS[baseId];
    if (!def) return;

    if (def.type === 'chart') {
        slot.modules = [moduleId];
        for (var i = 0; i < 4; i++) {
            if (i !== slotIdx) {
                settings.panelSlots[i].modules = settings.panelSlots[i].modules.filter(function(m) { return m.split(':')[0] !== baseId; });
            }
        }
    } else {
        slot.modules = slot.modules.filter(function(m) { return !m.split(':')[0].endsWith('-chart'); });
        slot.modules.push(moduleId);
    }

    saveSettings();
    renderAllSlots();
    renderSlotControls();
}

function removeModuleFromSlot(slotIdx, moduleId) {
    mutableLayout(); // 共享默认布局 → 派生当前源副本后再写入
    var slot = settings.panelSlots[slotIdx];
    slot.modules = slot.modules.filter(function(m) { return m !== moduleId; });
    saveSettings();
    renderAllSlots();
    renderSlotControls();
}

// === 数据源切换 ===
async function refreshSourceList() {
    if (!window.__TAURI__?.core) return;
    try {
        var list = await window.__TAURI__.core.invoke('get_sources');
        renderSourcePopup(list);
    } catch (e) {}
}

function renderSourcePopup(list) {
    var popup = dom.sourcePopup;
    popup.innerHTML = '';
    var sorted = (list || []).slice().sort(function(a, b) {
        if (a.id === '__local__') return -1;
        if (b.id === '__local__') return 1;
        return 0;
    });
    sorted.forEach(function(src, i) {
        if (i === 1) {
            var hr = document.createElement('div');
            hr.className = 'popup-divider';
            popup.appendChild(hr);
        }
        var div = document.createElement('div');
        div.className = 'popup-item' + (src.id === activeSourceId ? ' active' : '');
        var dot = document.createElement('span');
        dot.className = 'item-dot';
        dot.style.background = src.last_seen ? dotColor(src.last_seen * 1000) : '#ccc';
        div.appendChild(dot);
        div.appendChild(document.createTextNode(src.name));
        div.addEventListener('click', async function(e) {
            e.stopPropagation();
            popup.classList.remove('open');
            await switchSource(src.id, src.name);
        });
        popup.appendChild(div);
    });
}

async function switchSource(id, name) {
    activeSourceId = id;
    activeSourceName = name;
    dom.sourceName.textContent = name;
    lastDataTime = Date.now();
    dom.sourceDot.style.background = dotColor(lastDataTime);
    settings.activeSourceId = id;
    settings.activeSourceName = name;
    saveSettings();

    cpuHistory.length = 0;
    gpuHistory.length = 0;
    memHistory.length = 0;
    netHistoryMap = {};
    gpuModel = '--';
    ifaceList = [];
    cachedDiskList = [];

    // 每源布局：别名指向新源生效布局并重建面板
    syncPanelSlotsAlias();
    chartInstances = {};
    renderAllSlots();
    renderSlotControls();

    if (window.__TAURI__?.core) {
        await window.__TAURI__.core.invoke('set_active_source', { sourceId: id });
        var info = await window.__TAURI__.core.invoke('get_source_info', { sourceId: id });
        if (info) updateUI(info);
    }
}

// BUG FIX 2: use openPopup for fixed positioning
dom.sourceSelector.addEventListener('click', function(e) {
    e.stopPropagation();
    refreshSourceList();
    openPopup(dom.sourcePopup, dom.sourceSelector, 'down');
});

// === 更新 UI ===
function updateUI(info) {
    lastDataTime = Date.now();
    dom.sourceDot.style.background = dotColor(lastDataTime);

    dom.offlineOverlay.classList.remove('visible');

    // Pre-populate disk list for selectors
    if (info.disk_list?.length) {
        var wasEmpty = cachedDiskList.length === 0;
        cachedDiskList = info.disk_list;
        if (wasEmpty) renderSlotControls();
    }

    // Pre-populate interface list for selectors
    if (info.network_list?.length) {
        var wasIfaceEmpty = ifaceList.length === 0;
        ifaceList = info.network_list;
        if (wasIfaceEmpty) renderSlotControls();
    }

    // --- CPU ---
    if (info.cpu_usage?.length) {
        var avg = info.cpu_usage.reduce(function(a, b) { return a + b; }) / info.cpu_usage.length;
        cpuHistory.push(avg);
        if (cpuHistory.length > MAX_POINTS) cpuHistory.shift();

        document.querySelectorAll('[data-module="cpu-chart"]').forEach(function(el) {
            var valEl = el.querySelector('[data-role="value"]');
            if (valEl) valEl.textContent = avg.toFixed(1) + '%';
            var chart = findCharts('cpu-chart');
            chart.forEach(function(c) { drawChart(c, cpuHistory, '#888'); });
        });

        document.querySelectorAll('[data-module="cpu-text"]').forEach(function(el) {
            var valEl = el.querySelector('[data-role="value"]');
            if (valEl) valEl.textContent = avg.toFixed(1) + '%';
            var bar = el.querySelector('[data-role="bar"]');
            if (bar) bar.style.width = avg.toFixed(1) + '%';
        });
    }
    var cpuInfoText = info.cpu_model + ' · ' + info.cpu_cores + ' cores';
    document.querySelectorAll('[data-module="cpu-chart"] [data-role="info"],.text-module[data-module="cpu-text"] [data-role="info"]').forEach(function(el) {
        el.textContent = cpuInfoText;
    });

    // --- GPU ---
    if (info.gpu_model) gpuModel = info.gpu_model;
    var gv = info.gpu_usage || 0;
    gpuHistory.push(gv);
    if (gpuHistory.length > MAX_POINTS) gpuHistory.shift();

    document.querySelectorAll('[data-module="gpu-chart"]').forEach(function(el) {
        var valEl = el.querySelector('[data-role="value"]');
        if (valEl) valEl.textContent = Math.round(gv) + '%';
        var gpuCharts = findCharts('gpu-chart');
        gpuCharts.forEach(function(c) { drawChart(c, gpuHistory, '#888'); });
    });

    document.querySelectorAll('[data-module="gpu-text"]').forEach(function(el) {
        var valEl = el.querySelector('[data-role="value"]');
        if (valEl) valEl.textContent = Math.round(gv) + '%';
        var bar = el.querySelector('[data-role="bar"]');
        if (bar) bar.style.width = Math.round(gv) + '%';
    });

    document.querySelectorAll('[data-module="gpu-chart"] [data-role="info"],.text-module[data-module="gpu-text"] [data-role="info"]').forEach(function(el) {
        el.textContent = gpuModel;
    });

    // --- Memory ---
    if (info.memory_total > 0) {
        var pct = (info.memory_used / info.memory_total * 100);
        memHistory.push(pct);
        if (memHistory.length > MAX_POINTS) memHistory.shift();

        // BUG FIX 3: mem-chart shows GB instead of %
        document.querySelectorAll('[data-module="mem-chart"]').forEach(function(el) {
            var valEl = el.querySelector('[data-role="value"]');
            if (valEl) valEl.textContent = fmtGB(info.memory_used) + '/' + fmtGB(info.memory_total) + 'GB';
            var memCharts = findCharts('mem-chart');
            memCharts.forEach(function(c) { drawChart(c, memHistory, '#888'); });
        });
        document.querySelectorAll('[data-module="mem-chart"] [data-role="info"]').forEach(function(el) {
            el.textContent = fmtGB(info.memory_free) + 'GB free';
        });

        // Memory text
        document.querySelectorAll('[data-module="mem-text"]').forEach(function(el) {
            var valEl = el.querySelector('[data-role="value"]');
            if (valEl) valEl.textContent = fmtGB(info.memory_used) + ' / ' + fmtGB(info.memory_total) + ' GB';
            var bar = el.querySelector('[data-role="bar"]');
            if (bar) bar.style.width = pct.toFixed(1) + '%';
            var infoEl = el.querySelector('[data-role="info"]');
            if (infoEl) infoEl.textContent = pct.toFixed(1) + '% used · ' + fmtGB(info.memory_free) + ' GB free';
        });
    }

    // --- Disk (multi-disk support) ---
    // 存在缺磁盘名的模块且数据可用 → 若处于共享默认布局需先派生当前源副本（自动分配只落当前源）
    if (info.disk_list && info.disk_list.length) {
        if (!settings.panelSlots) syncPanelSlotsAlias();
        var diskNeedFork = false;
        for (var si0 = 0; si0 < 4 && !diskNeedFork; si0++) {
            var mm0 = settings.panelSlots[si0].modules;
            for (var mi0 = 0; mi0 < mm0.length; mi0++) {
                if (mm0[mi0].split(':')[0] === 'disk-text' && mm0[mi0].indexOf(':') < 0) {
                    diskNeedFork = true; break;
                }
            }
        }
        if (diskNeedFork) mutableLayout();
    }
    // Iterate by slot+index to handle duplicate modules correctly
    for (var si = 0; si < 4; si++) {
        var sMods = settings.panelSlots[si].modules;
        var slotEl = (si === 0) ? document.getElementById('slot-scroll-0') : document.querySelector('[data-slot="' + si + '"]');
        if (!slotEl) continue;
        for (var mi = 0; mi < sMods.length; mi++) {
            var moduleId = sMods[mi];
            if (moduleId.split(':')[0] !== 'disk-text') continue;
            var el = slotEl.querySelector('[data-idx="' + mi + '"]');
            if (!el) continue;
            var diskName = moduleId.split(':')[1] || '';
            if (info.disk_list?.length) {
                // If no disk name set, auto-assign first disk and persist
                if (!diskName) {
                    diskName = info.disk_list[0].name;
                    settings.panelSlots[si].modules[mi] = 'disk-text:' + diskName;
                    saveSettings();
                }
                var disk = info.disk_list.find(function(d) { return d.name === diskName; });
                if (!disk) {
                    var missEl = el.querySelector('[data-role="info"]');
                    if (missEl) missEl.textContent = diskName + ' · 该设备不可用';
                    continue;
                }
                var diskPct = disk.total > 0 ? (disk.used / disk.total * 100).toFixed(1) : '0';
                var valEl = el.querySelector('[data-role="value"]');
                if (valEl) valEl.textContent = fmtGB(disk.used) + ' / ' + fmtGB(disk.total) + ' GB';
                var bar = el.querySelector('[data-role="bar"]');
                if (bar) bar.style.width = diskPct + '%';
                var infoEl = el.querySelector('[data-role="info"]');
                if (infoEl) infoEl.textContent = disk.name + ' · ' + diskPct + '% used';
            } else if (info.disk_total > 0) {
                var diskPct = (info.disk_used / info.disk_total * 100).toFixed(1);
                var valEl = el.querySelector('[data-role="value"]');
                if (valEl) valEl.textContent = fmtGB(info.disk_used) + ' / ' + fmtGB(info.disk_total) + ' GB';
                var bar = el.querySelector('[data-role="bar"]');
                if (bar) bar.style.width = diskPct + '%';
                var infoEl = el.querySelector('[data-role="info"]');
                if (infoEl) infoEl.textContent = info.disk_name + ' · ' + diskPct + '% used';
            }
        }
    }

    // --- Network (per-interface) ---
    // ifaceList already populated above

    // Update per-interface net-chart modules
    document.querySelectorAll('[data-module^="net-chart:"]').forEach(function(el) {
        var moduleId = el.getAttribute('data-module');
        var ifaceName = moduleId.split(':')[1];
        var iface = ifaceList.find(function(i) { return i.name === ifaceName; }) || { upload: 0, download: 0, display: ifaceName };

        // Per-interface history
        if (!netHistoryMap[ifaceName]) netHistoryMap[ifaceName] = { up: [], dn: [] };
        var hist = netHistoryMap[ifaceName];
        hist.up.push(iface.upload || 0);
        hist.dn.push(iface.download || 0);
        if (hist.up.length > MAX_POINTS) hist.up.shift();
        if (hist.dn.length > MAX_POINTS) hist.dn.shift();

        var chart = null;
        var slotEl = el.closest('.slot-box');
        var slotIdx = slotEl ? slotEl.getAttribute('data-slot') : '';
        if (slotIdx !== '') chart = chartInstances[slotIdx + ':' + moduleId];
        if (chart) drawNetChart(chart, hist.up, hist.dn);

        // Speed display in title value
        var valEl = el.querySelector('[data-role="value"]');
        if (valEl) {
            var dv = fmtBytesUnit(iface.download);
            var uv = fmtBytesUnit(iface.upload);
            valEl.textContent = '↓' + dv[0] + dv[1] + '/s ↑' + uv[0] + uv[1] + '/s';
        }
        // Info shows interface name
        var infoEl = el.querySelector('[data-role="info"]');
        if (infoEl) infoEl.textContent = iface.display + ' (' + iface.name + ')';
    });

    // Update per-interface net-text modules
    document.querySelectorAll('[data-module^="net-text:"]').forEach(function(el) {
        var moduleId = el.getAttribute('data-module');
        var ifaceName = moduleId.split(':')[1];
        var iface = ifaceList.find(function(i) { return i.name === ifaceName; }) || { upload: 0, download: 0, display: ifaceName };

        var upEl = el.querySelector('.ns-up');
        var dnEl = el.querySelector('.ns-dn');
        if (upEl) { var uv = fmtBytesUnit(iface.upload); upEl.textContent = uv[0] + ' ' + uv[1] + '/s'; }
        if (dnEl) { var dv = fmtBytesUnit(iface.download); dnEl.textContent = dv[0] + ' ' + dv[1] + '/s'; }

        // Update interface name display
        var ifaceEl = el.querySelector('[data-role="iface-name"]');
        if (ifaceEl) ifaceEl.textContent = iface.display + ' (' + iface.name + ')';
    });
}
