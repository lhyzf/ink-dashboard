// 画布缩放逻辑：固定设计分辨率1280x720，根据窗口大小整体缩放
function scaleCanvas() {
    const canvas = document.getElementById('canvas');
    const DESIGN_WIDTH = 1280;
    const DESIGN_HEIGHT = 720;
    
    const windowWidth = window.innerWidth;
    const windowHeight = window.innerHeight;
    
    // 计算缩放比例，保持16:9比例
    const scaleX = windowWidth / DESIGN_WIDTH;
    const scaleY = windowHeight / DESIGN_HEIGHT;
    const scale = Math.min(scaleX, scaleY);
    
    canvas.style.transform = `scale(${scale})`;
    console.log(`Canvas scaled: ${scale.toFixed(3)} (window: ${windowWidth}x${windowHeight})`);
}

// 初始化缩放
scaleCanvas();
window.addEventListener('resize', scaleCanvas);

// 星期映射
const weekdays = ['星期日', '星期一', '星期二', '星期三', '星期四', '星期五', '星期六'];

// 格式化数字为两位数
function padZero(num) {
    return String(num).padStart(2, '0');
}

// 格式化日期时间
function updateDateTime() {
    const now = new Date();
    
    // 时间 HH:mm:ss
    const timeStr = `${padZero(now.getHours())}:${padZero(now.getMinutes())}:${padZero(now.getSeconds())}`;
    document.getElementById('time').textContent = timeStr;
    
    // 日期 yyyy-MM-dd
    const dateStr = `${now.getFullYear()}-${padZero(now.getMonth() + 1)}-${padZero(now.getDate())}`;
    document.getElementById('date').textContent = dateStr;
    
    // 星期
    document.getElementById('weekday').textContent = weekdays[now.getDay()];
}

// 格式化字节为可读格式
function formatBytes(bytes) {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i];
}

// 格式化 GB
function formatGB(bytes) {
    if (bytes === 0) return '0';
    return (bytes / (1024 * 1024 * 1024)).toFixed(1);
}

// 更新系统信息
async function updateSystemInfo() {
    try {
        // 检查 Tauri API 是否可用
        if (!window.__TAURI__) {
            console.log('window.__TAURI__ not available');
            return;
        }
        
        if (!window.__TAURI__.core) {
            console.log('window.__TAURI__.core not available');
            return;
        }
        
        if (typeof window.__TAURI__.core.invoke !== 'function') {
            console.log('window.__TAURI__.core.invoke is not a function');
            return;
        }
        
        console.log('Calling get_system_info...');
        
        // 调用 Tauri 后端
        const info = await window.__TAURI__.core.invoke('get_system_info');
        console.log('System info received:', info);
        
        // CPU
        if (info.cpu_usage && info.cpu_usage.length > 0) {
            const cpuAvg = info.cpu_usage.reduce((a, b) => a + b, 0) / info.cpu_usage.length;
            document.getElementById('cpu-usage').textContent = `${cpuAvg.toFixed(1)}%`;
            document.getElementById('cpu-bar').style.width = `${Math.min(cpuAvg, 100)}%`;
        }
        document.getElementById('cpu-detail').textContent = 
            `${info.cpu_model || 'Unknown'} (${info.cpu_cores || 0} cores)`;
        
        // GPU
        document.getElementById('gpu-usage').textContent = '--';
        document.getElementById('gpu-bar').style.width = '0%';
        document.getElementById('gpu-detail').textContent = info.gpu_model || 'Unknown GPU';
        
        // 磁盘
        if (info.disk_total > 0) {
            const diskUsedGB = formatGB(info.disk_used);
            const diskTotalGB = formatGB(info.disk_total);
            const diskPercent = (info.disk_used / info.disk_total * 100).toFixed(1);
            document.getElementById('disk-usage').textContent = `${diskUsedGB} / ${diskTotalGB} GB`;
            document.getElementById('disk-bar').style.width = `${diskPercent}%`;
        }
        document.getElementById('disk-detail').textContent = info.disk_name || 'Unknown';
        
        // 网络
        const netUp = formatBytes(info.network_up || 0);
        const netDown = formatBytes(info.network_down || 0);
        document.getElementById('net-speed').textContent = `↑${netUp} ↓${netDown}`;
        
    } catch (error) {
        console.error('Failed to get system info:', error);
    }
}

// 更新时间
setInterval(updateDateTime, 1000);
updateDateTime();

// 更新系统信息（每2秒）
setInterval(updateSystemInfo, 2000);

// 等待 Tauri API 就绪
window.addEventListener('load', () => {
    console.log('Window loaded, __TAURI__:', !!window.__TAURI__);
    setTimeout(updateSystemInfo, 500);
});

console.log('Ink Dashboard loaded!');
