import { invoke } from "@tauri-apps/api/core";

export interface EngineStatus {
  available: boolean;
  configured: string | null;
  resolved: string | null;
}

export const status = () => invoke<EngineStatus>("engine_status");

export const setPath = (path: string | null) =>
  invoke<EngineStatus>("engine_set_path", { path });
