<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { Radio, X } from "@lucide/vue";
import { run } from "./module";
import { hotspotState } from "./module-controls";

const dialog = ref<HTMLDialogElement>();
const busy = ref(false);
const error = ref("");
let retry: number | undefined;

async function update(action: "status" | "on" | "off") {
  if (busy.value) return;
  window.clearTimeout(retry);
  busy.value = true;
  error.value = "";
  try {
    hotspotState.value = (await run("hotspot " + action)).trim();
    if (hotspotState.value === "changing" && dialog.value?.open) {
      retry = window.setTimeout(refresh, 1500);
    }
    if (action !== "status" && hotspotState.value === action)
      dialog.value?.close();
  } catch (e) {
    hotspotState.value = "unknown";
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    busy.value = false;
  }
}
function refresh() {
  if (!document.hidden) void update("status");
}
function open() {
  dialog.value?.showModal();
  refresh();
}
defineExpose({ open });
onMounted(() => {
  refresh();
  document.addEventListener("visibilitychange", refresh);
});
onBeforeUnmount(() => {
  window.clearTimeout(retry);
  document.removeEventListener("visibilitychange", refresh);
});
</script>

<template>
  <button
    id="rp-hotspot"
    class="btn btn-sm gap-1 px-2"
    :class="hotspotState === 'on' ? 'btn-neutral' : 'btn-ghost'"
    :aria-pressed="hotspotState === 'on'"
    aria-haspopup="dialog"
    @click="open"
  >
    <Radio class="size-4" />热点
  </button>
  <dialog
    ref="dialog"
    class="modal modal-bottom sm:modal-middle"
    aria-labelledby="hotspot-title"
  >
    <div
      class="modal-box flex flex-col gap-6 border border-base-content/10 p-6"
    >
      <header class="flex items-center justify-between">
        <h2 id="hotspot-title" class="font-semibold">Wi-Fi 热点</h2>
        <button
          class="btn btn-ghost btn-sm btn-square"
          aria-label="关闭"
          @click="dialog?.close()"
        >
          <X class="size-5" />
        </button>
      </header>
      <p v-if="error" role="alert" class="text-error text-sm">{{ error }}</p>
      <p v-else class="text-base-content/70 text-sm" role="status">
        {{
          busy || hotspotState === "changing"
            ? "正在同步系统热点状态…"
            : hotspotState === "on"
              ? "热点已开启。关闭后，连接此热点的设备将断网。"
              : "使用手机系统保存的热点名称和密码。共享网络可能消耗移动数据。"
        }}
      </p>
      <button
        class="btn btn-neutral"
        :disabled="busy || hotspotState === 'changing'"
        @click="
          update(
            hotspotState === 'on'
              ? 'off'
              : hotspotState === 'off'
                ? 'on'
                : 'status',
          )
        "
      >
        {{
          busy || hotspotState === "changing"
            ? "请稍候…"
            : hotspotState === "on"
              ? "关闭热点"
              : hotspotState === "off"
                ? "开启热点"
                : "重试"
        }}
      </button>
    </div>
  </dialog>
</template>
