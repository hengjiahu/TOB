'use strict';

const { parseEquipmentInput, loadSeasonData } = require('../ocr');
const { calculateBuildDps, compareGear } = require('../calculator');

const TOOL_DEFINITIONS = [
  {
    name: 'parse_item_tooltip',
    description:
      'Parse Torchlight: Infinite equipment tooltip text, OCR lines, or a local screenshot path into structured item JSON. Unrecognized or low-confidence affixes are marked unverified.',
    inputSchema: {
      type: 'object',
      properties: {
        name: { type: 'string', description: 'Item name if known' },
        slot: {
          type: 'string',
          enum: [
            'weapon_main',
            'weapon_off',
            'helm',
            'chest',
            'gloves',
            'boots',
            'belt',
            'necklace',
            'ring_left',
            'ring_right'
          ]
        },
        rarity: { type: 'string' },
        rawText: { type: 'string', description: 'Newline-separated affix lines' },
        explicitLines: {
          type: 'array',
          description: 'Optional array of {text, confidence} OCR line objects',
          items: {
            type: 'object',
            properties: {
              text: { type: 'string' },
              confidence: { type: 'number' }
            },
            required: ['text']
          }
        },
        imagePath: { type: 'string', description: 'Local screenshot file path for Tesseract OCR' },
        confidenceThreshold: { type: 'number', default: 0.85 }
      }
    }
  },
  {
    name: 'estimate_build_dps',
    description:
      'Estimate Torchlight: Infinite DPS and multiplier bucket breakdown (Flat, Increased, More, Crit, Speed, Penetration) for a BuildContext.',
    inputSchema: {
      type: 'object',
      required: ['buildContext'],
      properties: {
        buildContext: { type: 'object', description: 'BuildContext JSON object' },
        includeUnverified: {
          type: 'boolean',
          default: false,
          description: 'Whether to include unverified affixes in hypothetical calculation'
        }
      }
    }
  },
  {
    name: 'compare_gear_swap',
    description:
      'Compare a candidate equipment item against the currently equipped item in a specific slot of BuildContext.',
    inputSchema: {
      type: 'object',
      required: ['buildContext', 'slot', 'candidateItem'],
      properties: {
        buildContext: { type: 'object' },
        slot: { type: 'string' },
        candidateItem: { type: 'object' },
        includeUnverified: { type: 'boolean', default: false }
      }
    }
  },
  {
    name: 'get_season_info',
    description:
      'Retrieve current seasonal database metadata (season name, updated_at, source, and loaded pattern/affix counts).',
    inputSchema: {
      type: 'object',
      properties: {}
    }
  }
];

/**
 * Execute an MCP tool by name with validated arguments.
 * @param {string} name
 * @param {object} args
 * @returns {Promise<object>}
 */
async function executeTool(name, args = {}) {
  switch (name) {
    case 'parse_item_tooltip':
      return parseEquipmentInput(args);
    case 'estimate_build_dps':
      if (!args.buildContext) {
        throw new Error('Missing required argument: buildContext');
      }
      return calculateBuildDps(args.buildContext, {
        includeUnverified: Boolean(args.includeUnverified)
      });
    case 'compare_gear_swap':
      if (!args.buildContext || !args.slot || !args.candidateItem) {
        throw new Error('Missing required arguments: buildContext, slot, candidateItem');
      }
      return compareGear({
        buildContext: args.buildContext,
        slot: args.slot,
        candidateItem: args.candidateItem,
        includeUnverified: Boolean(args.includeUnverified)
      });
    case 'get_season_info': {
      const data = loadSeasonData();
      return {
        season: data.season,
        updated_at: data.updated_at,
        source: data.source,
        data_integrity_note: data.data_integrity_note,
        affix_pattern_count: (data.affix_patterns || []).length,
        affix_pool_count: (data.affixes || []).length
      };
    }
    default:
      throw new Error(`Unknown tool: ${name}`);
  }
}

module.exports = {
  TOOL_DEFINITIONS,
  executeTool
};
