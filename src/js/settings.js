// 设置：每源布局模型、画布缩放、持久化
import { DW, DH, LAYOUT_DEFAULT_KEY } from './constants.js';
import {
    settings as _s, setSettings,
    defaultPanelSlots, defaultPeakRanges,
    activeSourceId,
} from './state.js';
import { cloneLayoutSlots } from './format.js';
import { canvasEl } from './dom.js';

// === 画布缩放 ===
export function applyScale() {
    const rw = _s.displayRatioW || 16;
    const rh = _s.displayRatioH || 9;
    const actualRatio = rw / rh;
    const designRatio = DW / DH;
    const hx = actualRatio / designRatio;

    canvasEl.style.width = (DW * hx) + 'px';
    canvasEl.style.height = DH + 'px';
    document.documentElement.style.setProperty('--hx', hx);

    const s = Math.min(window.innerWidth / DW, window.innerHeight / DH);
    canvasEl.style.transform = `translate(-50%, -50%) scale(${s}) scaleX(${1 / hx})`;
}

window.addEventListener('resize', applyScale);

// === 每源布局模型 ===
// layouts: { '<source-id>': { slots: [{modules:[...]} ×4] }, '__default__': 共享默认模板 }
// 某源未定制时回退到 '__default__'；对该源布局的任何写入都会先派生(copy-on-write)专属副本，
// 因此磁盘/网络接口等资源名按源独立保存，互不污染。

export function currentSourceId() {
    return activeSourceId || '__local__';
}

// 解析某源生效布局；未定制时回退共享默认模板（shared=true 表示写入前必须先派生）
export function resolvedLayout(sourceId) {
    const map = _s.layouts || {};
    if (sourceId && map[sourceId]) return { slots: map[sourceId].slots, shared: false };
    if (map[LAYOUT_DEFAULT_KEY]) return { slots: map[LAYOUT_DEFAULT_KEY].slots, shared: true };
    return { slots: defaultPanelSlots(), shared: true };
}

// settings.panelSlots 别名 → 当前源生效布局的 slots（读取统一入口）
export function syncPanelSlotsAlias() {
    _s.panelSlots = resolvedLayout(currentSourceId()).slots;
    return _s.panelSlots;
}

// 返回当前源可写布局；仍处于共享默认时先派生专属副本（所有写入前的统一入口）
export function mutableLayout() {
    const map = _s.layouts || (_s.layouts = {});
    const id = currentSourceId();
    if (!map[id]) {
        if (!map[LAYOUT_DEFAULT_KEY]) map[LAYOUT_DEFAULT_KEY] = { slots: defaultPanelSlots() };
        map[id] = { slots: cloneLayoutSlots(map[LAYOUT_DEFAULT_KEY].slots) };
    }
    _s.panelSlots = map[id].slots;
    return map[id];
}

// === 持久化 ===
// 不做历史版本迁移，只保证字段齐全：缺失/非法字段一律回落到默认值
function normalizeSettings(data) {
    const src = (data && typeof data === 'object') ? data : {};
    const next = {
        defaultScreen: 'screen-dashboard',
        animType: 'stripe',
        schedule: [],
        scheduleEnabled: false,
        displayRatioW: 16,
        displayRatioH: 9,
        peakRanges: defaultPeakRanges(),
        deepseekApiKey: '',
        activeSourceId: '__local__',
        activeSourceName: '本地',
        ...src,
    };

    const srcAnim = (src.animConfig && typeof src.animConfig === 'object') ? src.animConfig : {};
    next.animConfig = {
        stripe: {
            duration: 800, barWidth: 400, stripeRepeats: 4,
            ...(srcAnim.stripe && typeof srcAnim.stripe === 'object' ? srcAnim.stripe : {}),
        },
        flicker: {
            duration: 800, cycles: 4,
            ...(srcAnim.flicker && typeof srcAnim.flicker === 'object' ? srcAnim.flicker : {}),
        },
    };

    if (next.animType !== 'flicker') next.animType = 'stripe';
    if (!Array.isArray(next.schedule)) next.schedule = [];
    next.scheduleEnabled = !!next.scheduleEnabled;
    if (!Array.isArray(next.peakRanges) || next.peakRanges.length === 0) {
        next.peakRanges = defaultPeakRanges();
    }
    if (!(next.displayRatioW > 0)) next.displayRatioW = 16;
    if (!(next.displayRatioH > 0)) next.displayRatioH = 9;
    if (typeof next.deepseekApiKey !== 'string') next.deepseekApiKey = '';
    if (!next.activeSourceId) next.activeSourceId = '__local__';
    if (!next.activeSourceName) next.activeSourceName = '本地';
    if (!next.defaultScreen) next.defaultScreen = 'screen-dashboard';

    const layouts = (src.layouts && typeof src.layouts === 'object') ? src.layouts : {};
    next.layouts = {};
    for (const key of Object.keys(layouts)) {
        const slots = Array.isArray(layouts[key]?.slots) ? layouts[key].slots : [];
        const fixed = slots
            .filter((s) => s && Array.isArray(s.modules))
            .map((s) => ({ modules: s.modules.filter((m) => typeof m === 'string') }));
        while (fixed.length < 4) fixed.push({ modules: [] });
        fixed.length = 4;
        next.layouts[key] = { slots: fixed };
    }
    if (!next.layouts[LAYOUT_DEFAULT_KEY]) {
        next.layouts[LAYOUT_DEFAULT_KEY] = { slots: defaultPanelSlots() };
    }

    delete next.panelSlots; // 仅为活动别名，不入库
    return next;
}

export async function loadSettings() {
    if (!window.__TAURI__?.core) return;
    try {
        const raw = await window.__TAURI__.core.invoke('load_settings');
        let data = null;
        if (raw) {
            try { data = JSON.parse(raw); } catch { data = null; }
        }
        setSettings(normalizeSettings(data));
    } catch (e) {
        console.warn('加载设置失败:', e);
    }
    syncPanelSlotsAlias();
}

export async function saveSettings() {
    if (!window.__TAURI__?.core) return;
    try {
        const payload = {};
        for (const k in _s) {
            if (k !== 'panelSlots') payload[k] = _s[k]; // panelSlots 仅为活动别名，不入库
        }
        await window.__TAURI__.core.invoke('save_settings', { settings: JSON.stringify(payload) });
    } catch (e) {
        console.warn('保存设置失败:', e);
    }
}
