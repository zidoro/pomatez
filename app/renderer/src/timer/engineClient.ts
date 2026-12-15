import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { ConfigTypes } from "store/config/types";
import { TimerStatus } from "store/timer/types";

/**
 * The timer runs in the app's Rust side (app/tauri/src/timer), so it keeps
 * time while every window is hidden and can be shared by several windows.
 * This file is the only place the screens talk to it.
 */

export type EngineSnapshot = {
  phase: TimerStatus;
  round: number;
  sessionRounds: number;
  playing: boolean;
  durationMs: number;
  remainingMs: number;
  endsAtMs: number | null;
};

export type EngineEvent =
  | {
      kind: "phaseCompleted";
      completed: TimerStatus;
      next: TimerStatus;
    }
  | { kind: "specialBreakStarted"; minutes: number };

export type EngineConfig = {
  stayFocus: number;
  shortBreak: number;
  longBreak: number;
  sessionRounds: number;
  autoStartWorkTime: boolean;
  specialBreaks: { fromTime: string; duration: number }[];
};

export const STATE_EVENT = "timer://state";
export const ENGINE_EVENT = "timer://event";

/** True inside the desktop app; false in a plain browser tab. */
export const hasEngine = () =>
  typeof window !== "undefined" && Boolean(window.__TAURI__);

/** Builds what the engine needs from the saved settings. */
export function toEngineConfig(
  config: ConfigTypes,
  autoStartWorkTime: boolean
): EngineConfig {
  const { firstBreak, secondBreak, thirdBreak, fourthBreak } =
    config.specialBreaks;

  const specialBreaks = [
    firstBreak,
    secondBreak,
    thirdBreak,
    fourthBreak,
  ]
    .filter((b): b is NonNullable<typeof b> =>
      Boolean(b && b.fromTime && b.duration > 0)
    )
    .map((b) => ({ fromTime: b.fromTime, duration: b.duration }));

  return {
    stayFocus: config.stayFocus,
    shortBreak: config.shortBreak,
    longBreak: config.longBreak,
    sessionRounds: config.sessionRounds,
    autoStartWorkTime,
    specialBreaks,
  };
}

/** Seconds to show, rounded up so the display reaches 0 at the very end. */
export const shownSeconds = (snapshot: EngineSnapshot) =>
  Math.ceil(snapshot.remainingMs / 1000);

const call = <T = EngineSnapshot>(
  command: string,
  args?: Record<string, unknown>
): Promise<T> => invoke<T>(command, args);

export const engine = {
  getState: () => call("timer_get_state"),
  toggle: () => call("timer_toggle"),
  skip: () => call("timer_skip"),
  reset: () => call("timer_reset"),
  resetRounds: () => call("timer_reset_rounds"),
  setConfig: (config: EngineConfig) =>
    call("timer_set_config", { config }),

  onState: (cb: (s: EngineSnapshot) => void): Promise<UnlistenFn> =>
    listen<EngineSnapshot>(STATE_EVENT, (e) => cb(e.payload)),
  onEvent: (cb: (e: EngineEvent) => void): Promise<UnlistenFn> =>
    listen<EngineEvent>(ENGINE_EVENT, (e) => cb(e.payload)),
};
