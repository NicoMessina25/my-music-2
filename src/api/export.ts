import { invoke } from "@tauri-apps/api/core";

export const exportSongsCsv = () => invoke<string>("export_songs_csv");
