import { useCallback, useEffect, useState } from "react";
import { api } from "@/api/client";
import type { ReplyRating, TurnRating } from "@/api/types";

function byTurn(list: TurnRating[]): Record<number, ReplyRating> {
  return Object.fromEntries(list.map((r) => [r.turn, r.rating]));
}

/**
 * The user's rating of each turn's reply in a session, loaded from the
 * server so it survives a reload. `rate` shows the change at once and puts
 * the old rating back if the server refuses it.
 */
export function useReplyRatings(sessionId: string) {
  const [ratings, setRatings] = useState<Record<number, ReplyRating>>({});

  useEffect(() => {
    let current = true;
    setRatings({});
    api
      .sessionRatings(sessionId)
      .then((list) => current && setRatings(byTurn(list)))
      .catch((err) => console.error("Failed to load ratings:", err));
    return () => {
      current = false;
    };
  }, [sessionId]);

  const rate = useCallback(
    (turn: number, rating: ReplyRating | null) => {
      let before: ReplyRating | undefined;
      setRatings((all) => {
        before = all[turn];
        const { [turn]: _, ...rest } = all;
        return rating ? { ...rest, [turn]: rating } : rest;
      });
      api.setRating(sessionId, turn, rating).catch(() =>
        setRatings((all) => {
          // Only roll back if the rating hasn't been changed by another call.
          if ((all[turn] ?? null) !== rating) return all;
          const { [turn]: _, ...rest } = all;
          return before ? { ...rest, [turn]: before } : rest;
        }),
      );
    },
    [sessionId],
  );

  return { ratings, rate };
}
