# Howff 0.20.0

- 在 **START → 收藏布局** 切换网格和卡带架。选中游戏后可预览存档截图，启动和返回时能看到卡带插入和弹出。
- 收藏页更新了三套主题的山景、湖面和营地动效。翻卡时复用封面，连续按 **B** 从游戏库返回时保留收藏缩略图。
- 游戏内按 **FN + X** 打开暂停菜单，查看时间、电量和无线连接。保存时默认选中新槽位，覆盖旧档需要确认。
- 支持即时存档的单机游戏每 60 秒保留一次进度，轮换保存最近两份。手动槽和退出时的自动存档分开保留。
- 在 **A → 存档 → 联机存档** 选择以前的联机记录，房主可从该记录建房，好友加入时同步进度。
- 启动器和游戏内菜单使用 Mirui 0.63.0。导航、联机和插卡音效分轨混音。

## 安装与更新

下载本页的 **howff-0.20.0-arm64.tar.gz**。首次安装时，解压并将 `howff` 文件夹复制到游戏卡，在掌机文件管理器中运行 **Install Howff.sh**。

已安装 Howff 时，将安装包归档放到游戏卡，结束游戏与房间，在 **START → 应用管理 → 安装更新** 中选择归档并确认。安装后在应用管理中查看版本，两台掌机使用同一版本联机。

[安装与更新](https://github.com/W-Mai/howff/blob/v0.20.0/docs/installation.md) · [使用说明](https://github.com/W-Mai/howff/blob/v0.20.0/docs/usage.md) · [游戏兼容性](https://github.com/W-Mai/howff/blob/v0.20.0/docs/compatibility.md)

## 源码与校验

`SHA256SUMS` 提供下载文件的 SHA-256，`build-info.json` 记录应用、界面和构建资产的版本与摘要。应用源码随安装包发布。Rust 依赖与第三方组件的源码下载见下方链接，许可证与来源见 `docs/third-party.md`。

### 第三方源码

- [RetroArch 1.22.2](https://codeload.github.com/libretro/RetroArch/tar.gz/refs/tags/v1.22.2) 与 [游戏内菜单补丁和构建说明](https://github.com/W-Mai/howff/tree/v0.20.0/native/retroarch_overlay)
- [Linux 内核](https://github.com/W-Mai/howff/releases/download/v0.15.0/arkos-kernel-c6b78a0.tar.gz)
- [GCC](https://github.com/W-Mai/howff/releases/download/v0.15.0/gcc-16-16-20260315-source.tar.gz)
- [SDL2](https://github.com/W-Mai/howff/releases/download/v0.15.0/SDL2-2.32.10.tar.gz)
- [Nestopia](https://github.com/W-Mai/howff/releases/download/v0.15.0/nestopia-7dfdc25-footer1-source.tar.gz)
- [Rust 依赖源码](https://github.com/W-Mai/howff/releases/download/v0.20.0/howff-0.20.0-rust-sources.tar.gz)
- [无线驱动与配网源码](https://github.com/W-Mai/howff/releases/download/v0.15.0/howff-0.15.0-wireless-source.tar.gz)
