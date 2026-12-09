import { AlertWithDevice, DnsEventWithDevice, SystemHealth, getToken } from './api';

export type WsIncoming =
  | { type: 'dns_event'; payload: DnsEventWithDevice }
  | { type: 'alert_created'; payload: AlertWithDevice }
  | { type: 'alert_updated'; payload: AlertWithDevice }
  | { type: 'unread_count'; payload: number }
  | { type: 'health'; payload: SystemHealth };

type Listener = (msg: WsIncoming) => void;
type StatusListener = (connected: boolean) => void;

class WsClient {
  private socket: WebSocket | null = null;
  private listeners = new Set<Listener>();
  private statusListeners = new Set<StatusListener>();
  private reconnectTimer: number | null = null;
  private attempt = 0;
  private stopped = true;
  public connected = false;

  start() {
    this.stopped = false;
    this.connect();
  }

  stop() {
    this.stopped = true;
    if (this.reconnectTimer !== null) {
      window.clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    this.socket?.close();
    this.socket = null;
    this.setConnected(false);
  }

  private setConnected(val: boolean) {
    this.connected = val;
    this.statusListeners.forEach((cb) => cb(val));
  }

  private connect() {
    if (this.stopped) return;
    if (this.socket && this.socket.readyState <= WebSocket.OPEN) return;

    const token = getToken();
    if (!token) return;

    const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const url = `${proto}//${window.location.host}/api/ws?token=${encodeURIComponent(token)}`;
    const ws = new WebSocket(url);
    this.socket = ws;

    ws.onopen = () => {
      this.attempt = 0;
      this.setConnected(true);
    };

    ws.onmessage = (ev) => {
      try {
        const parsed = JSON.parse(ev.data) as WsIncoming;
        this.listeners.forEach((cb) => cb(parsed));
      } catch {
        // ignore invalid json
      }
    };

    ws.onclose = () => {
      this.socket = null;
      this.setConnected(false);
      if (!this.stopped) {
        const delay = Math.min(15000, 1000 * Math.pow(1.6, this.attempt));
        this.attempt += 1;
        this.reconnectTimer = window.setTimeout(() => this.connect(), delay);
      }
    };

    ws.onerror = () => {
      ws.close();
    };
  }

  subscribe(cb: Listener): () => void {
    this.listeners.add(cb);
    return () => this.listeners.delete(cb);
  }

  subscribeStatus(cb: StatusListener): () => void {
    this.statusListeners.add(cb);
    cb(this.connected);
    return () => this.statusListeners.delete(cb);
  }
}

export const wsClient = new WsClient();
