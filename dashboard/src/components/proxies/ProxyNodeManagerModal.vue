<template>
  <DialogWrapper
    v-model="modalValue"
    :title="$t('manageImportedNodes')"
    box-class="max-w-4xl"
  >
    <div class="grid gap-4 md:grid-cols-[minmax(13rem,0.8fr)_minmax(0,1.4fr)]">
      <section
        class="border-base-content/10 bg-base-200/30 rounded-box border p-3"
      >
        <div class="mb-3 flex items-center justify-between gap-2">
          <div>
            <h3 class="font-semibold">{{ $t("importedNodes") }}</h3>
            <p class="text-base-content/60 text-xs">
              {{ $t("manageImportedNodesTip") }}
            </p>
          </div>
          <span class="badge badge-ghost tabular-nums">{{ nodes.length }}</span>
        </div>
        <div
          v-if="nodes.length"
          class="max-h-[28rem] space-y-1 overflow-y-auto pr-1"
        >
          <button
            v-for="(node, index) in nodes"
            :key="`${node.name}-${index}`"
            type="button"
            class="hover:bg-base-200 flex w-full items-center gap-2 rounded-lg border px-2.5 py-2 text-left transition"
            :class="
              selectedIndex === index
                ? 'border-primary bg-base-200'
                : 'border-transparent'
            "
            @click="selectNode(index)"
          >
            <span
              class="text-base-content/45 w-5 text-right text-xs tabular-nums"
              >{{ index + 1 }}</span
            >
            <span class="min-w-0 flex-1">
              <span class="block truncate text-sm">{{
                node.name || $t("unnamedNode")
              }}</span>
              <span class="text-base-content/55 block truncate text-xs"
                >{{ node.type || "unknown" }} · {{ node.server || "-" }}</span
              >
            </span>
          </button>
        </div>
        <p v-else class="text-base-content/60 py-8 text-center text-sm">
          {{ $t("noImportedNodes") }}
        </p>
        <div class="mt-3 grid grid-cols-2 gap-2">
          <button
            class="btn btn-sm"
            type="button"
            :disabled="!hasSelection || selectedIndex === 0"
            @click="moveNode(-1)"
          >
            {{ $t("moveUp") }}
          </button>
          <button
            class="btn btn-sm"
            type="button"
            :disabled="!hasSelection || selectedIndex === nodes.length - 1"
            @click="moveNode(1)"
          >
            {{ $t("moveDown") }}
          </button>
        </div>
        <button
          class="btn btn-outline btn-error btn-sm mt-2 w-full"
          type="button"
          :disabled="!hasSelection"
          @click="deleteNode"
        >
          {{ $t("deleteNode") }}
        </button>
      </section>

      <section class="min-w-0">
        <div class="mb-2 flex items-center justify-between gap-2">
          <div>
            <h3 class="font-semibold">{{ $t("editNode") }}</h3>
            <p class="text-base-content/60 text-xs">{{ $t("editNodeTip") }}</p>
          </div>
          <button
            class="btn btn-ghost btn-sm"
            type="button"
            :disabled="isLoading"
            @click="loadProvider"
          >
            {{ $t("refresh") }}
          </button>
        </div>
        <textarea
          v-model="editor"
          class="textarea textarea-bordered min-h-[26rem] w-full font-mono text-xs leading-5"
          :disabled="!hasSelection || isLoading"
          :placeholder="$t('editNodePlaceholder')"
          spellcheck="false"
        />
        <p v-if="errorMessage" class="text-error mt-2 text-sm">
          {{ errorMessage }}
        </p>
        <div class="mt-3 flex flex-wrap justify-end gap-2">
          <button
            class="btn btn-sm"
            type="button"
            :disabled="isLoading"
            @click="modalValue = false"
          >
            {{ $t("close") }}
          </button>
          <button
            class="btn btn-primary btn-sm"
            type="button"
            :disabled="isSaving || !hasSelection"
            @click="saveAll"
          >
            <span
              v-if="isSaving"
              class="loading loading-spinner h-4 w-4"
            ></span>
            {{ $t("saveNodes") }}
          </button>
        </div>
      </section>
    </div>
  </DialogWrapper>
</template>

<script setup lang="ts">
import { fetchProxies } from "@/assembly/proxies";
import { restartCore } from "@/assembly/version";
import { notifyActionPending, showNotification } from "@/helper/notification";
import { notifyRequestError } from "@/helper/request-error";
import {
  readActiveConfig,
  writeActiveConfig,
  type ImportedProxy,
} from "@/helper/proxy-import";
import { computed, ref, watch } from "vue";
import * as YAML from "yaml";
import DialogWrapper from "../common/DialogWrapper.vue";

const modalValue = defineModel<boolean>();
const nodes = ref<ImportedProxy[]>([]);
const configDocument = ref<Record<string, unknown>>({});
const selectedIndex = ref(-1);
const editor = ref("");
const isLoading = ref(false);
const isSaving = ref(false);
const errorMessage = ref("");

const hasSelection = computed(
  () => selectedIndex.value >= 0 && selectedIndex.value < nodes.value.length,
);

const replaceNodeReferences = (oldName: string, nextName?: string) => {
  const groups = configDocument.value["proxy-groups"];
  if (Array.isArray(groups)) {
    for (const group of groups) {
      if (!group || typeof group !== "object") continue;
      const record = group as Record<string, unknown>;
      for (const key of ["proxies", "use"]) {
        if (!Array.isArray(record[key])) continue;
        const values = (record[key] as unknown[]).map(String);
        record[key] = [
          ...new Set(
            values.flatMap((value) =>
              value === oldName ? (nextName ? [nextName] : []) : [value],
            ),
          ),
        ];
        if (key === "proxies" && (record[key] as unknown[]).length === 0) {
          record[key] = ["DIRECT"];
        }
      }
    }
  }

  if (Array.isArray(configDocument.value.rules)) {
    configDocument.value.rules = configDocument.value.rules.map((rule) => {
      if (typeof rule !== "string") return rule;
      const parts = rule.split(",");
      if (parts.at(-1) === oldName) {
        if (nextName) parts[parts.length - 1] = nextName;
        else parts[parts.length - 1] = "DIRECT";
      }
      return parts.join(",");
    });
  }
};

const selectNode = (index: number) => {
  try {
    saveCurrentNode();
  } catch (error) {
    errorMessage.value = String(error);
    return;
  }
  selectedIndex.value = index;
  editor.value = YAML.stringify(nodes.value[index]);
  errorMessage.value = "";
};

const loadProvider = async () => {
  isLoading.value = true;
  errorMessage.value = "";
  try {
    const parsed = YAML.parse(await readActiveConfig()) as Record<
      string,
      unknown
    > | null;
    configDocument.value = parsed && typeof parsed === "object" ? parsed : {};
    nodes.value = Array.isArray(configDocument.value.proxies)
      ? configDocument.value.proxies.filter((node): node is ImportedProxy =>
          Boolean(node && typeof node === "object"),
        )
      : [];
    selectedIndex.value = nodes.value.length ? 0 : -1;
    editor.value =
      selectedIndex.value >= 0 ? YAML.stringify(nodes.value[0]) : "";
  } catch (error) {
    errorMessage.value = String(error);
  } finally {
    isLoading.value = false;
  }
};

const moveNode = (offset: number) => {
  if (!hasSelection.value) return;
  try {
    saveCurrentNode();
  } catch (error) {
    errorMessage.value = String(error);
    return;
  }
  const next = selectedIndex.value + offset;
  if (next < 0 || next >= nodes.value.length) return;
  const current = nodes.value[selectedIndex.value];
  nodes.value[selectedIndex.value] = nodes.value[next];
  nodes.value[next] = current;
  selectedIndex.value = next;
  editor.value = YAML.stringify(nodes.value[next]);
};

const deleteNode = () => {
  if (!hasSelection.value) return;
  try {
    saveCurrentNode();
  } catch (error) {
    errorMessage.value = String(error);
    return;
  }
  const deletedName = nodes.value[selectedIndex.value].name;
  replaceNodeReferences(deletedName);
  nodes.value.splice(selectedIndex.value, 1);
  selectedIndex.value = Math.min(selectedIndex.value, nodes.value.length - 1);
  editor.value =
    selectedIndex.value >= 0
      ? YAML.stringify(nodes.value[selectedIndex.value])
      : "";
};

const saveCurrentNode = () => {
  if (!hasSelection.value) return true;
  const parsed = YAML.parse(editor.value);
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    throw new Error("Invalid node YAML");
  }
  const node = parsed as ImportedProxy;
  if (!String(node.name || "").trim() || !String(node.type || "").trim()) {
    throw new Error("Node name and type are required");
  }
  const previousName = nodes.value[selectedIndex.value].name;
  if (previousName !== node.name) {
    replaceNodeReferences(previousName, node.name);
  }
  nodes.value[selectedIndex.value] = node;
  return true;
};

const saveAll = async () => {
  if (isSaving.value) return;
  isSaving.value = true;
  errorMessage.value = "";
  const notifyKey = notifyActionPending("saveNodes");
  try {
    saveCurrentNode();
    configDocument.value.proxies = nodes.value;
    await writeActiveConfig(YAML.stringify(configDocument.value));
    await restartCore();
    await fetchProxies();
    modalValue.value = false;
    showNotification({
      key: notifyKey,
      content: "nodesSaved",
      type: "alert-success",
    });
  } catch (error) {
    errorMessage.value = String(error);
    notifyRequestError(error, notifyKey);
  } finally {
    isSaving.value = false;
  }
};

watch(modalValue, (open) => {
  if (open) loadProvider();
});
</script>
