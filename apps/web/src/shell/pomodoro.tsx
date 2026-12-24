import { Pause, Play, RotateCcw, Timer } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { number, t } from "@/i18n";
import { usePlatform } from "@/platform";
import { useShellPrefs } from "./prefs";

type Phase = "work" | "break";
type Clock = { phase: Phase; left: number };

/** One second on: counts down, and swaps work and break at zero. */
export function tick(clock: Clock, workMinutes: number, breakMinutes: number): Clock {
  if (clock.left > 1) return { ...clock, left: clock.left - 1 };
  const phase: Phase = clock.phase === "work" ? "break" : "work";
  return { phase, left: (phase === "work" ? workMinutes : breakMinutes) * 60 };
}

/** A Pomodoro timer for Focus Mode (PRD §6.2): work and break blocks. */
export function Pomodoro() {
  const { workMinutes, breakMinutes } = useShellPrefs();
  const platform = usePlatform();
  const [clock, setClock] = useState<Clock>({ phase: "work", left: workMinutes * 60 });
  const [running, setRunning] = useState(false);
  const shownPhase = useRef(clock.phase);

  useEffect(() => {
    if (!running) return;
    const id = setInterval(() => setClock((c) => tick(c, workMinutes, breakMinutes)), 1000);
    return () => clearInterval(id);
  }, [running, workMinutes, breakMinutes]);

  // Tell the user when a block ends, even with the window in the background.
  useEffect(() => {
    if (shownPhase.current === clock.phase) return;
    shownPhase.current = clock.phase;
    void platform.notify({
      title: clock.phase === "break" ? t("focus.pomodoro.workDone") : t("focus.pomodoro.breakDone"),
      body:
        clock.phase === "break"
          ? t("focus.pomodoro.takeABreak", { minutes: breakMinutes })
          : t("focus.pomodoro.backToWork", { minutes: workMinutes }),
    });
  }, [clock.phase, platform, workMinutes, breakMinutes]);

  const minutes = Math.floor(clock.left / 60);
  const seconds = clock.left % 60;
  return (
    <div
      className="flex items-center gap-1 text-sm"
      role="timer"
      aria-label={t("focus.pomodoro.timer")}
    >
      <Timer className="size-4 text-ink-faint" aria-hidden="true" />
      <span className="text-ink-muted">
        {clock.phase === "work" ? t("focus.pomodoro.work") : t("focus.pomodoro.break")}
      </span>
      <span className="w-11 font-mono tabular-nums">
        {number(minutes)}:{String(seconds).padStart(2, "0")}
      </span>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={running ? t("focus.pomodoro.pause") : t("focus.pomodoro.start")}
        onClick={() => setRunning(!running)}
      >
        {running ? <Pause /> : <Play />}
      </Button>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={t("focus.pomodoro.reset")}
        onClick={() => {
          setRunning(false);
          shownPhase.current = "work";
          setClock({ phase: "work", left: workMinutes * 60 });
        }}
      >
        <RotateCcw />
      </Button>
    </div>
  );
}
