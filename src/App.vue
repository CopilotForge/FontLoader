<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { confirm, open } from "@tauri-apps/plugin-dialog";
import FontFamilies from "./FontFamilies.vue";
import InterfaceFontSettings from "./InterfaceFontSettings.vue";
import {
  AlertTriangle,
  CheckCircle2,
  CircleX,
  Eraser,
  FilePlus2,
  Languages,
  LoaderCircle,
  Moon,
  RotateCcw,
  Search,
  Sun,
  Trash2,
  X,
} from "lucide-vue-next";
import { browserLanguage, languageStorageKey, messages, type Language, type Messages } from "./language";
import type {
  AppSnapshot,
  BatchCompletion,
  BatchProgress,
  BatchResult,
  ExitResult,
  FontEntry,
  InitialState,
  LocalizedMessage,
  OperationError,
} from "./types";

const props = defineProps<{ initialLanguage?: Language }>();
const desktop = "__TAURI_INTERNALS__" in window;
const language = ref(props.initialLanguage ?? browserLanguage());
const changingLanguage = ref(false);
const text = computed(() => messages[language.value]);
watch(language, value => {
  document.documentElement.lang = value;
}, { immediate: true, flush: "sync" });

type Notice = (text: Messages) => string;

const emptySnapshot = (): AppSnapshot => ({
  fonts: [],
  restoreCandidates: [],
  exitErrors: [],
});

const snapshot = ref<AppSnapshot>(emptySnapshot());
const selectedPaths = ref<Set<string>>(new Set());
const searchTerm = ref("");
const busy = ref(false);
const initializing = ref(false);
const operationErrors = ref<OperationError[]>([]);
const statusNotice = ref<Notice>();
const statusMessage = computed(() => statusNotice.value?.(text.value));
const statusTone = ref<"success" | "warning" | "error">("success");
type OperationProgress = Omit<BatchProgress, "id"> & { id?: number };
const operationProgress = ref<OperationProgress | null>(null);
const exitErrors = ref<OperationError[]>([]);
const exitDecisionPending = computed(() => exitErrors.value.length > 0);
const actionsBlocked = computed(() => initializing.value || busy.value || exitDecisionPending.value);
const exitDialog = ref<HTMLDialogElement>();
const retryButton = ref<HTMLButtonElement>();
const exitRetryError = ref<Notice>();
const exitSessionSaveFailed = computed(() =>
  exitErrors.value.some(error => error.code === "session_log_failed"),
);
const theme = ref<"light" | "dark">("light");
const themeLabel = computed(() => theme.value === "light" ? text.value.darkTheme : text.value.lightTheme);
type SortMode = "name-asc" | "name-desc" | "loaded-at-asc" | "loaded-at-desc";

type DragDropPayload = {
  paths?: string[];
};

const sortMode = ref<SortMode>("name-asc");
const dragActive = ref(false);
const dropNotice = ref<Notice>();
let stopProgressListener: (() => void) | undefined;
let stopCompletionListener: (() => void) | undefined;
let stopDragEnterListener: (() => void) | undefined;
let stopDragOverListener: (() => void) | undefined;
let stopDragLeaveListener: (() => void) | undefined;
let stopDragDropListener: (() => void) | undefined;
let statusDismissTimer: number | undefined;
let dropNoticeTimer: number | undefined;
let batchInvocationActive = false;
let completedBatchId = 0;

watch(exitDialog, dialog => dialog?.showModal(), { flush: "post" });

watch(sortMode, nextSortMode => {
  localStorage.setItem("font-loader-sort", nextSortMode);
});

type IndexedFont = {
  font: FontEntry;
  nameKey: string;
  loadedAtMillis: number;
  fileFields: string[];
  faceFields: { family: string; fields: string[] }[];
};

type FontSearchResult = IndexedFont & { matchingFamilies?: Set<string> };

const indexedFonts = computed<IndexedFont[]>(() =>
  snapshot.value.fonts.map(font => ({
    font,
    nameKey: font.faces.map(face => `${face.family} · ${face.style}`).join("；"),
    loadedAtMillis: Date.parse(font.loadedAt),
    fileFields: [font.fileName, font.canonicalPath, font.format].map(value =>
      value.toLocaleLowerCase(),
    ),
    faceFields: font.faces.map(face => ({
      family: face.family,
      fields: [face.family, ...face.familyAliases, face.style].map(value =>
        value.toLocaleLowerCase(),
      ),
    })),
  })),
);

const nameCollator = new Intl.Collator("zh-CN", {
  numeric: true,
  sensitivity: "base",
});

function compareFontName(left: IndexedFont, right: IndexedFont) {
  const byName = nameCollator.compare(left.nameKey, right.nameKey);
  if (byName !== 0) {
    return byName;
  }
  const byFileName = nameCollator.compare(left.font.fileName, right.font.fileName);
  return byFileName !== 0
    ? byFileName
    : nameCollator.compare(left.font.canonicalPath, right.font.canonicalPath);
}

const filteredFonts = computed<FontSearchResult[]>(() => {
  const term = searchTerm.value.trim().toLocaleLowerCase();
  if (!term) {
    return indexedFonts.value;
  }
  const results: FontSearchResult[] = [];
  for (const entry of indexedFonts.value) {
    const matchingFamilies = new Set<string>();
    for (const { family, fields } of entry.faceFields) {
      if (fields.some(value => value.includes(term))) {
        matchingFamilies.add(family);
      }
    }
    if (matchingFamilies.size) {
      results.push({ ...entry, matchingFamilies });
    } else if (entry.fileFields.some(value => value.includes(term))) {
      results.push(entry);
    }
  }
  return results;
});

const sortedFonts = computed(() => {
  const fonts = [...filteredFonts.value];
  if (sortMode.value === "name-asc" || sortMode.value === "name-desc") {
    const direction = sortMode.value === "name-asc" ? 1 : -1;
    return fonts.sort((left, right) => compareFontName(left, right) * direction);
  }

  const direction = sortMode.value === "loaded-at-asc" ? 1 : -1;
  return fonts.sort((left, right) => {
    const byLoadedAt = (left.loadedAtMillis - right.loadedAtMillis) * direction;
    return byLoadedAt !== 0 ? byLoadedAt : compareFontName(left, right);
  });
});

const allVisibleSelected = computed(
  () =>
    filteredFonts.value.length > 0 &&
    filteredFonts.value.every(({ font }) => selectedPaths.value.has(font.canonicalPath)),
);

const loadedTimeFormatter = computed(() => new Intl.DateTimeFormat(language.value, {
  month: "2-digit",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
}));

const loadedTime = (value: string) => loadedTimeFormatter.value.format(new Date(value));

function messageFor(error: LocalizedMessage) {
  return language.value === "zh-CN" ? error.messageZhCn ?? error.message : error.message;
}

function errorDetails(error: unknown): LocalizedMessage {
  if (error && typeof error === "object" && !(error instanceof Error) &&
      "message" in error && typeof error.message === "string") {
    return error as LocalizedMessage;
  }
  return { message: String(error) };
}

function applySnapshot(next: AppSnapshot) {
  snapshot.value = next;
  const currentPaths = new Set(next.fonts.map(font => font.canonicalPath));
  selectedPaths.value = new Set(
    [...selectedPaths.value].filter(path => currentPaths.has(path)),
  );
  exitErrors.value = next.exitErrors;
}

function setSelection(path: string, selected: boolean) {
  const next = new Set(selectedPaths.value);
  if (selected) {
    next.add(path);
  } else {
    next.delete(path);
  }
  selectedPaths.value = next;
}

function toggleAllVisible(selected: boolean) {
  const next = new Set(selectedPaths.value);
  for (const { font } of filteredFonts.value) {
    if (selected) {
      next.add(font.canonicalPath);
    } else {
      next.delete(font.canonicalPath);
    }
  }
  selectedPaths.value = next;
}

function summarizeResult(result: BatchResult, operation: BatchProgress["operation"]) {
  const hasErrors = result.errors.length > 0;
  const failedFonts = result.errors.filter(error => error.path).length;
  const sessionSaveFailed = result.errors.some(error => error.code === "session_log_failed");
  const changed = result.changed.length;
  const skipped = result.skipped.length;
  statusNotice.value = text => {
    const parts: string[] = [];
    if (changed || !hasErrors) {
      parts.push(text[operation].success(changed));
    }
    if (skipped) {
      parts.push(text.skipped(skipped));
    }
    if (failedFonts) {
      parts.push(changed ? text.failed(failedFonts) : text[operation].failedCount(failedFonts));
    }
    if (sessionSaveFailed) {
      parts.push(text.sessionSaveFailed);
    }
    if (hasErrors && !failedFonts && !sessionSaveFailed) {
      parts.push(text[operation].failure);
    }
    return parts.join(text.resultSeparator);
  };
  statusTone.value = "success";
  if (hasErrors) {
    statusTone.value = changed ? "warning" : "error";
  }
  operationErrors.value = result.errors;
  scheduleStatusDismiss();
}

function scheduleStatusDismiss() {
  clearStatusTimer();
  if (operationErrors.value.length) {
    return;
  }
  statusDismissTimer = window.setTimeout(() => {
    statusNotice.value = undefined;
    statusDismissTimer = undefined;
  }, 3000);
}

function clearStatusTimer() {
  if (statusDismissTimer !== undefined) {
    window.clearTimeout(statusDismissTimer);
    statusDismissTimer = undefined;
  }
}

function dismissStatus() {
  clearStatusTimer();
  statusNotice.value = undefined;
  operationErrors.value = [];
}

function clearDropNoticeTimer() {
  if (dropNoticeTimer !== undefined) {
    window.clearTimeout(dropNoticeTimer);
    dropNoticeTimer = undefined;
  }
}

function showDropNotice(message: Notice) {
  clearDropNoticeTimer();
  dropNotice.value = message;
  dropNoticeTimer = window.setTimeout(() => {
    dropNotice.value = undefined;
    dropNoticeTimer = undefined;
  }, 4500);
}

function applyTheme(nextTheme: "light" | "dark") {
  theme.value = nextTheme;
  document.documentElement.dataset.theme = nextTheme;
  localStorage.setItem("font-loader-theme", nextTheme);
}

function toggleTheme() {
  applyTheme(theme.value === "light" ? "dark" : "light");
}

async function toggleLanguage() {
  changingLanguage.value = true;
  const next = language.value === "zh-CN" ? "en" : "zh-CN";
  try {
    if (desktop) {
      await invoke("set_language", { language: next });
    } else {
      localStorage.setItem(languageStorageKey, next);
    }
    language.value = next;
  } catch (error) {
    clearStatusTimer();
    statusTone.value = "error";
    statusNotice.value = text => text.languageChangeFailed;
    operationErrors.value = [{ path: "", code: "language_change_failed", ...errorDetails(error) }];
  } finally {
    changingLanguage.value = false;
  }
}

function operationFor(command: "load_fonts" | "unload_fonts" | "restore_last_session") {
  return command === "unload_fonts" ? "unload" : "load";
}

function totalFor(
  command: "load_fonts" | "unload_fonts" | "restore_last_session",
  args: Record<string, unknown>,
) {
  if (command === "restore_last_session") {
    return snapshot.value.restoreCandidates.length;
  }
  return Array.isArray(args.paths) ? args.paths.length : 0;
}

function applyBatchProgress(nextProgress: OperationProgress) {
  const current = operationProgress.value;
  if (
    nextProgress.id !== undefined &&
    (nextProgress.id <= completedBatchId ||
      (current?.id !== undefined &&
        (nextProgress.id < current.id ||
          (nextProgress.id === current.id && nextProgress.completed < current.completed))))
  ) {
    return;
  }
  statusTone.value = "success";
  busy.value = true;
  clearStatusTimer();
  operationErrors.value = [];
  operationProgress.value = nextProgress;
  const phase = nextProgress.completed >= nextProgress.total ? "finishing" : "progress";
  statusNotice.value = text => text[nextProgress.operation][phase];
}

function applyBatchCompletion(completion: BatchCompletion) {
  if (completion.id <= completedBatchId || completion.id < (operationProgress.value?.id ?? 0)) {
    return;
  }
  completedBatchId = completion.id;
  busy.value = false;
  operationProgress.value = null;
  applySnapshot(completion.result.snapshot);
  summarizeResult(completion.result, completion.operation);
  void invoke("acknowledge_batch_completion", { id: completion.id }).catch(() => {});
}

async function runBatch(
  command: "load_fonts" | "unload_fonts" | "restore_last_session",
  args: Record<string, unknown> = {},
) {
  if (actionsBlocked.value) {
    return;
  }
  batchInvocationActive = true;
  applyBatchProgress({
    operation: operationFor(command),
    completed: 0,
    total: totalFor(command, args),
  });
  try {
    applyBatchCompletion(await invoke<BatchCompletion>(command, args));
  } catch (error) {
    statusTone.value = "error";
    statusNotice.value = text => text[operationFor(command)].failure;
    operationErrors.value = [
      {
        path: "",
        code: "operation_failed",
        ...errorDetails(error),
      },
    ];
  } finally {
    batchInvocationActive = false;
    busy.value = false;
    operationProgress.value = null;
  }
}

async function chooseFonts() {
  const chosen = await open({
    title: text.value.chooseFonts,
    multiple: true,
    directory: false,
    filters: [
      {
        name: text.value.fontFiles,
        extensions: ["ttf", "otf", "ttc"],
      },
    ],
  });
  if (!chosen) {
    return;
  }
  const paths = Array.isArray(chosen) ? chosen : [chosen];
  await runBatch("load_fonts", { paths });
}

function isSupportedFontPath(path: string) {
  return /\.(ttf|otf|ttc)$/i.test(path);
}

function handleDragEnter() {
  dragActive.value = true;
}

function handleDragOver() {
  dragActive.value = true;
}

function handleDragLeave() {
  dragActive.value = false;
}

async function handleDragDrop(payload: DragDropPayload) {
  dragActive.value = false;
  if (exitDecisionPending.value) {
    return;
  }
  if (actionsBlocked.value) {
    showDropNotice(text => text.dropBusy);
    return;
  }

  const paths = Array.isArray(payload.paths) ? payload.paths : [];
  const supportedPaths = paths.filter(isSupportedFontPath);
  const ignoredCount = paths.length - supportedPaths.length;
  if (!supportedPaths.length) {
    showDropNotice(
      text => paths.length ? text.dropUnsupported : text.dropEmpty,
    );
    return;
  }
  if (ignoredCount) {
    showDropNotice(text => text.dropIgnored(ignoredCount));
  }
  await runBatch("load_fonts", { paths: supportedPaths });
}

async function unloadSelected() {
  if (!selectedPaths.value.size) {
    return;
  }
  await runBatch("unload_fonts", { paths: [...selectedPaths.value] });
}

async function unloadOne(path: string) {
  await runBatch("unload_fonts", { paths: [path] });
}

async function restoreSession() {
  if (!snapshot.value.restoreCandidates.length) {
    operationErrors.value = [];
    statusTone.value = "warning";
    statusNotice.value = text => text.noHistoryNotice;
    scheduleStatusDismiss();
    return;
  }
  await runBatch("restore_last_session");
}

async function dismissRestoreHistory() {
  busy.value = true;
  try {
    const confirmed = await confirm(text.value.clearHistoryConfirm, {
      title: text.value.clearHistory,
      okLabel: text.value.clearHistoryAction,
      cancelLabel: text.value.cancel,
    });
    if (confirmed) {
      applySnapshot(await invoke<AppSnapshot>("dismiss_last_session"));
      dismissStatus();
    }
  } catch (error) {
    clearStatusTimer();
    statusTone.value = "error";
    statusNotice.value = text => text.clearHistoryFailed;
    operationErrors.value = [{ path: "", code: "session_log_failed", ...errorDetails(error) }];
  } finally {
    busy.value = false;
  }
}

async function retryExit(force: boolean) {
  exitRetryError.value = undefined;
  busy.value = true;
  operationProgress.value = {
    operation: "unload",
    completed: 0,
    total: snapshot.value.fonts.length,
  };
  try {
    const result = await invoke<ExitResult>("request_exit", { force });
    exitErrors.value = result.errors;
  } catch (error) {
    const key = force || exitSessionSaveFailed.value ? "exitFailed" : "retryUnloadFailed";
    const details = errorDetails(error);
    exitRetryError.value = text => `${text[key]}${messageFor(details)}`;
  } finally {
    busy.value = false;
    operationProgress.value = null;
    await nextTick();
    retryButton.value?.focus();
  }
}

onMounted(async () => {
  const savedTheme = localStorage.getItem("font-loader-theme");
  applyTheme(
    savedTheme === "light" || savedTheme === "dark"
      ? savedTheme
      : window.matchMedia("(prefers-color-scheme: dark)").matches
        ? "dark"
        : "light",
  );
  const savedSortMode = localStorage.getItem("font-loader-sort");
  if (
    savedSortMode === "name-asc" ||
    savedSortMode === "name-desc" ||
    savedSortMode === "loaded-at-asc" ||
    savedSortMode === "loaded-at-desc"
  ) {
    sortMode.value = savedSortMode;
  }
  if (!desktop && import.meta.env.MODE !== "test") {
    return;
  }
  initializing.value = true;
  try {
    stopProgressListener = await listen<BatchProgress>("font-batch-progress", event => {
      if (
        busy.value &&
        operationProgress.value?.operation !== event.payload.operation
      ) {
        return;
      }
      applyBatchProgress(event.payload);
    });
    stopDragEnterListener = await listen("tauri://drag-enter", handleDragEnter);
    stopDragOverListener = await listen("tauri://drag-over", handleDragOver);
    stopDragLeaveListener = await listen("tauri://drag-leave", handleDragLeave);
    stopDragDropListener = await listen<DragDropPayload>("tauri://drag-drop", event => {
      void handleDragDrop(event.payload);
    });
    stopCompletionListener = await listen<number>("font-batch-complete", async event => {
      const id = event.payload;
      if (batchInvocationActive || id <= completedBatchId) {
        return;
      }
      try {
        const completion = await invoke<BatchCompletion | null>("get_batch_completion", { id });
        if (completion) {
          applyBatchCompletion(completion);
        }
      } catch (error) {
        if (id <= completedBatchId || id < (operationProgress.value?.id ?? 0)) {
          return;
        }
        completedBatchId = id;
        busy.value = false;
        operationProgress.value = null;
        statusTone.value = "error";
        statusNotice.value = text => text.batchResultUnavailable;
        operationErrors.value = [{ path: "", code: "operation_failed", ...errorDetails(error) }];
      }
    });
    await invoke("window_ready");
    const initial = await invoke<InitialState>("get_initial_state");
    if (!completedBatchId) {
      applySnapshot(initial.snapshot);
    }
    if (initial.progress) {
      applyBatchProgress(initial.progress);
    }
    if (initial.completion) {
      applyBatchCompletion(initial.completion);
    }
  } catch (error) {
    operationErrors.value = [
      {
        path: "",
        code: "initialization_failed",
        ...errorDetails(error),
      },
    ];
  } finally {
    initializing.value = false;
  }
});

onUnmounted(() => {
  stopProgressListener?.();
  stopCompletionListener?.();
  stopDragEnterListener?.();
  stopDragOverListener?.();
  stopDragLeaveListener?.();
  stopDragDropListener?.();
  clearStatusTimer();
  clearDropNoticeTimer();
});
</script>

<template>
  <div class="app-shell">
    <div v-if="dragActive && !exitDecisionPending" class="drop-overlay" :class="{ 'is-blocked': actionsBlocked }">
      <section class="drop-guide" role="status" aria-live="polite">
        <AlertTriangle v-if="actionsBlocked" :size="30" />
        <FilePlus2 v-else :size="30" />
        <strong>{{ actionsBlocked ? text.dropBlocked : text.dropTitle }}</strong>
        <span>{{ actionsBlocked ? text.dropBlockedHint : text.dropHint }}</span>
      </section>
    </div>

    <section v-if="dropNotice" class="drop-notice" role="status" aria-live="polite">
      <AlertTriangle :size="17" />
      <span>{{ dropNotice(text) }}</span>
    </section>

    <header class="app-header">
      <div class="brand-block">
        <h1>FontLoader</h1>
        <span class="font-count">{{ text.fontCount(snapshot.fonts.length) }}</span>
      </div>

      <div class="header-actions">
        <button
          class="icon-button theme-toggle"
          type="button"
          :aria-label="themeLabel"
          :title="themeLabel"
          @click="toggleTheme"
        >
          <Moon v-if="theme === 'light'" :size="17" />
          <Sun v-else :size="17" />
        </button>

        <InterfaceFontSettings :text="text" />

        <button
          class="icon-button language-toggle"
          type="button"
          :lang="language === 'zh-CN' ? 'en' : 'zh-CN'"
          :aria-label="text.languageButton"
          :title="text.languageButton"
          :disabled="changingLanguage"
          @click="toggleLanguage"
        >
          <Languages :size="18" aria-hidden="true" />
        </button>

        <label class="search-field">
          <Search :size="16" aria-hidden="true" />
          <input v-model="searchTerm" type="search" :placeholder="text.searchFonts" />
          <button
            v-if="searchTerm"
            class="icon-button"
            type="button"
            :aria-label="text.clearSearch"
            :title="text.clearSearch"
            @click="searchTerm = ''"
          >
            <X :size="15" />
          </button>
        </label>

        <button
          class="button button-secondary"
          type="button"
          :disabled="actionsBlocked"
          data-testid="load-last-fonts"
          :aria-label="text.loadLastLabel(snapshot.restoreCandidates.length)"
          :title="snapshot.restoreCandidates.length ? text.loadLastTip(snapshot.restoreCandidates.length) : text.noHistory"
          @click="restoreSession"
        >
          <RotateCcw :size="17" aria-hidden="true" />
          <span>{{ text.loadLastFonts }}</span>
          <span
            class="history-count"
            :class="{ 'is-empty': !snapshot.restoreCandidates.length }"
            aria-hidden="true"
          >{{ snapshot.restoreCandidates.length }}</span>
        </button>

        <button
          v-if="snapshot.restoreCandidates.length"
          class="icon-button"
          type="button"
          :disabled="actionsBlocked"
          :aria-label="text.clearHistory"
          :title="text.clearHistory"
          @click="dismissRestoreHistory"
        >
          <Eraser :size="16" aria-hidden="true" />
        </button>

        <button class="button button-primary" type="button" :disabled="actionsBlocked" @click="chooseFonts">
          <FilePlus2 :size="17" />
          {{ text.chooseFonts }}
        </button>
      </div>
    </header>

    <main class="content">
      <p v-if="snapshot.sessionWarning" class="session-warning" role="status">
        {{ messageFor(snapshot.sessionWarning) }}
      </p>
      <div class="list-toolbar">
        <div class="list-toolbar-start">
          <label class="select-all">
            <input
              type="checkbox"
              :checked="allVisibleSelected"
              :disabled="filteredFonts.length === 0"
              :aria-label="text.selectAllVisible"
              @change="toggleAllVisible(($event.target as HTMLInputElement).checked)"
            />
            <span>{{ text.selectAll }}</span>
          </label>

          <label class="sort-control">
            <span>{{ text.sort }}</span>
            <select v-model="sortMode" data-testid="font-sort" :aria-label="text.sortFonts">
              <option value="name-asc">{{ text.nameAsc }}</option>
              <option value="name-desc">{{ text.nameDesc }}</option>
              <option value="loaded-at-asc">{{ text.timeAsc }}</option>
              <option value="loaded-at-desc">{{ text.timeDesc }}</option>
            </select>
          </label>
        </div>

        <button
          class="button button-danger-quiet"
          type="button"
          :disabled="actionsBlocked || selectedPaths.size === 0"
          @click="unloadSelected"
        >
          <Trash2 :size="16" />
          {{ text.unloadSelected(selectedPaths.size) }}
        </button>
      </div>

      <div class="font-table" :class="{ 'is-empty': filteredFonts.length === 0 }">
        <div class="table-head" aria-hidden="true">
          <span></span>
          <span>{{ text.fontHeading }}</span>
          <span>{{ text.loadedAt }}</span>
          <span></span>
        </div>

        <div v-if="filteredFonts.length === 0" class="empty-state">
          <span>{{ searchTerm ? text.noMatches : text.noFonts }}</span>
        </div>

        <div
          v-for="{ font, matchingFamilies } in sortedFonts"
          :key="font.canonicalPath"
          class="font-row"
          data-testid="font-row"
        >
          <input
            type="checkbox"
            :checked="selectedPaths.has(font.canonicalPath)"
            :aria-label="text.selectFont(font.fileName)"
            @change="setSelection(font.canonicalPath, ($event.target as HTMLInputElement).checked)"
          />
          <FontFamilies :font="font" :matching-families="matchingFamilies" :text="text" />
          <time :datetime="font.loadedAt">{{ loadedTime(font.loadedAt) }}</time>
          <button
            class="icon-button row-action"
            type="button"
            :disabled="actionsBlocked"
            :aria-label="text.unloadFont(font.fileName)"
            :title="text.unloadFont(font.fileName)"
            @click="unloadOne(font.canonicalPath)"
          >
            <Trash2 :size="16" />
          </button>
        </div>
      </div>

      <section
        v-if="statusMessage || operationErrors.length"
        class="operation-status"
        :class="{ 'is-warning': statusTone === 'warning', 'is-error': statusTone === 'error' }"
        aria-live="polite"
      >
        <div v-if="statusMessage" class="status-summary">
          <LoaderCircle v-if="busy" class="status-spinner" :size="16" />
          <CircleX v-else-if="statusTone === 'error'" :size="16" />
          <AlertTriangle v-else-if="statusTone === 'warning'" :size="16" />
          <CheckCircle2 v-else :size="16" />
           <span>
             {{ statusMessage }}
             <strong v-if="busy && operationProgress" class="status-progress">
               {{ operationProgress.completed }}/{{ operationProgress.total }}
             </strong>
           </span>
          <button
            v-if="!busy"
            class="icon-button status-dismiss"
            type="button"
            :aria-label="text.dismissStatus"
            :title="text.dismissStatus"
            @click="dismissStatus"
          >
            <X :size="14" />
          </button>
        </div>
        <ul v-if="operationErrors.length" class="error-list">
          <li v-for="error in operationErrors" :key="`${error.path}-${error.code}`">
            <AlertTriangle :size="15" />
            <span>
              <strong v-if="error.path || error.code === 'session_log_failed'">
                {{ error.path || text.sessionLog }}
              </strong>
              {{ messageFor(error) }}
            </span>
          </li>
        </ul>
      </section>
    </main>

    <dialog
      v-if="exitDecisionPending"
      ref="exitDialog"
      class="exit-dialog"
      aria-labelledby="exit-dialog-title"
      @cancel.prevent
    >
      <AlertTriangle :size="22" />
      <div>
        <h2 id="exit-dialog-title">
          {{ exitSessionSaveFailed ? text.exitSaveFailed : text.exitUnloadFailed }}
        </h2>
        <ul>
          <li v-for="error in exitErrors" :key="`${error.path}-${error.code}`">
            <strong>{{ error.path || text.sessionLog }}</strong>
            <span>{{ messageFor(error) }}</span>
          </li>
        </ul>
        <p v-if="exitRetryError" class="exit-retry-error" role="alert">{{ exitRetryError(text) }}</p>
        <div class="dialog-actions">
          <button class="button button-secondary" type="button" :disabled="busy" @click="retryExit(true)">
            {{ text.forceExit }}
          </button>
          <button ref="retryButton" class="button button-primary" type="button" autofocus :disabled="busy" @click="retryExit(false)">
            <RotateCcw :size="16" />
            {{ exitSessionSaveFailed ? text.retryExit : text.retryUnload }}
          </button>
        </div>
      </div>
    </dialog>
  </div>
</template>
