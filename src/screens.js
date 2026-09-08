// === 时间（两个屏幕共享） ===
var WEEKDAYS = ['星期日','星期一','星期二','星期三','星期四','星期五','星期六'];
var pad2 = function(n) { return String(n).padStart(2, '0'); };

function isPeakTime() {
    var now = new Date();
    var day = now.getDay();
    if (day === 0 || day === 6) return false;
    var mins = now.getHours() * 60 + now.getMinutes();
    var ranges = settings.peakRanges || [
        { start: '09:00', end: '12:00' },
        { start: '14:00', end: '18:00' },
    ];
    for (var j = 0; j < ranges.length; j++) {
        var r = ranges[j];
        var sp = r.start.split(':').map(Number);
        var ep = r.end.split(':').map(Number);
        if (mins >= sp[0] * 60 + sp[1] && mins < ep[0] * 60 + ep[1]) return true;
    }
    return false;
}

function updatePeakValley() {
    var text = isPeakTime() ? '峰' : '谷';
    var el1 = document.getElementById('peak-valley');
    var el2 = document.getElementById('clock-peak-valley');
    if (el1) el1.textContent = text;
    if (el2) el2.textContent = text;
}

// === DeepSeek Balance ===
var DS_BALANCE_INTERVAL = 15 * 60 * 1000; // 15 minutes
var dsBalanceTimer = null;

function updateBalanceDisplay(data) {
    var el1 = document.getElementById('ds-balance');
    var el2 = document.getElementById('clock-ds-balance');
    var text = '';
    if (data && !data.error) {
        var sym = data.currency === 'USD' ? '$' : '¥';
        text = sym + parseFloat(data.total_balance).toFixed(2);
    }
    if (el1) el1.textContent = text;
    if (el2) el2.textContent = text;
}

function fetchDeepseekBalance() {
    var key = settings.deepseekApiKey;
    if (!key) { updateBalanceDisplay(null); return; }
    if (window.__TAURI__?.core?.invoke) {
        window.__TAURI__.core.invoke('fetch_deepseek_balance', { apiKey: key }).then(function(result) {
            updateBalanceDisplay(result);
        }).catch(function() {
            updateBalanceDisplay(null);
        });
    }
}

function startBalanceTimer() {
    if (dsBalanceTimer) clearInterval(dsBalanceTimer);
    fetchDeepseekBalance();
    dsBalanceTimer = setInterval(fetchDeepseekBalance, DS_BALANCE_INTERVAL);
}

function updateTime() {
    var d = new Date();
    var timeStr = pad2(d.getHours()) + ':' + pad2(d.getMinutes()) + ':' + pad2(d.getSeconds());
    var dateStr = d.getFullYear() + '-' + pad2(d.getMonth()+1) + '-' + pad2(d.getDate());
    var weekStr = WEEKDAYS[d.getDay()];

    document.getElementById('time').textContent = timeStr;
    document.getElementById('date').textContent = dateStr;
    document.getElementById('weekday').textContent = weekStr;

    document.getElementById('clock-time').textContent = timeStr;
    document.getElementById('clock-date').textContent = dateStr;
    document.getElementById('clock-weekday').textContent = weekStr;

    updatePeakValley();
}
setInterval(updateTime, 1000);
updateTime();

// === 屏幕管理 ===
var SCREENS = [
    { id: 'screen-dashboard', name: '仪表盘' },
    { id: 'screen-clock', name: '时钟' },
];

var currentScreenIndex = 0;
var isTransitioning = false;

function getScreenEl(id) {
    return document.getElementById(id);
}

function getCurrentScreenId() {
    return SCREENS[currentScreenIndex].id;
}

// === 屏幕切换动画 ===
var animDuration = 800;

function switchScreen(targetIndex) {
    if (targetIndex === currentScreenIndex || isTransitioning) return;
    if (settings.animType === 'flicker') {
        switchScreenFlicker(targetIndex);
        return;
    }
    switchScreenStripe(targetIndex);
}

function switchScreenStripe(targetIndex) {
    isTransitioning = true;

    var bar = document.getElementById('transition-bar');
    var fromScreen = getScreenEl(SCREENS[currentScreenIndex].id);
    var toScreen = getScreenEl(SCREENS[targetIndex].id);
    var barWidth = settings.animConfig.stripe.barWidth;

    toScreen.style.display = 'block';
    toScreen.style.visibility = 'hidden';
    var canvasW = parseFloat(canvasEl.style.width) || DW;
    toScreen.style.clipPath = 'inset(0 ' + (canvasW + barWidth) + 'px 0 0)';
    fromScreen.style.clipPath = 'inset(0 0 0 0)';

    bar.style.display = 'block';
    bar.style.left = -barWidth + 'px';
    bar.style.width = barWidth + 'px';
    var repeats = settings.animConfig.stripe.stripeRepeats;
    var stripeW = barWidth / (2 * repeats);
    bar.style.background = 'repeating-linear-gradient(to right, #fff 0px, #fff ' + stripeW + 'px, #000 ' + stripeW + 'px, #000 ' + (stripeW * 2) + 'px)';

    requestAnimationFrame(function() {
        toScreen.style.visibility = 'visible';
        var startTime = performance.now();
        var totalDist = canvasW + barWidth;
        var dur = settings.animConfig.stripe.duration;

        function animate(now) {
            var elapsed = now - startTime;
            var progress = Math.min(elapsed / dur, 1);
            var barX = progress * totalDist - barWidth;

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
                currentScreenIndex = targetIndex;
                isTransitioning = false;
                updateControlUI();
            }
        }

        requestAnimationFrame(animate);
    });
}

function switchScreenFlicker(targetIndex) {
    isTransitioning = true;

    var overlay = document.getElementById('flicker-overlay');
    var fromScreen = getScreenEl(SCREENS[currentScreenIndex].id);
    var toScreen = getScreenEl(SCREENS[targetIndex].id);

    var dur = settings.animConfig.flicker.duration;
    var cycles = settings.animConfig.flicker.cycles;
    var halfPeriod = dur / (2 * cycles);

    toScreen.style.display = 'block';
    toScreen.style.visibility = 'hidden';

    overlay.style.display = 'block';
    overlay.style.background = '#000';

    fromScreen.style.display = 'none';
    fromScreen.classList.remove('active');

    toScreen.style.visibility = 'visible';
    toScreen.classList.add('active');

    var delay = halfPeriod;
    var steps = [];
    for (var i = 0; i < 2 * cycles - 1; i++) {
        steps.push({ bg: i % 2 === 0 ? '#fff' : '#000', delay: delay });
        delay += halfPeriod;
    }

    steps.forEach(function(step) {
        setTimeout(function() {
            overlay.style.background = step.bg;
        }, step.delay);
    });

    setTimeout(function() {
        overlay.style.display = 'none';
        currentScreenIndex = targetIndex;
        isTransitioning = false;
        updateControlUI();
    }, delay);
}
