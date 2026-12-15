import { emit, listen } from "@tauri-apps/api/event";
import debounce from "lodash.debounce";
import type { Store } from "@reduxjs/toolkit";
import {
  hydrateState,
  selectPersisted,
  type AppStateTypes,
  type PersistedState,
} from "./store";

/**
 * Keeps settings and tasks the same in every window (the main window and the
 * menu bar panel). Each window has its own store; when one changes, it sends
 * its saved state to the others, which adopt it.
 *
 * The main window is the primary copy. The panel asks it for the state when
 * it opens and sends nothing until it has an answer, so a panel that starts
 * with empty or stale data can never overwrite the main window's.
 */

const SYNC_EVENT = "state://sync";
const REQUEST_EVENT = "state://request";

type SyncPayload = { from: string; state: PersistedState };

export function startStateSync(
  store: Store<AppStateTypes>,
  label: string,
  isPrimary: boolean
) {
  let ready = isPrimary;

  // The last state this window sent or adopted, as JSON. A change that only
  // repeats it is not sent again, which stops windows echoing each other.
  let lastShared = JSON.stringify(selectPersisted(store.getState()));

  const send = () => {
    if (!ready) return;
    const state = selectPersisted(store.getState());
    const json = JSON.stringify(state);
    if (json === lastShared) return;
    lastShared = json;
    emit(SYNC_EVENT, { from: label, state } as SyncPayload).catch(
      console.error
    );
  };

  const unsubscribe = store.subscribe(debounce(send, 150));

  const unlistenSync = listen<SyncPayload>(
    SYNC_EVENT,
    ({ payload }) => {
      if (payload.from === label) return;
      ready = true;
      const json = JSON.stringify(payload.state);
      if (json === lastShared) return;
      lastShared = json;
      store.dispatch(hydrateState(payload.state));
    }
  );

  // Another window just opened and wants the current state.
  const unlistenRequest = listen<{ from: string }>(
    REQUEST_EVENT,
    ({ payload }) => {
      if (!isPrimary || payload.from === label) return;
      emit(SYNC_EVENT, {
        from: label,
        state: selectPersisted(store.getState()),
      } as SyncPayload).catch(console.error);
    }
  );

  // Ask now, and again each time this window is shown until the main window
  // has answered (it may still be loading when the app starts).
  const request = () => {
    if (!ready) {
      emit(REQUEST_EVENT, { from: label }).catch(console.error);
    }
  };
  if (!isPrimary) {
    request();
    window.addEventListener("focus", request);
  }

  return () => {
    window.removeEventListener("focus", request);
    unsubscribe();
    unlistenSync.then((f) => f());
    unlistenRequest.then((f) => f());
  };
}
