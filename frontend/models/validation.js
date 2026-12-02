/**
 * Runtime guards for data crossing the persistence, backup, and updater
 * boundaries. Validation is intentionally structural and does not rewrite
 * content, especially Burmese translation text.
 */
export function validateWorkspacePayload(payload) {
  const errors = [];
  if (!payload || typeof payload !== 'object') errors.push('workspace must be an object');
  if (!Array.isArray(payload?.books)) errors.push('books must be an array');
  if (!payload?.chaptersByBook || typeof payload.chaptersByBook !== 'object') errors.push('chaptersByBook must be an object');
  Object.entries(payload?.chaptersByBook || {}).forEach(([bookId, chapters]) => {
    if (!Array.isArray(chapters)) {
      errors.push(`chaptersByBook.${bookId} must be an array`);
      return;
    }
    chapters.forEach((chapter, chapterIndex) => {
      const prefix = `chaptersByBook.${bookId}[${chapterIndex}]`;
      if (!chapter || typeof chapter !== 'object') {
        errors.push(`${prefix} must be an object`);
        return;
      }
      if (!String(chapter.id || '').trim()) errors.push(`${prefix}.id is required`);
      if (!Array.isArray(chapter.items)) errors.push(`${prefix}.items must be an array`);
      if (!Array.isArray(chapter.englishParagraphs)) errors.push(`${prefix}.englishParagraphs must be an array`);
      if (!Array.isArray(chapter.burmeseParagraphs)) errors.push(`${prefix}.burmeseParagraphs must be an array`);
      if (Array.isArray(chapter.items)) {
        chapter.items.forEach((item, itemIndex) => {
          if (!item || typeof item !== 'object') {
            errors.push(`${prefix}.items[${itemIndex}] must be an object`);
            return;
          }
          if (typeof item.en !== 'string') errors.push(`${prefix}.items[${itemIndex}].en must be text`);
          if (typeof item.my !== 'string') errors.push(`${prefix}.items[${itemIndex}].my must be text`);
        });
      }
      if (Array.isArray(chapter.items) && Array.isArray(chapter.englishParagraphs) && chapter.items.length !== chapter.englishParagraphs.length) errors.push(`${prefix} English paragraph count does not match items`);
      if (Array.isArray(chapter.items) && Array.isArray(chapter.burmeseParagraphs) && chapter.items.length !== chapter.burmeseParagraphs.length) errors.push(`${prefix} Burmese paragraph count does not match items`);
    });
  });
  return { valid: errors.length === 0, errors };
}

export function validateBackupPayload(payload) {
  return validateWorkspacePayload(payload);
}

export function validateSettingsPayload(payload) {
  const errors = [];
  if (!payload || typeof payload !== 'object') errors.push('settings must be an object');
  if (payload?.theme !== undefined && !['light', 'dark', 'pink-light', 'pink-dark', 'system'].includes(payload.theme)) errors.push('settings.theme is invalid');
  if (payload?.stylePreset !== undefined && !['original', 'sakura', 'strawberry', 'lavender', 'teddy', 'moonlight'].includes(payload.stylePreset)) errors.push('settings.stylePreset is invalid');
  if (payload?.workspaceScope !== undefined && !['local', 'personal-cloud', 'team'].includes(payload.workspaceScope)) errors.push('settings.workspaceScope is invalid');
  if (payload?.soundEnabled !== undefined && typeof payload.soundEnabled !== 'boolean') errors.push('settings.soundEnabled must be boolean');
  return { valid: errors.length === 0, errors };
}

export function validateUpdateMetadata(metadata) {
  const errors = [];
  if (!metadata || typeof metadata !== 'object') errors.push('update metadata must be an object');
  if (!String(metadata?.version || '').trim()) errors.push('update version is missing');
  return { valid: errors.length === 0, errors };
}
