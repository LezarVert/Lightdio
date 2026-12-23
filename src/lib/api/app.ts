import { invoke } from "@tauri-apps/api/core";

/** Version de l'application, exposée par Rust. */
export function appVersion(): Promise<string> {
  return invoke<string>("app_version");
}
