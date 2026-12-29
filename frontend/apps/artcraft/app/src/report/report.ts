// "Report a Bug" in the windows of ArtCraft. publik-report.js draws the button and the page; the call to publik is in
// Rust (crates/desktop/artcraft/src/services/report_a_bug). Prompts, pictures and names of projects are private: the
// names of pages and the messages are fixed words, and the module keeps no error texts of the system.
import "./publik-report.js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { usePublikStore } from "@storyteller/provider-setup-modal";
import { useTabStore } from "~/pages/Stores/TabState";

const pages: string[] = [];
const opened = (page: string) => {
  if (pages[pages.length - 1] !== page) pages.push(page);
};

/** Name, version, system and the call. The buttons come from <BugButton>. */
export function setupReport(colors: PublikReportColors) {
  PublikReport.mount({
    target: null,
    app: "ArtCraft",
    colors,
    errors: false,
    signedIn: true,
    pages: () => pages,
    send: (report) => invoke<PublikReportAnswer>("publik_report", { report }),
  });
  return invoke<{ version: string; os: string | null }>("publik_report_info")
    .then(({ version, os }) => void PublikReport.mount({ target: null, version, os: os ?? undefined }))
    .catch(() => {});
}

export function setupMainWindowReport() {
  const ready = setupReport({
    bg: "var(--st-bg)",
    surface: "var(--st-controls)",
    text: "var(--st-fg)",
    muted: "rgb(var(--st-fg-rgb) / 0.65)",
    line: "var(--st-controls-border)",
  });

  opened(useTabStore.getState().activeTabId);
  useTabStore.subscribe((state) => opened(state.activeTabId));

  // The app shows the reason of a failure, which can repeat the prompt: only fixed words go into a report.
  for (const [event, message] of [
    ["generation-failed-event", "Generation failed"],
    ["generation-enqueue-failure-event", "Generation did not start"],
  ]) {
    listen(event, () => PublikReport.note(message)).catch(() => {});
  }

  // The step "Found a bug? Have an idea?", one time. It is the last of the first pages: it waits until the setup card
  // had its turn (the card opens a moment after the start) and is closed.
  PublikReport.step({
    ready: () => {
      const { status, isSetupOpen } = usePublikStore.getState();
      return !!status && !status.wants_first_run && !status.owes_first_card && !isSetupOpen;
    },
  });

  // A menu can ask before this window listens, so it also asks one time now.
  const openIfAsked = () =>
    ready
      .then(() => invoke<boolean>("publik_report_asked"))
      .then((asked) => asked && PublikReport.openReport())
      .catch(() => {});
  listen("publik-report-open", openIfAsked).then(openIfAsked).catch(() => {});
}
