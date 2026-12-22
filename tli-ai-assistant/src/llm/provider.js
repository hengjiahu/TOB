'use strict';

const https = require('https');
const http = require('http');
const { URL } = require('url');

const PROVIDER_DEFAULTS = {
  openai: {
    baseUrl: 'https://api.openai.com/v1',
    model: 'gpt-4o-mini',
    style: 'openai'
  },
  deepseek: {
    baseUrl: 'https://api.deepseek.com/v1',
    model: 'deepseek-chat',
    style: 'openai'
  },
  ollama: {
    baseUrl: 'http://localhost:11434/v1',
    model: 'qwen2.5:14b',
    style: 'openai'
  },
  gemini: {
    baseUrl: 'https://generativelanguage.googleapis.com/v1beta',
    model: 'gemini-2.5-flash',
    style: 'gemini'
  }
};

function postJson(urlStr, headers, bodyObj) {
  return new Promise((resolve, reject) => {
    const parsedUrl = new URL(urlStr);
    const transport = parsedUrl.protocol === 'https:' ? https : http;
    const payload = JSON.stringify(bodyObj);

    const req = transport.request(
      {
        hostname: parsedUrl.hostname,
        port: parsedUrl.port || (parsedUrl.protocol === 'https:' ? 443 : 80),
        path: parsedUrl.pathname + parsedUrl.search,
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          'Content-Length': Buffer.byteLength(payload),
          ...headers
        }
      },
      (res) => {
        let data = '';
        res.on('data', (chunk) => {
          data += chunk;
        });
        res.on('end', () => {
          if (res.statusCode < 200 || res.statusCode >= 300) {
            return reject(new Error(`LLM HTTP ${res.statusCode}: ${data}`));
          }
          try {
            resolve(JSON.parse(data));
          } catch (err) {
            reject(new Error(`Invalid JSON from LLM provider: ${err.message}`));
          }
        });
      }
    );

    req.on('error', reject);
    req.write(payload);
    req.end();
  });
}

/**
 * Create a vendor-agnostic LLM provider adapter.
 * Supports OpenAI, DeepSeek, Ollama (OpenAI-compatible), and Gemini.
 *
 * @param {object} [config]
 * @returns {{name: string, model: string, generate: Function}}
 */
function createLlmProvider(config = {}) {
  const providerName = (config.provider || process.env.TLI_LLM_PROVIDER || 'openai').toLowerCase();
  const defaults = PROVIDER_DEFAULTS[providerName] || PROVIDER_DEFAULTS.openai;
  const apiKey = config.apiKey || process.env.TLI_LLM_API_KEY || '';
  const model = config.model || process.env.TLI_LLM_MODEL || defaults.model;
  const baseUrl = (config.baseUrl || process.env.TLI_LLM_BASE_URL || defaults.baseUrl).replace(/\/+$/, '');
  const style = config.style || defaults.style;

  return {
    name: providerName,
    model,
    async generate({ systemPrompt, userPrompt, imageBase64, mimeType }) {
      if (style === 'gemini') {
        if (!apiKey) {
          throw new Error('TLI_LLM_API_KEY is required for Gemini provider.');
        }
        const parts = [{ text: `${systemPrompt}\n\n${userPrompt}` }];
        if (imageBase64) {
          parts.push({
            inline_data: {
              mime_type: mimeType || 'image/png',
              data: imageBase64
            }
          });
        }
        const endpoint = `${baseUrl}/models/${model}:generateContent?key=${encodeURIComponent(apiKey)}`;
        const json = await postJson(endpoint, {}, { contents: [{ parts }] });
        const text =
          json.candidates &&
          json.candidates[0] &&
          json.candidates[0].content &&
          json.candidates[0].content.parts &&
          json.candidates[0].content.parts[0] &&
          json.candidates[0].content.parts[0].text;
        return text || '';
      }

      // OpenAI-compatible (OpenAI, DeepSeek, Ollama)
      const userContent = imageBase64
        ? [
            { type: 'text', text: userPrompt },
            {
              type: 'image_url',
              image_url: { url: `data:${mimeType || 'image/png'};base64,${imageBase64}` }
            }
          ]
        : userPrompt;

      const headers = {};
      if (apiKey) {
        headers.Authorization = `Bearer ${apiKey}`;
      }

      const json = await postJson(
        `${baseUrl}/chat/completions`,
        headers,
        {
          model,
          temperature: 0.1,
          messages: [
            { role: 'system', content: systemPrompt },
            { role: 'user', content: userContent }
          ]
        }
      );

      return (
        (json.choices &&
          json.choices[0] &&
          json.choices[0].message &&
          json.choices[0].message.content) ||
        ''
      );
    }
  };
}

module.exports = {
  PROVIDER_DEFAULTS,
  createLlmProvider
};
