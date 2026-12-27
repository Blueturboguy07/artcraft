// The page in its own small window, for the time before the sign-in (report.html). Closing the page closes the window;
// Rust only hides it while the sign-in window is there, so the text stays.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { setupReport } from "./report";

void setupReport({ bg: "#141416", surface: "#2a2a2e", text: "#f2f2f2", muted: "#b0b0b6", line: "#48484e" }).then(() => {
  PublikReport.openReport();
  new MutationObserver(() => {
    if (!document.querySelector("publik-report")) void getCurrentWindow().close();
  }).observe(document.body, { childList: true });
});
