#### Changelog v0.5.30 - 22-12-26
- 修复 BakeSu/KernelSU 模块执行按钮无输出，显示执行状态、错误信息和当前服务状态。

#### Changelog v0.5.29 - 22-12-26
- 修复覆盖升级交互等待与模块执行输出，已有依赖直接复用，执行结果显示标准输出、错误输出和返回码。

#### Changelog v0.5.28 - 21-12-26
- 修复覆盖升级时音量键等待导致安装卡死，已有 Mihomo、yq 和 curl 时直接复用，不再留下半成品模块。

#### Changelog v0.5.27 - 21-12-26
- 修复服务停止后的面板状态刷新和热点管理流程，确保执行脚本与 WebUI 控制状态一致。

#### Changelog v0.5.27 - 21-12-26
- 修复服务停止后面板状态未刷新导致的 WebUI 测试与界面状态错误。

#### Changelog v0.5.26 - 21-12-26
- 修复 WebUI 测试中停止服务结果弹窗被提前关闭导致的失败。

#### Changelog v0.5.25 - 21-12-26
- 修复 WebUI 测试在执行脚本后弹窗遮挡主界面导致的点击超时。

#### Changelog v0.5.24 - 21-12-26
- 修复 WebUI 自动化测试在 SPA 重载时等待 DOMContentLoaded 超时。

#### Changelog v0.5.23 - 21-12-26
- 修复执行脚本无输出，面板显示命令标准输出、错误输出和返回码，执行完成后保留日志不再自动刷新。

#### Changelog v0.5.22 - 21-12-26
- 修复热点网络重建后透明代理规则丢失，自动重新挂载 DNS、TProxy、UDP 和热点转发链。

#### Changelog v0.5.21 - 21-12-26
- 修复合并配置后导入节点弹窗不显示，单一 config.yaml 配置也始终可打开导入窗口。

#### Changelog v0.5.20 - 21-12-26
- 修复合并配置后下载/导入节点按钮不显示，Clash 本地配置始终提供节点导入入口。

#### Changelog v0.5.19 - 21-12-26
- 修复合并配置后的节点导入，导入节点会自动加入其他手动分组并保留单一 config.yaml 配置。

#### Changelog v0.5.18 - 21-12-26
- 修复合并配置后的节点导入，导入节点会自动加入其他手动分组并保留单一 config.yaml 配置。

#### Changelog v0.5.17 - 19-12-26
- 修复接入设备自用代理再次被热点代理转发的问题。跨配置跟踪节点域名、hosts 别名和动态 IPv4、IPv6 地址，按服务器和端口匹配直连，订阅变更后自动刷新本地规则集。

#### Changelog v0.5.16 - 18-12-26
- 共享热点策略自动为本地 Clash 配置和订阅缓存中的节点服务器生成 DIRECT 规则，避免接入设备自带 VPN 被热点代理二次转发。

#### Changelog v0.5.15 - 18-12-26
- 新增 hysteria2:// 和 hy2:// 节点链接导入，兼容 IPv4、IPv6 及 Android 剪贴板转义格式。

#### Changelog v0.5.14 - 18-12-26
- 清理成功升级后的临时备份目录，避免重复覆盖安装持续占用存储。

#### Changelog v0.5.13 - 18-12-26
- 增强升级兼容性，任意命名的用户配置文件都会被识别、备份和恢复，升级时保留用户当前配置。

#### Changelog v0.5.12 - 18-12-26
- 优化日志连接按需建立、规则刷新去重、后端切换竞态和网络事件日志开关，升级时自动停止旧核心并保留现有配置。

#### Changelog v0.5.11 - 17-12-26
- 优化 WebUI 首屏加载、页面懒加载、设置页内存占用和移动端渲染，降低服务日志 I/O 开销。

#### Changelog v0.5.10 - 17-12-26
- 修复旧 dashboard 目录继续被核心加载的问题，安装和启动时统一同步 RillProxy WebUI，保留已有配置和节点文件。

#### Changelog v0.5.9 - 17-12-26
- 固定 RillProxy 设置结构，移除旧面板升级与设置自定义入口，优化搜索和本地服务设置。

#### Changelog v0.5.8 - 17-12-26
- Redesign the RillProxy panel, remove upstream dashboard controls, and update the bundled WebUI.

#### Changelog v0.5.8 - 17-12-26
- Replace the bundled upstream dashboard with the RillProxy panel. Remove dashboard self-updates, remote preference sync and unrelated backend controls. Add a local service overview, grouped hotspot settings and compact node management entry points.

#### Changelog v0.5.7 - 16-12-26
- Keep proxy groups and rules valid when deleting or renaming nodes in the manual configuration.

#### Changelog v0.5.6 - 16-12-26
- Manage manual nodes directly in the active Clash profile and remove the unused RillProxy-Imported provider.

#### Changelog v0.5.5 - 16-12-26
- Add local imported-node management with edit, delete, reorder, and save support.

#### Changelog v0.5.4 - 16-12-26
- Ship the complete default Clash policy with country groups and an empty local import provider so fresh installs include routing rules.

#### Changelog v0.5.3 - 16-12-26
- Preserve XHTTP path, host, mode and XMUX concurrency when importing VLESS links.

#### Changelog v0.5.2 - 16-12-26
- Rename the manual profile to manual.yaml, keep ALONG.yaml as a separate subscription profile, remove stale upgrade backups, and ship a default Clash profile with the complete routing rules instead of an empty template.

#### Changelog v0.5.1 - 16-12-26
- Fix upgrade recovery selecting config_docs.yaml or empty templates. Restore only real profiles containing rules and proxy-groups. Reorganize the connected phone into 手动节点.yaml with country groups and a separate ALONG.yaml subscription profile.

#### Changelog v0.5.0 - 16-12-26
- Fix VMess and other proxy-link imports returning resource not found. Automatically add the RillProxy-Imported provider to every Clash profile and expose a clear restart message when a provider is missing.

#### Changelog v0.4.9 - 15-12-26
- Recover profiles, settings and node configurations from the previous installer backup when an overwrite upgrade finds an empty profile directory. Keep the visible proxy-page import entry.

#### Changelog v0.4.8 - 15-12-26
- Add a visible node import button to the Proxies page. Keep VLESS, VMess, Trojan, Shadowsocks and Clash configuration import available without navigating to backend settings.

#### Changelog v0.4.7 - 15-12-26
- Fix overwrite upgrades by copying a complete backup before replacing module files. Restore existing settings, Clash profiles, imported nodes and selection files with a post-restore profile check.

#### Changelog v0.4.6 - 15-12-26
- Add V2Ray link import, Clash configuration import and subscription refresh. Preserve existing user settings and profiles during upgrades.

# RillProxy v0.4.5

- 修复热点机应用占用 UDP 端口时，Mihomo 通过 TPROXY 给接入设备回包失败的问题。
- 共享策略只将接入设备的外网 UDP 引入独立 TUN，继续使用原有规则。关闭服务时清理对应路由和转发规则。

# RillProxy v0.4.4

- 监听共享接口的 IPv6 过滤器变化。系统重新加载转发规则时自动检查并恢复，发现其他 IPv6 或通用过滤器时撤回模块自己的规则。
- 定时检查同时验证规则缓存文件大小，避免把空文件当作刚更新的有效缓存。

# RillProxy v0.4.3

- 修复热点 IPv6 TCP 握手与数据走不同路径引发的连接重置。保留系统转发程序，按共享接口管理临时过滤器。
- 共享 DNS 保留按域名选上游和嗅探分流，避免缓存中同一 CDN 地址关联的其他域名影响直连目标。

# RillProxy v0.4.2

- 共享策略在 enhance 和 tproxy 模式下接管热点设备发往网关和自定义 DNS 的 TCP、UDP 53 查询，支持 IPv4 与 IPv6。
- 跟踪 Android 共享接口变化。启用规则前确认 Mihomo 已在本机监听，停止时移除监听相关规则。

# RillProxy v0.4.1

- 热点共享策略保留 HTTP、TLS、QUIC 域名嗅探，关闭全局及 HTTP 目标地址改写。
- 新增策略检查，防止协议单独开启改写或引入按域名跳过嗅探的临时例外。

# RillProxy v0.4.0

- 热点模式可从本地配置加载节点，统一使用模块内的 DNS、嗅探和分流策略。
- 增加规则集状态、手动更新和过期重试。保留已下载的规则缓存。
- 升级保留端口、配置选择和计划任务，避免恢复过期进程号。打包按清单排除设备私有文件。

# RillProxy v0.3.3

- 修复 Mihomo 在 enhance 模式下无法为热点客户端转发 IPv4 TCP 和 UDP 的问题。手机本机的 TCP 继续使用 REDIRECT。
- 保留 Android 的热点网关 DNS 服务，避免把客户端请求重定向至未监听的局域网端口。

# RillProxy v0.3.2

- 增加 Wi-Fi 热点开关，支持读取系统状态，切换时保留代理和 USB 共享。
- 代理服务停止时也可以从服务配置页管理热点。

# RillProxy v0.3.1

- 修复 enhance 模式下 IPv6 TCP 绕过透明代理的问题。IPv4 TCP 继续使用 REDIRECT，IPv6 TCP 和 UDP 使用 TPROXY。
- 为仅监听本机的 Mihomo 配置生成私有运行副本，增加 IPv6 回环监听。已有自定义 listeners 时需安装 yq。
- 从管理器启动时让服务离开应用冻结组，避免管理器进入后台后核心停止响应。

# RillProxy v0.3.0

- 以 Zashboard 3.30.0 为默认 WebUI，根据模块配置连接本机核心。
- 在面板顶部集成服务操作、配置文件切换和应用分流。
- 面板静态资源随安装包离线分发，保留上游授权与第三方声明。

# RillProxy v0.2.0

- 首版 Rust 控制器与四种 Android ABI 构建。
- 新增概览、原生代理管理、应用分流、运行日志与设置页面。
- 支持多配置选择、端口、Wi-Fi 名单、定时任务与运行中切换失败回滚。
- 使用独立模块 ID、目录与命令，保留原有代理核心和 Shell 适配。
