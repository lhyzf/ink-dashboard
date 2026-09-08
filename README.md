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
├── src/                    # 前端（HTML/CSS/JS）
│   ├── index.html
│   ├── style.css
│   └── main.js
├── src-tauri/              # Rust 后端
│   ├── Cargo.toml
│   ├── tauri.conf.json     # Tauri 配置（窗口、前端路径、capabilities）
│   ├── capabilities/       # 权限声明
│   └── src/
│       ├── main.rs         # Tauri 入口 + HTTP 接收器 + 设置持久化
│       ├── lib.rs          # 同 main.rs（lib target）
│       ├── collector_core.rs  # 本地系统信息采集（sysinfo）
│       └── bin/collector.rs   # 独立采集端进程
├── README.md
└── ink-dashboard.command   # macOS 启动脚本
```

## 架构

- **展示端** (Tauri app): 内置 HTTP 接收器 (:8420)，按来源 IP 注册远程源
- **采集端** (ink-collector): `ink-collector --target=IP:8420`，POST 推送系统信息
- **本地采集**: 展示端同时采集本机数据
- **设置持久化**: JSON 文件保存在 exe 同目录

## 关键设计

- 固定 1280×720 画布，CSS `transform: scale()` 整体缩放
- 支持显示比例矫正（如 2:1 墨水屏投屏去拉伸）
- 屏幕切换动画：黑白条纹 clip-path 划过，清除墨水屏残影
- 控制层：鼠标靠近底部 80px 浮现
- **每源面板布局**：设置按源（本地 / 各远程 IP）分别保存。默认共享一份模板，编辑某源时自动派生该源专属副本（copy-on-write），磁盘/网络接口选择互不干扰；某源配置的磁盘/接口在其设备上不可用时明确标出。控制面板「面板布局」区显示当前布局归属，可「设为所有源默认 / 恢复默认」
