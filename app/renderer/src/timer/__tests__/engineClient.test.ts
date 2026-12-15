import { shownSeconds, toEngineConfig } from "timer/engineClient";
import { TimerStatus } from "store/timer/types";
import type { ConfigTypes } from "store/config/types";

const baseConfig: ConfigTypes = {
  stayFocus: 25,
  shortBreak: 5,
  longBreak: 15,
  sessionRounds: 4,
  specialBreaks: {},
};

describe("toEngineConfig", () => {
  it("copies lengths and the auto start setting", () => {
    expect(toEngineConfig(baseConfig, true)).toEqual({
      stayFocus: 25,
      shortBreak: 5,
      longBreak: 15,
      sessionRounds: 4,
      autoStartWorkTime: true,
      specialBreaks: [],
    });
  });

  it("keeps only special breaks that have a time and a length", () => {
    const config: ConfigTypes = {
      ...baseConfig,
      specialBreaks: {
        firstBreak: {
          fromTime: "12:00",
          toTime: "12:30",
          duration: 30,
        },
        secondBreak: { fromTime: "", toTime: "", duration: 0 },
        fourthBreak: {
          fromTime: "16:00",
          toTime: "16:10",
          duration: 10,
        },
      },
    };
    expect(toEngineConfig(config, false).specialBreaks).toEqual([
      { fromTime: "12:00", duration: 30 },
      { fromTime: "16:00", duration: 10 },
    ]);
  });
});

describe("shownSeconds", () => {
  const snap = (remainingMs: number) => ({
    phase: TimerStatus.STAY_FOCUS,
    round: 1,
    sessionRounds: 4,
    playing: true,
    durationMs: 1_500_000,
    remainingMs,
    endsAtMs: null,
  });

  it("rounds up so a partial second still shows", () => {
    expect(shownSeconds(snap(1_499_001))).toBe(1500);
    expect(shownSeconds(snap(1))).toBe(1);
  });

  it("shows zero only at the end", () => {
    expect(shownSeconds(snap(0))).toBe(0);
  });
});
