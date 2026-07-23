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
    if (!b) return ['0', 'B'];
    const units = ['B','KB','MB','GB','TB'];
    const i = Math.floor(Math.log(b) / Math.log(1024));
    return [(b / Math.pow(1024, i)).toFixed(1), units[i]];
}

// === 状态 ===
let gpuModel = '--';
let prevNetUp = 0, prevNetDown = 0;
let selectedIface = null;  // null = 自动选第一个非 lo
let ifaceList = [];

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
};

// === 网络接口选择器 ===
function renderPopup() {
    const popup = dom.netPopup;
    popup.innerHTML = '';
    ifaceList.forEach(iface => {
        const div = document.createElement('div');
        div.className = 'net-popup-item' + (iface.name === getActiveName() ? ' active' : '');
        div.textContent = iface.name;
        div.addEventListener('click', (e) => {
            e.stopPropagation();
            selectedIface = iface.name;
            popup.classList.remove('open');
            updateNetDisplay();
        });
        popup.appendChild(div);
    });
}

function getActiveName() {
    if (selectedIface) return selectedIface;
    if (ifaceList.length > 0) {
        const nonLo = ifaceList.find(i => i.name !== 'lo0');
        return nonLo ? nonLo.name : ifaceList[0].name;
    }
    return '--';
}

function getActiveData() {
    const name = getActiveName();
    return ifaceList.find(i => i.name === name) || { total_up: 0, total_down: 0 };
}

function updateNetDisplay() {
    const iface = getActiveData();
    const upRate = Math.max(0, iface.total_up - prevNetUp);
    const dnRate = Math.max(0, iface.total_down - prevNetDown);
    prevNetUp = iface.total_up;
    prevNetDown = iface.total_down;
    const [uv, uu] = fmtBytesUnit(upRate);
    const [dv, du] = fmtBytesUnit(dnRate);
    dom.netUp.textContent = uv + ' ' + uu + '/s';
    dom.netDn.textContent = dv + ' ' + du + '/s';
    dom.netIfaceName.textContent = getActiveName();
}

// 点击切换弹窗
dom.netIface.addEventListener('click', (e) => {
    e.stopPropagation();
    renderPopup();
    dom.netPopup.classList.toggle('open');
});

// 点击外部关闭弹窗
document.addEventListener('click', () => {
    dom.netPopup.classList.remove('open');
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

    // 网络
    if (info.network_list?.length) {
        ifaceList = info.network_list;
    }
    updateNetDisplay();
}

// === 纯事件驱动 ===
(async () => {
    const { listen } = window.__TAURI__.event;
    await listen('sys-info', (event) => {
        updateUI(event.payload);
    });
})();
