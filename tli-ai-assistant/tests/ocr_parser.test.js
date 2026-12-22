'use strict';

const assert = require('assert/strict');
const { parseAffixLine, parseItemFromLines, parseEquipmentInput } = require('../src/ocr');

function runOcrParserTests() {
  // 1. Verified Chinese & English affix parsing
  const fireFlat = parseAffixLine('附加 15 - 35 點火焰傷害', { confidence: 0.95 });
  assert.equal(fireFlat.stat_id, 'flat_fire_damage');
  assert.equal(fireFlat.bucket, 'flat_damage');
  assert.deepEqual(fireFlat.values, [15, 35]);
  assert.equal(fireFlat.verification_status, 'verified');

  const moreDmg = parseAffixLine('額外 +18% 火焰傷害', { confidence: 0.92 });
  assert.equal(moreDmg.stat_id, 'more_damage');
  assert.equal(moreDmg.bucket, 'more_damage');
  assert.deepEqual(moreDmg.values, [18]);
  assert.equal(moreDmg.verification_status, 'verified');

  const incDmg = parseAffixLine('+45% 火焰傷害', { confidence: 0.95 });
  assert.equal(incDmg.stat_id, 'increased_damage');
  assert.equal(incDmg.bucket, 'increased_damage');
  assert.deepEqual(incDmg.values, [45]);

  const enCrit = parseAffixLine('+32% Critical Strike Damage', { confidence: 0.9 });
  assert.equal(enCrit.stat_id, 'crit_damage');
  assert.deepEqual(enCrit.values, [32]);
  assert.equal(enCrit.verification_status, 'verified');

  // 2. Low-confidence line must be marked unverified
  const lowConf = parseAffixLine('+40% 暴擊傷害', { confidence: 0.6, confidenceThreshold: 0.85 });
  assert.equal(lowConf.verification_status, 'unverified');

  // 3. Unrecognized line must be marked unverified
  const unknown = parseAffixLine('擊中時有 12% 機率觸發神秘效果', { confidence: 0.99 });
  assert.equal(unknown.bucket, 'unclassified');
  assert.equal(unknown.verification_status, 'unverified');

  // 4. Full item parsing populates unverified_fields
  const item = parseItemFromLines({
    name: '烈焰法杖',
    slot: 'weapon_main',
    rarity: 'rare',
    item_level: 85,
    explicitLines: [
      { text: '附加 20 - 40 點火焰傷害', confidence: 0.96 },
      { text: '額外 +15% 傷害', confidence: 0.7 } // below threshold
    ]
  });

  assert.equal(item.explicits.length, 2);
  assert.equal(item.explicits[0].verification_status, 'verified');
  assert.equal(item.explicits[1].verification_status, 'unverified');
  assert.equal(item.ocr_meta.unverified_fields.length, 1);

  return parseEquipmentInput({
    name: 'Test Ring',
    slot: 'ring_left',
    rarity: 'rare',
    rawText: '+30% 火焰傷害\n+10% 攻擊與施法速度'
  }).then((parsed) => {
    assert.equal(parsed.explicits.length, 2);
    assert.equal(parsed.explicits[0].bucket, 'increased_damage');
    assert.equal(parsed.explicits[1].bucket, 'attack_cast_speed');
  });
}

module.exports = { runOcrParserTests };
