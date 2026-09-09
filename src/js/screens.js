// 时钟、峰谷、DeepSeek 余额、屏幕切换动画
import { SCREENS, WEEKDAYS, DS_BALANCE_INTERVAL } from './constants.js';
import {
    settings,
    currentScreenIndex, setCurrentScreenIndex,
    isTransitioning, setIsTransitioning,
} from './state.js';
import { pad2 } from './format.js';
import { canvasEl, $ } from './dom.js';
import { updateControlUI } from './controls.js';

// === 峰谷时段 ===
export function isPeakTime() {
    const now = new Date();
    const day = now.getDay();
    if (day === 0 || day === 6) return false;
    const mins = now.getHours() * 60 + now.getMinutes();
    const ranges = settings.peakRanges?.length ? settings.peakRanges : [
        { start: '09:00', end: '12:00' },
        { start: '14:00', end: '18:00' },
    ];
    for (let j = 0; j < ranges.length; j++) {
        const r = ranges[j];
        const sp = r.start.split(':').map(Number);
        const ep = r.end.split(':').map(Number);
        if (mins >= sp[0] * 60 + sp[1] && mins < ep[0] * 60 + ep[1]) return true;
    }
    return false;
}

function updatePeakValley() {
    const text = isPeakTime() ? '峰' : '谷';
    const el1 = $('peak-valley');
    const el2 = $('clock-peak-valley');
    if (el1) el1.textContent = text;
    if (el2) el2.textContent = text;
}

// === DeepSeek 余额 ===
let dsBalanceTimer = null;

function updateBalanceDisplay(data) {
    const el1 = $('ds-balance');
    const el2 = $('clock-ds-balance');
    let text = '';
    if (data && !data.error) {
        const sym = data.currency === 'USD' ? '$' : '¥';
        text = sym + parseFloat(data.total_balance).toFixed(2);
    }
    if (el1) el1.textContent = text;
    if (el2) el2.textContent = text;
}

export function fetchDeepseekBalance() {
    const key = settings.deepseekApiKey;
    if (!key) { updateBalanceDisplay(null); return; }
    if (window.__TAURI__?.core?.invoke) {
        window.__TAURI__.core.invoke('fetch_deepseek_balance', { apiKey: key })
            .then((result) => updateBalanceDisplay(result))
            .catch(() => updateBalanceDisplay(null));
    }
}

export function startBalanceTimer() {
    if (dsBalanceTimer) clearInterval(dsBalanceTimer);
    fetchDeepseekBalance();
    dsBalanceTimer = setInterval(fetchDeepseekBalance, DS_BALANCE_INTERVAL);
}

// === 时间 ===
function updateTime() {
    const d = new Date();
    const timeStr = pad2(d.getHours()) + ':' + pad2(d.getMinutes()) + ':' + pad2(d.getSeconds());
    const dateStr = d.getFullYear() + '-' + pad2(d.getMonth() + 1) + '-' + pad2(d.getDate());
    const weekStr = WEEKDAYS[d.getDay()];

    $('time').textContent = timeStr;
    $('date').textContent = dateStr;
    $('weekday').textContent = weekStr;

    $('clock-time').textContent = timeStr;
    $('clock-date').textContent = dateStr;
    $('clock-weekday').textContent = weekStr;

    updatePeakValley();
}
setInterval(updateTime, 1000);
updateTime();

// === 屏幕管理 ===
export function getScreenEl(id) {
    return $(id);
}

export function getCurrentScreenId() {
    return SCREENS[currentScreenIndex].id;
}

// === 屏幕切换动画 ===
export function switchScreen(targetIndex) {
    if (targetIndex === currentScreenIndex || isTransitioning) return;
    if (settings.animType === 'flicker') {
        switchScreenFlicker(targetIndex);
        return;
    }
    switchScreenStripe(targetIndex);
}

function switchScreenStripe(targetIndex) {
    setIsTransitioning(true);

    const bar = $('transition-bar');
    const fromScreen = getScreenEl(SCREENS[currentScreenIndex].id);
    const toScreen = getScreenEl(SCREENS[targetIndex].id);
    const barWidth = settings.animConfig.stripe.barWidth;

    toScreen.style.display = 'block';
    toScreen.style.visibility = 'hidden';
    const canvasW = parseFloat(canvasEl.style.width) || 1280;
    toScreen.style.clipPath = 'inset(0 ' + (canvasW + barWidth) + 'px 0 0)';
    fromScreen.style.clipPath = 'inset(0 0 0 0)';

    bar.style.display = 'block';
    bar.style.left = -barWidth + 'px';
    bar.style.width = barWidth + 'px';
    const repeats = settings.animConfig.stripe.stripeRepeats;
    const stripeW = barWidth / (2 * repeats);
    bar.style.background = 'repeating-linear-gradient(to right, #fff 0px, #fff ' + stripeW + 'px, #000 ' + stripeW + 'px, #000 ' + (stripeW * 2) + 'px)';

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
            toScreen.style.clipPath = 'inset(0 ' + (totalDist - barX - barWidth) + 'px 0 0)';
            fromScreen.style.clipPath = 'inset(0 0 0 ' + (barX + barWidth) + 'px)';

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
                setCurrentScreenIndex(targetIndex);
                setIsTransitioning(false);
                updateControlUI();
            }
        }

        requestAnimationFrame(animate);
    });
}

function switchScreenFlicker(targetIndex) {
    setIsTransitioning(true);

    const overlay = $('flicker-overlay');
    const fromScreen = getScreenEl(SCREENS[currentScreenIndex].id);
    const toScreen = getScreenEl(SCREENS[targetIndex].id);

    const dur = settings.animConfig.flicker.duration;
    const cycles = settings.animConfig.flicker.cycles;
    const halfPeriod = dur / (2 * cycles);

    toScreen.style.display = 'block';
    toScreen.style.visibility = 'hidden';

    overlay.style.display = 'block';
    overlay.style.background = '#000';

    fromScreen.style.display = 'none';
    fromScreen.classList.remove('active');

    toScreen.style.visibility = 'visible';
    toScreen.classList.add('active');

    let delay = halfPeriod;
    const steps = [];
    for (let i = 0; i < 2 * cycles - 1; i++) {
        steps.push({ bg: i % 2 === 0 ? '#fff' : '#000', delay });
        delay += halfPeriod;
    }

    steps.forEach((step) => {
        setTimeout(() => { overlay.style.background = step.bg; }, step.delay);
    });

    setTimeout(() => {
        overlay.style.display = 'none';
        setCurrentScreenIndex(targetIndex);
        setIsTransitioning(false);
        updateControlUI();
    }, delay);
}
