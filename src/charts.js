// === 折线图 ===
var CHART_H = 190, DPR = 2;
var MAX_POINTS = 60;
var cpuHistory = [];
var gpuHistory = [];
var memHistory = [];

var chartInstances = {};

function initChart(cv) {
    var displayW = cv.getBoundingClientRect().width || 354;
    cv.width = displayW * DPR;
    cv.height = CHART_H * DPR;
    cv.style.width = displayW + 'px';
    cv.style.height = CHART_H + 'px';
    var ctx = cv.getContext('2d');
    ctx.scale(DPR, DPR);
    return { ctx: ctx, w: displayW };
}

function drawChart(chart, data, color) {
    var w = chart.w, h = CHART_H, pt = 16, pb = 6, pl = 6, pr = 6;
    var ctx = chart.ctx;
    var mx = 100;
    ctx.clearRect(0, 0, w, h);
    if (data.length < 2) return;

    ctx.strokeStyle = '#e0e0e0'; ctx.lineWidth = 1;
    for (var i = 0; i <= 4; i++) {
        var y = pt + (h - pt - pb) * i / 4;
        ctx.beginPath(); ctx.moveTo(pl, y); ctx.lineTo(w - pr, y); ctx.stroke();
    }
    ctx.fillStyle = '#bbb'; ctx.font = '10px monospace'; ctx.textAlign = 'right';
    for (var i = 0; i <= 4; i++) {
        var y = pt + (h - pt - pb) * i / 4;
        ctx.fillText(Math.round(mx * (1 - i/4)) + '%', w - pr - 2, y - 3);
    }

    var step = (w - pl - pr) / (MAX_POINTS - 1);
    var sx = w - pl - pr - (data.length - 1) * step;
    ctx.strokeStyle = color; ctx.lineWidth = 2.5; ctx.lineJoin = 'round';
    ctx.beginPath();
    data.forEach(function(v, i) {
        var x = sx + i * step;
        var y = pt + (h - pt - pb) * (1 - v / mx);
        i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y);
    });
    ctx.stroke();

    ctx.globalAlpha = 0.1; ctx.fillStyle = color;
    ctx.lineTo(w - pr, h - pb); ctx.lineTo(sx, h - pb); ctx.closePath(); ctx.fill();
    ctx.globalAlpha = 1;
}

function drawNetChart(chart, upData, dnData) {
    var w = chart.w, h = CHART_H, pt = 16, pb = 6, pl = 6, pr = 50;
    var ctx = chart.ctx;
    ctx.clearRect(0, 0, w, h);

    if (upData.length < 2 && dnData.length < 2) return;

    var allVals = upData.concat(dnData);
    var mx = Math.max.apply(null, allVals);
    if (mx <= 0) mx = 1024;
    var pow = Math.pow(10, Math.floor(Math.log10(mx)));
    mx = Math.ceil(mx / pow) * pow;

    ctx.strokeStyle = '#e0e0e0'; ctx.lineWidth = 1;
    for (var i = 0; i <= 4; i++) {
        var y = pt + (h - pt - pb) * i / 4;
        ctx.beginPath(); ctx.moveTo(pl, y); ctx.lineTo(w - pr, y); ctx.stroke();
    }

    ctx.fillStyle = '#bbb'; ctx.font = '10px monospace'; ctx.textAlign = 'right';
    for (var i = 0; i <= 4; i++) {
        var y = pt + (h - pt - pb) * i / 4;
        var val = mx * (1 - i / 4);
        var ref = fmtBytesUnit(val);
        ctx.fillText(ref[0] + ref[1], w - 6, y - 3);
    }

    var step = (w - pl - pr) / (MAX_POINTS - 1);

    // Download: solid line
    if (dnData.length >= 2) {
        var sx = w - pl - pr - (dnData.length - 1) * step;
        ctx.strokeStyle = '#888'; ctx.lineWidth = 2.5; ctx.lineJoin = 'round';
        ctx.setLineDash([]);
        ctx.beginPath();
        dnData.forEach(function(v, i) {
            var x = sx + i * step;
            var y = pt + (h - pt - pb) * (1 - v / mx);
            i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y);
        });
        ctx.stroke();
    }

    // Upload: dashed line
    if (upData.length >= 2) {
        var sx = w - pl - pr - (upData.length - 1) * step;
        ctx.strokeStyle = '#aaa'; ctx.lineWidth = 2; ctx.lineJoin = 'round';
        ctx.setLineDash([6, 4]);
        ctx.beginPath();
        upData.forEach(function(v, i) {
            var x = sx + i * step;
            var y = pt + (h - pt - pb) * (1 - v / mx);
            i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y);
        });
        ctx.stroke();
        ctx.setLineDash([]);
    }
}
