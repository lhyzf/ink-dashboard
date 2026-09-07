// === 状态 ===
var gpuModel = '--';
var selectedIface = null;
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

// === 网络接口 ===
function getActiveName() {
    if (selectedIface) return selectedIface;
    if (ifaceList.length > 0) {
        var en = ifaceList.find(function(i) { return i.name.startsWith('en'); });
        return en ? en.name : ifaceList[0].name;
    }
    return '--';
}

function getActiveData() {
    var name = getActiveName();
    return ifaceList.find(function(i) { return i.name === name; }) || { upload: 0, download: 0 };
}

function updateNetDisplay() {
    var iface = getActiveData();
    var uvuu = fmtBytesUnit(iface.upload);
    var dvdu = fmtBytesUnit(iface.download);
    var active = ifaceList.find(function(i) { return i.name === getActiveName(); });
    var displayName = active ? active.display + ' (' + active.name + ')' : getActiveName();

    document.querySelectorAll('.net-speed-module').forEach(function(el) {
        var upEl = el.querySelector('.ns-up');
        var dnEl = el.querySelector('.ns-dn');
        var ifaceEl = el.querySelector('.ns-iface-name');
        if (upEl) upEl.textContent = uvuu[0] + ' ' + uvuu[1] + '/s';
        if (dnEl) dnEl.textContent = dvdu[0] + ' ' + dvdu[1] + '/s';
        if (ifaceEl) ifaceEl.textContent = displayName;
    });
}

function renderIfacePopup(popup) {
    popup.innerHTML = '';
    var activeName = getActiveName();
    ifaceList.forEach(function(iface) {
        var div = document.createElement('div');
        div.className = 'popup-item' + (iface.name === activeName ? ' active' : '');
        div.textContent = iface.display + ' (' + iface.name + ')';
        div.addEventListener('click', function(e) {
            e.stopPropagation();
            selectedIface = iface.name;
            popup.classList.remove('open');
            updateNetDisplay();
        });
        popup.appendChild(div);
    });
}

document.addEventListener('click', function() {
    document.querySelectorAll('.popup').forEach(function(p) { p.classList.remove('open'); });
});

// === Module system ===
var MODULE_DEFS = {
    'cpu-chart':  { type: 'chart', title: 'CPU', item: 'cpu' },
    'gpu-chart':  { type: 'chart', title: 'GPU', item: 'gpu' },
    'mem-chart':  { type: 'chart', title: 'MEMORY', item: 'mem' },
    'net-chart':  { type: 'chart', title: 'NETWORK', item: 'net' },
    'cpu-text':   { type: 'text', title: 'CPU', item: 'cpu' },
    'gpu-text':   { type: 'text', title: 'GPU', item: 'gpu' },
    'mem-text':   { type: 'text', title: 'MEMORY', item: 'mem' },
    'disk-text':  { type: 'text', title: 'DISK', item: 'disk', needsDisk: true },
    'net-text':   { type: 'text', title: 'NETWORK', item: 'net' },
};

var CHART_ITEMS = ['cpu', 'gpu', 'mem', 'net'];
var TEXT_ITEMS = ['cpu', 'gpu', 'mem', 'disk', 'net'];

// BUG FIX 1: net-chart now shows speed display and interface selector above the canvas
function createChartModule(moduleId) {
    var def = MODULE_DEFS[moduleId];
    var wrapper = document.createElement('div');
    wrapper.className = 'chart-module';
    wrapper.setAttribute('data-module', moduleId);

    if (moduleId === 'net-chart') {
        wrapper.innerHTML =
            '<div class="box-title" style="padding:16px 18px 0">NETWORK <span class="box-value" data-role="value">--</span></div>' +
            '<div class="net-chart-speed">' +
                '<div class="up"><span class="label">↑ UP</span><span class="ns-up">0 KB/s</span></div>' +
                '<div class="down"><span class="label">↓ DN</span><span class="ns-dn">0 KB/s</span></div>' +
                '<div class="selector ns-iface" style="margin-top:0;margin-left:auto">' +
                    '<span class="ns-iface-name">--</span>' +
                    '<div class="popup" data-role="iface-popup"></div>' +
                '</div>' +
            '</div>' +
            '<canvas class="chart-canvas" data-role="canvas"></canvas>' +
            '<div class="box-info" data-role="info" style="padding:0 18px 12px">--</div>';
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
        wrapper.innerHTML +=
            '<div class="box-title">DISK</div>' +
            '<div class="box-value" data-role="value">-- / -- GB</div>' +
            '<div class="bar-track"><div class="bar-fill" data-role="bar"></div></div>' +
            '<div class="box-info" data-role="info">--</div>';
    } else if (baseId === 'net-text') {
        wrapper.classList.add('net-speed-module');
        wrapper.innerHTML +=
            '<div class="box-title">NETWORK</div>' +
            '<div class="net-speed-display">' +
                '<div class="up"><span class="label">↑ UP</span><span class="ns-up">0 KB/s</span></div>' +
                '<div class="down"><span class="label">↓ DN</span><span class="ns-dn">0 KB/s</span></div>' +
            '</div>' +
            '<div class="selector ns-iface">' +
                '<span class="ns-iface-name">--</span>' +
                '<div class="popup" data-role="iface-popup"></div>' +
            '</div>';
    }

    return wrapper;
}

function createCompactModule(moduleId, slotIdx) {
    return createTextModule(moduleId, slotIdx);
}

function renderSlot(slotIndex) {
    var config = settings.panelSlots[slotIndex];
    var slotEl = document.getElementById('slot-' + slotIndex);
    if (!slotEl) return;

    if (slotIndex === 0) {
        var sourceRow = slotEl.querySelector('.source-row');
        slotEl.innerHTML = '';
        if (sourceRow) slotEl.appendChild(sourceRow);

        slotEl.classList.add('slot-text');
        slotEl.classList.remove('slot-chart');

        config.modules.forEach(function(moduleId) {
            var el = createTextModule(moduleId, slotIndex);
            slotEl.appendChild(el);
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

    // BUG FIX 2: use openPopup for fixed positioning (no clip by overflow)
    slotEl.querySelectorAll('.ns-iface').forEach(function(sel) {
        sel.addEventListener('click', function(e) {
            e.stopPropagation();
            var popup = sel.querySelector('[data-role="iface-popup"]');
            renderIfacePopup(popup);
            openPopup(popup, sel);
        });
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
    netUpHistory.length = 0;
    netDnHistory.length = 0;
    gpuModel = '--';
    selectedIface = null;
    ifaceList = [];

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
    openPopup(dom.sourcePopup, dom.sourceSelector);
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

    // --- Network ---
    if (info.network_list?.length) {
        ifaceList = info.network_list;
        if (selectedIface && !ifaceList.find(function(i) { return i.name === selectedIface; })) {
            selectedIface = null;
        }
    }
    updateNetDisplay();

    var iface2 = getActiveData();
    netUpHistory.push(iface2.upload || 0);
    netDnHistory.push(iface2.download || 0);
    if (netUpHistory.length > MAX_POINTS) netUpHistory.shift();
    if (netDnHistory.length > MAX_POINTS) netDnHistory.shift();

    // BUG FIX 4: net-chart speed + interface name update
    document.querySelectorAll('[data-module="net-chart"]').forEach(function(el) {
        var chart = chartInstances['net-chart'];
        if (chart) drawNetChart(chart, netUpHistory, netDnHistory);
        var iface = getActiveData();
        var upEl = el.querySelector('.ns-up');
        var dnEl = el.querySelector('.ns-dn');
        var ifaceEl = el.querySelector('.ns-iface-name');
        if (upEl) { var uv = fmtBytesUnit(iface.upload); upEl.textContent = uv[0]+' '+uv[1]+'/s'; }
        if (dnEl) { var dv = fmtBytesUnit(iface.download); dnEl.textContent = dv[0]+' '+dv[1]+'/s'; }
        if (ifaceEl) { var a = ifaceList.find(function(i) { return i.name === getActiveName(); }); ifaceEl.textContent = a ? a.display+' ('+a.name+')' : getActiveName(); }
    });
}
