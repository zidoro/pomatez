import { createSlice, type PayloadAction } from "@reduxjs/toolkit";
import { defaultTimer } from "./defaultTimer";
import type { TimerTypes } from "./types";

/**
 * A read-only mirror of the timer engine in the app's Rust side.
 * Screens change the timer through `engine` in timer/engineClient.ts;
 * the engine's state events are the only thing that updates this slice.
 */
const timerSlice = createSlice({
  name: "timer",
  initialState: defaultTimer,
  reducers: {
    syncFromEngine(
      state,
      action: PayloadAction<
        Pick<TimerTypes, "playing" | "round" | "timerType">
      >
    ) {
      state.playing = action.payload.playing;
      state.round = action.payload.round;
      state.timerType = action.payload.timerType;
    },
  },
});

export const { syncFromEngine } = timerSlice.actions;

export default timerSlice.reducer;
