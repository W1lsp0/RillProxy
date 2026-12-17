<template>
  <div class="relative flex flex-col gap-6 text-sm">
    <section
      class="border-base-content/10 bg-base-100 flex flex-col gap-6 border p-6"
    >
      <div class="flex flex-wrap items-start justify-between gap-4">
        <div>
          <div
            class="text-base-content/55 mb-2 flex items-center gap-2 text-xs uppercase tracking-[0.14em]"
          >
            <Activity class="h-4 w-4" />
            RillProxy 服务
          </div>
          <h2 class="text-xl font-semibold tracking-tight">本地代理服务</h2>
          <p class="text-base-content/55 mt-1 max-w-xl leading-6">
            热点设备和本机流量共用同一个本地核心。配置、规则与节点都在手机上生效。
          </p>
        </div>
        <div
          class="flex items-center gap-2 border px-3 py-2 text-xs tabular-nums"
        >
          <span
            class="h-2 w-2 rounded-full"
            :class="serviceRunning ? 'bg-success' : 'bg-base-content/30'"
          ></span>
          {{ serviceRunning ? "运行中" : "已停止" }}
        </div>
      </div>

      <div
        class="grid gap-px border border-base-content/10 bg-base-content/10 sm:grid-cols-2 lg:grid-cols-4"
      >
        <div
          class="bg-base-100 flex min-h-20 flex-col justify-between gap-2 p-4"
        >
          <span class="text-base-content/50 flex items-center gap-2 text-xs"
            ><Cpu class="h-4 w-4" />核心</span
          >
          <span class="font-medium">{{ profile.core || "未检测" }}</span>
        </div>
        <div
          class="bg-base-100 flex min-h-20 flex-col justify-between gap-2 p-4"
        >
          <span class="text-base-content/50 flex items-center gap-2 text-xs"
            ><FileCog class="h-4 w-4" />配置</span
          >
          <span class="truncate font-medium" :title="activeFile || profile.file">{{
            activeFile || profile.file || "未选择"
          }}</span>
        </div>
        <div
          class="bg-base-100 flex min-h-20 flex-col justify-between gap-2 p-4"
        >
          <span class="text-base-content/50 flex items-center gap-2 text-xs"
            ><Radio class="h-4 w-4" />模式</span
          >
          <span class="font-medium">{{ profile.mode || "未检测" }}</span>
        </div>
        <div
          class="bg-base-100 flex min-h-20 flex-col justify-between gap-2 p-4"
        >
          <span class="text-base-content/50 flex items-center gap-2 text-xs"
            ><Wifi class="h-4 w-4" />监听端口</span
          >
          <span class="font-medium tabular-nums">{{
            profile.port || "未检测"
          }}</span>
        </div>
      </div>

      <div
        class="flex flex-wrap items-center gap-3 border-t border-base-content/10 pt-5"
      >
        <button class="btn btn-sm" type="button" @click="openModuleBar">
          <Settings2 class="h-4 w-4" />服务配置
        </button>
        <button
          class="btn btn-sm btn-ghost"
          type="button"
          @click="restartService"
        >
          <RefreshCw class="h-4 w-4" />重启服务
        </button>
        <span class="text-base-content/45 ml-auto text-xs"
          >版本 {{ appVersion
          }}<span v-if="commitId"> · {{ commitId }}</span></span
        >
      </div>
    </section>

    <section class="border-base-content/10 bg-base-100 border p-6">
      <h3 class="mb-1 text-base font-semibold">界面偏好</h3>
      <p class="text-base-content/50 mb-5 text-xs">
        只影响当前面板，不会修改代理核心配置。
      </p>
      <StyleSettings />
      <GeneralSettings />
    </section>
  </div>
</template>

<script setup lang="ts">
import {
  Activity,
  Cpu,
  FileCog,
  Radio,
  RefreshCw,
  Settings2,
  Wifi,
} from "@lucide/vue";
import { computed } from "vue";
import { localProfile } from "@/module";
import { activeFile, openModuleControl } from "@/module-controls";
import { backendProbe } from "@/assembly/version";
import GeneralSettings from "./GeneralSettings.vue";
import StyleSettings from "./StyleSettings.vue";

const appVersion = __APP_VERSION__;
const commitId = __COMMIT_ID__;
const profile = localProfile ?? {};
const serviceRunning = computed(
  () => Number(profile.pid) > 0 && backendProbe.value?.status !== "failed",
);

const openModuleBar = () => openModuleControl.trigger("service");

const restartService = async () => {
  await openModuleControl.trigger(serviceRunning.value ? "restart" : "service");
};
</script>
