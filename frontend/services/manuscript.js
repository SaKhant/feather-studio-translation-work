export function createManuscriptService() {
  const splitImportedParagraphs = text => {
    const normalized = String(text || '').replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n').trim();
    if (!normalized) return [];
    const blocks = normalized.split(/\n\s*\n+/).map(value => value.trim()).filter(Boolean);
    return blocks.length > 1 ? blocks : normalized.split('\n').map(value => value.trim()).filter(Boolean);
  };

  return Object.freeze({ splitImportedParagraphs });
}
