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
