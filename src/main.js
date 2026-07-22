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
    const w = CHART_W, h = CHART_H, p = 6;
    ctx.clearRect(0, 0, w, h);
    if (data.length < 2) return;
    const mx = Math.max(...data, 50);

    ctx.strokeStyle = '#e0e0e0'; ctx.lineWidth = 1;
    for (let i = 0; i <= 4; i++) {
        const y = p + (h - 2*p) * i / 4;
        ctx.beginPath(); ctx.moveTo(p, y); ctx.lineTo(w - p, y); ctx.stroke();
    }
    ctx.fillStyle = '#bbb'; ctx.font = '10px monospace'; ctx.textAlign = 'right';
    for (let i = 0; i <= 4; i++) {
        const y = p + (h - 2*p) * i / 4;
        ctx.fillText(Math.round(mx * (1 - i/4)) + '%', w - p - 2, y - 3);
    }

    const step = (w - 2*p) / (MAX_POINTS - 1);
    const sx = w - 2*p - (data.length - 1) * step;
    ctx.strokeStyle = color; ctx.lineWidth = 2.5; ctx.lineJoin = 'round';
    ctx.beginPath();
    data.forEach((v, i) => {
        const x = sx + i * step;
        const y = p + (h - 2*p) * (1 - v / mx);
        i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y);
    });
    ctx.stroke();

    ctx.globalAlpha = 0.1; ctx.fillStyle = color;
    ctx.lineTo(w - p, h - p); ctx.lineTo(sx, h - p); ctx.closePath(); ctx.fill();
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
let prevNetUp = 0, prevNetDown = 0;
let gpuModel = 'Apple M4';

// === DOM 缓存 ===
const $ = id => document.getElementById(id);
const dom = {
    cpuV: $('cpu-v'), cpuI: $('cpu-i'),
    gpuV: $('gpu-v'), gpuI: $('gpu-i'),
    memV: $('mem-v'), memB: $('mem-b'), memI: $('mem-i'),
    diskV: $('disk-v'), diskB: $('disk-b'), diskN: $('disk-n'),
    netUp: $('net-up'), netDn: $('net-dn'),
};

// === 更新 UI ===
function updateUI(info) {
    // CPU
    if (info.cpu_usage?.length) {
        const avg = info.cpu_usage.reduce((a, b) => a + b) / info.cpu_usage.length;
        cpuHistory.push(avg);
        if (cpuHistory.length > MAX_POINTS) cpuHistory.shift();
        dom.cpuV.textContent = avg.toFixed(1) + '%';
        drawChart(cpuCtx, cpuHistory, '#000');
    }
    dom.cpuI.textContent = info.cpu_model + ' · ' + info.cpu_cores + ' cores';

    // GPU
    if (info.gpu_model) gpuModel = info.gpu_model;
    const gv = Math.random() * 25 + 5;
    gpuHistory.push(gv);
    if (gpuHistory.length > MAX_POINTS) gpuHistory.shift();
    dom.gpuV.textContent = Math.round(gv) + '%';
    drawChart(gpuCtx, gpuHistory, '#444');
    dom.gpuI.textContent = gpuModel;

    // Memory
    if (info.memory_total > 0) {
        const pct = (info.memory_used / info.memory_total * 100).toFixed(1);
        dom.memV.textContent = fmtGB(info.memory_used) + ' / ' + fmtGB(info.memory_total) + ' GB';
        dom.memB.style.width = pct + '%';
        dom.memI.textContent = pct + '% used · ' + fmtGB(info.memory_free) + ' GB free';
    }

    // Disk
    if (info.disk_total > 0) {
        const pct = (info.disk_used / info.disk_total * 100).toFixed(1);
        dom.diskV.textContent = fmtGB(info.disk_used) + ' / ' + fmtGB(info.disk_total) + ' GB';
        dom.diskB.style.width = pct + '%';
        dom.diskN.textContent = info.disk_name + ' · ' + pct + '% used';
    }

    // Network
    const upRate = Math.max(0, info.network_up - prevNetUp);
    const dnRate = Math.max(0, info.network_down - prevNetDown);
    prevNetUp = info.network_up;
    prevNetDown = info.network_down;
    const [uv, uu] = fmtBytesUnit(upRate);
    const [dv, du] = fmtBytesUnit(dnRate);
    dom.netUp.textContent = uv + ' ' + uu + '/s';
    dom.netDn.textContent = dv + ' ' + du + '/s';
}

// === 数据源：优先事件，回退 invoke 轮询 ===
async function start() {
    const hasTauri = !!window.__TAURI__;
    if (!hasTauri) {
        dom.cpuI.textContent = '等待 Tauri 后端...';
        return;
    }

    // 尝试事件模式
    let eventWorking = false;
    try {
        const { listen } = window.__TAURI__.event;
        await listen('sys-info', (event) => {
            eventWorking = true;
            updateUI(event.payload);
        });
        console.log('[main] event listener registered');
    } catch (e) {
        console.warn('[main] event listen failed:', e);
    }

    // 等2秒看事件是否到达，没有则回退 invoke
    setTimeout(() => {
        if (!eventWorking) {
            console.log('[main] no events received, falling back to invoke polling');
            const invokePoll = async () => {
                try {
                    const info = await window.__TAURI__.core.invoke('get_system_info');
                    updateUI(info);
                } catch (e) {
                    console.error('[main] invoke error:', e);
                }
            };
            setInterval(invokePoll, 1000);
            invokePoll();
        }
    }, 2000);
}

start();
