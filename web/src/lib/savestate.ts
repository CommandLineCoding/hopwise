/** What the corner of the workspace says about where the lab is kept. */
export function saveStatus(state: { readOnly: boolean; unsaved: boolean; onDisk: boolean }): string {
  if (state.readOnly) return 'Read only';
  // The copy in the browser follows every edit, so a changed lab is kept there until it is saved to a file.
  if (state.unsaved) return 'Kept in this browser';
  return state.onDisk ? 'Saved to file' : 'Not changed';
}
