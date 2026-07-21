// 画布缩放
function scaleCanvas() {
    const canvas = document.getElementById('canvas');
    const DESIGN_WIDTH = 1280;
    const DESIGN_HEIGHT = 720;
    const scaleX = window.innerWidth / DESIGN_WIDTH;
    const scaleY = window.innerHeight / DESIGN_HEIGHT;
    const scale = Math.min(scaleX, scaleY);
    canvas.style.transform = `scale(${scale})`;
}

scaleCanvas();
window.addEventListener('resize', scaleCanvas);

// 星期
const weekdays = ['星期日', '星期一', '星期二', '星期三', '星期四', '星期五', '星期六'];
function padZero(num) { return String(num).padStart(2, '0'); }

// 更新时间
function updateDateTime() {
    const now = new Date();
    document.getElementById('time').textContent = 
        `${padZero(now.getHours())}:${padZero(now.getMinutes())}:${padZero(now.getSeconds())}`;
    document.getElementById('date').textContent = 
        `${now.getFullYear()}-${padZero(now.getMonth() + 1)}-${padZero(now.getDate())}`;
    document.getElementById('weekday').textContent = weekdays[now.getDay()];
}

// 格式化字节
function formatBytes(bytes) {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i];
}

function formatGB(bytes) {
    return bytes === 0 ? '0' : (bytes / (1024 * 1024 * 1024)).toFixed(1);
}

// 历史数据存储（最近60个点）
const cpuHistory = [];
const gpuHistory = [];
const MAX_HISTORY = 60;

// 绘制折线图
function drawLineChart(canvasId, data, color = '#000000') {
    const canvas = document.getElementById(canvasId);
    if (!canvas) return;
    
    const ctx = canvas.getContext('2d');
    const width = canvas.width;
    const height = canvas.height;
    const padding = 4;
    
    ctx.clearRect(0, 0, width, height);
    
    if (data.length < 2) return;
    
    // 计算最大值
    const maxVal = Math.max(...data, 100);
    const minVal = 0;
    const range = maxVal - minVal || 1;
    
    // 绘制网格线
    ctx.strokeStyle = '#e0e0e0';
    ctx.lineWidth = 1;
    for (let i = 0; i <= 4; i++) {
        const y = padding + (height - 2 * padding) * (i / 4);
        ctx.beginPath();
        ctx.moveTo(padding, y);
        ctx.lineTo(width - padding, y);
        ctx.stroke();
    }
    
    // 绘制折线
    ctx.strokeStyle = color;
    ctx.lineWidth = 2;
    ctx.lineJoin = 'round';
    ctx.beginPath();
    
    const stepX = (width - 2 * padding) / (MAX_HISTORY - 1);
    const startX = width - 2 * padding - (data.length - 1) * stepX;
    
    data.forEach((val, i) => {
        const x = startX + i * stepX;
        const y = padding + (height - 2 * padding) * (1 - (val - minVal) / range);
        if (i === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
    });
    ctx.stroke();
    
    // 绘制填充区域
    ctx.globalAlpha = 0.1;
    ctx.fillStyle = color;
    ctx.lineTo(width - padding, height - padding);
    ctx.lineTo(startX, height - padding);
    ctx.closePath();
    ctx.fill();
    ctx.globalAlpha = 1;
}

// 更新系统信息
async function updateSystemInfo() {
    try {
        if (!window.__TAURI__ || !window.__TAURI__.core) {
            return;
        }
        
        const info = await window.__TAURI__.core.invoke('get_system_info');
        
        // CPU
        if (info.cpu_usage && info.cpu_usage.length > 0) {
            const cpuAvg = info.cpu_usage.reduce((a, b) => a + b, 0) / info.cpu_usage.length;
            cpuHistory.push(cpuAvg);
            if (cpuHistory.length > MAX_HISTORY) cpuHistory.shift();
            
            document.getElementById('cpu-value').textContent = `${cpuAvg.toFixed(1)}%`;
            drawLineChart('cpu-chart', cpuHistory, '#000000');
        }
        document.getElementById('cpu-info').textContent = 
            `${info.cpu_model || 'Unknown'} (${info.cpu_cores || 0} cores)`;
        
        // GPU - 添加随机模拟数据用于演示
        const gpuSim = Math.random() * 30 + 5;
        gpuHistory.push(gpuSim);
        if (gpuHistory.length > MAX_HISTORY) gpuHistory.shift();
        document.getElementById('gpu-value').textContent = `${gpuSim.toFixed(0)}%`;
        drawLineChart('gpu-chart', gpuHistory, '#333333');
        document.getElementById('gpu-info').textContent = info.gpu_model || 'Unknown GPU';
        
        // 磁盘
        if (info.disk_total > 0) {
            const diskUsedGB = formatGB(info.disk_used);
            const diskTotalGB = formatGB(info.disk_total);
            const diskPercent = (info.disk_used / info.disk_total * 100).toFixed(1);
            document.getElementById('disk-usage').textContent = `${diskUsedGB} / ${diskTotalGB} GB`;
            document.getElementById('disk-bar').style.width = `${diskPercent}%`;
        }
        document.getElementById('disk-name').textContent = info.disk_name || 'Unknown';
        
        // 网络
        document.getElementById('net-up').textContent = formatBytes(info.network_up || 0) + '/s';
        document.getElementById('net-down').textContent = formatBytes(info.network_down || 0) + '/s';
        document.getElementById('net-name').textContent = 'Wi-Fi';
        
    } catch (error) {
        console.error('Failed to get system info:', error);
    }
}

// 初始化
setInterval(updateDateTime, 1000);
updateDateTime();

setInterval(updateSystemInfo, 1000);
setTimeout(updateSystemInfo, 500);
