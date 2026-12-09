/** What a reply carries when shared: its markdown, then where it came from. */
export interface ShareSource {
  project: string;
  session: string;
}

export function shareText(reply: string, source: ShareSource): string {
  return `${reply}\n\n— ${source.project} · ${source.session}`;
}
