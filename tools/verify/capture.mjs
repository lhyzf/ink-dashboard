// 验收脚本：无头浏览器加载前端，桩掉 Tauri 接口、冻结时间、喂入确定性数据，
// 抓取 DOM 结构 / 计算样式 / Canvas 像素摘要，用于改动前后对比，确保 UI 无变化。
//
// 用法：
//   CHROME_PATH=<chromium 可执行文件> NODE_PATH=<playwright-core 所在 node_modules> \
//     node tools/verify/capture.mjs <输出 json 路径>
//
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright-core');

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const SRC_DIR = path.resolve(__dirname, '../../src');
const OUT = process.argv[2] || path.resolve(__dirname, 'snapshot.json');
const PORT = 4567;

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
};

function serve() {
  return new Promise((resolve) => {
    const server = http.createServer((req, res) => {
      const urlPath = decodeURIComponent(req.url.split('?')[0]);
      const rel = urlPath === '/' ? '/index.html' : urlPath;
      const file = path.join(SRC_DIR, rel);
      if (!file.startsWith(SRC_DIR) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) {
        res.writeHead(404); res.end('not found'); return;
      }
      res.writeHead(200, { 'Content-Type': MIME[path.extname(file)] || 'application/octet-stream' });
      fs.createReadStream(file).pipe(res);
    });
    server.listen(PORT, '127.0.0.1', () => resolve(server));
  });
}

const FIXED_SETTINGS = {
  defaultScreen: 'screen-dashboard',
  animType: 'stripe',
  animConfig: {
    stripe: { duration: 800, barWidth: 400, stripeRepeats: 4 },
    flicker: { duration: 800, cycles: 4 },
  },
  schedule: [{ screen: 'screen-clock', start: '22:00', end: '08:00' }],
  scheduleEnabled: true,
  displayRatioW: 16,
  displayRatioH: 9,
  peakRanges: [
    { start: '09:00', end: '12:00' },
    { start: '14:00', end: '18:00' },
  ],
  deepseekApiKey: 'placeholder-api-key',
  activeSourceId: '__local__',
  activeSourceName: '本地',
  layouts: {
    __default__: {
      slots: [
        { modules: ['mem-text', 'disk-text:Macintosh HD'] },
        { modules: ['cpu-chart'] },
        { modules: ['gpu-chart'] },
        { modules: ['net-chart:en0'] },
      ],
    },
  },
};

// 确定性数据：i 递增，让 60 点历史有形状；刻意包含两块同名磁盘用于验证去重行为
function sampleInfo(i) {
  const t = i / 29;
  return {
    cpu_usage: [20 + 30 * Math.sin(t * 6), 15 + 20 * Math.cos(t * 5), 40 + 10 * t],
    cpu_model: 'Apple M3 Pro',
    cpu_cores: 11,
    memory_total: 19327352832,
    memory_used: 8000000000 + i * 60000000,
    memory_free: 11327352832 - i * 60000000,
    disk_total: 994662584320,
    disk_used: 400000000000 + i * 1000000,
    disk_name: 'Macintosh HD',
    disk_list: [
      { name: 'Macintosh HD', mount_point: '/', total: 994662584320, used: 400000000000 + i * 1000000 },
      { name: 'Macintosh HD', mount_point: '/System/Volumes/Data', total: 994662584320, used: 390000000000 },
      { name: 'Data', mount_point: '/Volumes/Data', total: 2000398934016, used: 1500000000000 },
    ],
    network_list: [
      { name: 'en0', display: 'Wi-Fi', upload: 12000 + i * 300, download: 240000 + i * 9000 },
      { name: 'en1', display: 'Ethernet', upload: 400, download: 1200 },
      { name: 'lo0', display: 'Loopback', upload: 0, download: 0 },
    ],
    gpu_model: 'Apple M3 Pro',
    gpu_usage: 30 + 25 * Math.sin(t * 4),
  };
}

const initScript = `
(() => {
  const FIXED = new Date('2026-09-09T10:30:00').getTime();
  const RealDate = Date;
  class MockDate extends RealDate {
    constructor(...a) { if (a.length === 0) super(FIXED); else super(...a); }
    static now() { return FIXED; }
  }
  window.Date = MockDate;

  window.__invokes = [];
  window.__listeners = {};
  window.__tauriErrors = [];

  const SETTINGS = ${JSON.stringify(FIXED_SETTINGS)};

  window.__TAURI__ = {
    core: {
      invoke: async (cmd, args) => {
        window.__invokes.push({ cmd, args });
        switch (cmd) {
          case 'load_settings': return JSON.stringify(SETTINGS);
          case 'save_settings': window.__savedSettings = args?.settings; return null;
          case 'get_sources': return [
            { id: '__local__', name: '本地', last_seen: 0 },
            { id: '192.168.1.5', name: 'studio-mac', last_seen: 0 },
          ];
          case 'get_source_info': return null;
          case 'set_active_source': return null;
          case 'get_receiver_status':
            return window.__receiverFail
              ? { ready: false, port: 8420, error: 'Address already in use (os error 48)' }
              : { ready: true, port: 8420, error: null };
          case 'get_settings_dir_path':
            return '/Users/test/Library/Application Support/com.inkdashboard.dashboard';
          case 'open_settings_dir':
            window.__openedSettingsDir = true;
            return null;
          case 'fetch_deepseek_balance':
            return { is_available: true, total_balance: '12.34', currency: 'CNY', error: null };
          default: return null;
        }
      },
    },
    event: {
      listen: async (name, cb) => {
        window.__listeners[name] = cb;
        return () => { delete window.__listeners[name]; };
      },
    },
    window: {
      getCurrentWindow: () => ({
        isFullscreen: async () => false,
        setFullscreen: async () => {},
      }),
    },
  };
})();
`;

const server = await serve();
const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || undefined,
  args: ['--force-device-scale-factor=2'],
});
const page = await browser.newPage({ viewport: { width: 1600, height: 900 }, deviceScaleFactor: 2 });

const consoleErrors = [];
page.on('console', (m) => {
  if (m.type() === 'error' || m.type() === 'warning') consoleErrors.push(`[${m.type()}] ${m.text()}`);
});
page.on('pageerror', (e) => consoleErrors.push(`[pageerror] ${e.message}`));

await page.addInitScript(initScript);
await page.addInitScript(`window.__receiverFail = ${process.env.RECEIVER_FAIL === '1'};`);
await page.goto(`http://127.0.0.1:${PORT}/index.html`, { waitUntil: 'load' });

await page.waitForFunction(() => !!window.__listeners['sys-info'], null, { timeout: 10000 });

// 喂 30 帧确定性数据，填满 60 点窗口的一半，图表有稳定形状
await page.evaluate(`window.__sampleInfo = ${sampleInfo.toString()}`);
await page.evaluate(async () => {
  for (let i = 0; i < 30; i++) {
    window.__listeners['sys-info']({ payload: window.__sampleInfo(i) });
    await new Promise((r) => setTimeout(r, 16));
  }
});

await page.waitForTimeout(500);

const snapshot = await page.evaluate(() => {
  const sha = (s) => {
    let h = 0;
    for (let i = 0; i < s.length; i++) h = (Math.imul(31, h) + s.charCodeAt(i)) | 0;
    return String(h);
  };
  const cleanHtml = (el) => {
    if (!el) return null;
    const c = el.cloneNode(true);
    // canvas 内容单独比对，这里去掉
    c.querySelectorAll('canvas').forEach((cv) => cv.remove());
    return c.innerHTML.replace(/\s+/g, ' ').trim();
  };

  const styles = {};
  const styleTargets = [
    ['canvas', '#canvas'],
    ['screen-dashboard', '#screen-dashboard'],
    ['slot-0', '#slot-0'],
    ['slot-1', '#slot-1'],
    ['slot-2', '#slot-2'],
    ['slot-3', '#slot-3'],
    ['control-overlay', '#control-overlay'],
    ['source-popup', '#source-popup'],
  ];
  for (const [key, sel] of styleTargets) {
    const el = document.querySelector(sel);
    if (!el) { styles[key] = null; continue; }
    const cs = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    styles[key] = {
      display: cs.display, position: cs.position, width: cs.width, height: cs.height,
      transform: cs.transform, clipPath: cs.clipPath, background: cs.backgroundColor,
      padding: cs.padding, margin: cs.margin, fontSize: cs.fontSize, color: cs.color,
      rect: [Math.round(r.x * 100) / 100, Math.round(r.y * 100) / 100,
             Math.round(r.width * 100) / 100, Math.round(r.height * 100) / 100],
    };
  }

  const canvases = {};
  document.querySelectorAll('canvas').forEach((cv, i) => {
    try {
      canvases['canvas' + i] = {
        w: cv.width, h: cv.height, cssW: cv.clientWidth, cssH: cv.clientHeight,
        data: sha(cv.toDataURL()),
      };
    } catch (e) { canvases['canvas' + i] = { error: String(e) }; }
  });

  return {
    dashboard: cleanHtml(document.getElementById('screen-dashboard')),
    clock: cleanHtml(document.getElementById('screen-clock')),
    controlPanel: cleanHtml(document.querySelector('.control-panel')),
    styles,
    canvases,
    time: document.getElementById('time')?.textContent,
    date: document.getElementById('date')?.textContent,
    peak: document.getElementById('peak-valley')?.textContent,
    balance: document.getElementById('ds-balance')?.textContent,
    sourceName: document.getElementById('source-name')?.textContent,
    sourceDot: document.getElementById('source-dot')?.style.background,
    layoutState: document.getElementById('layout-state-row')?.textContent,
    invokes: window.__invokes.map((x) => x.cmd),
  };
});

// 打开数据源下拉，验证列表内容与（必要时）端口失败提示
await page.click('#source-selector');
await page.waitForTimeout(300);
const sourcePopup = await page.evaluate(() => {
    const p = document.getElementById('source-popup');
    return {
        open: p.classList.contains('open'),
        html: p.innerHTML.replace(/\s+/g, ' ').trim(),
        items: Array.from(p.querySelectorAll('.popup-item')).map((el) => ({
            text: el.textContent, disabled: el.classList.contains('popup-item-disabled'),
        })),
    };
});
await page.keyboard.press('Escape');
await page.click('body', { position: { x: 5, y: 5 } });

snapshot.sourcePopup = sourcePopup;
snapshot.settingsDirTooltip = await page.evaluate(
    () => document.getElementById('open-settings-dir-btn')?.title || '',
);

// 控制层默认 pointer-events:none，需先触发 control-peek（等同鼠标靠近底部）
await page.evaluate(() => document.getElementById('canvas').classList.add('control-peek'));

// 面板布局浮层：监控项等特定于数据源的设置
await page.click('#open-layout-modal-btn');
await page.waitForTimeout(200);
const layoutModal = await page.evaluate(() => {
    const m = document.getElementById('layout-modal');
    const cs = getComputedStyle(m);
    const r = m.getBoundingClientRect();
    return {
        open: m.classList.contains('open'),
        coversViewport: cs.position === 'fixed' &&
            r.width >= window.innerWidth - 1 && r.height >= window.innerHeight - 1,
        source: document.getElementById('layout-modal-source')?.textContent,
        stateRow: document.getElementById('layout-state-row')?.textContent,
        slots: [0, 1, 2, 3].map((i) => ({
            items: document.querySelectorAll(`#slot-modules-${i} .slot-module-item`).length,
            selects: Array.from(document.querySelectorAll(`#slot-modules-${i} select`))
                .map((s) => s.options[s.selectedIndex]?.textContent || ''),
        })),
        controlPanelHasLayout: !!document.querySelector('.control-panel .layout-wrap'),
    };
});
// 点击卡片外的遮罩区域关闭
await page.click('#layout-modal-backdrop', { position: { x: 20, y: 20 } });
await page.waitForTimeout(150);
layoutModal.closedByBackdrop = !(await page.evaluate(() =>
    document.getElementById('layout-modal').classList.contains('open')));

snapshot.layoutModal = layoutModal;

// 模型设置浮层：DeepSeek API Key + 峰时时段
// 上一步点击视口边缘可能触发 mouseleave，重新补上 control-peek
await page.evaluate(() => document.getElementById('canvas').classList.add('control-peek'));
await page.click('#open-model-modal-btn');
await page.waitForTimeout(200);
const modelModal = await page.evaluate(() => {
    const m = document.getElementById('model-modal');
    const cs = getComputedStyle(m);
    const r = m.getBoundingClientRect();
    return {
        open: m.classList.contains('open'),
        coversViewport: cs.position === 'fixed' &&
            r.width >= window.innerWidth - 1 && r.height >= window.innerHeight - 1,
        hasApiKeyInput: !!document.querySelector('#model-modal #ds-api-key'),
        apiKeyValue: document.getElementById('ds-api-key')?.value,
        peakItems: document.querySelectorAll('#model-modal #peak-list .peak-item').length,
        controlPanelHasApiKey: !!document.querySelector('.control-panel #ds-api-key'),
        controlPanelHasPeak: !!document.querySelector('.control-panel #peak-list'),
        controlPanelHasSettingsDir: !!document.querySelector('.control-panel #open-settings-dir-btn'),
        settingsDirBelowScreenRow: (() => {
            const btn = document.getElementById('open-settings-dir-btn')?.getBoundingClientRect();
            const row = document.querySelector('.control-panel .screen-row')?.getBoundingClientRect();
            return !!(btn && row && btn.top >= row.bottom - 1);
        })(),
        controlPanelSections: Array.from(document.querySelectorAll('.control-panel .control-label'))
            .map((el) => el.textContent),
    };
});
await page.keyboard.press('Escape');
await page.waitForTimeout(150);
modelModal.closedByEscape = !(await page.evaluate(() =>
    document.getElementById('model-modal').classList.contains('open')));

snapshot.modelModal = modelModal;

snapshot.consoleErrors = consoleErrors;
snapshot.savedSettingsKeys = await page.evaluate(() => {
  try { return Object.keys(JSON.parse(window.__savedSettings || '{}')).sort(); }
  catch { return null; }
});

fs.writeFileSync(OUT, JSON.stringify(snapshot, null, 2));
console.log('snapshot ->', OUT);
console.log('console errors:', consoleErrors.length ? consoleErrors : 'none');

await browser.close();
server.close();
process.exit(consoleErrors.length ? 1 : 0);
