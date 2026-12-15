import WarningBell from "assets/audios/warning-bell.wav";
import { SVG } from "components";
import React, { useCallback, useEffect, useState } from "react";
import { useAppDispatch, useAppSelector } from "hooks/storeHooks";
import { setEnableCompactMode, toggleNotificationSound } from "store";
import { engine, hasEngine } from "timer/engineClient";
import {
  StyledControl,
  StyledControlMain,
  StyledStrictIndicator,
  StyledStrictSnackbar,
  StyledControlSpacer,
} from "styles";
import CompactModeButton from "./CompactModeButton";
import PlayButton from "./PlayButton";
import ResetButton from "./ResetButton";
import Sessions from "./Sessions";
import SkipButton from "./SkipButton";
import VolumeButton from "./VolumeButton";

type Props = {
  resetTimerAction: () => void;
};

const Control: React.FC<Props> = ({ resetTimerAction }) => {
  const { timer, config } = useAppSelector((state) => ({
    timer: state.timer,
    config: state.config,
  }));

  const settings = useAppSelector((state) => state.settings);

  const dispatch = useAppDispatch();

  const [warn, setWarn] = useState(false);

  const activateWarning = useCallback(() => {
    const warnSound = new Audio(WarningBell);

    setWarn(true);
    warnSound.play().catch((e) => {
      console.warn("There was a problem playing sound", e);
    });
  }, []);

  const onResetCallback = useCallback(() => {
    if (timer.playing && settings.enableStrictMode) {
      activateWarning();
      return;
    }
    resetTimerAction();
  }, [
    resetTimerAction,
    activateWarning,
    timer.playing,
    settings.enableStrictMode,
  ]);

  const onPlayCallback = useCallback(() => {
    if (timer.playing && settings.enableStrictMode) {
      activateWarning();
      return;
    }
    if (hasEngine()) engine.toggle().catch(console.error);
  }, [activateWarning, timer.playing, settings.enableStrictMode]);

  const onNotifacationSoundCallback = useCallback(() => {
    dispatch(toggleNotificationSound());
  }, [dispatch]);

  const onToggleCompactCallback = useCallback(() => {
    dispatch(setEnableCompactMode(!settings.compactMode));
  }, [dispatch, settings.compactMode]);

  const onSkipAction = useCallback(() => {
    if (timer.playing && settings.enableStrictMode) {
      activateWarning();
      return;
    }

    if (hasEngine()) engine.skip().catch(console.error);
  }, [timer.playing, settings.enableStrictMode, activateWarning]);

  const onResetSessionCallback = useCallback(() => {
    if (hasEngine()) engine.resetRounds().catch(console.error);
  }, []);

  useEffect(() => {
    let timeout: NodeJS.Timeout;

    if (warn) {
      timeout = setTimeout(() => {
        setWarn(false);
      }, 3000);
    }

    return () => clearTimeout(timeout);
  }, [warn]);

  if (settings.compactMode) {
    return (
      <StyledControl className="compact" type={timer.timerType}>
        <Sessions
          timerType={timer.timerType}
          round={timer.round}
          sessionRounds={config.sessionRounds}
          onClick={onResetSessionCallback}
        />
        <StyledControlSpacer className="test" />
        <StyledControlMain compact={settings.compactMode}>
          <ResetButton className="compact" onClick={onResetCallback} />
          <PlayButton
            compact
            playing={timer.playing}
            onClick={onPlayCallback}
          />
          <SkipButton className="compact" onClick={onSkipAction} />
        </StyledControlMain>
        <StyledControlSpacer className="test" />
        <CompactModeButton onClick={onToggleCompactCallback} />
      </StyledControl>
    );
  }

  return (
    <StyledControl type={timer.timerType}>
      <Sessions
        timerType={timer.timerType}
        round={timer.round}
        sessionRounds={config.sessionRounds}
        onClick={onResetSessionCallback}
      />

      <StyledControlSpacer />
      <StyledControlMain>
        <ResetButton onClick={onResetCallback} />
        <PlayButton playing={timer.playing} onClick={onPlayCallback} />
        <SkipButton onClick={onSkipAction} />
        <VolumeButton
          soundOn={settings.notificationSoundOn}
          onClick={onNotifacationSoundCallback}
        />
      </StyledControlMain>

      <StyledControlSpacer />
      {settings.enableStrictMode ? (
        <StyledStrictIndicator warn={warn}>
          <SVG name="alert" />

          <StyledStrictSnackbar warn={warn}>
            You are currently on <span>Strict Mode!</span>
          </StyledStrictSnackbar>
        </StyledStrictIndicator>
      ) : (
        <CompactModeButton flipped onClick={onToggleCompactCallback} />
      )}
    </StyledControl>
  );
};

export default React.memo(Control);
