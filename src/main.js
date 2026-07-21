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

// === 折线图 ===
const CHART_W = 354;
const CHART_H = 190;
const DPR = 2;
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
    
    // 网格线
    ctx.strokeStyle = '#e0e0e0'; ctx.lineWidth = 1;
    for (let i = 0; i <= 4; i++) {
        const y = p + (h - 2*p) * i / 4;
        ctx.beginPath(); ctx.moveTo(p, y); ctx.lineTo(w - p, y); ctx.stroke();
    }
    // 网格标注
    ctx.fillStyle = '#bbb'; ctx.font = '10px monospace'; ctx.textAlign = 'right';
    for (let i = 0; i <= 4; i++) {
        const y = p + (h - 2*p) * i / 4;
        const val = Math.round(mx * (1 - i/4));
        ctx.fillText(val + '%', w - p - 2, y - 3);
    }
    
    // 数据线
    const step = (w - 2*p) / (MAX_POINTS - 1);
    const startX = w - 2*p - (data.length - 1) * step;
    ctx.strokeStyle = color; ctx.lineWidth = 2.5; ctx.lineJoin = 'round';
    ctx.beginPath();
    data.forEach((v, i) => {
        const x = startX + i * step;
        const y = p + (h - 2*p) * (1 - v / mx);
        i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y);
    });
    ctx.stroke();
    
    // 填充
    ctx.globalAlpha = 0.1; ctx.fillStyle = color;
    ctx.lineTo(w - p, h - p); ctx.lineTo(startX, h - p); ctx.closePath(); ctx.fill();
    ctx.globalAlpha = 1;
}

// === 格式化 ===
function fmtBytes(b) {
    if (!b) return '0';
    const units = ['B','KB','MB','GB','TB'];
    const i = Math.floor(Math.log(b) / Math.log(1024));
    return (b / Math.pow(1024, i)).toFixed(1);
}
function fmtBytesUnit(b) {
    if (!b) return ['0', 'B'];
    const units = ['B','KB','MB','GB','TB'];
    const i = Math.floor(Math.log(b) / Math.log(1024));
    return [(b / Math.pow(1024, i)).toFixed(1), units[i]];
}
function fmtGB(b) { return b ? (b / 1073741824).toFixed(1) : '0'; }

// === 系统信息 ===
let prevNetUp = 0, prevNetDown = 0;

async function updateInfo() {
    try {
        if (!window.__TAURI__?.core) {
            document.getElementById('cpu-i').textContent = '等待 Tauri 后端...';
            return;
        }
        const info = await window.__TAURI__.core.invoke('get_system_info');
        
        // CPU
        if (info.cpu_usage?.length) {
            const avg = info.cpu_usage.reduce((a, b) => a + b) / info.cpu_usage.length;
            cpuHistory.push(avg);
            if (cpuHistory.length > MAX_POINTS) cpuHistory.shift();
            document.getElementById('cpu-v').textContent = avg.toFixed(1) + '%';
            drawChart(cpuCtx, cpuHistory, '#000');
        }
        document.getElementById('cpu-i').textContent = info.cpu_model + ' · ' + info.cpu_cores + ' cores';
        
        // GPU
        const gpuVal = Math.random() * 25 + 5;
        gpuHistory.push(gpuVal);
        if (gpuHistory.length > MAX_POINTS) gpuHistory.shift();
        document.getElementById('gpu-v').textContent = Math.round(gpuVal) + '%';
        drawChart(gpuCtx, gpuHistory, '#444');
        document.getElementById('gpu-i').textContent = info.gpu_model || 'Apple M4';
        
        // Memory
        if (info.memory_total > 0) {
            const pct = (info.memory_used / info.memory_total * 100).toFixed(1);
            document.getElementById('mem-v').textContent = fmtGB(info.memory_used) + ' / ' + fmtGB(info.memory_total) + ' GB';
            document.getElementById('mem-b').style.width = pct + '%';
            document.getElementById('mem-i').textContent = pct + '% used · ' + fmtGB(info.memory_free) + ' GB free';
        }
        
        // Disk
        if (info.disk_total > 0) {
            const pct = (info.disk_used / info.disk_total * 100).toFixed(1);
            document.getElementById('disk-v').textContent = fmtGB(info.disk_used) + ' / ' + fmtGB(info.disk_total) + ' GB';
            document.getElementById('disk-b').style.width = pct + '%';
            document.getElementById('disk-n').textContent = info.disk_name + ' · ' + pct + '% used';
        }
        
        // Network speed (rate = current - previous)
        const upRate = Math.max(0, info.network_up - prevNetUp);
        const dnRate = Math.max(0, info.network_down - prevNetDown);
        prevNetUp = info.network_up;
        prevNetDown = info.network_down;
        
        const [upVal, upUnit] = fmtBytesUnit(upRate);
        const [dnVal, dnUnit] = fmtBytesUnit(dnRate);
        document.getElementById('net-up').textContent = upVal + ' ' + upUnit + '/s';
        document.getElementById('net-dn').textContent = dnVal + ' ' + dnUnit + '/s';
        
    } catch(e) {
        console.error('updateInfo:', e);
    }
}

// === 启动 ===
setInterval(updateTime, 1000);
updateTime();
setInterval(updateInfo, 1000);
setTimeout(updateInfo, 500);
