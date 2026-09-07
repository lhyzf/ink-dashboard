// === 设置 ===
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
    deepseekApiKey: '',
    panelSlots: [
        { modules: ['mem-text', 'disk-text:Macintosh HD'] },
        { modules: ['cpu-chart'] },
        { modules: ['gpu-chart'] },
        { modules: [] },
    ],
};

// === 画布缩放 ===
var DW = 1280, DH = 720;
var canvasEl = document.getElementById('canvas');

function applyScale() {
    var rw = settings.displayRatioW || 16;
    var rh = settings.displayRatioH || 9;
    var actualRatio = rw / rh;
    var designRatio = DW / DH;
    var hx = actualRatio / designRatio;

    canvasEl.style.width = (DW * hx) + 'px';
    canvasEl.style.height = DH + 'px';
    document.documentElement.style.setProperty('--hx', hx);

    var s = Math.min(window.innerWidth / DW, window.innerHeight / DH);
    canvasEl.style.transform = `translate(-50%, -50%) scale(${s}) scaleX(${1 / hx})`;
}
applyScale();
window.addEventListener('resize', applyScale);

// === 格式化 ===
function fmtGB(b) { return b ? (b / 1073741824).toFixed(1) : '0'; }
function fmtBytesUnit(b) {
    if (!b) return ['0', 'KB'];
    var kb = b / 1024;
    if (kb < 1024) return [kb.toFixed(1), 'KB'];
    var mb = kb / 1024;
    if (mb < 1024) return [mb.toFixed(1), 'MB'];
    return [(mb / 1024).toFixed(1), 'GB'];
}

// === DOM 缓存 ===
var $ = id => document.getElementById(id);
var dom = {
    sourceSelector: $('source-selector'),
    sourceDot: $('source-dot'),
    sourceName: $('source-name'),
    sourcePopup: $('source-popup'),
    offlineOverlay: $('offline-overlay'),
    offlineDeviceName: $('offline-device-name'),
    offlineTime: $('offline-time'),
};

// === Popup 工具函数（BUG FIX 2: fixed positioning） ===
function openPopup(popup, triggerEl, direction) {
    document.querySelectorAll('.popup.open').forEach(function(p) { p.classList.remove('open'); });
    var rect = triggerEl.getBoundingClientRect();
    popup.style.position = 'fixed';
    popup.style.left = rect.left + 'px';
    if (direction === 'down') {
        popup.style.top = rect.bottom + 4 + 'px';
        popup.style.bottom = 'auto';
    } else {
        popup.style.bottom = (window.innerHeight - rect.top + 4) + 'px';
        popup.style.top = 'auto';
    }
    popup.classList.add('open');
}

// === 设置持久化 ===
function convertOldModuleId(oldId) {
    var map = {
        'cpu-chart': 'cpu-chart',
        'gpu-chart': 'gpu-chart',
        'cpu-bar': 'cpu-text',
        'gpu-bar': 'gpu-text',
        'mem': 'mem-text',
        'disk': 'disk-text:Macintosh HD',
        'net-speed': 'net-text',
    };
    return map[oldId] || oldId;
}

function convertPanelSlots(slots) {
    return slots.map(function(slot) {
        return { modules: slot.modules.map(function(m) { return convertOldModuleId(m); }) };
    });
}

async function loadSettings() {
    if (!window.__TAURI__?.core) return;
    try {
        var raw = await window.__TAURI__.core.invoke('load_settings');
        if (raw) {
            var data = JSON.parse(raw);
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
            if (data.animConfig.stripe) {
                if (!data.animConfig.stripe.barWidth) data.animConfig.stripe.barWidth = 400;
                if (!data.animConfig.stripe.stripeRepeats) data.animConfig.stripe.stripeRepeats = 4;
            }

            if (data.panelModes && !data.panelSlots) {
                data.panelSlots = [
                    { modules: ['mem-text', 'disk-text:Macintosh HD'] },
                    { modules: ['cpu-chart'] },
                    { modules: ['gpu-chart'] },
                    { modules: [] },
                ];
                if (data.panelModes.cpu === 'bar') {
                    data.panelSlots[1] = { modules: ['cpu-text'] };
                }
                if (data.panelModes.gpu === 'bar') {
                    data.panelSlots[2] = { modules: ['gpu-text'] };
                }
                // Old net modules without interface are dropped; user must re-add
                delete data.panelModes;
            }

            if (data.panelSlots) {
                data.panelSlots = convertPanelSlots(data.panelSlots);
            }

            if (data.panelSlots && data.panelSlots.length < 4) {
                while (data.panelSlots.length < 4) {
                    data.panelSlots.push({ modules: [] });
                }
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
