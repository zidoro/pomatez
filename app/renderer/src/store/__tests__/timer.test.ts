import timerReducer, { syncFromEngine } from "store/timer";
import { defaultTimer } from "store/timer/defaultTimer";
import { TimerStatus } from "store/timer/types";

describe("timer slice", () => {
  it("mirrors what the engine reports", () => {
    const state = timerReducer(
      defaultTimer,
      syncFromEngine({
        playing: true,
        round: 3,
        timerType: TimerStatus.LONG_BREAK,
      })
    );
    expect(state).toEqual({
      playing: true,
      round: 3,
      timerType: TimerStatus.LONG_BREAK,
    });
  });
});
