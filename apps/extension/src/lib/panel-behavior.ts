// The toolbar button opens the side panel. Chrome keeps the setting, but
// it is set again on every start so an update can't leave it off.

export const PANEL_BEHAVIOR = { openPanelOnActionClick: true } as const;

export interface SidePanelApi {
  setPanelBehavior(behavior: { openPanelOnActionClick?: boolean }): Promise<void>;
}

export async function openPanelFromToolbar(api: SidePanelApi): Promise<boolean> {
  try {
    await api.setPanelBehavior(PANEL_BEHAVIOR);
    return true;
  } catch (error) {
    console.error("Ingenious: the toolbar button could not open the side panel", error);
    return false;
  }
}
