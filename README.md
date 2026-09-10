# Ink Dashboard

墨水屏系统仪表盘，基于 Tauri v2 (Rust + 原生 HTML/CSS/JS)。

固定 1280×720 画布整屏缩放，支持比例矫正与黑白条纹/闪烁清屏动画以适配墨水屏。可监控本机或局域网内其他设备的 CPU、GPU、内存、磁盘与网络状态。前端零第三方依赖。

## 特性

- 4 个自由组合的槽位，每个可切换图表/文字模式
- 支持本地采集 + 多个远程采集端，布局按数据源独立保存
- 仪表盘 / 时钟两屏，支持手动与定时切换
- 显示比例矫正、清屏动画
- 峰谷时段标签、DeepSeek 账户余额显示

## 开发

环境要求、开发调试与打包分发均参见 [Tauri v2 官方文档](https://tauri.app/start/prerequisites/)。

> 构建时请使用 `cargo tauri build`（或 `npm run build`）。直接执行 `cargo build --release` 会跳过 Tauri 的前端资源嵌入流程，导致 WebView 加载不到最新的前端文件。

> GPU 信息与网卡友好名依赖 `system_profiler`、`ioreg`、`networksetup` 等 macOS 专有命令，其他平台会降级为 `Unknown`。

## 运行

```bash
./src-tauri/target/release/ink-dashboard
```

接收器默认监听 `0.0.0.0:8420`，可用 `--receiver-port=9000` 覆盖。

在其他设备上运行采集端，把系统信息推送到展示端：

```bash
./src-tauri/target/release/ink-collector --target=<展示端IP>:8420
```

## 免责声明

本项目为个人自用工具，按「原样」提供，不保证可用性、稳定性与准确性，作者不对使用本软件造成的任何损失负责。请勿用于生产环境或商业用途。

接收器无鉴权且数据为明文传输，请仅在可信内网中使用。

## 许可证

[MIT](./LICENSE) © 2026 lhyzf
