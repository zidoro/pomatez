import React, { useCallback, useEffect, useRef, useState } from "react";
import useStayAwake from "use-stay-awake";
import { syncFromEngine } from "store";
import { useNotification } from "hooks";
import { isEqualToOne } from "utils";
import {
  engine,
  hasEngine,
  shownSeconds,
  toEngineConfig,
  type EngineEvent,
  type EngineSnapshot,
} from "timer/engineClient";

import notificationIcon from "assets/logos/notification-dark.png";

import breakFinishedWav from "assets/audios/break-finished.wav";
import focusFinishedWav from "assets/audios/focus-finished.wav";
import sessionCompletedWav from "assets/audios/session-completed.wav";
import sixtySecondsLeftWav from "assets/audios/sixty-seconds-left.wav";
import specialBreakStartedWav from "assets/audios/special-break-started.wav";
import thirtySecondsLeftWav from "assets/audios/thirty-seconds-left.wav";
import { useAppDispatch, useAppSelector } from "hooks/storeHooks";
import { TimerStatus } from "store/timer/types";

type CounterProps = {
  /** Seconds left in the current phase. */
  count: number;
  /** Length of the current phase in seconds. */
  duration: number;
  timerType?: TimerStatus;
  resetTimerAction?: () => void;
  shouldFullscreen?: boolean;
};

const CounterContext = React.createContext<CounterProps>({
  count: 0,
  duration: 0,
});

const minutes = (n: number) =>
  `${n} ${isEqualToOne(n) ? "minute" : "minutes"}`;

/**
 * Shows the timer engine's state to the screens and turns its events into
 * notifications and sounds. It does no timekeeping of its own.
 */
type ProviderProps = {
  /**
   * A mirror only shows the timer. The main window is the one that sends
   * settings to the engine, gives notifications and keeps the Mac awake, so
   * the menu bar panel uses a mirror to avoid doing all of that twice.
   */
  mirror?: boolean;
};

const CounterProvider: React.FC<ProviderProps> = ({
  children,
  mirror = false,
}) => {
  const dispatch = useAppDispatch();

  const timer = useAppSelector((state) => state.timer);
  const config = useAppSelector((state) => state.config);
  const settings = useAppSelector((state) => state.settings);

  const { preventSleeping, allowSleeping } = useStayAwake();

  const notification = useNotification(
    {
      icon: notificationIcon,
      mute: !settings.notificationSoundOn,
    },
    settings.notificationType !== "none"
  );

  const [count, setCount] = useState(config.stayFocus * 60);
  const [duration, setDuration] = useState(config.stayFocus * 60);
  const [shouldFullscreen, setShouldFullscreen] = useState(false);

  // Which "seconds left" warnings were already given in this phase.
  const warned = useRef({ sixty: false, thirty: false });
  const lastPhase = useRef<TimerStatus | null>(null);
  const lastCount = useRef<number>(Infinity);

  // Latest values for the engine event listener, without re-subscribing.
  const latest = useRef({ config, settings, notification });
  latest.current = { config, settings, notification };

  const applySnapshot = useCallback(
    (s: EngineSnapshot) => {
      const seconds = shownSeconds(s);
      if (
        s.phase !== lastPhase.current ||
        seconds > lastCount.current
      ) {
        // New phase, or the same phase restarted: warnings may fire again.
        warned.current = { sixty: false, thirty: false };
      }
      lastPhase.current = s.phase;
      lastCount.current = seconds;

      setCount(seconds);
      setDuration(Math.round(s.durationMs / 1000));
      dispatch(
        syncFromEngine({
          playing: s.playing,
          round: s.round,
          timerType: s.phase,
        })
      );
    },
    [dispatch]
  );

  const onEngineEvent = useCallback((event: EngineEvent) => {
    const { config, settings, notification } = latest.current;
    const voice = settings.enableVoiceAssistance;

    if (event.kind === "specialBreakStarted") {
      notification(
        "Special break started.",
        { body: `Enjoy your ${minutes(event.minutes)} special break.` },
        specialBreakStartedWav
      );
      return;
    }

    if (event.completed === TimerStatus.STAY_FOCUS) {
      if (event.next === TimerStatus.LONG_BREAK) {
        notification(
          "Session rounds completed.",
          {
            body: `Enjoy your ${minutes(config.longBreak)} long break.`,
          },
          voice && sessionCompletedWav
        );
      } else {
        notification(
          "Focus time finished.",
          {
            body: `Enjoy your ${minutes(
              config.shortBreak
            )} short break.`,
          },
          voice && focusFinishedWav
        );
      }
      return;
    }

    notification(
      "Break time finished.",
      {
        body: `Stay focused as much as possible for ${minutes(
          config.stayFocus
        )}.`,
      },
      voice && breakFinishedWav
    );
  }, []);

  // Follow the engine.
  useEffect(() => {
    if (!hasEngine()) return;

    const unlistenState = engine.onState(applySnapshot);
    const unlistenEvent = mirror
      ? Promise.resolve(() => {})
      : engine.onEvent(onEngineEvent);
    engine.getState().then(applySnapshot).catch(console.error);

    return () => {
      unlistenState.then((f) => f());
      unlistenEvent.then((f) => f());
    };
  }, [applySnapshot, onEngineEvent, mirror]);

  // Send the saved settings to the engine whenever they change.
  useEffect(() => {
    if (!hasEngine() || mirror) return;
    engine
      .setConfig(toEngineConfig(config, settings.autoStartWorkTime))
      .then(applySnapshot)
      .catch(console.error);
  }, [config, settings.autoStartWorkTime, applySnapshot, mirror]);

  // "60 seconds left" before a break ends, "30 seconds left" before focus ends.
  useEffect(() => {
    if (mirror || settings.notificationType !== "extra" || count <= 0)
      return;

    const voice = settings.enableVoiceAssistance;
    if (timer.timerType === TimerStatus.STAY_FOCUS) {
      if (count <= 30 && !warned.current.thirty) {
        warned.current.thirty = true;
        notification(
          "30 seconds left.",
          { body: "Pause all media playing if there's one." },
          voice && thirtySecondsLeftWav
        );
      }
    } else if (count <= 60 && !warned.current.sixty) {
      warned.current.sixty = true;
      notification(
        "60 seconds left.",
        { body: "Prepare yourself to stay focused again." },
        voice && sixtySecondsLeftWav
      );
    }
  }, [
    count,
    timer.timerType,
    settings.notificationType,
    settings.enableVoiceAssistance,
    notification,
    mirror,
  ]);

  useEffect(() => {
    if (mirror) return;
    if (timer.playing && timer.timerType !== TimerStatus.STAY_FOCUS) {
      preventSleeping();
    } else {
      allowSleeping();
    }
  }, [
    timer.playing,
    timer.timerType,
    preventSleeping,
    allowSleeping,
    mirror,
  ]);

  useEffect(() => {
    if (settings.enableFullscreenBreak) {
      setShouldFullscreen(timer.timerType !== TimerStatus.STAY_FOCUS);
    }
  }, [settings.enableFullscreenBreak, timer.timerType]);

  const resetTimerAction = useCallback(() => {
    if (hasEngine()) {
      engine.reset().then(applySnapshot).catch(console.error);
    }
  }, [applySnapshot]);

  return (
    <CounterContext.Provider
      value={{
        count,
        duration,
        resetTimerAction,
        shouldFullscreen,
        timerType: timer.timerType,
      }}
    >
      {children}
    </CounterContext.Provider>
  );
};

export { CounterContext, CounterProvider };
