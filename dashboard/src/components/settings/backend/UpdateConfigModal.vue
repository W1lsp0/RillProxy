<template>
  <DialogWrapper
    v-if="isReady"
    v-model="modalValue"
    :title="$t('updateConfigs')"
    box-class="max-w-2xl"
  >
    <div class="flex flex-col gap-4 p-2">
      <div class="tabs tabs-boxed bg-base-200/60" role="tablist">
        <button
          class="tab"
          :class="{ 'tab-active': mode === 'links' }"
          type="button"
          role="tab"
          :aria-selected="mode === 'links'"
          @click="mode = 'links'"
        >
          {{ $t("importProxyLinks") }}
        </button>
        <button
          class="tab"
          :class="{ 'tab-active': mode === 'clash' }"
          type="button"
          role="tab"
          :aria-selected="mode === 'clash'"
          @click="mode = 'clash'"
        >
          {{ $t("importClashConfig") }}
        </button>
      </div>

      <template v-if="mode === 'links'">
        <p class="text-sm text-base-content/65">
          {{ $t("importProxyLinksTip") }}
        </p>
        <textarea
          v-model="proxyLinks"
          class="textarea textarea-bordered min-h-40 w-full font-mono text-xs"
          :placeholder="$t('importProxyLinksPlaceholder')"
          aria-label="V2Ray links"
        />
        <div
          class="flex flex-wrap items-center justify-between gap-2 text-xs text-base-content/60"
        >
          <span>{{
            parsedCount
              ? $t("importProxyLinksCount", { count: parsedCount })
              : ""
          }}</span>
          <span>{{ $t("importProxyLinksProviderTip") }}</span>
        </div>
        <button
          class="btn btn-primary btn-sm"
          type="button"
          :disabled="isUpdating || !proxyLinks.trim()"
          @click="handleImportLinks"
        >
          <span v-if="isUpdating" class="loading loading-spinner h-4 w-4"></span
          >{{ $t("importProxyLinks") }}
        </button>
      </template>

      <template v-else>
        <p class="text-sm text-base-content/65">
          {{ $t("importClashConfigTip") }}
        </p>
        <div class="flex flex-col gap-2">
          <label class="text-sm font-medium" for="clash-config-path">{{
            $t("configFilePath")
          }}</label>
          <input
            id="clash-config-path"
            v-model="configPath"
            class="input input-bordered input-sm w-full"
            type="text"
            :placeholder="$t('configFilePathPlaceholder')"
          />
        </div>
        <div class="flex flex-col gap-2">
          <label class="text-sm font-medium" for="clash-config-url">{{
            $t("clashConfigUrl")
          }}</label>
          <div class="join w-full">
            <input
              id="clash-config-url"
              v-model="configUrl"
              class="input input-bordered input-sm join-item w-full"
              type="url"
              :placeholder="$t('clashConfigUrlPlaceholder')"
            />
            <button
              class="btn btn-neutral btn-sm join-item"
              type="button"
              :disabled="isFetching || !configUrl.trim()"
              @click="fetchClashConfig"
            >
              <span
                v-if="isFetching"
                class="loading loading-spinner h-4 w-4"
              ></span
              >{{ $t("fetchConfig") }}
            </button>
          </div>
        </div>
        <div class="divider my-0">{{ $t("or") }}</div>
        <label class="btn btn-outline btn-sm w-fit"
          >{{ $t("chooseConfigFile")
          }}<input
            class="hidden"
            type="file"
            accept=".yaml,.yml,.json,text/yaml,application/json"
            @change="readConfigFile"
        /></label>
        <textarea
          v-model="configPayload"
          class="textarea textarea-bordered min-h-64 w-full font-mono text-xs"
          :placeholder="$t('configPayloadPlaceholder')"
          aria-label="Clash configuration"
        />
        <label class="label cursor-pointer justify-start gap-2 px-0"
          ><input
            v-model="forceUpdate"
            class="toggle toggle-sm"
            type="checkbox"
          /><span class="text-sm">{{ $t("forceUpdate") }}</span></label
        >
        <button
          class="btn btn-primary btn-sm"
          type="button"
          :disabled="isUpdating || (!configPath && !configPayload)"
          @click="handleUpdateConfigs"
        >
          <span v-if="isUpdating" class="loading loading-spinner h-4 w-4"></span
          >{{ $t("updateConfigs") }}
        </button>
      </template>
    </div>
  </DialogWrapper>
</template>

<script setup lang="ts">
import { fetchConfigs, loadConfigs } from "@/assembly/config";
import { fetchProxies, updateProxyProvider } from "@/assembly/proxies";
import { fetchRules } from "@/assembly/rules";
import { notifyActionPending, showNotification } from "@/helper/notification";
import { notifyRequestError } from "@/helper/request-error";
import {
  isClashConfig,
  parseProxyLinks,
  serializeProxyProvider,
  writeImportedProvider,
} from "@/helper/proxy-import";
import { onMounted, ref, watch } from "vue";
import DialogWrapper from "../../common/DialogWrapper.vue";

const IMPORT_PROVIDER = "RillProxy-Imported";
const modalValue = defineModel<boolean>();
const isReady = ref(false);
const mode = ref<"links" | "clash">("links");
const proxyLinks = ref("");
const parsedCount = ref(0);
const configPath = ref("");
const configPayload = ref("");
const configUrl = ref("");
const forceUpdate = ref(false);
const isUpdating = ref(false);
const isFetching = ref(false);

onMounted(() => (isReady.value = true));
watch(proxyLinks, (value) => {
  try {
    parsedCount.value = parseProxyLinks(value).length;
  } catch {
    parsedCount.value = 0;
  }
});
const reloadAll = () => {
  fetchConfigs();
  fetchRules();
  fetchProxies();
};
const finish = (notifyKey: string) => {
  reloadAll();
  modalValue.value = false;
  showNotification({
    key: notifyKey,
    content: "updateConfigsSuccess",
    type: "alert-success",
  });
};
const handleImportLinks = async () => {
  if (isUpdating.value) return;
  isUpdating.value = true;
  const notifyKey = notifyActionPending("importProxyLinks");
  try {
    const proxies = parseProxyLinks(proxyLinks.value);
    await writeImportedProvider(serializeProxyProvider(proxies));
    await updateProxyProvider(IMPORT_PROVIDER);
    finish(notifyKey);
  } catch (e) {
    if (String(e).toLowerCase().includes("resource not found")) {
      showNotification({ content: "importProxyProviderMissing", type: "alert-error" });
    } else {
      notifyRequestError(e, notifyKey);
    }
  } finally {
    isUpdating.value = false;
  }
};
const handleUpdateConfigs = async () => {
  if (isUpdating.value) return;
  if (configPayload.value && !isClashConfig(configPayload.value)) {
    showNotification({ content: "invalidClashConfig", type: "alert-error" });
    return;
  }
  isUpdating.value = true;
  const notifyKey = notifyActionPending("updateConfigs");
  try {
    await loadConfigs(
      { path: configPath.value, payload: configPayload.value },
      forceUpdate.value,
    );
    finish(notifyKey);
  } catch (e) {
    notifyRequestError(e, notifyKey);
  } finally {
    isUpdating.value = false;
  }
};
const fetchClashConfig = async () => {
  if (isFetching.value) return;
  isFetching.value = true;
  try {
    const response = await fetch(configUrl.value, { credentials: "omit" });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    configPayload.value = await response.text();
  } catch (e) {
    showNotification({ content: String(e), type: "alert-error" });
  } finally {
    isFetching.value = false;
  }
};
const readConfigFile = async (event: Event) => {
  const file = (event.target as HTMLInputElement).files?.[0];
  if (file) configPayload.value = await file.text();
};
</script>
