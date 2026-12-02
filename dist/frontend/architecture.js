/**
 * Frontend service boundaries.
 *
 * The application still owns its current rendering flow, but these factories
 * keep persistence, document normalization, AI, and updater access behind
 * explicit seams that can be moved into smaller modules safely.
 */
export function createFeatherArchitecture({ schemaVersion, storage, documents, ai, updater }) {
  return Object.freeze({
    schemaVersion,
    storage: Object.freeze(storage),
    documents: Object.freeze(documents),
    ai: Object.freeze(ai),
    updater: Object.freeze(updater)
  });
}

export function createAiJobs({ persistence = null } = {}) {
  let nextId = 0;
  const active = new Map();

  const start = (label, total = 0) => {
    const controller = typeof AbortController === 'function' ? new AbortController() : null;
    const jobState = {
      id: `ai-${++nextId}`,
      label,
      status: 'running',
      total: Math.max(0, total),
      loaded: 0,
      cancelled: false,
      startedAt: Date.now()
    };
    const job = {
      get id() { return jobState.id; },
      get signal() { return controller?.signal; },
      get label() { return jobState.label; },
      get loaded() { return jobState.loaded; },
      get total() { return jobState.total; },
      isCancelled: () => jobState.cancelled,
      update: (loaded, detail = '') => {
        jobState.loaded = Math.max(0, Number(loaded) || 0);
        jobState.detail = detail;
        persistence?.update?.({ ...jobState });
      },
      cancel: () => {
        if (jobState.cancelled) return;
        jobState.cancelled = true;
        jobState.status = 'cancelling';
        controller?.abort();
        persistence?.cancel?.({ ...jobState });
      },
      finish: (status = 'completed', error = '') => {
        jobState.status = status;
        jobState.error = error;
        persistence?.update?.({ ...jobState });
        active.delete(jobState.id);
      }
    };
    active.set(jobState.id, job);
    persistence?.start?.({ ...jobState });
    return job;
  };

  const current = () => active.values().next().value || null;

  const retry = async (job, task, maxAttempts = 3) => {
    let lastError;
    for (let attempt = 1; attempt <= maxAttempts; attempt++) {
      if (job?.isCancelled()) throw new Error('AI job cancelled.');
      try {
        return await task(attempt);
      } catch (error) {
        lastError = error;
        if (job?.isCancelled() || attempt === maxAttempts) throw error;
        await new Promise(resolve => setTimeout(resolve, 350 * attempt));
      }
    }
    throw lastError || new Error('AI job failed.');
  };

  return Object.freeze({
    start,
    current,
    retry,
    cancel: id => {
      const job = active.get(id);
      if (job) job.cancel();
    },
    snapshot: () => [...active.values()].map(job => ({
      id: job.id,
      label: job.label,
      loaded: job.loaded,
      total: job.total
    }))
  });
}
