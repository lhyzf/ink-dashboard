// 画布整体缩放
const DESIGN_WIDTH = 1280;
const DESIGN_HEIGHT = 720;

function scaleCanvas() {
    const canvas = document.getElementById('canvas');
    if (!canvas) return;
    
    const scaleX = window.innerWidth / DESIGN_WIDTH;
    const scaleY = window.innerHeight / DESIGN_HEIGHT;
    const scale = Math.min(scaleX, scaleY);
    
    canvas.style.transform = `scale(${scale})`;
}

scaleCanvas();
window.addEventListener('resize', scaleCanvas);

// 时间
const weekdays = ['星期日', '星期一', '星期二', '星期三', '星期四', '星期五', '星期六'];
function padZero(n) { return String(n).padStart(2, '0'); }

function updateTime() {
    const now = new Date();
    document.getElementById('time').textContent = 
        `${padZero(now.getHours())}:${padZero(now.getMinutes())}:${padZero(now.getSeconds())}`;
    document.getElementById('date').textContent = 
        `${now.getFullYear()}-${padZero(now.getMonth() + 1)}-${padZero(now.getDate())}`;
    document.getElementById('weekday').textContent = weekdays[now.getDay()];
}

// 折线图
const MAX_POINTS = 60;
const cpuData = [];
const gpuData = [];

function drawChart(canvasId, data, color = '#000') {
    const canvas = document.getElementById(canvasId);
    if (!canvas) return;
    
    // 设置canvas实际尺寸
    const rect = canvas.getBoundingClientRect();
    canvas.width = rect.width * 2;
    canvas.height = rect.height * 2;
    
    const ctx = canvas.getContext('2d');
    ctx.scale(2, 2);
    
    const w = rect.width;
    const h = rect.height;
    const pad = 4;
    
    ctx.clearRect(0, 0, w, h);
    
    if (data.length < 2) return;
    
    const max = Math.max(...data, 50);
    
    // 网格
    ctx.strokeStyle = '#e0e0e0';
    ctx.lineWidth = 1;
    for (let i = 0; i <= 4; i++) {
        const y = pad + (h - 2 * pad) * i / 4;
        ctx.beginPath();
        ctx.moveTo(pad, y);
        ctx.lineTo(w - pad, y);
        ctx.stroke();
    }
    
    // 折线
    const step = (w - 2 * pad) / (MAX_POINTS - 1);
    const start = w - 2 * pad - (data.length - 1) * step;
    
    ctx.strokeStyle = color;
    ctx.lineWidth = 2;
    ctx.lineJoin = 'round';
    ctx.beginPath();
    
    data.forEach((v, i) => {
        const x = start + i * step;
        const y = pad + (h - 2 * pad) * (1 - v / max);
        i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y);
    });
    ctx.stroke();
    
    // 填充
    ctx.globalAlpha = 0.15;
    ctx.fillStyle = color;
    ctx.lineTo(w - pad, h - pad);
    ctx.lineTo(start, h - pad);
    ctx.closePath();
    ctx.fill();
    ctx.globalAlpha = 1;
}

// 格式化
function fmtBytes(b) {
    if (b === 0) return '0 B';
    const k = 1024, u = ['B','KB','MB','GB'];
    const i = Math.floor(Math.log(b) / Math.log(k));
    return (b / Math.pow(k, i)).toFixed(1) + ' ' + u[i];
}

function fmtGB(b) {
    return b === 0 ? '0' : (b / 1073741824).toFixed(1);
}

// 系统信息
async function updateInfo() {
    try {
        if (!window.__TAURI__?.core) return;
        
        const info = await window.__TAURI__.core.invoke('get_system_info');
        
        // CPU
        if (info.cpu_usage?.length) {
            const avg = info.cpu_usage.reduce((a, b) => a + b) / info.cpu_usage.length;
            cpuData.push(avg);
            if (cpuData.length > MAX_POINTS) cpuData.shift();
            document.getElementById('cpu-value').textContent = avg.toFixed(1) + '%';
            drawChart('cpu-chart', cpuData, '#000');
        }
        document.getElementById('cpu-info').textContent = 
            `${info.cpu_model} (${info.cpu_cores} cores)`;
        
        // GPU (模拟)
        gpuData.push(Math.random() * 30 + 5);
        if (gpuData.length > MAX_POINTS) gpuData.shift();
        document.getElementById('gpu-value').textContent = 
            Math.round(gpuData[gpuData.length - 1]) + '%';
        drawChart('gpu-chart', gpuData, '#333');
        document.getElementById('gpu-info').textContent = info.gpu_model || 'GPU';
        
        // 磁盘
        if (info.disk_total > 0) {
            const pct = (info.disk_used / info.disk_total * 100).toFixed(1);
            document.getElementById('disk-usage').textContent = 
                `${fmtGB(info.disk_used)} / ${fmtGB(info.disk_total)} GB`;
            document.getElementById('disk-bar').style.width = pct + '%';
        }
        document.getElementById('disk-name').textContent = info.disk_name;
        
        // 网络
        document.getElementById('net-up').textContent = fmtBytes(info.network_up) + '/s';
        document.getElementById('net-down').textContent = fmtBytes(info.network_down) + '/s';
        
    } catch (e) {
        console.error(e);
    }
}

// 启动
setInterval(updateTime, 1000);
updateTime();
setInterval(updateInfo, 1000);
setTimeout(updateInfo, 500);
