// The page's side of the wasm engine: every call is a promise, kept
// by the worker in `worker.js`.

/** The engine in its worker. */
export class EngineClient {
  /** The worker that owns the wasm module. */
  #worker;

  /** Calls waiting for their answer, by id. */
  #pending = new Map();

  /** Id of the next call. */
  #next = 0;

  constructor() {
    const script = new URL("./worker.js", import.meta.url);
    this.#worker = new Worker(script, { type: "module" });

    this.#worker.onmessage = ({ data }) => this.#settle(data);
    this.#worker.onerror = (event) => this.#fail(event.message);
  }

  /**
   * Call `method` of the worker with `args`.
   *
   * `ArrayBuffer` arguments are handed over, not copied: they are
   * empty on this side afterwards.
   */
  call(method, ...args) {
    return new Promise((resolve, reject) => {
      const id = this.#next++;
      this.#pending.set(id, { resolve, reject });

      const buffers = args.filter((arg) => arg instanceof ArrayBuffer);
      this.#worker.postMessage({ id, method, args }, buffers);
    });
  }

  /** Settle the call an answer belongs to. */
  #settle({ id, value, error }) {
    const call = this.#pending.get(id);
    this.#pending.delete(id);

    if (error === undefined) {
      call.resolve(value);
    } else {
      call.reject(new Error(error));
    }
  }

  /** The worker itself broke: nothing pending will be answered. */
  #fail(message) {
    const error = new Error(message || "the engine's worker failed");

    for (const call of this.#pending.values()) {
      call.reject(error);
    }
    this.#pending.clear();
  }
}
