import React from "react";
import {
  TauriConnectorProvider,
  TauriInvokeConnector,
} from "./connectors/TauriConnector";

export type ConnectorProps = {
  onMinimizeCallback?: () => void;
  onExitCallback?: () => void;
  openExternalCallback?: () => void;
};

export const ConnnectorContext = React.createContext<ConnectorProps>(
  {}
);

export function getInvokeConnector() {
  if (window.__TAURI__) {
    return TauriInvokeConnector;
  }
  return undefined;
}

export const ConnectorProvider: React.FC = ({ children }) => {
  let Connector: React.FC<ConnectorProps> = () => <>{children}</>;
  if (window.__TAURI__) {
    Connector = TauriConnectorProvider;
  }

  return <Connector>{children}</Connector>;
};
