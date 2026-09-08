// === 定期更新活跃源指示灯颜色 ===
setInterval(function() {
    dom.sourceDot.style.background = dotColor(lastDataTime);
}, 1000);

// === 离线检测定时器 ===
var OFFLINE_THRESHOLD = 10;
setInterval(function() {
    var now = Date.now();
    var elapsed = (now - lastDataTime) / 1000;

    if (elapsed >= OFFLINE_THRESHOLD) {
        dom.offlineDeviceName.textContent = activeSourceName;
        dom.offlineTime.textContent = '已离线 ' + Math.floor(elapsed) + ' 秒';
        dom.offlineOverlay.classList.add('visible');
    } else {
        dom.offlineOverlay.classList.remove('visible');
    }
}, 1000);

// === 全屏切换 (F11) ===
document.addEventListener('keydown', async function(e) {
    if (e.key === 'F11') {
        e.preventDefault();
        if (window.__TAURI__?.window) {
            try {
                var win = window.__TAURI__.window.getCurrentWindow();
                var isFull = await win.isFullscreen();
                await win.setFullscreen(!isFull);
            } catch (err) {
                console.warn('全屏切换失败:', err);
            }
        }
    }
});

// === 控制层 ===
var controlOverlay = document.getElementById('control-overlay');

canvasEl.addEventListener('mousemove', function(e) {
    var rect = canvasEl.getBoundingClientRect();
    var y = e.clientY - rect.top;
    var canvasH = rect.height;
    if (y > canvasH - 80) {
        canvasEl.classList.add('control-peek');
    } else {
        canvasEl.classList.remove('control-peek');
    }
});

canvasEl.addEventListener('mouseleave', function() {
    canvasEl.classList.remove('control-peek');
});

controlOverlay.addEventListener('click', function(e) {
    e.stopPropagation();
});

// === 启动 ===
(async function() {
    await loadSettings();

    // === 每源布局初始化 ===
    if (!settings.layouts) settings.layouts = {};
    if (!settings.layouts[LAYOUT_DEFAULT_KEY]) {
        settings.layouts[LAYOUT_DEFAULT_KEY] = { slots: defaultPanelSlots() };
    }
    if (settings.activeSourceId && settings.activeSourceId !== '__local__') {
        activeSourceId = settings.activeSourceId;
        activeSourceName = settings.activeSourceName || activeSourceId;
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
        } catch (e) {}
    }

    // 注册数据推送（置于活动源确定之后，避免用错源的数据渲染）
    try {
        var { listen } = window.__TAURI__.event;
        await listen('sys-info', function(event) {
            updateUI(event.payload);
        });
    } catch (e) {
        // Graceful degradation: no event listener
    }

    renderAllSlots();

    var defaultIdx = SCREENS.findIndex(function(s) { return s.id === settings.defaultScreen; });
    if (defaultIdx > 0) {
        var screen = getScreenEl(SCREENS[defaultIdx].id);
        getScreenEl(SCREENS[0].id).classList.remove('active');
        screen.classList.add('active');
        currentScreenIndex = defaultIdx;
    }

    animDuration = settings.animConfig.stripe.duration;
    applyScale();
    updateControlUI();
    startScheduleChecker();

    // DeepSeek API key input
    var dsKeyInput = document.getElementById('ds-api-key');
    if (dsKeyInput) {
        dsKeyInput.value = settings.deepseekApiKey || '';
        dsKeyInput.addEventListener('change', function() {
            settings.deepseekApiKey = dsKeyInput.value.trim();
            saveSettings();
            fetchDeepseekBalance();
            startBalanceTimer();
        });
    }
    startBalanceTimer();
})();
