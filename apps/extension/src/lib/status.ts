// What the side panel says about its link to the host. Pairing (#580)
// adds the other states.

export type Link = { kind: "unpaired" };

export interface StatusText {
  title: string;
  detail: string;
}

export function statusText(link: Link): StatusText {
  switch (link.kind) {
    case "unpaired":
      return {
        title: "Not paired yet",
        detail: "Pair this browser with Ingenious on your computer to chat and share pages.",
      };
  }
}
