// 全局可变状态集中存放。
// 之所以集中：这些变量会被多个模块读写（甚至整体重新赋值），
// ESM 的 live binding 保证 import 进来的一定是当前值，避免各模块各存一份副本。

export function defaultPanelSlots() {
    return [
        { modules: ['mem-text', 'disk-text:Macintosh HD'] },
        { modules: ['cpu-chart'] },
        { modules: ['gpu-chart'] },
        { modules: [] },
    ];
}

export function defaultPeakRanges() {
    return [
        { start: '09:00', end: '12:00' },
        { start: '14:00', end: '18:00' },
    ];
}

// === 设置（loadSettings 时整体替换）===
export let settings = {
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
    peakRanges: defaultPeakRanges(),
    deepseekApiKey: '',
    activeSourceId: '__local__',
    activeSourceName: '本地',
    layouts: {},
};

export function setSettings(next) {
    settings = next;
}

// === 数据源 ===
export let activeSourceId = '__local__';
export function setActiveSourceId(v) { activeSourceId = v; }

export let activeSourceName = '本地';
export function setActiveSourceName(v) { activeSourceName = v; }

export let lastDataTime = Date.now();
export function setLastDataTime(v) { lastDataTime = v; }

// === 采集数据快照 ===
export let gpuModel = '--';
export function setGpuModel(v) { gpuModel = v; }

export let ifaceList = [];
export function setIfaceList(v) { ifaceList = v; }

export let cachedDiskList = [];
export function setCachedDiskList(v) { cachedDiskList = v; }

// === 屏幕与动画 ===
export let currentScreenIndex = 0;
export function setCurrentScreenIndex(v) { currentScreenIndex = v; }

export let isTransitioning = false;
export function setIsTransitioning(v) { isTransitioning = v; }

// === 图表 ===
export let chartInstances = {};
export function setChartInstances(v) { chartInstances = v; }

export let netHistoryMap = {};
export function setNetHistoryMap(v) { netHistoryMap = v; }

// 历史缓冲本身不会被整体替换，只在切换数据源时清空
export const cpuHistory = [];
export const gpuHistory = [];
export const memHistory = [];
