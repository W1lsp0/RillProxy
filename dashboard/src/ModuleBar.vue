<script setup lang="ts">
import { onBeforeUnmount, onMounted, reactive, ref } from "vue";
import {
  Activity,
  CalendarClock,
  ChevronDown,
  ChevronRight,
  Cpu,
  Network,
  Power,
  RefreshCw,
  Router,
  Wifi,
  X,
} from "@lucide/vue";
import { encode, localProfile, run, runDetailed } from "./module";
import { backendProbe } from "./assembly/version";
import { activeFile, openModuleControl } from "./module-controls";
import HotspotControl from "./HotspotControl.vue";

const hotspot = ref<InstanceType<typeof HotspotControl>>();
const profile = localProfile ?? {};
const running = ref(Number(profile.pid) > 0);
const busy = ref(false);
const error = ref(profile.error || "");
const executionOutput = ref("");
const dialog = ref<HTMLDialogElement>();
const section = ref<"服务配置" | "应用分流">("服务配置");
const openSections = reactive({ network: true, wifi: true, schedule: true });
const cores: Record<string, string> = {
  clash: "Mihomo / Clash",
  "sing-box": "sing-box",
  xray: "Xray",
  v2fly: "V2Fly",
  hysteria: "Hysteria",
};
const form = reactive<Record<string, string>>({
  core: profile.core || "clash",
  mode: profile.mode || "enhance",
  network: profile.network || "false",
  ipv6: profile.ipv6 || "false",
  file: "",
});
const files = ref<Record<string, { files: string[]; selected: string }>>({});
const search = ref("");
const packages = ref<string[]>([]);
const marked = ref(new Set<string>());
const filter = ref(
  profile.filter?.startsWith("white") ? "whitelist" : "blacklist",
);
const wifiSwitches: Record<string, string> = {
  network: "启用 Wi-Fi 自动启停",
  use_module_on_wifi: "连接 Wi-Fi 时启用",
  use_module_on_wifi_disconnect: "断开 Wi-Fi 时启用",
  use_ssid_matching: "匹配 Wi-Fi 名单",
  inotify_log_enabled: "网络切换日志",
};
const scheduleSwitches: Record<string, string> = {
  run_crontab: "定时任务与规则检查",
  update_geo: "更新独立 Geo 数据库",
  update_subscription: "更新订阅",
};

const modes = () =>
  ["xray", "v2fly"].includes(form.core)
    ? ["tproxy"]
    : form.core === "hysteria"
      ? ["tproxy", "redirect", "enhance"]
      : ["tproxy", "redirect", "enhance", "mixed", "tun"];

const shown = () =>
  packages.value.filter((p) =>
    p.toLowerCase().includes(search.value.toLowerCase()),
  );

function selectCore() {
  form.file = files.value[form.core]?.selected || "";
  activeFile.value = form.file;
  if (!modes().includes(form.mode)) form.mode = modes()[0];
}

async function load() {
  try {
    const opts = JSON.parse(await run("options"));
    for (const key in cores)
      files.value[key] = opts[key] || { files: [], selected: "" };
    for (const key in opts) {
      if (typeof opts[key] === "string") form[key] = opts[key];
    }
    form.ssids = Array.isArray(opts.ssids) ? opts.ssids.join("\n") : "";
    selectCore();
  } catch (e) {
    error.value = String(e);
  }
}

async function openApps() {
  section.value = "应用分流";
  openDialog();
  if (packages.value.length) return;
  try {
    const apps = new Set<string>();
    for (const line of (await run("apps")).split(/\r?\n/)) {
      const name = line.replace(/^\+/, "");
      if (!/^(?:\d+:)?[\w]+(?:\.[\w]+)+$/.test(name)) continue;
      if (line.startsWith("+")) marked.value.add(name);
      apps.add(name);
    }
    packages.value = [...apps].sort(
      (a, b) =>
        Number(marked.value.has(b)) - Number(marked.value.has(a)) ||
        a.localeCompare(b),
    );
  } catch (e) {
    error.value = String(e);
  }
}

const pending = ref("");
function openDialog() {
  if (!dialog.value?.open) dialog.value?.showModal();
}
function requestRestart() {
  if (busy.value) return;
  if (!running) {
    openDialog();
    return;
  }
  pending.value = "restart";
  openDialog();
}
function openControl(target: Parameters<typeof openModuleControl.trigger>[0]) {
  if (target === "hotspot") {
    hotspot.value?.open();
    return;
  }
  if (target === "restart") {
    requestRestart();
    return;
  }
  if (target === "apps") {
    void openApps();
    return;
  }
  section.value = "服务配置";
  if (target === "network") openSections.network = true;
  if (target === "wifi") openSections.wifi = true;
  if (target === "schedule") openSections.schedule = true;
  openDialog();
}

function save() {
  if (section.value === "应用分流") {
    if (!marked.value.size && filter.value === "whitelist") {
      error.value = "白名单至少需要一个应用";
      return;
    }
    pending.value = ["filter", filter.value, ...marked.value].join(" ");
  } else {
    if (!files.value[form.core]?.files.includes(form.file)) {
      error.value = "请选择一个配置文件";
      return;
    }
    pending.value =
      "apply " +
      encode({ ...form, ssids: form.ssids.split("\n").filter(Boolean) });
  }
}

async function execute(command: string) {
  if (busy.value) return;
  pending.value = "";
  busy.value = true;
  error.value = "";
  executionOutput.value = `执行：${command}\n`;
  try {
    const result = await runDetailed(command);
    executionOutput.value += result.output || "(无标准输出)";
    if (result.error) executionOutput.value += `\n错误输出：\n${result.error}`;
    if (result.code !== 0) error.value = `执行失败，返回码 ${result.code}`;
    else executionOutput.value += "\n\n执行完成";
    pending.value = "";
    busy.value = false;
    await load();
    const fresh = Object.fromEntries(
      (await run("profile")).trim().split(/\r?\n/).map((line) => line.split("=")),
    );
    Object.assign(profile, fresh);
    running.value = Number(profile.pid) > 0;
  } catch (e) {
    error.value = String(e);
    executionOutput.value += `\n异常：${String(e)}`;
    busy.value = false;
    if (!dialog.value?.open) dialog.value?.showModal();
  }
}

const stopOpenControl = openModuleControl.on(openControl);
onMounted(async () => {
  await load();
  if (!running || !Number(profile.port)) openDialog();
});
onBeforeUnmount(stopOpenControl);
</script>

<template>
  <div
    class="bg-base-100 border-base-content/10 flex min-w-0 items-center gap-2 border-b px-4 py-2"
    style="padding-top: calc(0.5rem + env(safe-area-inset-top))"
  >
    <button
      id="rp-open"
      class="flex min-w-0 flex-1 items-center gap-2 text-left"
      @click="openDialog"
    >
      <Activity
        class="size-4 shrink-0"
        :class="running ? 'text-success' : 'text-base-content/35'"
      />
      <span class="min-w-0">
        <strong class="block text-sm">RillProxy</strong>
        <span class="text-base-content/60 block truncate text-xs">
          {{
            busy
              ? "正在操作…"
              : !running
                ? "已停止 · 点击管理"
                : backendProbe?.status === "failed"
                  ? "服务运行中 · 控制接口连接失败"
                  : activeFile || profile.core
          }}
        </span>
      </span>
      <ChevronDown class="size-4 shrink-0" />
    </button>
    <HotspotControl ref="hotspot" />
    <button
      class="btn btn-ghost btn-sm btn-square"
      aria-label="重启服务"
      :disabled="busy || !running"
      @click="requestRestart"
    >
      <RefreshCw class="size-5" />
    </button>
    <button
      id="rp-power"
      class="btn btn-sm"
      :disabled="busy"
      @click="
        running
          ? ((pending = 'stop'), openDialog())
          : execute(profile.stale === 'true' ? 'stop' : 'start')
      "
    >
      <Power class="size-4" />{{
        running ? "停止" : profile.stale === "true" ? "清理" : "启动"
      }}
    </button>
  </div>
  <dialog
    ref="dialog"
    class="modal modal-bottom sm:modal-middle"
    @close="pending = ''"
    @cancel="busy && $event.preventDefault()"
  >
    <div
      class="modal-box flex max-h-[88dvh] flex-col gap-5 overflow-hidden p-6"
    >
      <header class="flex items-center justify-between">
        <div>
          <h2 class="font-semibold">RillProxy</h2>
          <p class="text-base-content/60 mt-1 text-xs tabular-nums">
            {{
              running
                ? profile.core +
                  " · " +
                  profile.mode +
                  " · PID " +
                  profile.pid +
                  " · " +
                  (+profile.rss / 1024).toFixed(1) +
                  " MiB"
                : "服务已停止"
            }}
          </p>
        </div>
        <button
          class="btn btn-ghost btn-sm btn-square"
          :disabled="busy"
          aria-label="关闭"
          @click="dialog?.close()"
        >
          <X class="size-5" />
        </button>
      </header>
      <p v-if="error" role="alert" class="text-error break-all text-sm">
        {{ error }}
      </p>
      <pre v-if="executionOutput" class="bg-base-200 max-h-48 overflow-auto whitespace-pre-wrap rounded border p-3 font-mono text-xs">{{ executionOutput }}</pre>
      <div v-if="busy" class="flex items-center gap-3 py-5">
        <span class="loading loading-spinner loading-sm"></span
        >正在应用，请稍候…
      </div>
      <template v-else-if="pending">
        <p>
          {{
            pending === "stop"
              ? "停止代理服务？"
              : pending === "restart"
                ? "重启代理服务？"
                : running
                  ? "保存后会重启服务，网络可能短暂中断。"
                  : "保存配置，下次启动时生效。"
          }}
        </p>
        <div class="grid grid-cols-2 gap-3">
          <button class="btn" @click="pending = ''">取消</button>
          <button class="btn btn-primary" @click="execute(pending)">
            确认
          </button>
        </div>
      </template>
      <template v-else>
        <div class="tabs tabs-box flex-nowrap">
          <button
            class="tab flex-1"
            :class="{ 'tab-active': section === '服务配置' }"
            @click="section = '服务配置'"
          >
            服务配置
          </button>
          <button
            class="tab flex-1"
            :class="{ 'tab-active': section === '应用分流' }"
            @click="openApps"
          >
            应用分流
          </button>
        </div>
        <div
          v-if="section === '服务配置'"
          class="rp-fields min-h-0 overflow-y-auto text-sm"
        >
          <section class="border-base-content/10 border p-4">
            <div
              class="mb-3 flex items-center gap-2 text-xs font-medium uppercase tracking-[0.12em]"
            >
              <Cpu class="size-4" />核心与配置
            </div>
            <div class="grid gap-3 sm:grid-cols-2">
              <label
                >代理核心<select
                  v-model="form.core"
                  class="select select-sm"
                  @change="selectCore"
                >
                  <option v-for="(label, key) in cores" :key="key" :value="key">
                    {{ label }}
                  </option>
                </select></label
              >
              <label class="!block"
                >配置文件<select
                  id="rp-config"
                  v-model="form.file"
                  class="select mt-2 !w-full"
                >
                  <option v-for="file in files[form.core]?.files" :key="file">
                    {{ file }}
                  </option>
                </select></label
              >
            </div>
          </section>

          <section class="border-base-content/10 border p-4">
            <button
              class="flex w-full items-center justify-between text-left font-medium"
              type="button"
              :aria-expanded="openSections.network"
              aria-controls="rp-section-network"
              @click="openSections.network = !openSections.network"
            >
              <span class="flex items-center gap-2"
                ><Network class="size-4" />网络与端口</span
              >
              <ChevronRight
                class="size-4 transition-transform"
                :class="openSections.network && 'rotate-90'"
              />
            </button>
            <div
              v-show="openSections.network"
              id="rp-section-network"
              class="mt-4 grid gap-3 sm:grid-cols-2"
            >
              <label
                >网络模式<select v-model="form.mode" class="select select-sm">
                  <option v-for="mode in modes()" :key="mode">
                    {{ mode }}
                  </option>
                </select></label
              >
              <label
                >IPv6 支持<input
                  v-model="form.ipv6"
                  type="checkbox"
                  true-value="true"
                  false-value="false"
                  class="toggle toggle-primary toggle-sm"
              /></label>
              <label
                >TProxy 端口<input
                  v-model="form.tproxy_port"
                  class="input input-sm"
                  inputmode="numeric"
              /></label>
              <label
                >Redirect 端口<input
                  v-model="form.redir_port"
                  class="input input-sm"
                  inputmode="numeric"
              /></label>
            </div>
          </section>

          <section class="border-base-content/10 border p-4">
            <button
              class="flex w-full items-center justify-between text-left font-medium"
              type="button"
              :aria-expanded="openSections.wifi"
              aria-controls="rp-section-wifi"
              @click="openSections.wifi = !openSections.wifi"
            >
              <span class="flex items-center gap-2"
                ><Wifi class="size-4" />Wi-Fi 自动启停</span
              >
              <ChevronRight
                class="size-4 transition-transform"
                :class="openSections.wifi && 'rotate-90'"
              />
            </button>
            <div
              v-show="openSections.wifi"
              id="rp-section-wifi"
              class="mt-4 flex flex-col gap-3"
            >
              <label v-for="(label, key) in wifiSwitches" :key="key"
                >{{ label
                }}<input
                  v-model="form[key]"
                  type="checkbox"
                  true-value="true"
                  false-value="false"
                  class="toggle toggle-primary toggle-sm"
              /></label>
              <label
                >Wi-Fi 名单<select
                  v-model="form.use_wifi_list_mode"
                  class="select select-sm"
                >
                  <option value="blacklist">黑名单</option>
                  <option value="whitelist">白名单</option>
                </select></label
              >
              <textarea
                v-model="form.ssids"
                class="textarea w-full"
                placeholder="每行一个 Wi-Fi 名称"
              />
              <button
                class="btn btn-sm btn-ghost w-full justify-between"
                @click="hotspot?.open()"
              >
                <span class="flex items-center gap-2"
                  ><Router class="size-4" />Wi-Fi 热点</span
                ><span class="text-base-content/60">管理</span>
              </button>
            </div>
          </section>

          <section class="border-base-content/10 border p-4">
            <button
              class="flex w-full items-center justify-between text-left font-medium"
              type="button"
              :aria-expanded="openSections.schedule"
              aria-controls="rp-section-schedule"
              @click="openSections.schedule = !openSections.schedule"
            >
              <span class="flex items-center gap-2"
                ><CalendarClock class="size-4" />定时更新</span
              >
              <ChevronRight
                class="size-4 transition-transform"
                :class="openSections.schedule && 'rotate-90'"
              />
            </button>
            <div
              v-show="openSections.schedule"
              id="rp-section-schedule"
              class="mt-4 flex flex-col gap-3"
            >
              <label v-for="(label, key) in scheduleSwitches" :key="key"
                >{{ label
                }}<input
                  v-model="form[key]"
                  type="checkbox"
                  true-value="true"
                  false-value="false"
                  class="toggle toggle-primary toggle-sm"
              /></label>
              <label
                >Cron 表达式<input
                  v-model="form.interva_update"
                  class="input input-sm"
              /></label>
            </div>
          </section>
        </div>
        <template v-else>
          <select v-model="filter" class="select w-full">
            <option value="blacklist">黑名单 · 所选应用直连</option>
            <option value="whitelist">白名单 · 仅代理所选应用</option>
          </select>
          <input
            v-model="search"
            type="search"
            placeholder="搜索包名"
            class="input w-full"
          />
          <div class="rp-fields min-h-0 overflow-y-auto text-sm">
            <label v-for="p in shown()" :key="p"
              ><span class="break-all">{{ p }}</span
              ><input
                v-model="marked"
                class="checkbox checkbox-primary checkbox-sm shrink-0"
                type="checkbox"
                :value="p"
            /></label>
          </div>
        </template>
        <div class="flex gap-3">
          <button
            class="btn flex-1"
            @click="
              running
                ? (pending = 'restart')
                : execute(profile.stale === 'true' ? 'stop' : 'start')
            "
          >
            {{
              running
                ? "重启服务"
                : profile.stale === "true"
                  ? "清理残留"
                  : "启动服务"
            }}
          </button>
          <button class="btn btn-primary flex-1" @click="save">
            保存{{ section === "应用分流" ? "名单" : "配置" }}
          </button>
        </div>
      </template>
    </div>
  </dialog>
</template>

<style scoped>
.rp-fields {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}

.rp-fields label {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  padding: 0.35rem 0;
}

.rp-fields select,
.rp-fields input:not([type="checkbox"]) {
  width: 53%;
}
</style>
