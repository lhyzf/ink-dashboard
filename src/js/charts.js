// Canvas 折线图（无第三方库）
import { CHART_H, MAX_POINTS } from './constants.js';
import { fmtBytesUnit } from './format.js';

// 显示尺寸完全由 CSS 控制(.chart-canvas width:100% / height:190px)，canvas 在任何平台/时序下都填满容器。
// 这里只负责把位图分辨率与当前 CSS 尺寸 + devicePixelRatio 对齐。
export function sizeChart(chart) {
    const cv = chart.cv;
    const cssW = cv.clientWidth || 0;
    if (cssW <= 0) return; // 隐藏(如时钟屏)时保留原尺寸，重新显示后由 ResizeObserver 恢复
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const bw = Math.round(cssW * dpr);
    const bh = Math.round(CHART_H * dpr);
    if (cv.width !== bw) cv.width = bw;
    if (cv.height !== bh) cv.height = bh;
    // 设置 width/height 会重置变换，须在之后重新建立 CSS 像素→位图像素映射
    chart.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    chart.w = cssW;
}

export function initChart(cv) {
    const chart = { cv, ctx: cv.getContext('2d'), w: 0 };
    sizeChart(chart);
    if (typeof ResizeObserver !== 'undefined') {
        // observer 挂在 canvas 元素上：renderAllSlots/reinitAllCharts 重建实例时复用，避免泄漏
        if (!cv._chartRO) {
            cv._chartRO = new ResizeObserver(() => {
                const c = cv._chart;
                if (c) sizeChart(c);
            });
            cv._chartRO.observe(cv);
        }
        cv._chart = chart;
    }
    return chart;
}

// 重建槽位前必须调用：元素被 innerHTML 清空后，旧 observer 仍持有已移除的 canvas
export function disposeCharts(container) {
    if (!container) return;
    container.querySelectorAll('canvas').forEach((cv) => {
        if (cv._chartRO) {
            cv._chartRO.disconnect();
            delete cv._chartRO;
        }
        delete cv._chart;
    });
}

export function drawChart(chart, data, color) {
    sizeChart(chart); // 每次绘制前对齐：容器尺寸/--hx/devicePixelRatio 变化都能在下一帧自愈
    if (chart.w <= 0) return; // 隐藏(时钟屏)时跳过，可见后首个绘制周期自动恢复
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
        ctx.fillText(Math.round(mx * (1 - i / 4)) + '%', w - pr - 2, y - 3);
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

export function drawNetChart(chart, upData, dnData) {
    sizeChart(chart);
    if (chart.w <= 0) return;
    const w = chart.w, h = CHART_H, pt = 16, pb = 6, pl = 6, pr = 50;
    const ctx = chart.ctx;
    ctx.clearRect(0, 0, w, h);

    if (upData.length < 2 && dnData.length < 2) return;

    const allVals = upData.concat(dnData);
    let mx = Math.max.apply(null, allVals);
    if (mx <= 0) mx = 1024;
    const pow = Math.pow(10, Math.floor(Math.log10(mx)));
    mx = Math.ceil(mx / pow) * pow;

    ctx.strokeStyle = '#e0e0e0'; ctx.lineWidth = 1;
    for (let i = 0; i <= 4; i++) {
        const y = pt + (h - pt - pb) * i / 4;
        ctx.beginPath(); ctx.moveTo(pl, y); ctx.lineTo(w - pr, y); ctx.stroke();
    }

    ctx.fillStyle = '#bbb'; ctx.font = '10px monospace'; ctx.textAlign = 'right';
    for (let i = 0; i <= 4; i++) {
        const y = pt + (h - pt - pb) * i / 4;
        const ref = fmtBytesUnit(mx * (1 - i / 4));
        ctx.fillText(ref[0] + ref[1], w - 6, y - 3);
    }

    const step = (w - pl - pr) / (MAX_POINTS - 1);

    // Download: solid line
    if (dnData.length >= 2) {
        const sx = w - pl - pr - (dnData.length - 1) * step;
        ctx.strokeStyle = '#888'; ctx.lineWidth = 2.5; ctx.lineJoin = 'round';
        ctx.setLineDash([]);
        ctx.beginPath();
        dnData.forEach((v, i) => {
            const x = sx + i * step;
            const y = pt + (h - pt - pb) * (1 - v / mx);
            i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y);
        });
        ctx.stroke();
    }

    // Upload: dashed line
    if (upData.length >= 2) {
        const sx = w - pl - pr - (upData.length - 1) * step;
        ctx.strokeStyle = '#aaa'; ctx.lineWidth = 2; ctx.lineJoin = 'round';
        ctx.setLineDash([6, 4]);
        ctx.beginPath();
        upData.forEach((v, i) => {
            const x = sx + i * step;
            const y = pt + (h - pt - pb) * (1 - v / mx);
            i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y);
        });
        ctx.stroke();
        ctx.setLineDash([]);
    }
}
