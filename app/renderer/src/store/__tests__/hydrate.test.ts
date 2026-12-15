import "extensions";
import { addTaskList, hydrateState, rootReducer } from "store";

describe("hydrateState", () => {
  it("adopts another window's settings and tasks but keeps the timer", () => {
    let state = rootReducer(undefined, { type: "@@init" });
    state = rootReducer(state, addTaskList("mine"));
    const timerBefore = state.timer;
    const undoBefore = state.tasks.past.length;

    const other = rootReducer(undefined, { type: "@@init" });
    const next = rootReducer(
      state,
      hydrateState({
        config: { ...other.config, stayFocus: 50 },
        settings: { ...other.settings, enableStrictMode: true },
        tasks: [],
      })
    );

    expect(next.config.stayFocus).toBe(50);
    expect(next.settings.enableStrictMode).toBe(true);
    expect(next.tasks.present).toEqual([]);
    expect(next.tasks.past.length).toBe(undoBefore);
    expect(next.timer).toBe(timerBefore);
  });
});
