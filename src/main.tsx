import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/unified-workbench-v3.css";
import "allotment/dist/style.css";
import "./styles/warm-workbench.css";
import "./styles/web-login.css";
import "./styles/watch-chat.css";
import { UnifiedWorkbenchHost } from "./app/UnifiedWorkbenchHost";
import {DesktopFirstRun} from "./features/onboarding/DesktopFirstRun";
import {SharedRetirementPrompt} from "./features/workbench/SharedRetirement";
import {openWebLinksInBrowser} from "./app/webLinks";

openWebLinksInBrowser();

// Desktop entry only. The phone loads `mainMobile` so it never downloads the
// desktop Host, Tauri bindings or the split-pane layout.
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <DesktopFirstRun><UnifiedWorkbenchHost /></DesktopFirstRun>
    <SharedRetirementPrompt />
  </StrictMode>,
);

import "./styles/bridge-v5.css";
import "./styles/native-router.css";

import "./styles/interaction-motion.css";
import "./styles/conversation-v6.css";
import "./styles/agbrio-v6-theme.css";
import "./styles/conversation-polish.css";
// v7 token layer loads last (management-approved redesign, 2026-10-31).
import "./styles/agbrio-v7.css";
import "./styles/agbrio-v7-r2.css";
import "./styles/starling-shell.css";
import "./styles/scrollbars.css";
