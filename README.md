<div align="center">

<img src="assets/logo.svg" alt="Mango Logo" width="104" />

# Mango

**轻量高性能原生本地漫画阅读器**

基于 **Rust + [NSH](https://github.com/longbridge/nsh) + [Bento](https://github.com/Summe-rsnow/Bento)** 构建，纯原生渲染，无 JavaScript 运行时开销。

<p>
  <a href="https://github.com/Summe-rsnow/Mango/releases"><img src="https://img.shields.io/github/v/release/Summe-rsnow/Mango?style=flat-square&label=Release&color=10b981" alt="Latest Release" /></a>
  <img src="https://img.shields.io/badge/Rust-2024-orange?style=flat-square&logo=rust" alt="Rust 2024" />
  <img src="https://img.shields.io/badge/Platform-Windows-0ea5e9?style=flat-square" alt="Platform Windows" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache--2.0-146c2e?style=flat-square" alt="License Apache-2.0" /></a>
</p>

<p>
  <a href="https://github.com/Summe-rsnow/Mango/releases">下载 Release</a> ·
  <a href="https://github.com/Summe-rsnow/Bento#-家族工具集">Bento 家族工具集</a>
</p>

</div>

---

## ✨ 核心特性

- **本地书库与归档扫描**：支持目录章节、单话目录与 `.cbz` / `.zip` 归档，自然排序且只读扫描不修改原文件，基于 `redb` 持久化书库与阅读进度。
- **高效浏览与管理**：虚拟化网格流畅承载大书库，支持实时搜索、阅读状态/收藏筛选、排序、批量操作、右键菜单与顶部「继续阅读」入口。
- **元信息与封面编辑**：支持编辑作者、语言、类型、标签与简介，并可从章节页面选取或上传自定义封面。
- **沉浸式阅读器**：独立深色阅读画布，支持**滚动**与**翻页**（单页 / 双页 / RTL 日漫方向）、多种适配与缩放拖拽、点击显隐悬浮 HUD 与跳页、完整键盘控制（方向键 / `Space` / `+` `-` `0` / `F` 全屏 / `Esc`）。
- **双语与桌面体验**：原生支持简体中文 / English 实时切换、浅色 / 深色 / 跟随系统主题、窗口位置记忆与 GitHub Releases 更新检测。

---

## 🚀 快速开始

### 下载安装

前往 [GitHub Releases](https://github.com/Summe-rsnow/Mango/releases) 下载 Windows 安装包（`.exe`）或便携包（`.zip`）。

### 从源码运行

需要 [Rust](https://www.rust-lang.org/tools/install)（Edition 2024）与 [NSH CLI](https://nsh.dev/docs/installation)：

```bash
nsh run                        # 运行开发版
nsh check && nsh test          # 检查与测试
nsh package --target windows   # 打包 Windows 发行版
```

---

## 📄 开源协议

[Apache License 2.0](LICENSE) · 属于 [Bento 家族工具集](https://github.com/Summe-rsnow/Bento#-家族工具集)
