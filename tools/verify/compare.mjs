// 对比两份快照，用于确认重构没有改变 UI
// 用法：node tools/verify/compare.mjs <基线.json> <改动后.json>
import fs from 'node:fs';

const a = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
const b = JSON.parse(fs.readFileSync(process.argv[3], 'utf8'));

// 这些是本次明确要求新增/调整的部分，差异属预期
const EXPECTED = [
    'controlPanel',     // 布局/模型设置移入浮层，配置文件夹入口前置
    'canvases',         // 数据/绘制细节
    'invokes',          // 新增 get_receiver_status / get_settings_dir_path 等
    'sourcePopup',      // 基线未采集
    'settingsDirShown', // 基线未采集
    'settingsDirTooltip', // 基线未采集
    'layoutModal',      // 基线未采集
    'modelModal',       // 基线未采集
];

// 控制条高度随其内容变化（布局编辑器移入浮层后变矮），属预期
const ALLOWED_PREFIXES = ['styles.control-overlay'];

// 磁盘信息行新增了装载点（本次明确要求），对比前先抹平这一处
const MOUNT_RE = /(>[^<]+?) \(([^)]*)\) · /g;
const stripMount = (s) => (s || '').replace(MOUNT_RE, '$1 · ');

function walk(x, y, path, out) {
    if (path === 'dashboard') { x = stripMount(x); y = stripMount(y); }
    if (typeof x !== typeof y) { out.push(`${path}: 类型 ${typeof x} → ${typeof y}`); return; }
    if (x && y && typeof x === 'object') {
        const keys = new Set([...Object.keys(x), ...Object.keys(y)]);
        for (const k of keys) walk(x?.[k], y?.[k], path ? `${path}.${k}` : k, out);
        return;
    }
    if (x !== y) out.push(`${path}:\n    - ${JSON.stringify(x)}\n    + ${JSON.stringify(y)}`);
}

let failed = false;
for (const key of Object.keys(a)) {
    if (key === 'consoleErrors') continue;
    const out = [];
    walk(a[key], b[key], key, out);
    const real = out.filter((l) => !ALLOWED_PREFIXES.some((p) => l.startsWith(p)));
    const allowed = out.length - real.length;
    if (real.length) {
        console.log(`\n### ${key} ${EXPECTED.includes(key) ? '(预期差异)' : '(!!! 非预期差异 !!!)'}`);
        real.forEach((l) => console.log('  ' + l));
        if (!EXPECTED.includes(key)) failed = true;
    } else if (allowed) {
        console.log(`### ${key} 一致（${allowed} 处已放行的预期差异）`);
    } else {
        console.log(`### ${key} 一致`);
    }
}

const errA = a.consoleErrors || [], errB = b.consoleErrors || [];
console.log(`\n控制台错误：基线 ${errA.length} → 现在 ${errB.length}`);
errB.forEach((e) => console.log('  ' + e));
if (errB.length) failed = true;

console.log(failed ? '\n结果：存在非预期差异' : '\n结果：通过（差异均为预期）');
process.exit(failed ? 1 : 0);
