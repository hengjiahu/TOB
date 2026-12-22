'use strict';

/**
 * Extract numeric stat contributions from a single equipment item.
 * Respects `verification_status`: by default, `unverified` affixes are excluded
 * from calculation and surfaced in `unverifiedAffixes` to prevent fabricated precision.
 *
 * @param {object|null} item
 * @param {object} [options]
 * @param {boolean} [options.includeUnverified=false]
 * @returns {object}
 */
function aggregateItemStats(item, options = {}) {
  const includeUnverified = Boolean(options.includeUnverified);
  const stats = {
    flat_min: 0,
    flat_max: 0,
    increased_damage_pct: 0,
    more_multipliers_pct: [],
    crit_rating_pct: 0,
    crit_damage_pct: 0,
    speed_pct: 0,
    penetration_pct: 0,
    unverified_affixes: []
  };

  if (!item) {
    return stats;
  }

  const allAffixes = [...(item.implicits || []), ...(item.explicits || [])];

  for (const affix of allAffixes) {
    if (affix.verification_status !== 'verified') {
      stats.unverified_affixes.push({
        raw_text: affix.raw_text,
        stat_id: affix.stat_id || null,
        notes: affix.notes || 'Unverified affix'
      });
      if (!includeUnverified) {
        continue;
      }
    }

    const values = Array.isArray(affix.values) ? affix.values : [];
    if (values.length === 0) {
      continue;
    }

    switch (affix.bucket) {
      case 'flat_damage': {
        const minVal = values[0] || 0;
        const maxVal = values.length > 1 ? values[1] : minVal;
        stats.flat_min += minVal;
        stats.flat_max += maxVal;
        break;
      }
      case 'increased_damage':
        stats.increased_damage_pct += values[0] || 0;
        break;
      case 'more_damage':
        stats.more_multipliers_pct.push(values[0] || 0);
        break;
      case 'crit_rating':
        stats.crit_rating_pct += values[0] || 0;
        break;
      case 'crit_damage':
        stats.crit_damage_pct += values[0] || 0;
        break;
      case 'attack_cast_speed':
        stats.speed_pct += values[0] || 0;
        break;
      case 'penetration':
        stats.penetration_pct += values[0] || 0;
        break;
      default:
        break;
    }
  }

  return stats;
}

/**
 * Compute Torchlight: Infinite DPS estimate from a BuildContext and optional slot override.
 *
 * Formula:
 *   BaseHit = SkillBaseAvg + (TotalAddedFlatAvg * AddedDamageEffectiveness)
 *   DPS = BaseHit * IncFactor * MoreFactor * CritFactor * Speed * ResFactor
 *
 * @param {object} buildContext
 * @param {object} [options]
 * @param {string} [options.overrideSlot]
 * @param {object|null} [options.overrideItem]
 * @param {boolean} [options.includeUnverified=false]
 * @returns {object}
 */
function calculateBuildDps(buildContext, options = {}) {
  const skill = buildContext.main_skill || {};
  const baseline = buildContext.baseline_buckets || {};
  const target = buildContext.target_config || {};
  const equipped = { ...(buildContext.equipped_items || {}) };

  if (options.overrideSlot) {
    if (options.overrideItem) {
      equipped[options.overrideSlot] = options.overrideItem;
    } else {
      delete equipped[options.overrideSlot];
    }
  }

  const itemTotals = {
    flat_min: 0,
    flat_max: 0,
    increased_damage_pct: 0,
    more_multipliers_pct: [],
    crit_rating_pct: 0,
    crit_damage_pct: 0,
    speed_pct: 0,
    penetration_pct: 0,
    unverified_affixes: []
  };

  for (const [slot, item] of Object.entries(equipped)) {
    const s = aggregateItemStats(item, { includeUnverified: options.includeUnverified });
    itemTotals.flat_min += s.flat_min;
    itemTotals.flat_max += s.flat_max;
    itemTotals.increased_damage_pct += s.increased_damage_pct;
    itemTotals.more_multipliers_pct.push(...s.more_multipliers_pct);
    itemTotals.crit_rating_pct += s.crit_rating_pct;
    itemTotals.crit_damage_pct += s.crit_damage_pct;
    itemTotals.speed_pct += s.speed_pct;
    itemTotals.penetration_pct += s.penetration_pct;
    for (const u of s.unverified_affixes) {
      itemTotals.unverified_affixes.push({ slot, ...u });
    }
  }

  // 1. Base Flat Damage
  const skillFlatAvg = ((skill.base_flat_min || 0) + (skill.base_flat_max || 0)) / 2;
  const addedEffectiveness =
    typeof skill.added_damage_effectiveness === 'number' ? skill.added_damage_effectiveness : 1.0;
  const totalAddedMin = (baseline.flat_damage_min || 0) + itemTotals.flat_min;
  const totalAddedMax = (baseline.flat_damage_max || 0) + itemTotals.flat_max;
  const addedFlatAvg = ((totalAddedMin + totalAddedMax) / 2) * addedEffectiveness;
  const totalBaseFlat = skillFlatAvg + addedFlatAvg;

  // 2. Increased Damage (Additive)
  const totalIncPct = (baseline.increased_damage_pct || 0) + itemTotals.increased_damage_pct;
  const incFactor = Math.max(0, 1 + totalIncPct / 100);

  // 3. More Damage (Multiplicative)
  const allMorePct = [
    ...(baseline.more_multipliers_pct || []),
    ...itemTotals.more_multipliers_pct
  ];
  const moreFactor = allMorePct.reduce((acc, m) => acc * Math.max(0, 1 + m / 100), 1);

  // 4. Crit Factor
  const baseCritChance = (skill.base_crit_chance_pct || 5) / 100;
  const totalCritRatingPct = (baseline.increased_crit_rating_pct || 0) + itemTotals.crit_rating_pct;
  const effectiveCritChance = Math.min(1, Math.max(0, baseCritChance * (1 + totalCritRatingPct / 100)));
  const totalCritDmgPct =
    (baseline.crit_damage_pct || skill.base_crit_damage_pct || 150) + itemTotals.crit_damage_pct;
  const effectiveCritDmg = Math.max(1, totalCritDmgPct / 100);
  const critFactor = 1 + effectiveCritChance * (effectiveCritDmg - 1);

  // 5. Attack / Cast Speed
  const baseSpeed = skill.base_speed || 1.0;
  const totalIncSpeedPct = (baseline.increased_speed_pct || 0) + itemTotals.speed_pct;
  const moreSpeedFactor = (baseline.more_speed_pct || []).reduce(
    (acc, ms) => acc * Math.max(0, 1 + ms / 100),
    1
  );
  const effectiveSpeed = Math.max(0.01, baseSpeed * (1 + totalIncSpeedPct / 100) * moreSpeedFactor);

  // 6. Resistance & Penetration
  const enemyResPct = typeof target.enemy_resistance_pct === 'number' ? target.enemy_resistance_pct : 30;
  const totalPenPct = (baseline.penetration_pct || 0) + itemTotals.penetration_pct;
  const effectiveEnemyResPct = enemyResPct - totalPenPct;
  const resFactor = Math.max(0, 1 - effectiveEnemyResPct / 100);

  const avgHit = totalBaseFlat * incFactor * moreFactor * critFactor * resFactor;
  const estimatedDps = avgHit * effectiveSpeed;

  const warnings = [];
  if (skill.verification_status === 'unverified') {
    warnings.push('Main skill base stats are marked unverified.');
  }
  if (itemTotals.unverified_affixes.length > 0) {
    warnings.push(
      options.includeUnverified
        ? `Included ${itemTotals.unverified_affixes.length} unverified affix(es) in hypothetical estimate.`
        : `Excluded ${itemTotals.unverified_affixes.length} unverified affix(es) from calculation.`
    );
  }

  return {
    estimated_dps: Number(estimatedDps.toFixed(2)),
    avg_hit: Number(avgHit.toFixed(2)),
    buckets: {
      base_flat_avg: Number(totalBaseFlat.toFixed(2)),
      increased_factor: Number(incFactor.toFixed(4)),
      more_factor: Number(moreFactor.toFixed(4)),
      crit_factor: Number(critFactor.toFixed(4)),
      effective_crit_chance_pct: Number((effectiveCritChance * 100).toFixed(2)),
      effective_crit_damage_pct: Number((effectiveCritDmg * 100).toFixed(2)),
      effective_speed: Number(effectiveSpeed.toFixed(3)),
      resistance_factor: Number(resFactor.toFixed(4))
    },
    has_unverified_inputs:
      skill.verification_status === 'unverified' || itemTotals.unverified_affixes.length > 0,
    unverified_affixes: itemTotals.unverified_affixes,
    warnings
  };
}

/**
 * Compare a candidate equipment piece against the currently equipped item in `slot`.
 *
 * @param {object} params
 * @param {object} params.buildContext
 * @param {string} params.slot
 * @param {object} params.candidateItem
 * @param {boolean} [params.includeUnverified=false]
 * @returns {object}
 */
function compareGear({ buildContext, slot, candidateItem, includeUnverified = false }) {
  const currentResult = calculateBuildDps(buildContext, { includeUnverified });
  const candidateResult = calculateBuildDps(buildContext, {
    overrideSlot: slot,
    overrideItem: candidateItem,
    includeUnverified
  });

  const currentDps = currentResult.estimated_dps;
  const candidateDps = candidateResult.estimated_dps;
  const deltaDps = Number((candidateDps - currentDps).toFixed(2));
  const deltaPct =
    currentDps > 0 ? Number((((candidateDps - currentDps) / currentDps) * 100).toFixed(2)) : 0;

  const pctChange = (nextVal, prevVal) =>
    prevVal > 0 ? Number((((nextVal - prevVal) / prevVal) * 100).toFixed(2)) : 0;

  const bucketChangesPct = {
    base_flat_avg: pctChange(candidateResult.buckets.base_flat_avg, currentResult.buckets.base_flat_avg),
    increased_factor: pctChange(
      candidateResult.buckets.increased_factor,
      currentResult.buckets.increased_factor
    ),
    more_factor: pctChange(candidateResult.buckets.more_factor, currentResult.buckets.more_factor),
    crit_factor: pctChange(candidateResult.buckets.crit_factor, currentResult.buckets.crit_factor),
    effective_speed: pctChange(
      candidateResult.buckets.effective_speed,
      currentResult.buckets.effective_speed
    ),
    resistance_factor: pctChange(
      candidateResult.buckets.resistance_factor,
      currentResult.buckets.resistance_factor
    )
  };

  let verdict = 'sidegrade';
  if (candidateResult.has_unverified_inputs && !includeUnverified) {
    verdict = 'partial_verified_only';
  } else if (deltaPct >= 1.0) {
    verdict = 'upgrade';
  } else if (deltaPct <= -1.0) {
    verdict = 'downgrade';
  }

  return {
    slot,
    current_dps: currentDps,
    candidate_dps: candidateDps,
    delta_dps: deltaDps,
    delta_pct: deltaPct,
    verdict,
    bucket_changes_pct: bucketChangesPct,
    current_details: currentResult,
    candidate_details: candidateResult
  };
}

module.exports = {
  aggregateItemStats,
  calculateBuildDps,
  compareGear
};
