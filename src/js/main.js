// 启动入口：定时器、全屏、控制层显隐、初始化流程
import { SCREENS, OFFLINE_THRESHOLD, LAYOUT_DEFAULT_KEY } from './constants.js';
import {
    settings, activeSourceId, activeSourceName, lastDataTime,
    setActiveSourceId, setActiveSourceName, setCurrentScreenIndex,
    defaultPanelSlots,
} from './state.js';
import { dotColor } from './format.js';
import { dom, canvasEl, $ } from './dom.js';
import { loadSettings, saveSettings, applyScale, syncPanelSlotsAlias } from './settings.js';
import { updateUI, renderAllSlots } from './modules.js';
import { getScreenEl, startBalanceTimer, fetchDeepseekBalance } from './screens.js';
import { updateControlUI, startScheduleChecker } from './controls.js';

// === 定期更新活跃源指示灯颜色 ===
setInterval(() => {
    dom.sourceDot.style.background = dotColor(lastDataTime);
}, 1000);

// === 离线检测定时器 ===
setInterval(() => {
    const elapsed = (Date.now() - lastDataTime) / 1000;
    if (elapsed >= OFFLINE_THRESHOLD) {
        dom.offlineDeviceName.textContent = activeSourceName;
        dom.offlineTime.textContent = '已离线 ' + Math.floor(elapsed) + ' 秒';
        dom.offlineOverlay.classList.add('visible');
    } else {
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
            } catch (err) {
                console.warn('全屏切换失败:', err);
            }
        }
    }
});

// === 控制层 ===
const controlOverlay = $('control-overlay');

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

controlOverlay.addEventListener('click', (e) => {
    e.stopPropagation();
});

// === 启动 ===
(async () => {
    await loadSettings();

    // === 每源布局初始化 ===
    if (!settings.layouts) settings.layouts = {};
    if (!settings.layouts[LAYOUT_DEFAULT_KEY]) {
        settings.layouts[LAYOUT_DEFAULT_KEY] = { slots: defaultPanelSlots() };
    }
    if (settings.activeSourceId && settings.activeSourceId !== '__local__') {
        setActiveSourceId(settings.activeSourceId);
        setActiveSourceName(settings.activeSourceName || settings.activeSourceId);
        dom.sourceName.textContent = activeSourceName;
    } else {
        settings.activeSourceId = '__local__';
        settings.activeSourceName = '本地';
    }
    syncPanelSlotsAlias();

    // 后端活动源同步（若恢复的是远程源，其推送才会被转发到前端）
    if (window.__TAURI__?.core) {
        try {
            await window.__TAURI__.core.invoke('set_active_source', { sourceId: activeSourceId });
        } catch (e) { /* 忽略 */ }
    }

    // 注册数据推送（置于活动源确定之后，避免用错源的数据渲染）
    try {
        const { listen } = window.__TAURI__.event;
        await listen('sys-info', (event) => updateUI(event.payload));
    } catch (e) {
        // Graceful degradation: no event listener
    }

    renderAllSlots();

    const defaultIdx = SCREENS.findIndex((s) => s.id === settings.defaultScreen);
    if (defaultIdx > 0) {
        const screen = getScreenEl(SCREENS[defaultIdx].id);
        getScreenEl(SCREENS[0].id).classList.remove('active');
        screen.classList.add('active');
        setCurrentScreenIndex(defaultIdx);
    }

    applyScale();
    updateControlUI();
    startScheduleChecker();

    // DeepSeek API key input
    const dsKeyInput = $('ds-api-key');
    if (dsKeyInput) {
        dsKeyInput.value = settings.deepseekApiKey || '';
        dsKeyInput.addEventListener('change', () => {
            settings.deepseekApiKey = dsKeyInput.value.trim();
            saveSettings();
            fetchDeepseekBalance();
            startBalanceTimer();
        });
    }
    startBalanceTimer();
})();
