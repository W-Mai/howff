# Howff 0.20.1

- 收藏页左上角换成圆形像素小人头像，进入游戏库时头像保持原位。
- 选房、搜索、配对和恢复网络时，山景和湖面随主题变化。小屏幕上也能看清连接状态图标。
- 更新应用截图和双机演示动画，展示从收藏页建房、加入和仅组网的操作。

## 安装与更新

下载本页的 **howff-0.20.1-arm64.tar.gz**。首次安装时，解压并将 `howff` 文件夹复制到游戏卡，在掌机文件管理器中运行 **Install Howff.sh**。

已安装 Howff 时，将安装包归档放到游戏卡，结束游戏与房间，在 **START → 应用管理 → 安装更新** 中选择归档并确认。安装后在应用管理中查看版本，两台掌机使用同一版本联机。

[安装与更新](https://github.com/W-Mai/howff/blob/v0.20.1/docs/installation.md) · [使用说明](https://github.com/W-Mai/howff/blob/v0.20.1/docs/usage.md) · [游戏兼容性](https://github.com/W-Mai/howff/blob/v0.20.1/docs/compatibility.md)

## 源码与校验

`SHA256SUMS` 提供下载文件的 SHA-256，`build-info.json` 记录应用、界面和构建资产的版本与摘要。应用源码随安装包发布。Rust 依赖与第三方组件的源码下载见下方链接，许可证与来源见 `docs/third-party.md`。

### 第三方源码

- [RetroArch 1.22.2](https://codeload.github.com/libretro/RetroArch/tar.gz/refs/tags/v1.22.2) 与 [游戏内菜单补丁和构建说明](https://github.com/W-Mai/howff/tree/v0.20.1/native/retroarch_overlay)
- [Linux 内核](https://github.com/W-Mai/howff/releases/download/v0.15.0/arkos-kernel-c6b78a0.tar.gz)
- [GCC](https://github.com/W-Mai/howff/releases/download/v0.15.0/gcc-16-16-20260315-source.tar.gz)
- [SDL2](https://github.com/W-Mai/howff/releases/download/v0.15.0/SDL2-2.32.10.tar.gz)
- [Nestopia](https://github.com/W-Mai/howff/releases/download/v0.15.0/nestopia-7dfdc25-footer1-source.tar.gz)
- [Rust 依赖源码](https://github.com/W-Mai/howff/releases/download/v0.20.1/howff-0.20.1-rust-sources.tar.gz)
- [无线驱动与配网源码](https://github.com/W-Mai/howff/releases/download/v0.15.0/howff-0.15.0-wireless-source.tar.gz)
