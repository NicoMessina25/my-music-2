import { showNotification } from "@mantine/notifications";
import { useState } from "react";
import { errorMessage } from "../../api/error";
import { exportSongsCsv } from "../../api/export";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { Anchor } from "@mantine/core";

export default function useExportSongs() {
  const [loading, setLoading] = useState(false);

  function exportSongs() {
    setLoading(true);
    exportSongsCsv()
      .then((path) =>
        showNotification({
          message: (
            <p>
              {`Archivo descargado en: ${path}. `}
              <Anchor className="text-sm" onClick={() => revealItemInDir(path)}>
                Mostrar en carpeta
              </Anchor>
            </p>
          ),
          color: "green",
        }),
      )
      .catch((err) =>
        showNotification({ message: errorMessage(err), color: "red" }),
      )
      .finally(() => setLoading(false));
  }

  return { loading, exportSongs };
}
