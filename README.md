<div align="center">

<img src="assets/logo.svg" alt="Mango Logo" width="104" />

# Mango

**轻量高性能原生本地漫画与小说阅读器**

基于 **Rust + [NSH](https://github.com/longbridge/nsh) + [Bento](https://github.com/Summe-rsnow/Bento)** 构建，纯原生渲染，无 JavaScript 运行时开销。

<p>
  <a href="https://github.com/Summe-rsnow/Mango/releases"><img src="https://img.shields.io/github/v/release/Summe-rsnow/Mango?style=flat-square&label=Release&color=10b981" alt="Latest Release" /></a>
  <img src="https://img.shields.io/badge/Rust-2024-orange?style=flat-square&logo=rust" alt="Rust 2024" />
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Android-0ea5e9?style=flat-square" alt="Platform Windows and Android" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache--2.0-146c2e?style=flat-square" alt="License Apache-2.0" /></a>
</p>

<p>
  <a href="https://github.com/Summe-rsnow/Mango/releases">下载 Release</a> ·
  <a href="https://github.com/Summe-rsnow/Bento#-家族工具集">Bento 家族工具集</a>
</p>

</div>

---

## ✨ 核心特性

- **本地书库与多格式扫描**：支持漫画目录章节、单话目录、`.cbz` / `.zip` 归档，以及本地 **`.epub`**（自动解析封面、目录与内联插图）与 **`.txt`**（自动识别 UTF-8/GBK 编码、正则分章与文件夹分章），自然排序且只读扫描不修改原文件，基于 `redb` 持久化书库与阅读进度。
- **高效浏览与管理**：虚拟化网格流畅承载大书库，支持实时搜索、漫画/小说/阅读状态/收藏筛选、排序、批量操作、右键菜单与顶部「继续阅读」入口。
- **元信息与封面编辑**：支持编辑作者、语言、类型、标签与简介，并可从章节页面选取或上传自定义封面。
- **沉浸式漫画阅读器**：独立深色阅读画布，支持**滚动**与**翻页**（单页 / 双页 / RTL 日漫方向）、多种适配与缩放拖拽、点击显隐悬浮 HUD 与跳页、完整键盘控制（方向键 / `Space` / `+` `-` `0` / `F` 全屏 / `Esc`）。
- **沉浸式小说阅读器与原生翻页动画**：支持**左右平移（Slide）**、**覆盖翻页（Cover，带页边阴影）**、**淡入淡出（Fade）**与**上下滚动**四种模式（遵循系统减弱动态设置）；支持桌面宽屏**单栏 / 双栏**摊开排版、5 套护眼主题（白纸 / 羊皮纸 / 护眼绿 / 深灰 / 纯黑）、字号/行距/页边距实时调节、EPUB 插图内联与全屏灯箱预览、以及纯 Rust 词组优先**繁转简**。
- **双端原生体验（Desktop & Android）**：支持 Windows / macOS / Linux 桌面端与 Android Edge-to-Edge 移动端自适应界面（刘海屏/手势条安全区适配、44pt 触控目标、底部悬浮胶囊导航栏滚动自动隐显、底部 Action Sheet 快捷操作、硬件返回键栈、设置页文件导入与单页图片保存）；原生支持简体中文 / English 实时切换、浅色 / 深色 / 跟随系统主题、窗口位置记忆与 GitHub Releases 更新检测。

---

## 🚀 快速开始

### 下载安装

前往 [GitHub Releases](https://github.com/Summe-rsnow/Mango/releases) 下载 Windows 安装包（`.exe`）、便携包（`.zip`）或 Android 安装包（`.apk`）。

### 从源码运行

需要 [Rust](https://www.rust-lang.org/tools/install)（Edition 2024）与 [NSH CLI](https://nsh.dev/docs/installation)：

```bash
nsh run                        # 运行开发版
nsh check && nsh test          # 检查与测试
nsh package --target windows   # 打包 Windows 发行版
nsh package --target android   # 打包 Android APK
```

---

## 📄 开源协议

[Apache License 2.0](LICENSE) · 属于 [Bento 家族工具集](https://github.com/Summe-rsnow/Bento#-家族工具集)
