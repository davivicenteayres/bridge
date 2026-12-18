type Pending = { resolve: (value: unknown) => void; reject: (error: Error) => void };

type Listener = (params: unknown) => void;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function field(value: unknown, ...path: string[]): unknown {
  let here = value;
  for (const key of path) {
    if (!isRecord(here)) return undefined;
    here = here[key];
  }
  return here;
}

export class Cdp {
  readonly #socket: WebSocket;
  #next = 1;
  readonly #pending = new Map<number, Pending>();
  readonly #listeners = new Map<string, Set<Listener>>();

  private constructor(socket: WebSocket) {
    this.#socket = socket;
    socket.addEventListener("message", (event) => this.#read(event.data));
    socket.addEventListener("close", () => {
      for (const pending of this.#pending.values())
        pending.reject(new Error("a conexão com o WebView2 fechou."));
      this.#pending.clear();
    });
  }

  static open(url: string): Promise<Cdp> {
    return new Promise((resolve, reject) => {
      const socket = new WebSocket(url);
      socket.addEventListener("open", () => resolve(new Cdp(socket)), { once: true });
      socket.addEventListener(
        "error",
        () => reject(new Error(`não deu pra ligar no WebView2 em ${url}.`)),
        { once: true },
      );
    });
  }

  #read(data: unknown): void {
    if (typeof data !== "string") return;
    let message: unknown;
    try {
      message = JSON.parse(data);
    } catch {
      // Uma linha que não é JSON não é do protocolo, então não há pedido pra responder.
      return;
    }
    const id = field(message, "id");
    if (typeof id === "number") {
      const pending = this.#pending.get(id);
      if (!pending) return;
      this.#pending.delete(id);
      const error = field(message, "error", "message");
      if (typeof error === "string") pending.reject(new Error(error));
      else pending.resolve(field(message, "result"));
      return;
    }
    const method = field(message, "method");
    if (typeof method !== "string") return;
    for (const listener of this.#listeners.get(method) ?? []) listener(field(message, "params"));
  }

  send(method: string, params: Record<string, unknown> = {}, seconds = 30): Promise<unknown> {
    const id = this.#next++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.#pending.delete(id);
        reject(new Error(`o WebView2 não respondeu ao ${method} em ${seconds} s.`));
      }, seconds * 1000);
      this.#pending.set(id, {
        resolve: (value) => {
          clearTimeout(timer);
          resolve(value);
        },
        reject: (error) => {
          clearTimeout(timer);
          reject(error);
        },
      });
      this.#socket.send(JSON.stringify({ id, method, params }));
    });
  }

  on(method: string, listener: Listener): () => void {
    const listeners = this.#listeners.get(method) ?? new Set<Listener>();
    listeners.add(listener);
    this.#listeners.set(method, listeners);
    return () => listeners.delete(listener);
  }

  close(): void {
    this.#socket.close();
  }
}
