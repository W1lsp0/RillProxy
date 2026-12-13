# RillProxy

RillProxy 用 Android Root 手机为连接 Wi-Fi 热点和 USB 共享的设备提供透明代理。当前版本为 **v0.4.5**，已在 Android 15 ARM64 的 KernelSU 环境下验证 Mihomo、策略组读取、节点测速与代理联网。测试采用手动部署，尚未验证管理器刷入和重启自启。

## 热点分流

推荐使用 Mihomo、enhance 和 IPv6。手机自身与接入设备均按分流规则联网。系统热点和代理服务是两个独立开关。停止代理后，Android 仍可能继续直接共享网络。

- 私有配置放在手机的 `/data/adb/rillproxy/clash/`。准备好含有 `PROXY` 策略组的 YAML，安装 Mike Farah yq v4 到模块的 `bin/yq`，并在 `/data/adb/rillproxy/hotspot.list` 中每行写一个需要使用共享策略的文件名，包含扩展名。重启服务后生效。列表外的配置保留各自的规则。
- [共享策略](rillproxy/policies/hotspot.yaml) 包含 DNS、嗅探、分流顺序和规则源。运行时合并进私有副本，保留节点和策略组，控制端口请使用本机地址。规则按顺序匹配，国内和内网直连，Google 和境外走代理，Apple 和微软的指定 CDN 直连。
- 在共享策略的 enhance 和 tproxy 模式下，接入设备使用网关或手动指定 DNS 时，UDP 和 TCP 53 查询均交给 Mihomo。开启 IPv6 后同时接管 IPv6 传输。共享策略沿用 `dns.ipv6: false`，不返回 AAAA 地址。DoH、DoT、DoQ、VPN 内部解析和应用缓存不在接管范围内。
- 共享策略在 enhance 和 tproxy 模式下使用 Mihomo 的 gVisor TUN 处理热点外网 UDP，避免与热点机上的应用争用回包端口。保留 TCP、普通 DNS、内网和本机原有路径。此功能使用 `rpudp0`、路由表 2025 和标记 `0x52000000/0xff000000`，需要支持 gVisor 的核心。表已占用或核心未持有该接口时，UDP 沿用 TPROXY。检查 `ip -s link show rpudp0` 可查看收发统计。
- 控制器从 Android 的 `local_network` 路由表识别共享接口，再按 `ap.list.cfg` 的 allow 列表筛选。热点变化后自动更新。请保留本机回环端口 1054 和名称 `rillproxy-resolver` 供运行时使用。检查 `iptables -t mangle -nvL RILLPROXY_DNS` 和 `ip6tables -t mangle -nvL RILLPROXY_DNS` 的计数可确认命中情况。
- 共享策略使用 `dns.enhanced-mode: normal`。保留上游 DNS 策略，关闭共享 IP 到缓存域名的反向映射。没有可识别域名的透明连接按 IP 规则和默认策略处理。
- 在开启 IPv6 的共享策略下，控制器检查 Android 热点上行加速。如果接口的 IPv6 流量由优先级 2 的 `tether_upstream6` 处理，且没有其他 IPv6 或通用过滤器，就在该接口添加优先级 1 的 `matchall`，让握手和后续数据都经过内核转发规则。支持 `tc monitor` 的设备还会监听 IPv6 过滤器变化。系统单独重建转发规则时，控制器会重新检查。检测到其他 IPv6 或通用过滤器时会撤回自己的规则。此操作可能增加热点机耗电。停止服务或撤销共享时只清理本模块创建的过滤器。可在 `run/tether-v6/` 查看已处理的接口，命令失败时检查 `run/tether-error.log`。
- HTTP、TLS 和 QUIC 嗅探结果用于分流。嗅探器保留客户端指定的目标 IP，HTTP 也遵循此策略。原本以域名发起的连接仍然需要 DNS 解析。
- Mihomo 每 24 小时检查 8 个规则集。启用定时任务时，共享策略每小时第 17 分钟额外检查一次，仅重试缺失、为空或超过 36 小时的缓存。更新单个规则集无需重启热点或核心。首次使用需要能访问规则源。规则源、分流顺序和域名例外随模块升级。
- 面板的「规则」页可以手动刷新。命令行支持 `rillproxyctl rules status`、`rillproxyctl rules update` 和 `rillproxyctl rules repair`。上次定时检查结果位于 `run/rules.log`。Geo 数据更新和订阅是独立任务，共享策略跳过订阅覆盖。
- 升级保留本机文件、规则缓存、热点列表、端口及计划任务。安装包用 `package-files.txt` 指定模块数据文件。请保留仓库的配置模板，将私有数据放在手机或仓库外。

## 在模块中使用 Zashboard

打开 KernelSU 中的 RillProxy 即进入代理页。面板资源随模块安装，默认连接当前核心的本机控制端口。配置文件若设置了 API 密钥，请在面板的后端设置中填写。

- 点击顶部 **热点** 可以开启或关闭手机 Wi-Fi 网络共享。沿用系统设置的名称和密码，与代理服务独立。需要 Android 11 或更高版本及系统网络共享权限，部分厂商可能限制此功能。
- 在代理页切换策略、节点和代理模式，测速或更新代理提供者。
- 在概览、连接、日志、规则和设置页使用 Zashboard 原生工具。
- 点击顶部的 **RillProxy 或当前配置名**，可切换核心和文件，调整端口、IPv6、Wi-Fi 策略、更新任务与应用分流。保存时会重启正在运行的服务。
- 未启动服务时，仍可从顶部进入模块设置。核心需支持 Clash API 才能使用 Zashboard 的实时功能。

<img src="docs/proxy-preview.png" width="276" alt="代理页测试示例"> <img src="docs/webui-preview.png" width="276" alt="模块控制示例">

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

Linux x86_64 环境需要 Python 3、PyYAML、JDK 17+、curl、Rust 1.89+、Android NDK、Node.js 24、pnpm 11、zip 和 unzip。将 ANDROID_NDK_HOME 指向 NDK 根目录。

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android
cargo test --manifest-path controller/Cargo.toml --locked
./build.sh
python3 tests/policy.py rillproxy-*.zip
```

- `controller/` 包含 Rust 控制器，处理进程识别、启停编排、并发锁、配置写入、应用 UID、Wi-Fi 策略和地址变更。
- `rillproxy/scripts/` 保留 Android Shell 适配，包括核心启动参数、规则下发、订阅和工具更新。
- `dashboard/` 基于 Vue、TypeScript、Tailwind CSS 和 daisyUI。构建产物放在 `webroot/`，离线运行。
- `tests/smoke.sh` 需要 mksh、BusyBox 和 Python 3，在临时目录模拟系统网络命令。浏览器测试 `node tests/webui.cjs` 需要 playwright-core 和 Chrome，可通过 CHROME 指定路径。测试使用模拟数据。设置 `UPDATE_PREVIEWS=1` 可更新预览截图。

## 来源

基于 [taamarin/box_for_magisk](https://github.com/taamarin/box_for_magisk/tree/75d7150) 修改，保留 [GPL-3.0 许可证](LICENSE)。旧版文档存放于 `docs/upstream/`，其中的路径和命令仅适用于旧项目。WebUI 基于 [Zashboard 3.30.0](https://github.com/Zephyruso/zashboard/tree/a35833e)，原项目使用 [MIT 许可证](dashboard/LICENSE)。
