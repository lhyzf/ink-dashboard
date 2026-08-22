// === 设置（必须在最前面声明，供 applyScale 等函数使用） ===
var settings = {
    defaultScreen: 'screen-dashboard',
    animType: 'stripe',
    animConfig: {
        stripe: { duration: 800, barWidth: 400, stripeRepeats: 4 },
        flicker: { duration: 800, cycles: 4 },
    },
    schedule: [],
    scheduleEnabled: false,
    displayRatioW: 16,
    displayRatioH: 9,
    peakRanges: [
        { start: '09:00', end: '12:00' },
        { start: '14:00', end: '18:00' },
    ],
};

// === 画布缩放 ===
const DW = 1280, DH = 720;
const canvasEl = document.getElementById('canvas');

function applyScale() {
    const rw = settings.displayRatioW || 16;
    const rh = settings.displayRatioH || 9;
    const actualRatio = rw / rh;
    const designRatio = DW / DH;
    const hx = actualRatio / designRatio;

    // 渲染分辨率：1280*hx × 720（如18:9→1440×720）
    canvasEl.style.width = (DW * hx) + 'px';
    canvasEl.style.height = DH + 'px';

    // CSS 自定义属性：面板位置按渲染分辨率布局
    document.documentElement.style.setProperty('--hx', hx);

    // scaleX(1/hx) 压回 16:9，scale(s) 适配窗口
    const s = Math.min(window.innerWidth / DW, window.innerHeight / DH);
    canvasEl.style.transform = `translate(-50%, -50%) scale(${s}) scaleX(${1 / hx})`;
}
applyScale();
window.addEventListener('resize', applyScale);

// === 时间（两个屏幕共享） ===
const WEEKDAYS = ['星期日','星期一','星期二','星期三','星期四','星期五','星期六'];
const pad2 = n => String(n).padStart(2, '0');

// DeepSeek 峰谷时段（北京时间 UTC+8，2026-08-17 起生效）
// 默认峰时: 09:00-12:00, 14:00-18:00，可通过 settings.peakRanges 配置
function isPeakTime() {
    const now = new Date();
    // 周六、周日全天谷时
    const day = now.getDay();
    if (day === 0 || day === 6) return false;
    const mins = now.getHours() * 60 + now.getMinutes();
    const ranges = settings.peakRanges || [
        { start: '09:00', end: '12:00' },
        { start: '14:00', end: '18:00' },
    ];
    for (const r of ranges) {
        const [sh, sm] = r.start.split(':').map(Number);
        const [eh, em] = r.end.split(':').map(Number);
        if (mins >= sh * 60 + sm && mins < eh * 60 + em) return true;
    }
    return false;
}

function updatePeakValley() {
    const text = isPeakTime() ? '峰' : '谷';
    const el1 = document.getElementById('peak-valley');
    const el2 = document.getElementById('clock-peak-valley');
    if (el1) el1.textContent = text;
    if (el2) el2.textContent = text;
}

function updateTime() {
    const d = new Date();
    const timeStr = `${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`;
    const dateStr = `${d.getFullYear()}-${pad2(d.getMonth()+1)}-${pad2(d.getDate())}`;
    const weekStr = WEEKDAYS[d.getDay()];

    // 屏幕1：仪表盘
    document.getElementById('time').textContent = timeStr;
    document.getElementById('date').textContent = dateStr;
    document.getElementById('weekday').textContent = weekStr;

    // 屏幕2：纯时钟
    document.getElementById('clock-time').textContent = timeStr;
    document.getElementById('clock-date').textContent = dateStr;
    document.getElementById('clock-weekday').textContent = weekStr;

    // 峰谷显示
    updatePeakValley();
}
setInterval(updateTime, 1000);
updateTime();

// === 屏幕管理 ===
const SCREENS = [
    { id: 'screen-dashboard', name: '仪表盘' },
    { id: 'screen-clock', name: '时钟' },
];

let currentScreenIndex = 0;
let isTransitioning = false;

function getScreenEl(id) {
    return document.getElementById(id);
}

function getCurrentScreenId() {
    return SCREENS[currentScreenIndex].id;
}

// === 屏幕切换动画 ===
let animDuration = 800; // 从 settings.animConfig 读取

function switchScreen(targetIndex) {
    if (targetIndex === currentScreenIndex || isTransitioning) return;
    if (settings.animType === 'flicker') {
        switchScreenFlicker(targetIndex);
        return;
    }
    switchScreenStripe(targetIndex);
}

// --- 条纹动画（从左往右划过，清除墨水屏残影） ---
function switchScreenStripe(targetIndex) {
    isTransitioning = true;

    const bar = document.getElementById('transition-bar');
    const fromScreen = getScreenEl(SCREENS[currentScreenIndex].id);
    const toScreen = getScreenEl(SCREENS[targetIndex].id);
    const barWidth = settings.animConfig.stripe.barWidth;

    toScreen.style.display = 'block';
    toScreen.style.visibility = 'hidden';
    const canvasW = parseFloat(canvasEl.style.width) || DW;
    toScreen.style.clipPath = `inset(0 ${canvasW + barWidth}px 0 0)`;
    fromScreen.style.clipPath = 'inset(0 0 0 0)';

    bar.style.display = 'block';
    bar.style.left = -barWidth + 'px';
    bar.style.width = barWidth + 'px';
    // 动态设置条纹：每条宽度 = barWidth / (2 * stripeRepeats)
    const repeats = settings.animConfig.stripe.stripeRepeats;
    const stripeW = barWidth / (2 * repeats);
    bar.style.background = `repeating-linear-gradient(to right, #fff 0px, #fff ${stripeW}px, #000 ${stripeW}px, #000 ${stripeW * 2}px)`;

    requestAnimationFrame(() => {
        toScreen.style.visibility = 'visible';
        const startTime = performance.now();
        const totalDist = canvasW + barWidth;
        const dur = settings.animConfig.stripe.duration;

        function animate(now) {
            const elapsed = now - startTime;
            const progress = Math.min(elapsed / dur, 1);
            const barX = progress * totalDist - barWidth;

            bar.style.left = barX + 'px';
            toScreen.style.clipPath = `inset(0 ${totalDist - barX - barWidth}px 0 0)`;
            fromScreen.style.clipPath = `inset(0 0 0 ${barX + barWidth}px)`;

            if (progress < 1) {
                requestAnimationFrame(animate);
            } else {
                bar.style.display = 'none';
                toScreen.style.clipPath = '';
                toScreen.style.visibility = '';
                toScreen.classList.add('active');
                fromScreen.style.clipPath = '';
                fromScreen.style.display = 'none';
                fromScreen.classList.remove('active');
                currentScreenIndex = targetIndex;
                isTransitioning = false;
                updateControlUI();
            }
        }

        requestAnimationFrame(animate);
    });
}

// --- 黑白闪烁动画（无过渡，先黑后白循环，清除墨水屏残影） ---
function switchScreenFlicker(targetIndex) {
    isTransitioning = true;

    const overlay = document.getElementById('flicker-overlay');
    const fromScreen = getScreenEl(SCREENS[currentScreenIndex].id);
    const toScreen = getScreenEl(SCREENS[targetIndex].id);

    const dur = settings.animConfig.flicker.duration;
    const cycles = settings.animConfig.flicker.cycles;
    // N次循环 = 2N个半周期（初始黑占1个，后续2N-1个setTimeout）
    const halfPeriod = dur / (2 * cycles);

    // 准备新屏幕
    toScreen.style.display = 'block';
    toScreen.style.visibility = 'hidden';

    // 显示覆盖层（初始黑色）
    overlay.style.display = 'block';
    overlay.style.background = '#000';

    // 隐藏老屏幕（新屏幕在覆盖层下方）
    fromScreen.style.display = 'none';
    fromScreen.classList.remove('active');

    toScreen.style.visibility = 'visible';
    toScreen.classList.add('active');

    // 构建闪烁序列：初始已黑(占1个半周期) → 白 → 黑 → ... → 白(末尾)
    // 共2N个半周期，第0个是初始黑（不需setTimeout），后续2N-1个
    let delay = halfPeriod;
    const steps = [];
    for (let i = 0; i < 2 * cycles - 1; i++) {
        steps.push({ bg: i % 2 === 0 ? '#fff' : '#000', delay: delay });
        delay += halfPeriod;
    }
    // 循环末尾已停在白色，无需额外步骤

    steps.forEach(step => {
        setTimeout(() => {
            overlay.style.background = step.bg;
        }, step.delay);
    });

    // cleanup：最终白帧结束后立即移除
    setTimeout(() => {
        overlay.style.display = 'none';
        currentScreenIndex = targetIndex;
        isTransitioning = false;
        updateControlUI();
    }, delay);
}

// === 折线图 ===
const CHART_H = 190, DPR = 2;
const MAX_POINTS = 60;
const cpuHistory = [];
const gpuHistory = [];

function initChart(cv) {
    // 使用 CSS 计算后的宽度（受 --hx 影响）
    const displayW = cv.getBoundingClientRect().width || 354;
    cv.width = displayW * DPR;
    cv.height = CHART_H * DPR;
    cv.style.height = CHART_H + 'px';
    const ctx = cv.getContext('2d');
    ctx.scale(DPR, DPR);
    return { ctx, w: displayW };
}
const cpuChart = initChart(document.getElementById('cpu-c'));
const gpuChart = initChart(document.getElementById('gpu-c'));

function drawChart(chart, data, color) {
    const w = chart.w, h = CHART_H, pt = 16, pb = 6, pl = 6, pr = 6;
    const ctx = chart.ctx;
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
let activeSourceName = '本地';
let lastDataTime = Date.now();

function dotColor(ts) {
    const age = (Date.now() - ts) / 1000;
    if (age <= 5) return '#4caf50';
    return '#ff9800';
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
    offlineOverlay: $('offline-overlay'),
    offlineDeviceName: $('offline-device-name'),
    offlineTime: $('offline-time'),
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
    activeSourceName = name;
    dom.sourceName.textContent = name;
    lastDataTime = Date.now();
    dom.sourceDot.style.background = dotColor(lastDataTime);

    cpuHistory.length = 0;
    gpuHistory.length = 0;
    gpuModel = '--';
    selectedIface = null;
    ifaceList = [];

    if (window.__TAURI__?.core) {
        await window.__TAURI__.core.invoke('set_active_source', { sourceId: id });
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
    
    // 隐藏离线提示
    dom.offlineOverlay.classList.remove('visible');

    if (info.cpu_usage?.length) {
        const avg = info.cpu_usage.reduce((a, b) => a + b) / info.cpu_usage.length;
        cpuHistory.push(avg);
        if (cpuHistory.length > MAX_POINTS) cpuHistory.shift();
        dom.cpuV.textContent = avg.toFixed(1) + '%';
        drawChart(cpuChart, cpuHistory, '#888');
    }
    dom.cpuI.textContent = info.cpu_model + ' · ' + info.cpu_cores + ' cores';

    if (info.gpu_model) gpuModel = info.gpu_model;
    const gv = info.gpu_usage || 0;
    gpuHistory.push(gv);
    if (gpuHistory.length > MAX_POINTS) gpuHistory.shift();
    dom.gpuV.textContent = Math.round(gv) + '%';
    drawChart(gpuChart, gpuHistory, '#888');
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

// === 离线检测定时器 ===
const OFFLINE_THRESHOLD = 10; // 10秒
setInterval(() => {
    const now = Date.now();
    const elapsed = (now - lastDataTime) / 1000;
    
    if (elapsed >= OFFLINE_THRESHOLD) {
        // 显示离线提示
        dom.offlineDeviceName.textContent = activeSourceName;
        dom.offlineTime.textContent = `已离线 ${Math.floor(elapsed)} 秒`;
        dom.offlineOverlay.classList.add('visible');
    } else {
        // 隐藏离线提示
        dom.offlineOverlay.classList.remove('visible');
    }
}, 1000);

// === 全屏切换 (F11) ===
document.addEventListener('keydown', async (e) => {
    if (e.key === 'F11') {
        e.preventDefault();
        if (window.__TAURI__?.window) {
            try {
                const win = window.__TAURI__.window.getCurrentWindow();
                const isFull = await win.isFullscreen();
                await win.setFullscreen(!isFull);
            } catch (e) {
                console.warn('全屏切换失败:', e);
            }
        }
    }
});

// === 控制层 ===
const controlOverlay = document.getElementById('control-overlay');

// 鼠标靠近底部 80px 时显示控制层
canvasEl.addEventListener('mousemove', (e) => {
    const rect = canvasEl.getBoundingClientRect();
    const y = e.clientY - rect.top;
    const canvasH = rect.height;
    if (y > canvasH - 80) {
        canvasEl.classList.add('control-peek');
    } else {
        canvasEl.classList.remove('control-peek');
    }
});

canvasEl.addEventListener('mouseleave', () => {
    canvasEl.classList.remove('control-peek');
});

// 阻止控制层内的点击冒泡到 document（避免关 popup）
controlOverlay.addEventListener('click', (e) => {
    e.stopPropagation();
});

// 渲染屏幕切换按钮
function renderScreenBtns() {
    const container = document.getElementById('screen-btns');
    container.innerHTML = '';
    SCREENS.forEach((scr, i) => {
        const btn = document.createElement('button');
        btn.className = 'screen-btn' + (i === currentScreenIndex ? ' active' : '');
        btn.textContent = scr.name;
        btn.addEventListener('click', () => {
            switchScreen(i);
        });
        container.appendChild(btn);
    });
}

// 渲染默认屏幕下拉
function renderDefaultScreenSelect() {
    const sel = document.getElementById('default-screen-select');
    sel.innerHTML = '';
    SCREENS.forEach((scr, i) => {
        const opt = document.createElement('option');
        opt.value = scr.id;
        opt.textContent = scr.name;
        if (scr.id === settings.defaultScreen) opt.selected = true;
        sel.appendChild(opt);
    });
    sel.onchange = () => {
        settings.defaultScreen = sel.value;
        saveSettings();
    };
}

// 渲染动画类型选择
function renderAnimType() {
    const sel = document.getElementById('anim-type');
    if (!sel) return;
    sel.innerHTML = '';
    const types = [
        { value: 'stripe', label: '条纹' },
        { value: 'flicker', label: '闪烁' },
    ];
    types.forEach(t => {
        const opt = document.createElement('option');
        opt.value = t.value;
        opt.textContent = t.label;
        if (t.value === settings.animType) opt.selected = true;
        sel.appendChild(opt);
    });
    sel.onchange = () => {
        settings.animType = sel.value;
        saveSettings();
        renderAnimTypeUI();
    };
    renderAnimTypeUI();
}

// 根据动画类型显示/隐藏对应的设置控件
function renderAnimTypeUI() {
    const isStripe = settings.animType === 'stripe';
    const stripeWrap = document.getElementById('anim-duration-wrap');
    const flickerWrap = document.getElementById('anim-flicker-wrap');
    if (stripeWrap) stripeWrap.style.display = isStripe ? '' : 'none';
    if (flickerWrap) flickerWrap.style.display = isStripe ? 'none' : '';

    if (isStripe) {
        const input = document.getElementById('anim-duration');
        const bwInput = document.getElementById('stripe-bar-width');
        if (input) {
            input.value = settings.animConfig.stripe.duration;
            input.onchange = () => {
                const v = parseInt(input.value, 10);
                if (v >= 100) {
                    settings.animConfig.stripe.duration = v;
                    animDuration = v;
                    saveSettings();
                }
            };
        }
        if (bwInput) {
            bwInput.value = settings.animConfig.stripe.barWidth;
            bwInput.onchange = () => {
                const v = parseInt(bwInput.value, 10);
                if (v >= 50) {
                    settings.animConfig.stripe.barWidth = v;
                    saveSettings();
                }
            };
        }
        const repInput = document.getElementById('stripe-repeats');
        if (repInput) {
            repInput.value = settings.animConfig.stripe.stripeRepeats;
            repInput.onchange = () => {
                const v = parseInt(repInput.value, 10);
                if (v >= 1) {
                    settings.animConfig.stripe.stripeRepeats = v;
                    saveSettings();
                }
            };
        }
    } else {
        const durInput = document.getElementById('flicker-duration');
        const cycInput = document.getElementById('flicker-cycles');
        if (durInput) {
            durInput.value = settings.animConfig.flicker.duration;
            durInput.onchange = () => {
                const v = parseInt(durInput.value, 10);
                if (v >= 100) {
                    settings.animConfig.flicker.duration = v;
                    saveSettings();
                }
            };
        }
        if (cycInput) {
            cycInput.value = settings.animConfig.flicker.cycles;
            cycInput.onchange = () => {
                const v = parseInt(cycInput.value, 10);
                if (v >= 1) {
                    settings.animConfig.flicker.cycles = v;
                    saveSettings();
                }
            };
        }
    }
}

// 渲染显示比例设置
function renderDisplayRatio() {
    const inputW = document.getElementById('ratio-w');
    const inputH = document.getElementById('ratio-h');
    inputW.value = settings.displayRatioW || 16;
    inputH.value = settings.displayRatioH || 9;
    const onChange = () => {
        const w = parseInt(inputW.value, 10);
        const h = parseInt(inputH.value, 10);
        if (w > 0 && h > 0) {
            settings.displayRatioW = w;
            settings.displayRatioH = h;
            saveSettings();
            applyScale();
        }
    };
    inputW.onchange = onChange;
    inputH.onchange = onChange;
}

// 渲染峰时时段设置
function renderPeakRanges() {
    const container = document.getElementById('peak-list');
    container.innerHTML = '';
    settings.peakRanges.forEach((item, idx) => {
        const div = document.createElement('div');
        div.className = 'peak-item';

        const startInput = document.createElement('input');
        startInput.type = 'time';
        startInput.value = item.start;
        startInput.onchange = () => {
            settings.peakRanges[idx].start = startInput.value;
            saveSettings();
        };

        const sep = document.createElement('span');
        sep.textContent = '→';
        sep.style.color = '#999';
        sep.style.fontSize = '11px';

        const endInput = document.createElement('input');
        endInput.type = 'time';
        endInput.value = item.end;
        endInput.onchange = () => {
            settings.peakRanges[idx].end = endInput.value;
            saveSettings();
        };

        const removeBtn = document.createElement('span');
        removeBtn.className = 'remove-btn';
        removeBtn.textContent = '×';
        removeBtn.addEventListener('click', () => {
            settings.peakRanges.splice(idx, 1);
            saveSettings();
            renderPeakRanges();
        });

        div.appendChild(startInput);
        div.appendChild(sep);
        div.appendChild(endInput);
        div.appendChild(removeBtn);
        container.appendChild(div);
    });
}

// 更新控制层 UI
function updateControlUI() {
    renderScreenBtns();
    renderDefaultScreenSelect();
    renderAnimType();
    renderDisplayRatio();
    renderPeakRanges();
    renderScheduleList();
}

// === 定时切换（时间段制） ===
// schedule 格式: [{ screen: 'screen-clock', start: '22:00', end: '08:00' }, ...]
// 未匹配的时间段显示默认屏幕

function parseTime(str) {
    // "HH:MM" -> { h, m }
    const [h, m] = str.split(':').map(Number);
    return { h: h || 0, m: m || 0 };
}

function timeToMinutes(t) {
    return t.h * 60 + t.m;
}

function isTimeInRange(now, start, end) {
    const nowMin = now.h * 60 + now.m;
    const startMin = timeToMinutes(start);
    const endMin = timeToMinutes(end);

    if (startMin <= endMin) {
        // 同日范围：09:00-17:00
        return nowMin >= startMin && nowMin < endMin;
    } else {
        // 跨午夜：22:00-08:00
        return nowMin >= startMin || nowMin < endMin;
    }
}

function getScreenForCurrentTime() {
    if (!settings.scheduleEnabled || settings.schedule.length === 0) {
        return settings.defaultScreen;
    }
    const now = new Date();
    const nowTime = { h: now.getHours(), m: now.getMinutes() };

    for (const item of settings.schedule) {
        if (isTimeInRange(nowTime, parseTime(item.start), parseTime(item.end))) {
            return item.screen;
        }
    }
    return settings.defaultScreen;
}

let scheduleCheckTimer = null;
let lastScheduleMinute = -1;

function startScheduleChecker() {
    if (scheduleCheckTimer) {
        clearInterval(scheduleCheckTimer);
        scheduleCheckTimer = null;
    }
    lastScheduleMinute = -1;
    if (!settings.scheduleEnabled || settings.schedule.length === 0) return;

    // 每秒检查，精确到分钟
    scheduleCheckTimer = setInterval(() => {
        const now = new Date();
        const currentMinute = now.getHours() * 60 + now.getMinutes();
        // 仅在分钟变化时检查
        if (currentMinute !== lastScheduleMinute) {
            lastScheduleMinute = currentMinute;
            checkAndSwitchBySchedule();
        }
    }, 1000);

    // 启动时立即检查一次
    checkAndSwitchBySchedule();
}

function checkAndSwitchBySchedule() {
    const targetScreenId = getScreenForCurrentTime();
    const targetIdx = SCREENS.findIndex(s => s.id === targetScreenId);
    if (targetIdx >= 0 && targetIdx !== currentScreenIndex && !isTransitioning) {
        switchScreen(targetIdx);
    }
}

function renderScheduleList() {
    const container = document.getElementById('schedule-list');
    container.innerHTML = '';
    settings.schedule.forEach((item, idx) => {
        const div = document.createElement('div');
        div.className = 'schedule-item';

        // 屏幕选择
        const sel = document.createElement('select');
        SCREENS.forEach(scr => {
            const opt = document.createElement('option');
            opt.value = scr.id;
            opt.textContent = scr.name;
            if (scr.id === item.screen) opt.selected = true;
            sel.appendChild(opt);
        });
        sel.onchange = () => {
            settings.schedule[idx].screen = sel.value;
            saveSettings();
            startScheduleChecker();
        };

        // 开始时间
        const startInput = document.createElement('input');
        startInput.type = 'time';
        startInput.value = item.start;
        startInput.title = '开始时间';
        startInput.onchange = () => {
            settings.schedule[idx].start = startInput.value;
            saveSettings();
            startScheduleChecker();
        };

        const sep = document.createElement('span');
        sep.textContent = '→';
        sep.style.color = '#999';
        sep.style.fontSize = '11px';

        // 结束时间
        const endInput = document.createElement('input');
        endInput.type = 'time';
        endInput.value = item.end;
        endInput.title = '结束时间';
        endInput.onchange = () => {
            settings.schedule[idx].end = endInput.value;
            saveSettings();
            startScheduleChecker();
        };

        const removeBtn = document.createElement('span');
        removeBtn.className = 'remove-btn';
        removeBtn.textContent = '×';
        removeBtn.addEventListener('click', () => {
            settings.schedule.splice(idx, 1);
            saveSettings();
            renderScheduleList();
            startScheduleChecker();
        });

        div.appendChild(sel);
        div.appendChild(startInput);
        div.appendChild(sep);
        div.appendChild(endInput);
        div.appendChild(removeBtn);
        container.appendChild(div);
    });

    // 启用复选框
    const checkbox = document.getElementById('schedule-enabled');
    checkbox.checked = settings.scheduleEnabled;
    checkbox.onchange = () => {
        settings.scheduleEnabled = checkbox.checked;
        saveSettings();
        startScheduleChecker();
    };
}

// 添加定时项
document.getElementById('add-schedule-btn').addEventListener('click', () => {
    settings.schedule.push({
        screen: SCREENS[1].id,   // 默认选时钟
        start: '22:00',
        end: '08:00'
    });
    saveSettings();
    renderScheduleList();
    startScheduleChecker();
});

document.getElementById('add-peak-btn').addEventListener('click', () => {
    settings.peakRanges.push({ start: '09:00', end: '12:00' });
    saveSettings();
    renderPeakRanges();
});

// === 设置持久化 ===
async function loadSettings() {
    if (!window.__TAURI__?.core) return;
    try {
        const raw = await window.__TAURI__.core.invoke('load_settings');
        if (raw) {
            const data = JSON.parse(raw);
            // 兼容旧格式：animDuration → animConfig.stripe.duration
            if (data.animDuration && !data.animConfig) {
                data.animConfig = {
                    stripe: { duration: data.animDuration, barWidth: 400, stripeRepeats: 4 },
                    flicker: { duration: 800, cycles: 4 },
                };
                delete data.animDuration;
            }
            if (!data.animType) data.animType = 'stripe';
            if (!data.animConfig) {
                data.animConfig = {
                    stripe: { duration: 800, barWidth: 400, stripeRepeats: 4 },
                    flicker: { duration: 800, cycles: 4 },
                };
            }
            // 补全可能缺失的字段
            if (data.animConfig.stripe) {
                if (!data.animConfig.stripe.barWidth) data.animConfig.stripe.barWidth = 400;
                if (!data.animConfig.stripe.stripeRepeats) data.animConfig.stripe.stripeRepeats = 4;
            }
            settings = { ...settings, ...data };
            animDuration = settings.animConfig.stripe.duration;
        }
    } catch (e) {
        console.warn('加载设置失败:', e);
    }
}

async function saveSettings() {
    if (!window.__TAURI__?.core) return;
    try {
        await window.__TAURI__.core.invoke('save_settings', { settings: JSON.stringify(settings) });
    } catch (e) {
        console.warn('保存设置失败:', e);
    }
}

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

    // 加载设置
    await loadSettings();

    // 切换到默认屏幕
    const defaultIdx = SCREENS.findIndex(s => s.id === settings.defaultScreen);
    if (defaultIdx > 0) {
        const screen = getScreenEl(SCREENS[defaultIdx].id);
        getScreenEl(SCREENS[0].id).classList.remove('active');
        screen.classList.add('active');
        currentScreenIndex = defaultIdx;
    }

    animDuration = settings.animConfig.stripe.duration;
    applyScale();
    updateControlUI();
    startScheduleChecker();
})();
