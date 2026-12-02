import { createApp } from "vue";
import { invoke } from "@tauri-apps/api/core";
import App from "./App.vue";
import { browserLanguage, type Language } from "./language";
import "./styles.css";

async function mountApp() {
  const initialLanguage = "__TAURI_INTERNALS__" in window
    ? await invoke<Language>("get_language")
    : browserLanguage();
  createApp(App, { initialLanguage }).mount("#app");
}

void mountApp();
