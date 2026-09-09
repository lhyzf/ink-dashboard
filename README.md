# Ink Dashboard

墨水屏仪表盘 — Tauri v2 (Rust + HTML/CSS/JS)

## 前置依赖

- Rust (rustup)
- Tauri CLI v2: `cargo install tauri-cli --version "^2"`

## 开发

```bash
# 启动开发模式（热重载前端，Rust 变更需重启）
cargo tauri dev
```

`tauri.conf.json` 中 `build.beforeDevCommand` 会自动启动前端 dev server (python3 http.server :1420)。

## 构建 Release

```bash
# 正确方式：使用 cargo tauri build
cargo tauri build --no-bundle

# 生成 .app + DMG（macOS）
cargo tauri build
```

**不要使用** `cargo build --release --manifest-path src-tauri/Cargo.toml` — 这会跳过 Tauri 的前端资源嵌入流程，导致 WebView 加载不到最新的 HTML/JS/CSS。

## 运行

```bash
# 直接运行构建产物
./src-tauri/target/release/ink-dashboard

# 或使用启动脚本
./ink-dashboard.command
```

## 项目结构

```
ink-dashboard/
├── src/                    # 前端（HTML/CSS/ES Module）
│   ├── index.html
│   ├── style.css
│   └── js/
│       ├── main.js           启动入口：定时器、全屏、初始化流程
│       ├── constants.js      屏幕/画布/模块元数据常量
│       ├── state.js          全局可变状态（集中读写，含 setter）
│       ├── format.js         格式化、时间计算、磁盘标识
│       ├── dom.js            DOM 引用、弹出层、槽位容器定位
│       ├── settings.js       每源布局、画布缩放、持久化
│       ├── charts.js         Canvas 折线图
│       ├── screens.js        时钟、峰谷、余额、切换动画
│       ├── modules.js        模块构建、槽位渲染、数据源切换、数据渲染
│       └── controls.js       控制面板
├── src-tauri/              # Rust 后端
│   ├── Cargo.toml
│   ├── tauri.conf.json     # Tauri 配置（窗口、前端路径、capabilities）
│   ├── capabilities/       # 权限声明
│   └── src/
│       ├── main.rs         # Tauri 入口
│       ├── lib.rs          # HTTP 接收器 + 设置持久化 + DeepSeek
│       ├── collector_core.rs  # 本地系统信息采集（sysinfo）
│       └── bin/collector.rs   # 独立采集端进程
├── tools/verify/           # 无头浏览器验收脚本（见下）
├── README.md
└── ink-dashboard.command   # macOS 启动脚本
```

## 架构

- **展示端** (Tauri app): 内置 HTTP 接收器 (:8420)，按来源 IP 注册远程源
- **采集端** (ink-collector): `ink-collector --target=IP:8420`，POST 推送系统信息
- **本地采集**: 展示端同时采集本机数据
- **设置持久化**: JSON 保存在应用数据目录（macOS: `~/Library/Application Support/com.inkdashboard.dashboard/`），
  控制面板「设置文件 → 打开配置文件夹」可直接打开；每次写入前把上一份改名为 `*.bak.json`，
  始终保留两份，主文件损坏时自动回退备份

## 验收

`tools/verify/` 下有一套无头浏览器验收脚本：桩掉 Tauri 接口、冻结时间、喂入确定性数据，
抓取 DOM 结构与 Canvas 像素，用于确认重构没有改变 UI。

```bash
# CHROME_PATH 指向 Playwright 缓存的 Chromium（headless shell 即可）
# NODE_PATH 指向安装了 playwright-core 的 node_modules
export CHROME_PATH=~/Library/Caches/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-mac-arm64/chrome-headless-shell
export NODE_PATH=/path/to/node_modules
node tools/verify/capture.mjs tools/verify/after.json     # 抓当前快照
node tools/verify/compare.mjs tools/verify/baseline.json tools/verify/after.json
```

`baseline.json` 是改动前的基准，改动后重跑并对比即可。

## 关键设计

- 固定 1280×720 画布，CSS `transform: scale()` 整体缩放
- 支持显示比例矫正（如 2:1 墨水屏投屏去拉伸）
- 屏幕切换动画：黑白条纹 clip-path 划过，清除墨水屏残影
- 控制层：鼠标靠近底部 80px 浮现；只保留全局设置（界面/默认/定时/动画/比例等），
  次要设置通过浮层打开：「配置监控项…」→ 面板布局，「余额与峰谷…」→ 模型设置；
  打开配置文件夹的入口固定在控制条最前、与屏幕按钮上下排列
- **每源面板布局**：设置按源（本地 / 各远程 IP）分别保存。默认共享一份模板，编辑某源时自动派生该源专属副本（copy-on-write），磁盘/网络接口选择互不干扰；某源配置的磁盘/接口在其设备上不可用时明确标出。浮层顶部显示当前布局归属，可「设为所有源默认 / 恢复默认」
