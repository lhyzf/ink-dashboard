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

// === 数据源管理 ===
const sources = [{ name: '本地', url: null }]; // url=null 表示本地 Tauri 事件
let activeSourceIdx = 0;
let remoteTimer = null;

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
    sourceIndicator: $('source-indicator'),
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
function renderSourcePopup() {
    const popup = dom.sourcePopup;
    popup.innerHTML = '';
    sources.forEach((src, i) => {
        const div = document.createElement('div');
        div.className = 'popup-item' + (i === activeSourceIdx ? ' active' : '');
        div.textContent = src.name;
        div.addEventListener('click', (e) => {
            e.stopPropagation();
            switchSource(i);
            popup.classList.remove('open');
        });
        popup.appendChild(div);
    });
    // "添加远程源" 选项
    const addDiv = document.createElement('div');
    addDiv.className = 'popup-item add-source';
    addDiv.textContent = '+ 添加远程采集端...';
    addDiv.addEventListener('click', (e) => {
        e.stopPropagation();
        popup.classList.remove('open');
        addRemoteSource();
    });
    popup.appendChild(addDiv);
}

function switchSource(idx) {
    activeSourceIdx = idx;
    const src = sources[idx];
    dom.sourceName.textContent = src.name;
    dom.sourceDot.className = 'dot' + (src.url ? ' remote' : '');

    // 停止旧的远程轮询
    if (remoteTimer) {
        clearInterval(remoteTimer);
        remoteTimer = null;
    }

    // 清空历史
    cpuHistory.length = 0;
    gpuHistory.length = 0;
    gpuModel = '--';
    selectedIface = null;
    ifaceList = [];

    if (src.url) {
        // 远程模式：HTTP 轮询
        startRemotePolling(src.url);
    }
    // 本地模式不需要特殊处理，Tauri 事件监听已在运行
}

function startRemotePolling(url) {
    const poll = async () => {
        try {
            const resp = await fetch(url + '/api/info');
            if (!resp.ok) return;
            const info = await resp.json();
            updateUI(info);
        } catch (e) {
            // 连接失败，静默重试
        }
    };
    poll();
    remoteTimer = setInterval(poll, 1000);
}

function addRemoteSource() {
    const url = prompt('输入采集端地址（如 http://192.168.1.100:8420）');
    if (!url) return;
    // 验证连接
    fetch(url + '/api/info')
        .then(r => r.json())
        .then(() => {
            const name = new URL(url).hostname;
            sources.push({ name, url });
            switchSource(sources.length - 1);
        })
        .catch(() => alert('无法连接到 ' + url));
}

// 定位弹窗到指示器下方
function positionSourcePopup() {
    const rect = dom.sourceIndicator.getBoundingClientRect();
    dom.sourcePopup.style.left = rect.left + 'px';
    dom.sourcePopup.style.top = (rect.bottom + 4) + 'px';
    dom.sourcePopup.style.minWidth = rect.width + 'px';
}

dom.sourceIndicator.addEventListener('click', (e) => {
    e.stopPropagation();
    positionSourcePopup();
    renderSourcePopup();
    dom.sourcePopup.classList.toggle('open');
});

// 点击外部关闭所有弹窗
document.addEventListener('click', () => {
    dom.netPopup.classList.remove('open');
    dom.sourcePopup.classList.remove('open');
});

// === 更新 UI ===
function updateUI(info) {
    if (info.cpu_usage?.length) {
        const avg = info.cpu_usage.reduce((a, b) => a + b) / info.cpu_usage.length;
        cpuHistory.push(avg);
        if (cpuHistory.length > MAX_POINTS) cpuHistory.shift();
        dom.cpuV.textContent = avg.toFixed(1) + '%';
        drawChart(cpuCtx, cpuHistory, '#000');
    }
    dom.cpuI.textContent = info.cpu_model + ' · ' + info.cpu_cores + ' cores';

    if (info.gpu_model) gpuModel = info.gpu_model;
    const gv = info.gpu_usage || 0;
    gpuHistory.push(gv);
    if (gpuHistory.length > MAX_POINTS) gpuHistory.shift();
    dom.gpuV.textContent = Math.round(gv) + '%';
    drawChart(gpuCtx, gpuHistory, '#444');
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
    }
    updateNetDisplay();
}

// === 启动：本地 Tauri 事件 ===
(async () => {
    try {
        const { listen } = window.__TAURI__.event;
        await listen('sys-info', (event) => {
            // 只在本地模式下更新
            if (!sources[activeSourceIdx].url) {
                updateUI(event.payload);
            }
        });
    } catch (e) {
        dom.cpuI.textContent = '事件监听失败: ' + (e.message || e);
    }
})();
