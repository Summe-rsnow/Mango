<div align="center">

<img src="assets/logo.svg" alt="Mango Logo" width="112" />

# Mango

**轻量高性能原生本地漫画阅读器**

在一个清爽克制的原生桌面窗口内完成本地漫画库扫描、系列管理、元信息编辑、阅读进度持久化与沉浸式阅读体验。  
基于 **Rust + [NSH](https://github.com/longbridge/nsh) (`0.7.2`) + [Bento](https://github.com/Summe-rsnow/Bento) `v1.4.0`** 构建，纯原生渲染，无 JavaScript 运行时开销。

<p>
  <a href="https://github.com/Summe-rsnow/Mango/releases"><img src="https://img.shields.io/badge/Version-v1.1.1-10b981?style=flat-square" alt="Version v1.1.1" /></a>
  <img src="https://img.shields.io/badge/Rust-2024-orange?style=flat-square&logo=rust" alt="Rust 2024" />
  <img src="https://img.shields.io/badge/Platform-Windows-0ea5e9?style=flat-square" alt="Platform Windows" />
  <img src="https://img.shields.io/badge/UI-NSH%20Native-6366f1?style=flat-square" alt="UI NSH Native" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache--2.0-146c2e?style=flat-square" alt="License Apache-2.0" /></a>
</p>

<p>
  <a href="#-核心特性">核心特性</a> ·
  <a href="#-快速开始">快速开始</a> ·
  <a href="#-项目结构">项目结构</a> ·
  <a href="#-家族工具集">家族工具集</a> ·
  <a href="https://github.com/Summe-rsnow/Mango/releases">下载 Release</a>
</p>

</div>

---

## ✨ 核心特性

- **📚 本地书库与归档扫描**
  - 支持文件夹章节、单话扁平目录以及混合 `.cbz` / `.zip` 归档，内置自然数字排序（`2 < 10`）并自动忽略 `__MACOSX` 等隐藏条目。
  - 基于嵌入式 `redb` 数据库持久化系列记录、章节索引、自定义封面、筛选排序偏好与阅读进度，只读扫描绝不改写磁盘原目录或图片文件名。
- **🗂️ 高效浏览、筛选与批量管理**
  - 基于 `virtual_list` 虚拟网格与零行级信号流畅渲染大书库，支持实时关键词搜索、状态筛选（`全部` / `待看` / `看完` / `搁置` / `收藏`）以及按名称或状态升/降序排序。
  - 支持右键上下文菜单快捷收藏/设置状态/快速编辑，以及多选批量设置收藏与阅读状态。
  - 漫画库与收藏页顶部自动展示**继续阅读**横幅，一键直达上次阅读的章节与页码。
- **🏷️ 系列详情与元数据编辑**
  - 展示封面、作者、语言、类型、标签胶囊、简介、章节列表与进度恢复按钮；支持内联编辑或快速编辑弹窗，并通过 `bento::ui::tag_input` 增删标签。
  - 内置**更换封面**弹窗，支持从前 3 话页面中挑选或上传本地图片。
- **📖 沉浸式阅读器**
  - 全窗无边框沉浸画布，阅读界面始终采用深色沉浸配色（不受外部浅色主题影响）；支持**滚动**（虚拟化垂直长图流）与**翻页**（单页 / 双页跨页，支持从右到左 RTL 日漫方向）。
  - 支持 4 种适配模式（`宽度` / `高度` / `最佳` / `原图`）、`0.25x–5.0x` 缩放与拖拽平移、点击画布唤醒或隐藏悬浮 HUD 顶栏（含可随顶栏一并隐藏的右上角最小化 / 最大化 / 关闭窗口按钮）与底部页码胶囊（点击页码即可输入页数精准跳页），以及章节目录弹窗与阅读器快捷设置弹窗。
  - 完整键盘操作：`ArrowLeft` / `ArrowRight` / `ArrowUp` / `ArrowDown` / `Space` 翻页或滚动，`+` / `-` / `0` 缩放与重置，`F` 切换全屏，`Esc` 关闭弹窗或退出阅读器；进度 500ms 防抖保存并在切换/退出时立即落盘。
- **🌐 双语界面与原生桌面体验**
  - 原生支持**简体中文 (`zh-CN`) / English (`en-US`)** 即时切换（含关于与更新弹窗、标题栏控件、全页视图及提示文案）与**跟随系统 / 浅色 / 深色**三模式外观。
  - 自动记忆窗口位置与尺寸，集成 **GitHub Releases** 新版本检查。

---

## 🚀 快速开始

### 环境要求

- [Rust](https://www.rust-lang.org/tools/install)（Edition 2024，`rust-version = "1.97"`）
- [NSH CLI](https://nsh.dev/docs/installation)（`0.7.2+`）

### 运行与检查

```bash
cargo check --all-targets
cargo test
nsh check
nsh test
nsh run
```

---

## 📁 项目结构

```text
Mango/
├── .github/workflows/
│   └── release.yml         # Tag 推送自动构建并发布 GitHub Release 工作流
├── assets/                 # 应用图标、品牌矢量标（logo-mark.svg / logo.svg）与托盘图标
├── Cargo.toml              # Crate 元信息与依赖（Bento v1.4.0 / NSH 0.7.2 / redb / zip）
├── nsh.json                # 应用元信息、版本号（1.1.1）、窗口配置与主题声明
├── theme.json              # 浅色 / 深色语义色 Token（含 reader-canvas / reader-overlay / star-active）
├── DESIGN.md               # 设计规范、布局架构、动效清单与无障碍约定
├── src/
│   ├── lib.rs              # 根组件 App（#[native_module]）与 APP_META 常量
│   ├── main.rs             # 桌面二进制入口（1160×740，单实例 com.xcmm.mango）
│   ├── shell.rs            # 主窗口壳层、48px 标题栏、侧边栏、全局快捷键与浮层编排
│   ├── image_loader.rs     # 磁盘图片路径与 CBZ/ZIP 归档页面解码（有界 LRU 缓存）
│   ├── db/                 # redb 初始化、数据模型与 CRUD / 进度 / 清理操作
│   ├── scanner/            # 本地目录与 CBZ/ZIP 归档自然排序扫描器
│   ├── i18n/               # zh-CN / en-US 双语本地化词典与格式化辅助函数
│   ├── store/              # 私有 Signal 状态中心与纯命令/查询接口（零 pub Signal）
│   ├── ui/                 # 基于 Bento 的语义组件封装与图标重导出
│   ├── views/              # 书库/收藏网格、系列详情、沉浸式阅读器与设置页面
│   └── dialogs/            # 关于与更新、快速编辑、更换封面模态框
└── tests/
    └── screen.rs           # Rust Headless 端到端 UI 交互测试
```

---

## 🍱 家族工具集

| 工具 | 当前版本 | 仓库地址 | 定位与职责 |
|---|---|---|---|
| **Bento** | `v1.5.0` | [Summe-rsnow/Bento](https://github.com/Summe-rsnow/Bento) | 共享原生 UI 组件库、统一 24×24 图标库与桌面壳基础设施 |
| **Wonton** | `v1.5.0` | [Summe-rsnow/Wonton](https://github.com/Summe-rsnow/Wonton) | 专为 Antigravity 打造的进程级独立代理与多账号额度管理工具 |
| **Sundae** | `v1.3.0` | [Summe-rsnow/Sundae](https://github.com/Summe-rsnow/Sundae) | 专为 Windows Scoop 打造的轻快原生桌面软件包管理器 |
| **Ramen** | `v1.3.1` | [Summe-rsnow/Ramen](https://github.com/Summe-rsnow/Ramen) | 专为 Windows 打造的极速桌面文件搜索与即时索引检索工具 |
| **Mango** | `v1.1.1` | [Summe-rsnow/Mango](https://github.com/Summe-rsnow/Mango) | 轻量高性能原生本地漫画阅读器 |
| **Baozi** | `v1.0.0` | [Summe-rsnow/Baozi](https://github.com/Summe-rsnow/Baozi) | 轻量、原生的 Steam 加速、脚本注入、账号切换与原生挂卡工具 |

---

## 📄 开源协议

本项目基于 [Apache License 2.0](LICENSE) 开源。
