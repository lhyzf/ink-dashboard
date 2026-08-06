// === 画布缩放 ===
const DW = 1280, DH = 720;
const canvasEl = document.getElementById('canvas');

function applyScale() {
    const s = Math.min(window.innerWidth / DW, window.innerHeight / DH);
    canvasEl.style.transform = `translate(-50%, -50%) scale(${s})`;
}
applyScale();
window.addEventListener('resize', applyScale);

// === 时间（两个屏幕共享） ===
const WEEKDAYS = ['星期日','星期一','星期二','星期三','星期四','星期五','星期六'];
const pad2 = n => String(n).padStart(2, '0');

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
let animDuration = 800;

function switchScreen(targetIndex, direction) {
    if (targetIndex === currentScreenIndex || isTransitioning) return;
    isTransitioning = true;

    const bar = document.getElementById('transition-bar');
    const fromScreen = getScreenEl(SCREENS[currentScreenIndex].id);
    const toScreen = getScreenEl(SCREENS[targetIndex].id);

    // 确定方向：默认从左往右，direction 可覆盖
    const dir = direction ?? 'forward';

    // 预备：新屏幕就位（不可见）
    toScreen.classList.add('active');

    const halfDuration = animDuration / 2;
    bar.style.display = 'block';
    bar.style.transition = 'none';

    if (dir === 'forward') {
        // 第一阶段：黑条从左扫到右
        bar.style.left = '0';
        bar.style.width = '0';
        requestAnimationFrame(() => {
            bar.style.transition = `width ${halfDuration}ms linear`;
            bar.style.width = '100%';
        });

        setTimeout(() => {
            // 黑条覆盖全屏，切换内容
            fromScreen.classList.remove('active');

            // 第二阶段：黑条从左缩回（露出新屏幕）
            bar.style.transition = 'none';
            bar.style.left = '0';
            bar.style.width = '100%';
            requestAnimationFrame(() => {
                bar.style.transition = `width ${halfDuration}ms linear`;
                bar.style.width = '0';
            });

            setTimeout(() => {
                bar.style.display = 'none';
                bar.style.width = '0';
                currentScreenIndex = targetIndex;
                isTransitioning = false;
                updateControlUI();
            }, halfDuration);
        }, halfDuration);
    } else {
        // 反向：黑条从右扫到左
        bar.style.right = '0';
        bar.style.left = 'auto';
        bar.style.width = '0';
        requestAnimationFrame(() => {
            bar.style.transition = `width ${halfDuration}ms linear`;
            bar.style.width = '100%';
        });

        setTimeout(() => {
            fromScreen.classList.remove('active');
            bar.style.transition = 'none';
            bar.style.width = '100%';
            requestAnimationFrame(() => {
                bar.style.transition = `width ${halfDuration}ms linear`;
                bar.style.width = '0';
            });

            setTimeout(() => {
                bar.style.display = 'none';
                bar.style.width = '0';
                bar.style.left = '0';
                bar.style.right = 'auto';
                currentScreenIndex = targetIndex;
                isTransitioning = false;
                updateControlUI();
            }, halfDuration);
        }, halfDuration);
    }
}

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
            const direction = i > currentScreenIndex ? 'forward' : 'backward';
            switchScreen(i, direction);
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

// 渲染动画时长
function renderAnimDuration() {
    const input = document.getElementById('anim-duration');
    input.value = settings.animDuration;
    input.onchange = () => {
        const v = parseInt(input.value, 10);
        if (v >= 100 && v <= 5000) {
            settings.animDuration = v;
            animDuration = v;
            saveSettings();
        }
    };
}

// 更新控制层 UI
function updateControlUI() {
    renderScreenBtns();
    renderDefaultScreenSelect();
    renderAnimDuration();
    renderScheduleList();
}

// === 定时切换 ===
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
            restartScheduleTimer();
        };

        // 间隔输入
        const input = document.createElement('input');
        input.type = 'number';
        input.min = '1';
        input.value = item.interval;
        input.title = '切换间隔（秒）';
        input.onchange = () => {
            const v = parseInt(input.value, 10);
            if (v >= 1) {
                settings.schedule[idx].interval = v;
                saveSettings();
                restartScheduleTimer();
            }
        };

        const unitSpan = document.createElement('span');
        unitSpan.textContent = 's';
        unitSpan.style.color = '#888';
        unitSpan.style.fontSize = '11px';

        const removeBtn = document.createElement('span');
        removeBtn.className = 'remove-btn';
        removeBtn.textContent = '×';
        removeBtn.addEventListener('click', () => {
            settings.schedule.splice(idx, 1);
            saveSettings();
            renderScheduleList();
            restartScheduleTimer();
        });

        div.appendChild(sel);
        div.appendChild(input);
        div.appendChild(unitSpan);
        div.appendChild(removeBtn);
        container.appendChild(div);
    });

    // 启用复选框
    const checkbox = document.getElementById('schedule-enabled');
    checkbox.checked = settings.scheduleEnabled;
    checkbox.onchange = () => {
        settings.scheduleEnabled = checkbox.checked;
        saveSettings();
        restartScheduleTimer();
    };
}

// 添加定时项
document.getElementById('add-schedule-btn').addEventListener('click', () => {
    settings.schedule.push({
        screen: SCREENS[0].id,
        interval: 30
    });
    saveSettings();
    renderScheduleList();
    restartScheduleTimer();
});

// === 定时切换执行 ===
let scheduleTimerId = null;
let scheduleIndex = 0;

function restartScheduleTimer() {
    if (scheduleTimerId) {
        clearInterval(scheduleTimerId);
        scheduleTimerId = null;
    }
    if (!settings.scheduleEnabled || settings.schedule.length === 0) return;

    scheduleIndex = 0;
    runNextSchedule();
}

function runNextSchedule() {
    if (scheduleTimerId) clearTimeout(scheduleTimerId);
    if (!settings.scheduleEnabled || settings.schedule.length === 0) return;

    const item = settings.schedule[scheduleIndex % settings.schedule.length];
    const intervalMs = item.interval * 1000;

    scheduleTimerId = setTimeout(() => {
        const targetIdx = SCREENS.findIndex(s => s.id === item.screen);
        if (targetIdx >= 0 && targetIdx !== currentScreenIndex) {
            const direction = targetIdx > currentScreenIndex ? 'forward' : 'backward';
            switchScreen(targetIdx, direction);
        }
        scheduleIndex++;
        runNextSchedule();
    }, intervalMs);
}

// === 设置持久化 ===
let settings = {
    defaultScreen: 'screen-dashboard',
    animDuration: 800,
    schedule: [],
    scheduleEnabled: false,
};

function getSettingsPath() {
    // 通过 Tauri 命令获取可执行文件目录
    return 'ink-dashboard-settings.json';
}

async function loadSettings() {
    if (!window.__TAURI__?.core) return;
    try {
        const data = await window.__TAURI__.core.invoke('load_settings');
        if (data) {
            settings = { ...settings, ...data };
            animDuration = settings.animDuration || 800;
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

    animDuration = settings.animDuration || 800;
    updateControlUI();
    restartScheduleTimer();
})();
