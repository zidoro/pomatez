import {
  combineReducers,
  configureStore,
  createAction,
  type AnyAction,
} from "@reduxjs/toolkit";
import debounce from "lodash.debounce";

import { saveToStorage, getFromStorage } from "utils";
import configReducer from "./config";
import settingReducer from "./settings";
import timerReducer from "./timer";
import undoableTasksReducer from "./tasks";
import updateReducer from "./update";
import type { ConfigTypes } from "./config/types";
import type { SettingTypes } from "./settings/types";
import type { TaskList } from "./tasks/types";

/** The part of the state that is saved and shared between windows. */
export type PersistedState = {
  config: ConfigTypes;
  settings: SettingTypes;
  tasks: TaskList[];
};

/** Replaces the saved part of the state with another window's copy. */
export const hydrateState =
  createAction<PersistedState>("app/hydrateState");

const combined = combineReducers({
  config: configReducer,
  settings: settingReducer,
  timer: timerReducer,
  tasks: undoableTasksReducer,
  update: updateReducer,
});

type CombinedState = ReturnType<typeof combined>;

export const rootReducer = (
  state: CombinedState | undefined,
  action: AnyAction
): CombinedState => {
  if (state && hydrateState.match(action)) {
    const { config, settings, tasks } = action.payload;
    return {
      ...state,
      config,
      settings,
      // Keep this window's undo history; only the current tasks change.
      tasks: { ...state.tasks, present: tasks },
    };
  }
  return combined(state, action);
};

const store = configureStore({ reducer: rootReducer });

export type AppStateTypes = ReturnType<typeof store.getState>;
export type AppDispatchTypes = typeof store.dispatch;

export const selectPersisted = (
  state: AppStateTypes
): PersistedState => ({
  config: state.config,
  settings: state.settings,
  tasks: state.tasks.present,
});

if (!getFromStorage("state")) {
  saveToStorage("state", selectPersisted(store.getState()));
}

store.subscribe(
  debounce(() => {
    saveToStorage("state", selectPersisted(store.getState()));
  }, 1000)
);

export default store;
