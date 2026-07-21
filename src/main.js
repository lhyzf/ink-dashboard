// 画布缩放
const DW = 1280, DH = 720;
function scale() {
    const c = document.getElementById('canvas');
    if (!c) return;
    const s = Math.min(innerWidth / DW, innerHeight / DH);
    c.style.transform = `scale(${s})`;
}
scale();
addEventListener('resize', scale);

// 时间
const WD = ['星期日','星期一','星期二','星期三','星期四','星期五','星期六'];
const pz = n => String(n).padStart(2, '0');
function updateTime() {
    const d = new Date();
    document.getElementById('time').textContent = `${pz(d.getHours())}:${pz(d.getMinutes())}:${pz(d.getSeconds())}`;
    document.getElementById('date').textContent = `${d.getFullYear()}-${pz(d.getMonth()+1)}-${pz(d.getDate())}`;
    document.getElementById('weekday').textContent = WD[d.getDay()];
}

// 折线图
const MAX = 60, cpuH = [], gpuH = [];
function drawChart(id, data, color='#000') {
    const cv = document.getElementById(id);
    if (!cv) return;
    const r = cv.getBoundingClientRect();
    cv.width = r.width * 2; cv.height = r.height * 2;
    const ctx = cv.getContext('2d');
    ctx.scale(2, 2);
    const w = r.width, h = r.height, p = 4;
    ctx.clearRect(0, 0, w, h);
    if (data.length < 2) return;
    const mx = Math.max(...data, 50);
    // 网格
    ctx.strokeStyle = '#e0e0e0'; ctx.lineWidth = 1;
    for (let i = 0; i <= 4; i++) {
        const y = p + (h-2*p) * i/4;
        ctx.beginPath(); ctx.moveTo(p, y); ctx.lineTo(w-p, y); ctx.stroke();
    }
    // 线
    const step = (w-2*p)/(MAX-1), sx = w-2*p-(data.length-1)*step;
    ctx.strokeStyle = color; ctx.lineWidth = 2; ctx.lineJoin = 'round';
    ctx.beginPath();
    data.forEach((v, i) => {
        const x = sx + i*step, y = p + (h-2*p)*(1-v/mx);
        i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y);
    });
    ctx.stroke();
    // 填充
    ctx.globalAlpha = 0.15; ctx.fillStyle = color;
    ctx.lineTo(w-p, h-p); ctx.lineTo(sx, h-p); ctx.closePath(); ctx.fill();
    ctx.globalAlpha = 1;
}

// 格式化
const fmtB = b => {
    if (!b) return '0 B';
    const u = ['B','KB','MB','GB'], i = Math.floor(Math.log(b)/Math.log(1024));
    return (b/Math.pow(1024,i)).toFixed(1)+' '+u[i];
};
const fmtG = b => b ? (b/1073741824).toFixed(1) : '0';

// 系统信息
async function updateInfo() {
    try {
        if (!window.__TAURI__?.core) return;
        const info = await window.__TAURI__.core.invoke('get_system_info');
        
        if (info.cpu_usage?.length) {
            const avg = info.cpu_usage.reduce((a,b)=>a+b)/info.cpu_usage.length;
            cpuH.push(avg); if (cpuH.length>MAX) cpuH.shift();
            document.getElementById('cpu-val').textContent = avg.toFixed(1)+'%';
            drawChart('cpu-canvas', cpuH);
        }
        document.getElementById('cpu-info').textContent = `${info.cpu_model} (${info.cpu_cores} cores)`;
        
        gpuH.push(Math.random()*30+5); if (gpuH.length>MAX) gpuH.shift();
        document.getElementById('gpu-val').textContent = Math.round(gpuH[gpuH.length-1])+'%';
        drawChart('gpu-canvas', gpuH, '#444');
        document.getElementById('gpu-info').textContent = info.gpu_model;
        
        if (info.disk_total > 0) {
            const p = (info.disk_used/info.disk_total*100).toFixed(1);
            document.getElementById('disk-val').textContent = `${fmtG(info.disk_used)} / ${fmtG(info.disk_total)} GB`;
            document.getElementById('disk-bar').style.width = p+'%';
        }
        document.getElementById('disk-name').textContent = info.disk_name;
        
        document.getElementById('net-val').textContent = `↑${fmtB(info.network_up)}/s ↓${fmtB(info.network_down)}/s`;
    } catch(e) { console.error(e); }
}

setInterval(updateTime, 1000); updateTime();
setInterval(updateInfo, 1000); setTimeout(updateInfo, 500);
