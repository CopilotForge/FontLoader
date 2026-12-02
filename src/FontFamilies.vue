<script setup lang="ts">
import { computed, onUnmounted, ref } from "vue";
import { Check, ChevronDown, ChevronUp, Copy } from "lucide-vue-next";
import type { Messages } from "./language";
import type { FontEntry } from "./types";

const props = defineProps<{
  font: FontEntry;
  matchingFamilies?: ReadonlySet<string>;
  text: Messages;
}>();
const expanded = ref(false);
const copiedKey = ref<string | null>(null);
const copyFailed = ref(false);
const copyMessage = computed(() =>
  copyFailed.value ? props.text.copyFailed : copiedKey.value ? props.text.copiedFamily(copiedKey.value) : "",
);
const copying = ref(false);
let copyTimer: number | undefined;

const families = computed(() => {
  const groups = new Map<string, Set<string>>();
  for (const face of props.font.faces) {
    if (!groups.has(face.family)) {
      groups.set(face.family, new Set());
    }
    groups.get(face.family)!.add(face.style);
  }
  return [...groups].map(([name, styles]) => ({ name, styles: [...styles] }));
});
const visibleFamilies = computed(() => {
  const matches = props.matchingFamilies;
  if (matches) {
    return families.value.filter(family => matches.has(family.name));
  }
  return expanded.value ? families.value : families.value.slice(0, 2);
});

async function copyFamily(name: string) {
  window.clearTimeout(copyTimer);
  copying.value = true;
  copiedKey.value = null;
  copyFailed.value = false;
  try {
    await navigator.clipboard.writeText(name);
    copiedKey.value = name;
    copyTimer = window.setTimeout(() => {
      copiedKey.value = null;
    }, 2000);
  } catch {
    copyFailed.value = true;
  } finally {
    copying.value = false;
  }
}

onUnmounted(() => window.clearTimeout(copyTimer));
</script>

<template>
  <div class="font-identity">
    <div class="font-file-header">
      <span class="file-name" :title="font.canonicalPath">{{ font.fileName }}</span>
      <span class="format-badge">{{ font.format }}</span>
      <span v-if="font.format === 'TTC'" class="collection-count">
        {{ text.collectionCount(families.length, font.faces.length) }}
      </span>
    </div>
    <div class="font-details">
      <ul class="family-list">
        <li v-for="family in visibleFamilies" :key="family.name" class="family-row">
          <div class="family-name-line">
            <strong class="family-name">{{ family.name }}</strong>
            <span class="family-styles">{{ family.styles.join(" · ") }}</span>
            <button
              class="icon-button copy-family"
              :class="{ 'is-copied': copiedKey === family.name }"
              type="button"
              :disabled="copying"
              :aria-label="text.copyFamilyLabel(family.name)"
              :title="copiedKey === family.name ? text.copied : text.copyFamily"
              @click="copyFamily(family.name)"
            >
              <Check v-if="copiedKey === family.name" :size="15" />
              <Copy v-else :size="15" />
            </button>
          </div>
        </li>
      </ul>
      <button
        v-if="families.length > 2 && !matchingFamilies"
        class="text-button collection-toggle"
        type="button"
        :aria-expanded="expanded"
        @click="expanded = !expanded"
      >
        <ChevronUp v-if="expanded" :size="14" />
        <ChevronDown v-else :size="14" />
        {{ expanded ? text.collapseFamilies : text.expandFamilies(families.length - 2) }}
      </button>
      <span class="copy-feedback" :class="{ 'visually-hidden': !copyFailed }" role="status">
        {{ copyMessage }}
      </span>
    </div>
  </div>
</template>
