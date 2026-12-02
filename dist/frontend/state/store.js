/**
 * @typedef {{en: string, my: string, note?: string, footnote?: string, reviewStatus?: string}} FeatherParagraph
 * @typedef {{id: string|number, title: string, items: FeatherParagraph[], englishParagraphs: string[], burmeseParagraphs: string[]}} FeatherChapter
 * @typedef {{id: string|number, title: string, chapters?: number, paragraphs?: number, status?: string}} FeatherBook
 * @typedef {Object} FeatherAppState
 * @property {string} page
 * @property {string|number|null} selected
 * @property {object|null} currentUser
 * @property {string} view
 * @property {string} search
 * @property {boolean} focus
 * @property {string} theme
 * @property {'original'|'sakura'|'strawberry'|'lavender'|'teddy'|'moonlight'} stylePreset
 * @property {boolean} compact
 * @property {FeatherBook[]} books
 * @property {string} editorLayout
 * @property {string} columnView
 * @property {Record<string, FeatherChapter[]>} chaptersByBook
 * @property {Record<string, string>} activeChapterByBook
 * @property {object|null} chapterSetup
 * @property {string} assignmentFilter
 * @property {object[]} assignments
 * @property {object[]} glossary
 * @property {object[]} teamMembers
 * @property {object[]} announcements
 * @property {object} officeData
 * @property {string} notes
 * @property {object} aiConfig
 */

/**
 * Keep one stable state object so existing rendering code can continue to use
 * `state.someField`, while all top-level changes pass through one observable
 * store boundary. Nested book/chapter edits retain the existing data contract.
 *
 * @param {FeatherAppState} initialState
 * @returns {{state: FeatherAppState, get: () => FeatherAppState, set: (key: string, value: any) => any, patch: (values: object) => FeatherAppState, replace: (values: object) => FeatherAppState, subscribe: (listener: (state: FeatherAppState, key?: string) => void) => () => void, snapshot: () => object}}
 */
export function createAppStore(initialState) {
  const listeners = new Set();
  const target = { ...initialState };
  const state = new Proxy(target, {
    set(object, key, value) {
      const previous = object[key];
      object[key] = value;
      if (previous !== value) listeners.forEach(listener => listener(state, String(key)));
      return true;
    },
    deleteProperty(object, key) {
      if (!(key in object)) return true;
      delete object[key];
      listeners.forEach(listener => listener(state, String(key)));
      return true;
    }
  });

  const set = (key, value) => {
    state[key] = value;
    return value;
  };

  const patch = values => {
    Object.entries(values || {}).forEach(([key, value]) => set(key, value));
    return state;
  };

  const replace = values => {
    Object.keys(state).forEach(key => {
      if (!Object.prototype.hasOwnProperty.call(values || {}, key)) delete state[key];
    });
    return patch(values || {});
  };

  const subscribe = listener => {
    if (typeof listener !== 'function') return () => {};
    listeners.add(listener);
    return () => listeners.delete(listener);
  };

  return Object.freeze({
    state,
    get: () => state,
    set,
    patch,
    replace,
    subscribe,
    snapshot: () => ({ ...state })
  });
}
