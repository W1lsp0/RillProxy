# RillProxy

RillProxy 是面向 Android Root 设备的透明代理管理模块。当前版本为 **v0.2.0**，已在 Android 15 ARM64 的 KernelSU 环境下验证 Mihomo、策略组读取、节点测速与代理联网。测试采用手动部署，尚未验证管理器刷入和重启自启。

## 模块内管理

| 页面 | 操作 |
| --- | --- |
| 概览 | 查看服务、当前文件和内存占用，启动、停止或重启代理 |
| 代理 | 切换模式、策略与节点，进行单节点或分组延迟测试，查看流量、连接和规则，更新已有代理与规则提供者 |
| 应用 | 搜索包名，维护黑白名单 |
| 日志 | 查看核心、服务与网络切换日志，调整核心日志级别 |
| 设置 | 切换配置文件，设置透明代理端口、IPv6、Wi-Fi 策略、SSID 名单和定时更新 |

代理页通过设备上的 Rust 控制器访问本机 Clash API。需要安装 curl，带密钥的配置还需 yq。实际功能取决于核心及其 API 支持。代理模式和日志级别即时生效，重启后以文件为准。保存服务配置或应用名单会重启正在运行的服务。配置文件来自对应核心目录，不会上传。

<img src="docs/webui-preview.png" width="276" alt="概览示例"> <img src="docs/proxy-preview.png" width="276" alt="代理管理示例">

## 使用

1. 备份现有配置，停用旧代理模块并重启。RillProxy 独立使用 `/data/adb/rillproxy`，不会自动迁移或删除旧模块数据。两个模块的端口和路由表可能冲突。
2. 通过 Magisk、KernelSU 或 APatch 管理器安装构建生成的 ZIP。安装包包含控制器和 WebUI，代理核心与辅助工具需在安装时选择下载或另行准备。
3. 为所选核心准备可用的配置和节点。配置文件在 `/data/adb/rillproxy/<核心目录>/`，主配置为 `settings.ini`。手动编辑文件前先停止服务。请勿直接覆盖为旧版脚本或整份旧配置。
4. 在提供 KernelSU 兼容接口的管理器中打开 WebUI。没有该接口时可以使用命令行。应用列表按包名检索，保存名单会重写 `package.list.cfg`，保留上一版本的 `.bak`。

```sh
su -c 'rillproxyctl profile'
su -c 'rillproxyctl start'
su -c 'rillproxyctl stop'
su -c 'rillproxyctl restart'
su -c 'rillproxyctl t help'
```

Mihomo（clash）和 sing-box 支持 redirect、tproxy、mixed、enhance、tun。Xray 和 V2Fly 使用 tproxy。Hysteria 支持 redirect、tproxy 和 enhance。实际可用模式取决于核心配置与系统内核。

日志在 `/data/adb/rillproxy/run/`。创建 `/data/adb/rillproxy/manual` 后重启可关闭自动启停。卸载会删除 RillProxy 的数据目录，请提前备份。

## 构建与测试

Linux x86_64 环境需要 Rust 1.89+、Android NDK、Node.js、npm、zip 和 unzip。将 ANDROID_NDK_HOME 指向 NDK 根目录。

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android
cargo test --manifest-path controller/Cargo.toml --locked
./build.sh
```

- `controller/` 包含 Rust 控制器，处理进程识别、启停编排、并发锁、配置写入、应用 UID、Wi-Fi 策略和地址变更。
- `rillproxy/scripts/` 保留 Android Shell 适配，包括核心启动参数、规则下发、订阅和工具更新。
- `ui/` 使用 TypeScript、Tailwind CSS 和 Lucide。构建产物放在 `webroot/`，离线运行。
- `tests/smoke.sh` 需要 mksh 和 BusyBox，在临时目录模拟系统网络命令。浏览器测试 `node tests/webui.cjs` 需要 playwright-core 和 Chrome，可通过 CHROME 指定路径。测试使用模拟数据并生成预览截图。

## 来源

基于 [taamarin/box_for_magisk](https://github.com/taamarin/box_for_magisk/tree/75d7150) 修改，保留 [GPL-3.0 许可证](LICENSE)。旧版文档存放于 `docs/upstream/`，其中的路径和命令仅适用于旧项目。界面导航参考 [CustomMyKeymint](https://github.com/ITxiao6666/CustomMyKeymint/tree/4cd0ff6/webui/src/vue)。
