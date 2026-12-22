'use strict';

const fs = require('fs');
const path = require('path');
const { execFile } = require('child_process');
const { parseItemFromLines } = require('./affix_parser');

/**
 * Run local Tesseract CLI on an image file if `tesseract` is installed on PATH.
 * Compliance: Operates strictly on local screenshot files; never touches game memory.
 *
 * @param {string} imagePath
 * @param {string} [lang='chi_tra+eng']
 * @returns {Promise<{engine: string, lines: Array<{text: string, confidence: number}>}>}
 */
function runLocalTesseract(imagePath, lang = 'chi_tra+eng') {
  return new Promise((resolve, reject) => {
    if (!imagePath || !fs.existsSync(imagePath)) {
      return reject(new Error(`Screenshot file not found: ${imagePath}`));
    }

    execFile(
      'tesseract',
      [imagePath, 'stdout', '-l', lang, '--psm', '6'],
      { maxBuffer: 5 * 1024 * 1024 },
      (err, stdout) => {
        if (err) {
          return reject(
            new Error(
              `Local Tesseract OCR unavailable or failed (${err.message}). Provide text lines or use a Multimodal LLM adapter.`
            )
          );
        }

        const lines = stdout
          .split(/\r?\n/)
          .map((line) => line.trim())
          .filter(Boolean)
          .map((text) => ({
            text,
            // Standard stdout tesseract does not output per-line confidence without TSV;
            // mark 0.75 by default so ambiguous OCR lines require user/TSV verification.
            confidence: 0.75
          }));

        resolve({
          engine: 'tesseract_cli',
          lines
        });
      }
    );
  });
}

/**
 * Extract structured item JSON from a screenshot using a pluggable Multimodal LLM Provider.
 * The provider must implement `generate({ systemPrompt, userPrompt, imageBase64, mimeType })`.
 *
 * @param {object} params
 * @param {string} params.imagePath
 * @param {object} params.llmProvider
 * @param {string} [params.slotHint]
 * @returns {Promise<object>}
 */
async function extractItemWithMultimodalLLM({ imagePath, llmProvider, slotHint }) {
  if (!llmProvider || typeof llmProvider.generate !== 'function') {
    throw new Error('A valid llmProvider with generate() is required for multimodal screenshot parsing.');
  }
  if (!imagePath || !fs.existsSync(imagePath)) {
    throw new Error(`Screenshot file not found: ${imagePath}`);
  }

  const ext = path.extname(imagePath).toLowerCase();
  const mimeType = ext === '.jpg' || ext === '.jpeg' ? 'image/jpeg' : 'image/png';
  const imageBase64 = fs.readFileSync(imagePath).toString('base64');

  const systemPrompt = [
    'You are a strict Torchlight: Infinite equipment tooltip OCR extractor.',
    'Extract only text and numbers clearly visible in the screenshot.',
    'If any field or number is blurry, cut off, or uncertain, set confidence < 0.7 and verification_status = "unverified".',
    'NEVER guess or fabricate missing stats. Return pure JSON only.'
  ].join(' ');

  const userPrompt = JSON.stringify({
    task: 'extract_tli_item',
    slot_hint: slotHint || null,
    expected_json_shape: {
      name: 'string',
      base_type: 'string',
      slot: 'weapon_main|weapon_off|helm|chest|gloves|boots|belt|necklace|ring_left|ring_right',
      rarity: 'normal|magic|rare|legendary|precious|unverified',
      item_level: 'number|null',
      implicit_lines: [{ text: 'string', confidence: '0..1' }],
      explicit_lines: [{ text: 'string', confidence: '0..1' }]
    }
  });

  const rawResponse = await llmProvider.generate({
    systemPrompt,
    userPrompt,
    imageBase64,
    mimeType
  });

  const cleaned = String(rawResponse)
    .replace(/^```json\s*/i, '')
    .replace(/^```\s*/i, '')
    .replace(/```\s*$/i, '')
    .trim();

  const parsed = JSON.parse(cleaned);

  return parseItemFromLines({
    name: parsed.name,
    base_type: parsed.base_type,
    slot: parsed.slot || slotHint || 'weapon_main',
    rarity: parsed.rarity || 'unverified',
    item_level: parsed.item_level || null,
    implicitLines: parsed.implicit_lines || [],
    explicitLines: parsed.explicit_lines || [],
    source: 'multimodal_llm',
    engine: llmProvider.name || 'multimodal_llm',
    imagePath
  });
}

/**
 * Unified entry point for parsing equipment from raw text, OCR line objects, or screenshot image.
 *
 * @param {object} input
 * @returns {Promise<object>}
 */
async function parseEquipmentInput(input) {
  if (input.explicitLines || input.rawText) {
    const explicitLines =
      input.explicitLines ||
      String(input.rawText)
        .split(/\r?\n/)
        .map((l) => l.trim())
        .filter(Boolean);

    return parseItemFromLines({
      name: input.name,
      base_type: input.base_type,
      slot: input.slot,
      rarity: input.rarity,
      item_level: input.item_level,
      implicitLines: input.implicitLines || [],
      explicitLines,
      confidenceThreshold: input.confidenceThreshold,
      source: input.source || 'manual',
      engine: 'text_parser',
      seasonFilePath: input.seasonFilePath
    });
  }

  if (input.imagePath) {
    if (input.llmProvider) {
      return extractItemWithMultimodalLLM({
        imagePath: input.imagePath,
        llmProvider: input.llmProvider,
        slotHint: input.slot
      });
    }

    const ocrResult = await runLocalTesseract(input.imagePath, input.lang);
    return parseItemFromLines({
      name: input.name,
      base_type: input.base_type,
      slot: input.slot,
      rarity: input.rarity || 'unverified',
      explicitLines: ocrResult.lines,
      confidenceThreshold: input.confidenceThreshold,
      source: 'ocr',
      engine: ocrResult.engine,
      imagePath: input.imagePath,
      seasonFilePath: input.seasonFilePath
    });
  }

  throw new Error('Either rawText/explicitLines or imagePath must be provided.');
}

module.exports = {
  runLocalTesseract,
  extractItemWithMultimodalLLM,
  parseEquipmentInput
};
