'use strict';

const assert = require('assert/strict');
const { calculateBuildDps, compareGear } = require('../src/calculator');

function createSampleBuildContext() {
  return {
    build_id: 'test-fire-mage',
    season: 'SS-Current',
    main_skill: {
      name: 'Flame Jet',
      damage_kind: 'spell',
      primary_damage_type: 'fire',
      base_flat_min: 80,
      base_flat_max: 120,
      added_damage_effectiveness: 1.0,
      base_speed: 2.0,
      base_crit_chance_pct: 10,
      base_crit_damage_pct: 150,
      verification_status: 'verified'
    },
    baseline_buckets: {
      flat_damage_min: 0,
      flat_damage_max: 0,
      increased_damage_pct: 100,
      more_multipliers_pct: [20],
      increased_crit_rating_pct: 100,
      crit_damage_pct: 150,
      increased_speed_pct: 0,
      more_speed_pct: [],
      penetration_pct: 0
    },
    equipped_items: {
      ring_left: {
        id: 'old-ring',
        name: 'Old Ring',
        slot: 'ring_left',
        rarity: 'rare',
        implicits: [],
        explicits: [
          {
            raw_text: '+20% 火焰傷害',
            stat_id: 'increased_damage',
            bucket: 'increased_damage',
            values: [20],
            verification_status: 'verified'
          }
        ]
      }
    },
    target_config: {
      enemy_level: 85,
      enemy_resistance_pct: 30,
      is_boss: true
    }
  };
}

function runCalculatorTests() {
  const build = createSampleBuildContext();

  // 1. Baseline DPS math check
  // BaseFlat = 100, Inc = 1 + (100+20)/100 = 2.2, More = 1.2
  // CritChance = 0.1 * (1 + 1.0) = 0.2, CritDmg = 1.5 => CritFactor = 1 + 0.2 * 0.5 = 1.1
  // Speed = 2.0, ResFactor = 1 - 0.3 = 0.7
  // AvgHit = 100 * 2.2 * 1.2 * 1.1 * 0.7 = 203.28
  // DPS = 203.28 * 2.0 = 406.56
  const baseResult = calculateBuildDps(build);
  assert.equal(baseResult.estimated_dps, 406.56);
  assert.equal(baseResult.has_unverified_inputs, false);

  // 2. Compare upgrade ring (adds More +15% and +10% penetration)
  const upgradeRing = {
    id: 'new-ring',
    name: 'New Ring',
    slot: 'ring_left',
    rarity: 'rare',
    implicits: [],
    explicits: [
      {
        raw_text: '額外 +15% 火焰傷害',
        stat_id: 'more_damage',
        bucket: 'more_damage',
        values: [15],
        verification_status: 'verified'
      },
      {
        raw_text: '火焰抗性穿透 +10%',
        stat_id: 'elemental_penetration',
        bucket: 'penetration',
        values: [10],
        verification_status: 'verified'
      }
    ]
  };

  const comparison = compareGear({
    buildContext: build,
    slot: 'ring_left',
    candidateItem: upgradeRing
  });

  assert.equal(comparison.verdict, 'upgrade');
  assert.ok(comparison.delta_dps > 0);
  assert.ok(comparison.bucket_changes_pct.more_factor > 0);
  assert.ok(comparison.bucket_changes_pct.resistance_factor > 0);

  // 3. Unverified affixes must be excluded by default
  const unverifiedRing = {
    id: 'unverified-ring',
    name: 'Blurry Ring',
    slot: 'ring_left',
    rarity: 'rare',
    implicits: [],
    explicits: [
      {
        raw_text: '額外 +50% 火焰傷害',
        stat_id: 'more_damage',
        bucket: 'more_damage',
        values: [50],
        verification_status: 'unverified'
      }
    ]
  };

  const unverifiedCompare = compareGear({
    buildContext: build,
    slot: 'ring_left',
    candidateItem: unverifiedRing,
    includeUnverified: false
  });

  assert.equal(unverifiedCompare.verdict, 'partial_verified_only');
  assert.equal(unverifiedCompare.candidate_details.has_unverified_inputs, true);
  assert.equal(unverifiedCompare.candidate_details.buckets.more_factor, 1.2); // +50% was excluded!
}

module.exports = { runCalculatorTests };
