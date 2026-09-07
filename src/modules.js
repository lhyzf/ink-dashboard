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
    var def = MODULE_DEFS[moduleId];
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

    if (baseId === 'cpu-text') {
        wrapper.innerHTML +=
            '<div class="box-title">CPU</div>' +
            '<div class="box-value" data-role="value">0%</div>' +
            '<div class="bar-track"><div class="bar-fill" data-role="bar"></div></div>' +
            '<div class="box-info" data-role="info">--</div>';
    } else if (baseId === 'gpu-text') {
        wrapper.innerHTML +=
            '<div class="box-title">GPU</div>' +
            '<div class="box-value" data-role="value">--</div>' +
            '<div class="bar-track"><div class="bar-fill" data-role="bar"></div></div>' +
            '<div class="box-info" data-role="info">--</div>';
    } else if (baseId === 'mem-text') {
        wrapper.innerHTML +=
            '<div class="box-title">MEMORY</div>' +
            '<div class="box-value" data-role="value">-- / -- GB</div>' +
            '<div class="bar-track"><div class="bar-fill" data-role="bar"></div></div>' +
            '<div class="box-info" data-role="info">--</div>';
    } else if (baseId === 'disk-text') {
        var diskName = moduleId.split(':')[1] || '';
        wrapper.innerHTML +=
            '<div class="box-title">DISK <select class="module-selector" data-role="disk-sel"></select></div>' +
            '<div class="box-value" data-role="value">-- / -- GB</div>' +
            '<div class="bar-track"><div class="bar-fill" data-role="bar"></div></div>' +
            '<div class="box-info" data-role="info">--</div>';
        // Populate disk selector
        var diskSel = wrapper.querySelector('[data-role="disk-sel"]');
        var disks = cachedDiskList || [];
        disks.forEach(function(d) {
            var opt = document.createElement('option');
            opt.value = d.name;
            opt.textContent = d.name;
            if (d.name === diskName) opt.selected = true;
            diskSel.appendChild(opt);
        });
        diskSel.addEventListener('change', function() {
            var newId = 'disk-text:' + diskSel.value;
            var mods = settings.panelSlots[slotIdx].modules;
            var idx = mods.indexOf(moduleId);
            if (idx >= 0) mods[idx] = newId;
            moduleId = newId;
            wrapper.setAttribute('data-module', newId);
            saveSettings();
            renderSlotControls();
        });
    } else if (baseId === 'net-text') {
        var ifaceName = moduleId.split(':')[1] || '--';
        var ifaceInfo = ifaceList.find(function(i) { return i.name === ifaceName; });
        var displayName = ifaceInfo ? ifaceInfo.display + ' (' + ifaceInfo.name + ')' : ifaceName;
        wrapper.innerHTML +=
            '<div class="box-title">NETWORK <select class="module-selector" data-role="iface-sel"></select></div>' +
            '<div class="net-speed-display">' +
                '<div class="up"><span class="label">↑ UP</span><span class="ns-up">0 KB/s</span></div>' +
                '<div class="down"><span class="label">↓ DN</span><span class="ns-dn">0 KB/s</span></div>' +
            '</div>';
        // Populate interface selector
        var ifaceSel = wrapper.querySelector('[data-role="iface-sel"]');
        (ifaceList || []).forEach(function(iface) {
            var opt = document.createElement('option');
            opt.value = iface.name;
            opt.textContent = iface.display + ' (' + iface.name + ')';
            if (iface.name === ifaceName) opt.selected = true;
            ifaceSel.appendChild(opt);
        });
        ifaceSel.addEventListener('change', function() {
            var newId = 'net-text:' + ifaceSel.value;
            var mods = settings.panelSlots[slotIdx].modules;
            var idx = mods.indexOf(moduleId);
            if (idx >= 0) mods[idx] = newId;
            moduleId = newId;
            wrapper.setAttribute('data-module', newId);
            // Reset history for old interface
            saveSettings();
            renderSlotControls();
        });
    }

    return wrapper;
}

function createCompactModule(moduleId, slotIdx) {
    return createTextModule(moduleId, slotIdx);
}

function resolveNetModuleId(moduleId) {
    var baseId = moduleId.split(':')[0];
    if ((baseId === 'net-chart' || baseId === 'net-text') && !moduleId.includes(':')) {
        var defaultIface = ifaceList.length > 0 ? ifaceList[0].name : '';
        if (defaultIface) return baseId + ':' + defaultIface;
    }
    return moduleId;
}

function renderSlot(slotIndex) {
    var config = settings.panelSlots[slotIndex];
    var slotEl = document.getElementById('slot-' + slotIndex);
    if (!slotEl) return;

    // Fix net module IDs that lack interface suffix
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

        config.modules.forEach(function(moduleId) {
            var el = createTextModule(moduleId, slotIndex);
            scrollEl.appendChild(el);
        });
        return;
    }

    slotEl.innerHTML = '';

    var hasChart = config.modules.length === 1 && config.modules[0].split(':')[0].endsWith('-chart');
    slotEl.classList.toggle('slot-chart', hasChart);
    slotEl.classList.toggle('slot-text', !hasChart);

    config.modules.forEach(function(moduleId) {
        var def = MODULE_DEFS[moduleId.split(':')[0]];
        if (!def) return;

        if (def.type === 'chart') {
            var el = createChartModule(moduleId);
            slotEl.appendChild(el);
            var cv = el.querySelector('[data-role="canvas"]');
            if (cv) {
                chartInstances[moduleId] = initChart(cv);
            }
        } else {
            var el = createTextModule(moduleId, slotIndex);
            slotEl.appendChild(el);
        }
    });

}

function renderAllSlots() {
    for (var i = 0; i < 4; i++) {
        renderSlot(i);
    }
}

function reinitAllCharts() {
    document.querySelectorAll('.chart-module').forEach(function(el) {
        var moduleId = el.getAttribute('data-module');
        var cv = el.querySelector('[data-role="canvas"]');
        if (cv) {
            chartInstances[moduleId] = initChart(cv);
        }
    });
}

// === Slot settings ===
function addModuleToSlot(slotIdx, moduleId) {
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
        if (!slot.modules.includes(moduleId)) {
            slot.modules.push(moduleId);
        }
    }

    saveSettings();
    renderAllSlots();
    renderSlotControls();
}

function removeModuleFromSlot(slotIdx, moduleId) {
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

    cpuHistory.length = 0;
    gpuHistory.length = 0;
    memHistory.length = 0;
    netHistoryMap = {};
    gpuModel = '--';
    ifaceList = [];

    if (window.__TAURI__?.core) {
        await window.__TAURI__.core.invoke('set_active_source', { sourceId: id });
        var info = await window.__TAURI__.core.invoke('get_source_info', { sourceId: id });
        if (info) updateUI(info);
    }
    renderAllSlots();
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

    if (info.disk_list?.length) {
        cachedDiskList = info.disk_list;
    }

    // --- CPU ---
    if (info.cpu_usage?.length) {
        var avg = info.cpu_usage.reduce(function(a, b) { return a + b; }) / info.cpu_usage.length;
        cpuHistory.push(avg);
        if (cpuHistory.length > MAX_POINTS) cpuHistory.shift();

        document.querySelectorAll('[data-module="cpu-chart"]').forEach(function(el) {
            var valEl = el.querySelector('[data-role="value"]');
            if (valEl) valEl.textContent = avg.toFixed(1) + '%';
            var chart = chartInstances['cpu-chart'];
            if (chart) drawChart(chart, cpuHistory, '#888');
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
        var chart = chartInstances['gpu-chart'];
        if (chart) drawChart(chart, gpuHistory, '#888');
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
            var chart = chartInstances['mem-chart'];
            if (chart) drawChart(chart, memHistory, '#888');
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
    if (info.disk_list?.length) {
        document.querySelectorAll('[data-module^="disk-text"]').forEach(function(el) {
            var moduleId = el.getAttribute('data-module');
            var diskName = moduleId.split(':')[1] || '';
            var disk = info.disk_list.find(function(d) { return d.name === diskName; });
            if (!disk) return;
            var diskPct = disk.total > 0 ? (disk.used / disk.total * 100).toFixed(1) : '0';
            var valEl = el.querySelector('[data-role="value"]');
            if (valEl) valEl.textContent = fmtGB(disk.used) + ' / ' + fmtGB(disk.total) + ' GB';
            var bar = el.querySelector('[data-role="bar"]');
            if (bar) bar.style.width = diskPct + '%';
            var infoEl = el.querySelector('[data-role="info"]');
            if (infoEl) infoEl.textContent = disk.name + ' · ' + diskPct + '% used';
        });
    } else if (info.disk_total > 0) {
        var diskPct = (info.disk_used / info.disk_total * 100).toFixed(1);
        document.querySelectorAll('[data-module^="disk-text"]').forEach(function(el) {
            var valEl = el.querySelector('[data-role="value"]');
            if (valEl) valEl.textContent = fmtGB(info.disk_used) + ' / ' + fmtGB(info.disk_total) + ' GB';
            var bar = el.querySelector('[data-role="bar"]');
            if (bar) bar.style.width = diskPct + '%';
            var infoEl = el.querySelector('[data-role="info"]');
            if (infoEl) infoEl.textContent = info.disk_name + ' · ' + diskPct + '% used';
        });
    }

    // --- Network (per-interface) ---
    if (info.network_list?.length) {
        ifaceList = info.network_list;
    }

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

        var chart = chartInstances[moduleId];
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
