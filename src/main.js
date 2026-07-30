// === 画布缩放 ===
const DW = 1280, DH = 720;
const canvasEl = document.getElementById('canvas');

function applyScale() {
    const s = Math.min(window.innerWidth / DW, window.innerHeight / DH);
    canvasEl.style.transform = `translate(-50%, -50%) scale(${s})`;
}
applyScale();
window.addEventListener('resize', applyScale);

// === 时间 ===
const WEEKDAYS = ['星期日','星期一','星期二','星期三','星期四','星期五','星期六'];
const pad2 = n => String(n).padStart(2, '0');

function updateTime() {
    const d = new Date();
    document.getElementById('time').textContent = `${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`;
    document.getElementById('date').textContent = `${d.getFullYear()}-${pad2(d.getMonth()+1)}-${pad2(d.getDate())}`;
    document.getElementById('weekday').textContent = WEEKDAYS[d.getDay()];
}
setInterval(updateTime, 1000);
updateTime();

// === 折线图 ===
const CHART_W = 354, CHART_H = 190, DPR = 2;
const MAX_POINTS = 60;
const cpuHistory = [];
const gpuHistory = [];

function initChart(cv) {
    cv.width = CHART_W * DPR;
    cv.height = CHART_H * DPR;
    cv.style.width = CHART_W + 'px';
    cv.style.height = CHART_H + 'px';
    const ctx = cv.getContext('2d');
    ctx.scale(DPR, DPR);
    return ctx;
}
const cpuCtx = initChart(document.getElementById('cpu-c'));
const gpuCtx = initChart(document.getElementById('gpu-c'));

function drawChart(ctx, data, color) {
    const w = CHART_W, h = CHART_H, pt = 16, pb = 6, pl = 6, pr = 6;
    const mx = 100;
    ctx.clearRect(0, 0, w, h);
    if (data.length < 2) return;

    ctx.strokeStyle = '#e0e0e0'; ctx.lineWidth = 1;
    for (let i = 0; i <= 4; i++) {
        const y = pt + (h - pt - pb) * i / 4;
        ctx.beginPath(); ctx.moveTo(pl, y); ctx.lineTo(w - pr, y); ctx.stroke();
    }
    ctx.fillStyle = '#bbb'; ctx.font = '10px monospace'; ctx.textAlign = 'right';
    for (let i = 0; i <= 4; i++) {
        const y = pt + (h - pt - pb) * i / 4;
        ctx.fillText(Math.round(mx * (1 - i/4)) + '%', w - pr - 2, y - 3);
    }

    const step = (w - pl - pr) / (MAX_POINTS - 1);
    const sx = w - pl - pr - (data.length - 1) * step;
    ctx.strokeStyle = color; ctx.lineWidth = 2.5; ctx.lineJoin = 'round';
    ctx.beginPath();
    data.forEach((v, i) => {
        const x = sx + i * step;
        const y = pt + (h - pt - pb) * (1 - v / mx);
        i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y);
    });
    ctx.stroke();

    ctx.globalAlpha = 0.1; ctx.fillStyle = color;
    ctx.lineTo(w - pr, h - pb); ctx.lineTo(sx, h - pb); ctx.closePath(); ctx.fill();
    ctx.globalAlpha = 1;
}

// === 格式化 ===
function fmtGB(b) { return b ? (b / 1073741824).toFixed(1) : '0'; }
function fmtBytesUnit(b) {
    if (!b) return ['0', 'KB'];
    const kb = b / 1024;
    if (kb < 1024) return [kb.toFixed(1), 'KB'];
    const mb = kb / 1024;
    if (mb < 1024) return [mb.toFixed(1), 'MB'];
    return [(mb / 1024).toFixed(1), 'GB'];
}

// === 状态 ===
let gpuModel = '--';
let selectedIface = null;
let ifaceList = [];
let activeSourceId = '__local__';
let lastDataTime = Date.now(); // 上次收到数据的时间戳

function dotColor(ts) {
    // ts: 毫秒时间戳，返回颜色
    const age = (Date.now() - ts) / 1000;
    if (age <= 5) return '#4caf50';   // 绿色：5s内有数据
    return '#ff9800';                 // 橙色：超过5s无数据
}

// === DOM 缓存 ===
const $ = id => document.getElementById(id);
const dom = {
    cpuV: $('cpu-v'), cpuI: $('cpu-i'),
    gpuV: $('gpu-v'), gpuI: $('gpu-i'),
    memV: $('mem-v'), memB: $('mem-b'), memI: $('mem-i'),
    diskV: $('disk-v'), diskB: $('disk-b'), diskN: $('disk-n'),
    netUp: $('net-up'), netDn: $('net-dn'),
    netIface: $('net-iface'), netIfaceName: $('net-iface-name'),
    netPopup: $('net-popup'),
    sourceSelector: $('source-selector'),
    sourceDot: $('source-dot'),
    sourceName: $('source-name'),
    sourcePopup: $('source-popup'),
};

// === 网络接口选择器 ===
function getActiveName() {
    if (selectedIface) return selectedIface;
    if (ifaceList.length > 0) {
        const en = ifaceList.find(i => i.name.startsWith('en'));
        return en ? en.name : ifaceList[0].name;
    }
    return '--';
}

function getActiveData() {
    const name = getActiveName();
    return ifaceList.find(i => i.name === name) || { upload: 0, download: 0 };
}

function updateNetDisplay() {
    const iface = getActiveData();
    const [uv, uu] = fmtBytesUnit(iface.upload);
    const [dv, du] = fmtBytesUnit(iface.download);
    dom.netUp.textContent = uv + ' ' + uu + '/s';
    dom.netDn.textContent = dv + ' ' + du + '/s';
    const active = ifaceList.find(i => i.name === getActiveName());
    dom.netIfaceName.textContent = active ? active.display + ' (' + active.name + ')' : getActiveName();
}

function renderIfacePopup() {
    const popup = dom.netPopup;
    popup.innerHTML = '';
    const activeName = getActiveName();
    ifaceList.forEach(iface => {
        const div = document.createElement('div');
        div.className = 'popup-item' + (iface.name === activeName ? ' active' : '');
        div.textContent = iface.display + ' (' + iface.name + ')';
        div.addEventListener('click', (e) => {
            e.stopPropagation();
            selectedIface = iface.name;
            popup.classList.remove('open');
            updateNetDisplay();
        });
        popup.appendChild(div);
    });
}

dom.netIface.addEventListener('click', (e) => {
    e.stopPropagation();
    renderIfacePopup();
    dom.netPopup.classList.toggle('open');
});

// === 数据源切换 ===
async function refreshSourceList() {
    if (!window.__TAURI__?.core) return;
    try {
        const list = await window.__TAURI__.core.invoke('get_sources');
        renderSourcePopup(list);
    } catch (e) {}
}

function renderSourcePopup(list) {
    const popup = dom.sourcePopup;
    popup.innerHTML = '';
    const sorted = (list || []).slice().sort((a, b) => {
        if (a.id === '__local__') return -1;
        if (b.id === '__local__') return 1;
        return 0;
    });
    sorted.forEach((src, i) => {
        // 本地源之后、远程源之前插入分割线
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

async function switchSource(id, name) {
    activeSourceId = id;
    dom.sourceName.textContent = name;
    lastDataTime = Date.now();
    dom.sourceDot.style.background = dotColor(lastDataTime);

    // 清空图表历史
    cpuHistory.length = 0;
    gpuHistory.length = 0;
    gpuModel = '--';
    selectedIface = null;
    ifaceList = [];

    if (window.__TAURI__?.core) {
        await window.__TAURI__.core.invoke('set_active_source', { sourceId: id });
        // 立即获取该源的最新数据
        const info = await window.__TAURI__.core.invoke('get_source_info', { sourceId: id });
        if (info) updateUI(info);
    }
}

dom.sourceSelector.addEventListener('click', (e) => {
    e.stopPropagation();
    refreshSourceList();
    dom.sourcePopup.classList.toggle('open');
});

document.addEventListener('click', () => {
    dom.netPopup.classList.remove('open');
    dom.sourcePopup.classList.remove('open');
});

// === 更新 UI ===
function updateUI(info) {
    lastDataTime = Date.now();
    dom.sourceDot.style.background = dotColor(lastDataTime);

    if (info.cpu_usage?.length) {
        const avg = info.cpu_usage.reduce((a, b) => a + b) / info.cpu_usage.length;
        cpuHistory.push(avg);
        if (cpuHistory.length > MAX_POINTS) cpuHistory.shift();
        dom.cpuV.textContent = avg.toFixed(1) + '%';
        drawChart(cpuCtx, cpuHistory, '#888');
    }
    dom.cpuI.textContent = info.cpu_model + ' · ' + info.cpu_cores + ' cores';

    if (info.gpu_model) gpuModel = info.gpu_model;
    const gv = info.gpu_usage || 0;
    gpuHistory.push(gv);
    if (gpuHistory.length > MAX_POINTS) gpuHistory.shift();
    dom.gpuV.textContent = Math.round(gv) + '%';
    drawChart(gpuCtx, gpuHistory, '#888');
    dom.gpuI.textContent = gpuModel;

    if (info.memory_total > 0) {
        const pct = (info.memory_used / info.memory_total * 100).toFixed(1);
        dom.memV.textContent = fmtGB(info.memory_used) + ' / ' + fmtGB(info.memory_total) + ' GB';
        dom.memB.style.width = pct + '%';
        dom.memI.textContent = pct + '% used · ' + fmtGB(info.memory_free) + ' GB free';
    }

    if (info.disk_total > 0) {
        const pct = (info.disk_used / info.disk_total * 100).toFixed(1);
        dom.diskV.textContent = fmtGB(info.disk_used) + ' / ' + fmtGB(info.disk_total) + ' GB';
        dom.diskB.style.width = pct + '%';
        dom.diskN.textContent = info.disk_name + ' · ' + pct + '% used';
    }

    if (info.network_list?.length) {
        ifaceList = info.network_list;
        // 验证当前选中接口是否在新列表中，不在则重置
        if (selectedIface && !ifaceList.find(i => i.name === selectedIface)) {
            selectedIface = null;
        }
    }
    updateNetDisplay();
}

// === 定期更新活跃源指示灯颜色 ===
setInterval(() => {
    dom.sourceDot.style.background = dotColor(lastDataTime);
}, 1000);

// === 启动 ===
(async () => {
    try {
        const { listen } = window.__TAURI__.event;
        await listen('sys-info', (event) => {
            updateUI(event.payload);
        });
    } catch (e) {
        dom.cpuI.textContent = '事件监听失败: ' + (e.message || e);
    }
})();
