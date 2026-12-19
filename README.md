# RillProxy

[简体中文](#简体中文) · [English](#english) · [命令行 / CLI](#cli) · [构建 / Build](#build) · [更新日志 / Changelog](CHANGELOG.md)

**RillProxy 是一款 Android Root 模块，可以把手机变成透明代理网关。** 在手机上配置一次，连接 Wi-Fi 热点或通过 USB 共享上网的设备就能按同一套规则直连或走代理。

**RillProxy is an Android module that turns a rooted phone into a transparent proxy gateway.** Configure routing on the phone once. Devices connected over Wi-Fi or USB tethering can then share the same direct and proxied routes.

<p align="center">
  <img src="docs/proxy-preview.png" width="40%" alt="代理组与节点选择 / Proxy groups and node selection">
  <img src="docs/webui-preview.png" width="40%" alt="核心、配置文件与热点设置 / Core, profile and hotspot settings">
</p>

## 简体中文

### RillProxy 能做什么

例如，手机开启热点后，平板可以直连局域网里的设备，笔记本访问指定网站时可以走代理。你只需在热点手机上切换节点。**接入设备通常无需 Root、安装代理应用或填写代理地址。**

| 功能 | 使用方式 |
| --- | --- |
| 共享网络 | 通过 Wi-Fi 热点或 USB 共享接入其他设备。热点手机自身也可以使用代理。 |
| 分流 | 按域名和 IP 决定直连或代理。可单独选择热点手机上哪些应用使用代理。 |
| 内置面板 | 在模块内切换配置和节点、测试延迟、查看连接与日志、更新规则。面板是 RillProxy 内置界面，无需跳转浏览器。 |
| 节点导入 | 在配置面板直接导入 VLESS、VMess、Trojan、Shadowsocks 链接，或从文件和订阅 URL 更新完整 Clash YAML。 |
| 自动化 | 根据 Wi-Fi 连接状态和网络名称启停服务，按计划检查规则缓存。 |

**热点和代理是两个独立开关。** 停止 RillProxy 后，Android 可能继续直接共享网络。要让接入设备断网，请同时关闭网络共享。

### 快速开始

推荐使用 **Mihomo（`clash`）+ `enhance` + IPv6**。你需要一台已 Root 的 Android 手机和自己的节点配置。项目不提供节点或订阅。

1. **安装模块。** 先备份已有配置。若旧代理模块仍在运行，停用并重启手机。用 Magisk、KernelSU 或 APatch 安装 [构建生成的模块 ZIP](#build)。按安装提示选择下载 Mihomo、`yq` 和 `curl`，也可以自行准备。安装完成后重启。
2. **放入配置。** 停止代理服务，把可用的 Mihomo YAML 放进 `/data/adb/rillproxy/clash/`。安装包自带的 `config.yaml` 已包含默认分流规则和空的 `PROXY` 组，可以直接添加节点后使用。如果想让多个配置共用项目的分流规则，继续完成下面的[共享策略设置](#启用共享策略)。
3. **启动代理。** 在支持 KernelSU WebUI 接口的管理器中打开 RillProxy。点击顶部的 **RillProxy 或当前配置名**，选择核心、配置文件和网络模式，保存并启动服务。保存设置会重启正在运行的服务。
4. **连接设备。** 点击面板顶部的 **热点**，或在 Android 系统设置中开启 Wi-Fi 热点或 USB 共享。用另一台设备连接并访问网站，在面板的 **连接** 页查看命中的规则和实际出口。

面板的热点按钮沿用系统热点名称和密码，需要 Android 11 及以上版本和系统授权。部分厂商会限制此操作。实时面板需要核心提供 Clash API，控制端口建议只监听本机。如果设置了 API 密钥，请在面板后端设置中填写。

### 启用共享策略

有多个国家或地区的节点配置时，可以分别保存节点，再用一份[共享策略](rillproxy/policies/hotspot.yaml)管理 DNS、嗅探和分流。**此功能按文件名启用。** 未列入的配置继续使用各自的规则。

1. 确保 `/data/adb/rillproxy/bin/yq` 是可执行的 Mike Farah yq v4，每份参与共享的 YAML 都有名为 `PROXY` 的策略组。
2. 在 `/data/adb/rillproxy/hotspot.list` 中每行填写一个完整文件名。例如，节点文件位于 `clash/japan.yaml` 和 `clash/us.yaml` 时，列表内容如下。

   ```text
   japan.yaml
   us.yaml
   ```

3. 选中其中一份配置并重启服务。RillProxy 在运行时副本中合并策略，保留原文件中的节点和策略组。切换列表内的配置时，分流规则保持一致。

面板中的 V2Ray 链接导入和节点管理会直接读写当前选中的 Clash 配置文件中的 `proxies`，保存后重启核心使改动生效。订阅配置单独保存，订阅更新仍由订阅源控制。

共享策略优先直连内网、中国大陆站点和指定的 Apple、Microsoft CDN。Google、命中境外规则的域名以及最终未匹配的流量走 `PROXY`。具体匹配顺序和例外见[策略文件](rillproxy/policies/hotspot.yaml)。

**接入设备也开代理时**，规则模式会优先检查本地规则集 `rillproxy-endpoints`。服务器域名或 IP 与节点端口同时匹配的连接走 `DIRECT`。RillProxy 从本机所有 Clash YAML 配置和 YAML 订阅缓存读取节点，包括未选中的配置。它会跟踪 `hosts` 中的精确域名映射，通过 Android 系统解析 IPv4 和 IPv6，保留节点原有的 TLS 设置和 `dialer-proxy` 链。

控制器每 30 秒检查一次文件变更，约每两分钟刷新一次 DNS，轮换的旧地址保留最多 15 分钟。无需启用定时任务。删除节点后，对应的端口规则会在刷新时撤销。更新对新建连接生效。接入设备若使用尚未收录的地址，仍可能走原代理。其他服务若共用同一 IP 和端口，也可能直连。可在**连接**页核对命中的规则集 `rillproxy-endpoints` 和出口 `DIRECT`。

Mihomo 每 24 小时检查 8 个远程规则集。启用定时任务后，每小时第 17 分钟会额外检查缓存，重试缺失、为空或已满 36 小时的规则集。首次使用需要能连接规则源。也可在 **规则** 页手动更新，最近一次定时检查结果保存在 `run/rules.log`。

<details>
<summary>转发原理、兼容性与排障</summary>

以下说明适用于 Mihomo 共享策略的 `enhance` 和 `tproxy` 模式。

- **域名与 IP**　DNS 使用 `normal` 模式，按域名选择上游。HTTP、TLS 和 QUIC 嗅探用于匹配规则，保留客户端指定的目标 IP。无法识别域名时，继续匹配 IP 规则和默认策略。
- **DNS**　接入设备发往网关或自选服务器的 TCP、UDP 53 查询交给 Mihomo。开启 IPv6 后也接管经 IPv6 发送的查询。默认 `dns.ipv6: false` 不返回 AAAA 记录，已有 IPv6 地址仍可连接。DoH、DoT、DoQ、VPN 内部解析和应用缓存不在接管范围内。
- **TCP 与 UDP**　热点外网 TCP 交给 TPROXY。支持 gVisor 的 Mihomo 使用独立 TUN 接口 `rpudp0` 处理接入设备的外网 UDP，避免与本机应用争用回包端口。路由表 2025 已占用或核心未持有该接口时，UDP 使用 TPROXY。
- **IPv6**　部分 Android 设备的 eBPF 热点加速会让握手和后续数据走不同路径。控制器在兼容的共享接口上添加临时过滤器，停止服务或关闭共享时撤回。支持 `tc monitor` 时还会检查系统重建的过滤器。此处理可能增加热点机耗电。
- **排障**　先用下方[诊断命令](#diagnostics)检查共享接口和规则计数。数据目录为 `/data/adb/rillproxy/`，主配置为 `settings.ini`，日志位于 `run/`。创建空文件 `/data/adb/rillproxy/manual` 后重启可关闭自动启停。卸载会删除整个数据目录，请先备份。

</details>

## English

### What RillProxy does

A tablet on your phone's hotspot can reach local devices directly while a laptop uses a proxy for selected sites. Switch nodes on the host phone to change the route for connected devices. **Clients typically need no root access, proxy app or manual proxy settings.**

| Feature | What you can do |
| --- | --- |
| Tethering | Share the connection over Wi-Fi or USB. The host phone can also use the proxy. |
| Routing | Route traffic by domain or IP address. Choose which apps on the host phone use the proxy. |
| Built-in dashboard | Switch profiles and nodes, test latency, inspect connections and logs, and refresh rules in the bundled RillProxy interface. |
| Node import | Import VLESS, VMess, Trojan and Shadowsocks links, or load a complete Clash YAML from a file or subscription URL. |
| Automation | Start or stop the service based on Wi-Fi connectivity and network names. Schedule checks for stale rule caches. |

**Tethering and the proxy service have separate switches.** Android may continue sharing a direct connection after you stop RillProxy. Turn off tethering as well to disconnect clients.

### Quick start

The recommended setup is **Mihomo (`clash`) + `enhance` + IPv6**. Bring a rooted Android phone and a working proxy profile. The project does not supply proxy servers or subscriptions.

1. **Install the module.** Back up your configuration. If another transparent proxy module is active, disable it and reboot. Install the [built module ZIP](#build) through Magisk, KernelSU or APatch. Select Mihomo, `yq` and `curl` when prompted, or supply the binaries yourself. Reboot after installation.
2. **Add a profile.** Stop the proxy service and put your Mihomo YAML file in `/data/adb/rillproxy/clash/`. The bundled `config.yaml` already contains the default routing rules and an empty `PROXY` group, so you can add nodes and use it immediately. To apply the same routing rules to several profiles, follow the [shared policy setup](#enable-the-shared-policy) below.
3. **Start the proxy.** Open RillProxy in a manager that supports the KernelSU WebUI interface. Tap **RillProxy or the current profile name** at the top. Select the core, profile and network mode, save, then start the service. Saving changes restarts a running service.
4. **Connect a client.** Tap **Hotspot** in the dashboard or enable Wi-Fi or USB tethering in Android settings. Open a site on a connected device and check **Connections** to see which rule and route it used.

The hotspot button uses the system hotspot name and password. It requires Android 11 or later and permission to control tethering. Some vendors restrict this feature. Live dashboard features require a Clash API endpoint. Keep the controller bound to loopback and enter the API secret in the dashboard's backend settings if configured.

### Enable the shared policy

Keep nodes for different regions in separate profiles and manage DNS, sniffing and routing in one [shared policy](rillproxy/policies/hotspot.yaml). **Profiles opt in by filename.** Unlisted profiles keep their own rules.

1. Install Mike Farah yq v4 as an executable at `/data/adb/rillproxy/bin/yq`. Each participating profile needs a proxy group named `PROXY`.
2. Create `/data/adb/rillproxy/hotspot.list` with one exact filename per line. For example, if your profiles are `clash/japan.yaml` and `clash/us.yaml`, use the following entries.

   ```text
   japan.yaml
   us.yaml
   ```

3. Select a listed profile and restart the service. RillProxy merges the policy into a runtime copy, preserving the original nodes and groups. Switching between listed profiles keeps the same routing rules.

V2Ray links imported from the dashboard and node edits are written directly to the `proxies` section of the active Clash profile, then the core restarts to apply the change. Subscription profiles remain separate and are controlled by their subscription source.

The shared policy routes local networks, mainland Chinese sites and selected Apple and Microsoft CDNs directly. Google, domains on the overseas proxy list and unmatched traffic use `PROXY`. See the [policy file](rillproxy/policies/hotspot.yaml) for rule order and exceptions.

**Clients running a second proxy.** In rule mode, the local `rillproxy-endpoints` rule set sends connections matching a known server **and its port** through `DIRECT`. RillProxy reads nodes from all local Clash YAML profiles and YAML provider caches, including inactive profiles. It follows exact `hosts` aliases and uses the Android resolver for IPv4 and IPv6. It leaves node definitions, TLS server names and explicit `dialer-proxy` chains alone.

The controller checks files every 30 seconds, refreshes DNS about every two minutes and keeps previous answers for up to 15 minutes to cover address rotation. This works without cron. Removed nodes lose their port rules on refresh. New connections use the updated rules. Clients using an unknown address can still hit the regular proxy rules. Unrelated traffic sharing the same IP and port may also go direct. Check **Connections** for `RuleSet / rillproxy-endpoints` and `DIRECT`.

Mihomo checks eight remote rule sets every 24 hours. With scheduled tasks enabled, RillProxy also checks the cache at 17 minutes past each hour and retries missing, empty or 36-hour-old entries. The first download requires access to the rule sources. Use **Rules** for manual updates and `run/rules.log` for the latest scheduled check.

<details>
<summary>Packet routing, compatibility and troubleshooting</summary>

The following applies to the shared Mihomo policy in `enhance` and `tproxy` modes.

- **Domains and IPs** — DNS runs in `normal` mode and selects upstream resolvers by domain. RillProxy uses HTTP, TLS and QUIC sniffing for routing while preserving client-specified destination IPs. When the domain is unknown, IP rules and the default route apply.
- **DNS** — Mihomo handles client queries sent over TCP or UDP port 53 to the gateway or a custom resolver, including over IPv6 when enabled. The default `dns.ipv6: false` suppresses AAAA answers. Clients can still connect to known IPv6 addresses. Encrypted DNS (DoH, DoT and DoQ), DNS inside VPNs and app caches are outside this mechanism.
- **TCP and UDP** — TPROXY handles outbound TCP from clients. Mihomo builds that include gVisor use a dedicated TUN interface, `rpudp0`, for client internet UDP to avoid reply port conflicts with apps on the host. UDP falls back to TPROXY if routing table 2025 is busy or the core does not own the interface.
- **IPv6** — Android eBPF tethering offload can send a handshake and subsequent packets along different paths. The controller adds a temporary filter to compatible downstream interfaces and removes it when the service or tethering stops. With `tc monitor` support, it also checks filters rebuilt by Android. This can increase power consumption on the host.
- **Troubleshooting** — Use the [diagnostics](#diagnostics) below to check interfaces and packet counters. The data directory is `/data/adb/rillproxy/`. It contains `settings.ini` and the `run/` log directory. Create an empty file named `/data/adb/rillproxy/manual` and reboot to disable automatic start and stop. Back up the directory before uninstalling, as uninstall removes it.

</details>

## 兼容性 / Compatibility

| 代理核心 / Core | 网络模式 / Network modes |
| --- | --- |
| Mihomo (`clash`), sing-box | `enhance`, `tproxy`, `redirect`, `mixed`, `tun` |
| Xray, V2Fly | `tproxy` |
| Hysteria | `enhance`, `tproxy`, `redirect` |

实际支持取决于核心和系统内核。已通过手动部署在 Android 15 ARM64、KernelSU 和 Mihomo 上验证 Wi-Fi 热点分流。管理器刷入和整机重启自启尚未实测。

Availability depends on the core and Android kernel. Wi-Fi tethering was tested with a manual deployment on Android 15 ARM64 using KernelSU and Mihomo. Manager installation and automatic startup after a full reboot remain unverified.

## CLI

| 命令 / Command | 功能 / Action |
| --- | --- |
| `su -c 'rillproxyctl profile'` | 查看配置与进程状态 / Show the active configuration and PID |
| `su -c 'rillproxyctl start'` | 启动代理 / Start the proxy |
| `su -c 'rillproxyctl stop'` | 停止代理 / Stop the proxy |
| `su -c 'rillproxyctl restart'` | 重启并应用配置 / Restart and apply changes |
| `su -c 'rillproxyctl rules status'` | 查看规则集 / List rule sets |
| `su -c 'rillproxyctl rules update'` | 更新全部 HTTP 规则集 / Refresh all HTTP rule sets |
| `su -c 'rillproxyctl rules repair'` | 重试缺失、空或过期的规则集 / Retry missing, empty or stale rule sets |
| `su -c 'rillproxyctl t help'` | 查看维护工具 / Show maintenance tools |

## Diagnostics

共享策略会从 Android 的 `local_network` 路由表识别共享接口，并匹配 [ap.list.cfg](rillproxy/ap.list.cfg) 中的 `allow` 列表。连接客户端后，在热点手机的 Root 终端执行下列命令。

The shared policy identifies downstream interfaces in Android's `local_network` routing table and checks them against the `allow` entries in [ap.list.cfg](rillproxy/ap.list.cfg). Connect a client, then run these commands in a root shell on the host.

| 检查项 / Check | 命令 / Command |
| --- | --- |
| 共享接口 / Downstream routes | `ip route show table local_network` |
| IPv4 DNS | `iptables -t mangle -nvL RILLPROXY_DNS` |
| IPv6 DNS | `ip6tables -t mangle -nvL RILLPROXY_DNS` |
| UDP 收发 / UDP traffic | `ip -s link show rpudp0` |
| 已处理的 IPv6 接口 / Managed IPv6 interfaces | `ls /data/adb/rillproxy/run/tether-v6/` |

<details>
<summary>资源占用与冲突排查 / Reserved resources and conflicts</summary>

- 共享 DNS 使用回环端口 `1054` 和名称 `rillproxy-resolver`。UDP 使用路由表 `2025` 和标记 `0x52000000/0xff000000`。IPv6 适配仅在优先级 2 的 `tether_upstream6` 且无其他 IPv6 或通用过滤器时添加优先级 1 的 `matchall`。执行错误见 `run/tether-error.log`。
- Shared DNS uses loopback port `1054` and the name `rillproxy-resolver`. UDP uses routing table `2025` and mark `0x52000000/0xff000000`. The controller adds a priority 1 `matchall` filter only when it finds a priority 2 `tether_upstream6` filter and no other IPv6 or catch-all filters. See `run/tether-error.log` for command errors.

</details>

## Build

在 Linux x86_64 上安装以下依赖，将 `ANDROID_NDK_HOME` 指向 NDK 根目录。构建产物为项目根目录的 `rillproxy-v*.zip`。

On Linux x86_64, install the dependencies below and set `ANDROID_NDK_HOME` to the NDK root. The build writes `rillproxy-v*.zip` to the repository root.

- Rust 1.89+, Android NDK, JDK 17+
- Node.js 24, pnpm 11
- Python 3, PyYAML, curl, zip, unzip

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android
cargo test --manifest-path controller/Cargo.toml --locked
./build.sh
version=$(sed -n 's/^version=//p' module.prop)
python3 tests/policy.py "rillproxy-${version}.zip"
python3 tests/endpoints.py /path/to/mihomo /path/to/yq
```

| 目录 / Directory | 内容 / Contents |
| --- | --- |
| [controller/](controller/) | Rust 服务控制器、配置和接口管理 / Rust service controller, configuration and interfaces |
| [rillproxy/scripts/](rillproxy/scripts/) | Android 启动、转发规则与更新 / Android startup, routing and updates |
| [dashboard/](dashboard/) | Vue、TypeScript 和 Tailwind CSS 面板 / Vue, TypeScript and Tailwind CSS dashboard |
| [tests/](tests/) | 脚本、策略与 WebUI 测试 / Script, policy and WebUI tests |

`tests/smoke.sh` 需要 mksh 和 BusyBox。`node tests/webui.cjs` 需要 playwright-core 和 Chrome，可通过 `CHROME` 指定浏览器路径。截图使用模拟数据。

`tests/smoke.sh` requires mksh and BusyBox. `node tests/webui.cjs` requires playwright-core and Chrome. Set `CHROME` to select the browser executable. Screenshots use mock data.

## 来源与许可 / Credits and licenses

RillProxy 基于 [taamarin/box_for_magisk](https://github.com/taamarin/box_for_magisk/tree/75d7150)，采用 [GPL-3.0](LICENSE)。内置 WebUI 保留原始 MIT 许可声明，详见 [dashboard/LICENSE](dashboard/LICENSE)。[上游文档](docs/upstream/)中的路径和命令适用于原项目。

RillProxy is based on [taamarin/box_for_magisk](https://github.com/taamarin/box_for_magisk/tree/75d7150) and licensed under [GPL-3.0](LICENSE). The bundled WebUI keeps the original MIT license notice in [dashboard/LICENSE](dashboard/LICENSE). Paths and commands in the [archived upstream docs](docs/upstream/) apply to the original project.
