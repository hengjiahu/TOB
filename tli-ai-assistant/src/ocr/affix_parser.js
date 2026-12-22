'use strict';

const fs = require('fs');
const path = require('path');

const DEFAULT_SEASON_PATH = path.resolve(__dirname, '../../data/seasons/ss_current.json');

/**
 * Load seasonal affix patterns from a season JSON file.
 * @param {string} [seasonFilePath]
 * @returns {object}
 */
function loadSeasonData(seasonFilePath = DEFAULT_SEASON_PATH) {
  const raw = fs.readFileSync(seasonFilePath, 'utf8');
  return JSON.parse(raw);
}

/**
 * Parse a single affix line against seasonal patterns.
 * Marks low-confidence or unrecognized lines as `unverified` so the calculator
 * and LLM never fabricate or assume unconfirmed numbers.
 *
 * @param {string} rawText
 * @param {object} [options]
 * @param {number} [options.confidence=1.0]
 * @param {number} [options.confidenceThreshold=0.85]
 * @param {string} [options.source='ocr']
 * @param {Array}  [options.patterns]
 * @returns {object} parsedAffix
 */
function parseAffixLine(rawText, options = {}) {
  const text = String(rawText || '').trim();
  const confidence = typeof options.confidence === 'number' ? options.confidence : 1.0;
  const threshold = typeof options.confidenceThreshold === 'number' ? options.confidenceThreshold : 0.85;
  const source = options.source || 'ocr';
  const patterns = options.patterns || loadSeasonData().affix_patterns || [];

  if (!text) {
    return {
      raw_text: '',
      stat_id: null,
      bucket: 'unclassified',
      damage_type: null,
      values: [],
      is_percentage: false,
      tier: null,
      confidence: 0,
      verification_status: 'unverified',
      source,
      notes: 'Empty affix line'
    };
  }

  for (const entry of patterns) {
    for (const patternStr of entry.patterns || []) {
      const regex = new RegExp(patternStr, 'i');
      const match = text.match(regex);
      if (match) {
        const values = match
          .slice(1)
          .filter((v) => v !== undefined)
          .map((v) => Number(v))
          .filter((v) => !Number.isNaN(v));

        const hasValidValues = values.length > 0;
        const isConfident = confidence >= threshold && hasValidValues;

        return {
          raw_text: text,
          stat_id: entry.stat_id,
          bucket: entry.bucket,
          damage_type: entry.damage_type || 'all',
          values,
          is_percentage: Boolean(entry.is_percentage),
          tier: null,
          confidence,
          verification_status: isConfident ? 'verified' : 'unverified',
          source,
          notes: isConfident
            ? undefined
            : `Confidence (${confidence.toFixed(2)}) below threshold (${threshold}) or missing numeric values`
        };
      }
    }
  }

  return {
    raw_text: text,
    stat_id: null,
    bucket: 'unclassified',
    damage_type: null,
    values: [],
    is_percentage: text.includes('%'),
    tier: null,
    confidence,
    verification_status: 'unverified',
    source,
    notes: 'Unrecognized affix pattern; requires manual verification against TLIDB or user input'
  };
}

/**
 * Parse multiple affix lines into a structured equipment item object.
 *
 * @param {object} params
 * @param {string} [params.name='Unknown Item']
 * @param {string} [params.base_type='Unknown Base']
 * @param {string} [params.slot='weapon_main']
 * @param {string} [params.rarity='rare']
 * @param {number|null} [params.item_level=null]
 * @param {Array<string|{text: string, confidence?: number}>} [params.implicitLines=[]]
 * @param {Array<string|{text: string, confidence?: number}>} [params.explicitLines=[]]
 * @param {number} [params.confidenceThreshold=0.85]
 * @param {string} [params.source='ocr']
 * @param {string} [params.engine='pattern_parser']
 * @param {string|null} [params.imagePath=null]
 * @param {string} [params.seasonFilePath]
 * @returns {object} structured item matching data/schema/item.schema.json
 */
function parseItemFromLines(params) {
  const seasonData = loadSeasonData(params.seasonFilePath || DEFAULT_SEASON_PATH);
  const patterns = seasonData.affix_patterns || [];
  const threshold = typeof params.confidenceThreshold === 'number' ? params.confidenceThreshold : 0.85;
  const source = params.source || 'ocr';

  const normalizeLine = (item) =>
    typeof item === 'string'
      ? { text: item, confidence: 1.0 }
      : { text: item.text || '', confidence: typeof item.confidence === 'number' ? item.confidence : 0.0 };

  const implicits = (params.implicitLines || [])
    .map(normalizeLine)
    .filter((l) => l.text.trim().length > 0)
    .map((l) =>
      parseAffixLine(l.text, {
        confidence: l.confidence,
        confidenceThreshold: threshold,
        source,
        patterns
      })
    );

  const explicits = (params.explicitLines || [])
    .map(normalizeLine)
    .filter((l) => l.text.trim().length > 0)
    .map((l) =>
      parseAffixLine(l.text, {
        confidence: l.confidence,
        confidenceThreshold: threshold,
        source,
        patterns
      })
    );

  const allAffixes = [...implicits, ...explicits];
  const unverifiedFields = [];

  if (!params.name || params.name === 'Unknown Item') {
    unverifiedFields.push('name');
  }
  if (!params.item_level) {
    unverifiedFields.push('item_level');
  }

  allAffixes.forEach((affix, idx) => {
    if (affix.verification_status === 'unverified') {
      unverifiedFields.push(`affix[${idx}]: ${affix.raw_text}`);
    }
  });

  const overallConfidence =
    allAffixes.length > 0
      ? Number(
          (allAffixes.reduce((sum, a) => sum + (a.confidence || 0), 0) / allAffixes.length).toFixed(3)
        )
      : 0;

  return {
    id: params.id || `item_${Date.now()}`,
    name: params.name || 'Unknown Item',
    base_type: params.base_type || 'Unknown Base',
    slot: params.slot || 'weapon_main',
    rarity: params.rarity || 'unverified',
    item_level: params.item_level || null,
    energy: params.energy || null,
    implicits,
    explicits,
    ocr_meta: {
      engine: params.engine || 'pattern_parser',
      image_path: params.imagePath || null,
      overall_confidence: overallConfidence,
      unverified_fields: unverifiedFields
    }
  };
}

module.exports = {
  loadSeasonData,
  parseAffixLine,
  parseItemFromLines
};
