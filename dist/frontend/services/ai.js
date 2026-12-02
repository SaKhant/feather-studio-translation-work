export function createAiService({ getConfig, getModel, getGlossary, resolveTone, splitParagraphs, onMissingKey }) {
  const callAlignmentOnlyAi = async (englishText, existingBurmese, cfg, key, job) => {
    const sourceParts = splitParagraphs(englishText);
    const draftParts = splitParagraphs(existingBurmese || '');
    const prompt = 'You are an alignment-only matching tool, not a translator. The English source is immutable and must never be replaced, re-split, trimmed, filtered, blanked, or regenerated. Do not translate, paraphrase, rewrite, summarize, normalize, or generate any English or Burmese text.' +
      ' Paragraph counts and line breaks may differ; CHAPTER 1 / SET APART UNTO THE LORD may match separate Burmese segments such as အခန်း ၁ and ဘုရားသခင်အဖို့ သီးသန့်ခွဲထားခြင်း, or the reverse.' +
      ' Return ONLY JSON object {"pairs":[{"englishIndices":[0],"burmeseIndices":[0,1]}]}. Use zero-based indexes, use exactly one English index per pair, reference every supplied segment exactly once, and use only supplied indexes. The app copies existing segment text as-is; never return translated or rewritten text.' +
      '\n\nEnglish source segments:\n' + sourceParts.map((part, index) => '[' + index + '] ' + part).join('\n') +
      '\n\nBurmese draft segments:\n' + draftParts.map((part, index) => '[' + index + '] ' + part).join('\n');
    const provider = cfg.provider || 'gemini';
    const model = getModel(cfg);
    let response;
    let data;
    if (provider === 'gemini') {
      response = await fetch('https://generativelanguage.googleapis.com/v1beta/models/' + encodeURIComponent(model) + ':generateContent?key=' + encodeURIComponent(key), {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ contents: [{ parts: [{ text: prompt }] }] }),
        signal: job?.signal
      });
      data = await response.json();
    } else if (provider === 'anthropic') {
      response = await fetch('https://api.anthropic.com/v1/messages', {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          'x-api-key': key,
          'anthropic-version': '2023-06-01',
          'anthropic-dangerous-direct-browser-access': 'true'
        },
        body: JSON.stringify({ model, max_tokens: 2048, messages: [{ role: 'user', content: prompt }] }),
        signal: job?.signal
      });
      data = await response.json();
    } else {
      const endpoints = {
        openai: 'https://api.openai.com/v1/chat/completions',
        deepseek: 'https://api.deepseek.com/chat/completions',
        groq: 'https://api.groq.com/openai/v1/chat/completions',
        openrouter: 'https://openrouter.ai/api/v1/chat/completions'
      };
      response = await fetch(endpoints[provider] || endpoints.openai, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Authorization: 'Bearer ' + key },
        body: JSON.stringify({ model, messages: [{ role: 'user', content: prompt }], temperature: 0 }),
        signal: job?.signal
      });
      data = await response.json();
    }
    if (!response.ok) throw new Error(data?.error?.message || 'AI alignment API error');
    return provider === 'gemini'
      ? (data.candidates?.[0]?.content?.parts?.[0]?.text || '').trim()
      : provider === 'anthropic'
        ? (data.content?.[0]?.text || '').trim()
        : (data.choices?.[0]?.message?.content || '').trim();
  };

  const generate = async (englishText, existingBurmese, mode, contextText = '', job = null) => {
    const cfg = getConfig() || {};
    const key = (cfg.apiKey || '').trim();
    if (!key) {
      onMissingKey?.();
      return null;
    }
    if (job?.isCancelled()) throw new Error('AI job cancelled.');
    if (mode === 'align') return callAlignmentOnlyAi(englishText, existingBurmese, cfg, key, job);
    const matched = (getGlossary?.() || []).filter(item => item.en && englishText.toLowerCase().includes(item.en.toLowerCase()));
    const glossaryNote = matched.length
      ? 'Use these exact Burmese glossary terms where applicable: ' + matched.map(item => `${item.en} = ${item.my}`).join(', ') + '.'
      : '';
    const toneText = resolveTone(cfg);
    const taskInstruction = mode === 'polish'
      ? `Refine and polish the following Burmese translation so it sounds natural, clear, and publication-ready. Style/Tone requirement: ${toneText}. ${glossaryNote} ${contextText}Return ONLY the improved Burmese text without explanations.\n\nEnglish original:\n${englishText}\n\nCurrent Burmese draft:\n${existingBurmese || '(none)'}`
      : `Translate the following English book paragraph into Burmese suitable for book publication. Style/Tone requirement: ${toneText}. ${glossaryNote} ${contextText}Return ONLY the Burmese translation without extra notes.\n\nEnglish text:\n${englishText}`;
    const provider = cfg.provider || 'gemini';
    const model = getModel(cfg);
    if (provider === 'gemini') {
      const response = await fetch(`https://generativelanguage.googleapis.com/v1beta/models/${encodeURIComponent(model)}:generateContent?key=${encodeURIComponent(key)}`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ contents: [{ parts: [{ text: taskInstruction }] }] }),
        signal: job?.signal
      });
      const data = await response.json();
      if (!response.ok) throw new Error(data.error?.message || 'Gemini API error');
      return (data.candidates?.[0]?.content?.parts?.[0]?.text || '').trim();
    }
    if (provider === 'anthropic') {
      const response = await fetch('https://api.anthropic.com/v1/messages', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'x-api-key': key, 'anthropic-version': '2023-06-01', 'anthropic-dangerous-direct-browser-access': 'true' },
        body: JSON.stringify({ model, max_tokens: 2048, messages: [{ role: 'user', content: taskInstruction }] }),
        signal: job?.signal
      });
      const data = await response.json();
      if (!response.ok) throw new Error(data.error?.message || 'Anthropic API error');
      return (data.content?.[0]?.text || '').trim();
    }
    const endpoints = { openai: 'https://api.openai.com/v1/chat/completions', deepseek: 'https://api.deepseek.com/chat/completions', groq: 'https://api.groq.com/openai/v1/chat/completions', openrouter: 'https://openrouter.ai/api/v1/chat/completions' };
    const response = await fetch(endpoints[provider] || endpoints.openai, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Authorization: 'Bearer ' + key },
      body: JSON.stringify({ model, messages: [{ role: 'user', content: taskInstruction }], temperature: 0.3 }),
      signal: job?.signal
    });
    const data = await response.json();
    if (!response.ok) throw new Error(data.error?.message || `${provider} API error`);
    return (data.choices?.[0]?.message?.content || '').trim();
  };

  return Object.freeze({ align: callAlignmentOnlyAi, generate });
}
