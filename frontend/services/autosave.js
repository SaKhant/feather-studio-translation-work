/**
 * Small persistence primitives shared by the native data layer.
 *
 * Autosave keeps only the newest pending payload while a write is in flight.
 * The serial queue keeps different SQLite mutations ordered, so a paragraph
 * update cannot race a full-workspace transaction.
 */
export function createSerialQueue({ onError = () => {} } = {}) {
  let tail = Promise.resolve();

  const enqueue = operation => {
    if (typeof operation !== 'function') return Promise.resolve(false);
    const next = tail.then(operation).catch(error => {
      onError(error);
      return false;
    });
    tail = next.catch(() => false);
    return next;
  };

  return Object.freeze({
    enqueue,
    flush: () => tail
  });
}

export function createAutosaveQueue({ write, onError = () => {} } = {}) {
  let pending = null;
  let running = false;
  let sequence = 0;
  let drainPromise = Promise.resolve();
  const waiters = [];

  const drain = async () => {
    while (pending) {
      const job = pending;
      pending = null;
      let result = false;
      try {
        result = await write(job.payload, job.sequence);
      } catch (error) {
        onError(error);
      }
      if (!pending) {
        waiters.splice(0).forEach(resolve => resolve(Boolean(result)));
      }
    }
    running = false;
    return true;
  };

  const enqueue = payload => {
    pending = { payload, sequence: ++sequence };
    const result = new Promise(resolve => waiters.push(resolve));
    if (!running) {
      running = true;
      drainPromise = drain();
    }
    return result;
  };

  return Object.freeze({
    enqueue,
    flush: () => drainPromise,
    hasPending: () => Boolean(pending || running)
  });
}
