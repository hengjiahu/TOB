use crate::models::{DamageBucket, ParsedAffix, VerificationStatus};
use regex::Regex;
use std::sync::OnceLock;

struct PatternRule {
    stat_id: &'static str,
    bucket: DamageBucket,
    regex: Regex,
}

static COMPILED_RULES: OnceLock<Vec<PatternRule>> = OnceLock::new();

fn rules() -> &'static [PatternRule] {
    COMPILED_RULES.get_or_init(compile_rules)
}

/// 推導傷害類型的精細標籤（用於區分攻擊/法術、近戰/投射物/範圍/持續、物理/火焰/冰冷/閃電/腐蝕/元素）
fn classify_damage_stat_id(prefix: &str, text: &str) -> String {
    let mut parts: Vec<&str> = vec![prefix];

    // 技能型態作用域（修正「攻擊和法術」複合詞綴不該被判成純法術而使攻擊流派失效）
    let lower = text.to_ascii_lowercase();
    let has_spell = text.contains("法術") || text.contains("法术") || lower.contains("spell");
    let has_attack = text.contains("攻擊") || text.contains("攻击") || lower.contains("attack");
    if has_spell && has_attack {
        parts.push("bothatkspell");
    } else if has_spell {
        parts.push("spell");
    } else if has_attack {
        parts.push("attack");
    }
    if text.contains("近戰") || text.contains("近战") || text.to_ascii_lowercase().contains("melee") {
        parts.push("melee");
    }
    if text.contains("遠程") || text.contains("远程") || text.to_ascii_lowercase().contains("ranged") {
        parts.push("ranged");
    }
    if text.contains("投射物") || text.to_ascii_lowercase().contains("projectile") {
        parts.push("proj");
    }
    if text.contains("範圍") || text.contains("范围") || text.to_ascii_lowercase().contains("area") {
        parts.push("area");
    }
    if text.contains("持續") || text.contains("持续") || text.contains("異常") || text.contains("异常")
        || text.to_ascii_lowercase().contains("damage over time")
    {
        parts.push("dot");
    }
    let has_minion = text.contains("召喚物") || text.contains("召唤物") || text.to_ascii_lowercase().contains("minion");
    let has_both_dmg_and_minion = text.contains("傷害和召喚物")
        || text.contains("傷害與召喚物")
        || text.contains("伤害和召唤物")
        || text.contains("伤害与召唤物")
        || text.to_ascii_lowercase().contains("damage and minion");
    if has_minion && !has_both_dmg_and_minion {
        parts.push("minion");
    }

    // 傷害屬性作用域
    if text.contains("物理") || text.to_ascii_lowercase().contains("physical") {
        parts.push("phys");
    } else if text.contains("火焰") || text.to_ascii_lowercase().contains("fire") {
        parts.push("fire");
    } else if text.contains("冰冷") || text.to_ascii_lowercase().contains("cold") {
        parts.push("cold");
    } else if text.contains("閃電") || text.contains("闪电") || text.to_ascii_lowercase().contains("lightning") {
        parts.push("lightning");
    } else if text.contains("腐蝕") || text.contains("腐蚀") || text.contains("侵蝕") || text.contains("侵蚀")
        || text.to_ascii_lowercase().contains("erosion")
    {
        parts.push("erosion");
    } else if text.contains("元素") || text.to_ascii_lowercase().contains("elemental") {
        parts.push("elem");
    }

    if parts.len() == 1 {
        parts.push("generic");
    }
    parts.join("_")
}

fn classify_element_tag(text: &str) -> &'static str {
    let lower = text.to_ascii_lowercase();
    // 必須先判斷「非X」，避免「非腐蝕」被後面的「腐蝕」提前攔截
    if text.contains("非腐蝕") || text.contains("非腐蚀") || text.contains("非侵蝕") || text.contains("非侵蚀")
        || lower.contains("non-erosion") || lower.contains("non_erosion")
    {
        "non_erosion"
    } else if text.contains("非物理") || lower.contains("non-physical") || lower.contains("non_phys") {
        "non_phys"
    } else if text.contains("非火焰") || lower.contains("non-fire") || lower.contains("non_fire") {
        "non_fire"
    } else if text.contains("非冰冷") || lower.contains("non-cold") || lower.contains("non_cold") {
        "non_cold"
    } else if text.contains("非閃電") || text.contains("非闪电") || lower.contains("non-lightning") || lower.contains("non_lightning") {
        "non_lightning"
    } else if text.contains("非元素") || lower.contains("non-elemental") || lower.contains("non_elem") {
        "non_elem"
    } else if text.contains("物理") || lower.contains("physical") {
        "phys"
    } else if text.contains("火焰") || lower.contains("fire") {
        "fire"
    } else if text.contains("冰冷") || lower.contains("cold") {
        "cold"
    } else if text.contains("閃電") || text.contains("闪电") || lower.contains("lightning") {
        "lightning"
    } else if text.contains("腐蝕") || text.contains("腐蚀") || text.contains("侵蝕") || text.contains("侵蚀")
        || lower.contains("erosion")
    {
        "erosion"
    } else if text.contains("元素") || lower.contains("elemental") {
        "elem"
    } else if text.contains("全部") || text.contains("所有") || lower.contains("all") {
        "all"
    } else {
        "generic"
    }
}

fn compile_rules() -> Vec<PatternRule> {
    vec![
        // 0. 承受傷害轉化（支援「60% 受到的腐蝕傷害轉化為冰冷/隨機(一種)元素傷害」與「受到的 X% ...」；必須在 damage_conversion 之前攔截）
        PatternRule {
            stat_id: "incoming_conv",
            bucket: DamageBucket::IncomingDamageConversion,
            regex: Regex::new(
                r"(?i)(?:[將将]\s*)?\+?(\d+(?:\.\d+)?)%\s*(?:的)?(?:受到的|承受的)\s*(?:物理|火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])[傷伤]害?[轉转]化[為为](?:[隨随][機机](?:一[種种])?)?(?:物理|火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])[傷伤]害?|(?:受到的|承受的)\s*(\d+(?:\.\d+)?)%\s*(?:的)?(?:物理|火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])[傷伤]害?[轉转]化[為为](?:[隨随][機机](?:一[種种])?)?(?:物理|火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])[傷伤]害?|(\d+(?:\.\d+)?)%\s*(?:的)?(?:物理|火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])[傷伤]害?[轉转]化[為为](?:受到的|承受的)(?:[隨随][機机](?:一[種种])?)?(?:物理|火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])[傷伤]害?"
            ).unwrap(),
        },
        // 1. 傷害轉化（必須在一般傷害加成之前攔截；排除「受到的/承受的」；支援物理/閃電/冰冷/火焰/元素→高優先級與反序寫法）
        PatternRule {
            stat_id: "damage_conversion",
            bucket: DamageBucket::DamageConversion,
            regex: Regex::new(
                r"(?i)(?:[將将]\s*)?\+?(\d+(?:\.\d+)?)%\s*(?:的)?(?:物理|火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])[傷伤]害[轉转]化[為为](?:物理|火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])[傷伤]害|(?:物理|火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])[傷伤]害[轉转]化[為为]\s*(\d+(?:\.\d+)?)%\s*(?:的)?(?:物理|火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])[傷伤]害"
            ).unwrap(),
        },
        // 2. 額外獲得屬性傷害（Gain as Extra，支援多種編年史寫法與「非腐蝕 / 非物理 / 非元素…」）
        PatternRule {
            stat_id: "gain_as_extra",
            bucket: DamageBucket::GainAsExtra,
            regex: Regex::new(
                r"(?i)(?:附加(?:等同[於于])?|[額额]外[獲获]得|[獲获]得等同[於于]|造成[額额]外)\s*\+?(\d+(?:\.\d+)?)%\s*(?:的)?非?(?:物理|火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])[傷伤]害的(?:火焰|冰冷|[閃闪][電电]|腐[蝕蚀]|元素|物理)[傷伤]害|(?:[獲获]得等同[於于]|附加等同[於于])非?(?:物理|火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])[傷伤]害\s*(\d+(?:\.\d+)?)%\s*的(?:火焰|冰冷|[閃闪][電电]|腐[蝕蚀]|元素|物理)[傷伤]害|[將将]\s*(\d+(?:\.\d+)?)%\s*(?:的)?非?(?:物理|火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])[傷伤]害附加[為为](?:火焰|冰冷|[閃闪][電电]|腐[蝕蚀]|元素|物理)[傷伤]害"
            ).unwrap(),
        },
        // 3. 附加點傷（Flat Damage，支援單值或區間；含「攻擊和法術」前後綴）
        PatternRule {
            stat_id: "flat_damage",
            bucket: DamageBucket::FlatDamage,
            regex: Regex::new(
                r"(?i)(?:(?:[攻进][擊击](?:[和與与]法[術术])?|法[術术](?:[和與与][攻进][擊击])?)?附加\s*(\d+(?:\.\d+)?)\s*[-~到至]\s*(\d+(?:\.\d+)?)\s*[點点]?(?:[攻进][擊击][和與与]法[術术]|法[術术][和與与][攻进][擊击]|[攻进][擊击]|法[術术])?(?:火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素)?[傷伤]害|Adds\s*(\d+(?:\.\d+)?)\s*(?:to|-)\s*(\d+(?:\.\d+)?)\s*(?:Attack\s*(?:and|&)\s*Spell\s*)?(?:Fire|Cold|Lightning|Physical|Erosion|Elemental)?\s*Damage)"
            ).unwrap(),
        },
        // 4. 敵人承受傷害（Damage Taken — 獨立乘區；嚴格避免誤抓「自身受到的傷害減免」）
        PatternRule {
            stat_id: "damage_taken",
            bucket: DamageBucket::DamageTaken,
            regex: Regex::new(
                r"(?i)(?:[敵敌]人(?:承受|[額额]外)\s*[額额]?外?\s*([+-]?\d+(?:\.\d+)?)%\s*(?:受到的)?(?:火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素|持[續续]|[擊击]中)?[傷伤]害|[敵敌]人受到的(?:火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素)?[傷伤]害\s*[額额]?外?\s*([+-]?\d+(?:\.\d+)?)%|承受[傷伤]害\s*([+-]?\d+(?:\.\d+)?)%|Enemies\s*take\s*([+-]?\d+(?:\.\d+)?)%\s*(?:increased|additional)?\s*Damage)"
            ).unwrap(),
        },
        // 5. 防禦減傷（必須在傷害規則前攔截，避免「傷害減免」或「額外 -X% 受到的傷害」被當成增減傷）
        PatternRule {
            stat_id: "damage_mitigation",
            bucket: DamageBucket::DamageMitigation,
            regex: Regex::new(
                r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*(?:全域|全局|物理|元素|[擊击]中|持[續续]|受到的)?[傷伤]害[減减]免|(?:全域|全局|物理|元素|[擊击]中|持[續续])[傷伤]害[減减]免\s*([+-]?\d+(?:\.\d+)?)%|受到的(?:物理|元素|火焰|冰冷|[閃闪][電电]|腐[蝕蚀])?[傷伤]害\s*[額额]?外?\s*-(\d+(?:\.\d+)?)%|[額额]外\s*-(\d+(?:\.\d+)?)%\s*受到的(?:物理|元素|火焰|冰冷|[閃闪][電电]|腐[蝕蚀]|[擊击]中|持[續续])?[傷伤]害)"
            ).unwrap(),
        },
        // 6. 雙倍傷害機率
        PatternRule {
            stat_id: "double_damage_chance",
            bucket: DamageBucket::DoubleDamageChance,
            regex: Regex::new(
                r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*[雙双]倍[傷伤]害[機机幾几]率|([+-]?\d+(?:\.\d+)?)%\s*[機机幾几]率造成[雙双]倍[傷伤]害|造成[雙双]倍[傷伤]害的?[機机幾几]率\s*([+-]?\d+(?:\.\d+)?)%|([+-]?\d+(?:\.\d+)?)%\s*chance\s*to\s*deal\s*Double\s*Damage)"
            ).unwrap(),
        },
        // 6b. 額外法術迸發充能速度（More Spell Burst Charge Speed）
        PatternRule {
            stat_id: "more_spell_burst_charge_speed",
            bucket: DamageBucket::MoreSpellBurstChargeSpeed,
            regex: Regex::new(
                r"(?i)(?:[額额]外\s*([+-]?\d+(?:\.\d+)?)%\s*(?:法[術术])?迸[發发]充能速度|([+-]?\d+(?:\.\d+)?)%\s*additional\s*Spell\s*Burst\s*Charge\s*Speed)"
            ).unwrap(),
        },
        // 6c. 法術迸發充能速度加成（Inc Spell Burst Charge Speed）
        PatternRule {
            stat_id: "spell_burst_charge_speed",
            bucket: DamageBucket::SpellBurstChargeSpeed,
            regex: Regex::new(
                r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*(?:法[術术])?迸[發发]充能速度|([+-]?\d+(?:\.\d+)?)%\s*(?:increased\s*)?Spell\s*Burst\s*Charge\s*Speed)"
            ).unwrap(),
        },
        // 6d. 法術迸發上限（Max Spell Burst Stacks）
        PatternRule {
            stat_id: "spell_burst_max",
            bucket: DamageBucket::SpellBurstMax,
            regex: Regex::new(
                r"(?i)(?:(?:法[術术])?迸[發发]\s*(?:[層层][數数])?\s*上限\s*([+-]?\d+(?:\.\d+)?)|([+-]?\d+(?:\.\d+)?)\s*(?:[層层])?\s*(?:法[術术])?迸[發发]\s*(?:[層层][數数])?\s*上限|([+-]?\d+(?:\.\d+)?)\s*(?:to\s*)?Max\s*Spell\s*Burst)"
            ).unwrap(),
        },
        // 7. 額外攻/施速（More Speed — 疊乘；支援無 + 號之「被輔助技能額外 24.5% 攻擊和施法速度」）
        PatternRule {
            stat_id: "more_speed",
            bucket: DamageBucket::MoreSpeed,
            regex: Regex::new(
                r"(?i)(?:[額额]外\s*([+-]?\d+(?:\.\d+)?)%\s*(?:[攻进][擊击](?:速度)?[與与和及]施法速度|[攻进][擊击]速度|施法速度|攻速)|([+-]?\d+(?:\.\d+)?)%\s*additional\s*(?:Attack and Cast Speed|Attack Speed|Cast Speed))"
            ).unwrap(),
        },
        // 8. 額外暴擊值（More Crit Rating — 疊乘）
        PatternRule {
            stat_id: "more_crit_rating",
            bucket: DamageBucket::MoreCritRating,
            regex: Regex::new(
                r"(?i)(?:[額额]外\s*([+-]?\d+(?:\.\d+)?)%\s*(?:[攻进][擊击][與与和]法[術术]|[攻进][擊击]|法[術术])?(?:[基]?[礎础])?暴[擊击]值|([+-]?\d+(?:\.\d+)?)%\s*additional\s*(?:Attack\s*(?:and|&)\s*Spell|Attack|Spell)?\s*Critical Strike Rating)"
            ).unwrap(),
        },
        // 9. 額外傷害（More Damage — 疊乘！必須在 IncreasedDamage 之前）
        PatternRule {
            stat_id: "more_damage",
            bucket: DamageBucket::MoreDamage,
            regex: Regex::new(
                r"(?i)(?:[額额]外(?:造成)?\s*([+-]?\d+(?:\.\d+)?)%\s*(?:[攻进][擊击][和與与]法[術术]|法[術术][和與与][攻进][擊击]|火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素|法[術术]|[攻进][擊击]|近[戰战]|[遠远]程|直射|投射物|[範范][圍围]|持[續续]|[擊击]中|[異异]常|召喚物|召唤物|地面|影[襲袭]|破[擊击]|斬[擊击]|斩[击擊]|[該该]技能|[對对][勁劲][敵敌]造成的|最大|最小)*[傷伤]害|([+-]?\d+(?:\.\d+)?)%\s*[額额]外(?:[攻进][擊击][和與与]法[術术]|法[術术][和與与][攻进][擊击]|火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素|法[術术]|[攻进][擊击]|近[戰战]|直射|投射物|[範范][圍围]|持[續续]|[擊击]中)?[傷伤]害|([+-]?\d+(?:\.\d+)?)%\s*additional\s*(?:Attack\s*(?:and|&)\s*Spell|Fire|Cold|Lightning|Physical|Erosion|Elemental|Spell|Attack|Melee|Projectile|Area)?\s*Damage)"
            ).unwrap(),
        },
        // 10. 暴擊傷害（必須在 IncreasedDamage 之前）
        PatternRule {
            stat_id: "crit_damage",
            bucket: DamageBucket::CritDamage,
            regex: Regex::new(
                r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*(?:[攻进][擊击]|法[術术])?暴[擊击][傷伤]害|([+-]?\d+(?:\.\d+)?)%\s*(?:Attack|Spell)?\s*Critical Strike Damage)"
            ).unwrap(),
        },
        // 11. 暴擊值百分比加成（Inc）
        PatternRule {
            stat_id: "crit_rating",
            bucket: DamageBucket::CritRating,
            regex: Regex::new(
                r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*(?:[該该][裝装][備备])?(?:[攻进][擊击][與与和]法[術术]|[攻进][擊击]|法[術术])?(?:[基]?[礎础])?暴[擊击]值|(?:[該该][裝装][備备])?(?:[攻进][擊击][與与和]法[術术]|[攻进][擊击]|法[術术])?(?:[基]?[礎础])?暴[擊击]值\s*([+-]?\d+(?:\.\d+)?)%|([+-]?\d+(?:\.\d+)?)%\s*(?:Attack\s*(?:and|&)\s*Spell|Attack|Spell)?\s*Critical Strike Rating)"
            ).unwrap(),
        },
        // 12. 基礎暴擊值（Flat Crit Rating，不帶 %；% 規則已在上方先匹配）
        PatternRule {
            stat_id: "flat_crit_rating",
            bucket: DamageBucket::FlatCritRating,
            regex: Regex::new(
                r"(?i)(?:([+-]?\d+(?:\.\d+)?)\s*(?:[點点])?(?:[該该][裝装][備备])?(?:[攻进][擊击][與与和]法[術术]|[攻进][擊击]|法[術术])?(?:投射物技能)?(?:[基]?[礎础])?暴[擊击]值|(?:[該该][裝装][備备])?(?:[攻进][擊击][與与和]法[術术]|[攻进][擊击]|法[術术])?(?:[基]?[礎础])?暴[擊击]值\s*([+-]?\d+(?:\.\d+)?)|([+-]?\d+(?:\.\d+)?)\s*(?:Attack\s*(?:and|&)\s*Spell|Attack|Spell)?\s*(?:base\s*)?Critical Strike Rating)"
            ).unwrap(),
        },
        // 13. 攻擊/施法速度加成（Inc）
        PatternRule {
            stat_id: "attack_cast_speed",
            bucket: DamageBucket::AttackCastSpeed,
            regex: Regex::new(
                r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*(?:[攻进][擊击](?:速度)?[與与和及]施法速度|[攻进][擊击]速度|施法速度|攻速)|([+-]?\d+(?:\.\d+)?)%\s*(?:Attack and Cast Speed|Attack Speed|Cast Speed))"
            ).unwrap(),
        },
        // 14. 抗性穿透 & 護甲減傷穿透（含「+26% 元素和腐蝕抗性穿透」、「傷害穿透 8% 元素抗性」）
        PatternRule {
            stat_id: "penetration",
            bucket: DamageBucket::Penetration,
            regex: Regex::new(
                r"(?i)(?:(?:火焰|冰冷|[閃闪][電电]|元素(?:[和與与]腐[蝕蚀])?|腐[蝕蚀]|侵[蝕蚀])?\s*(?:抗性穿透|穿透)\s*([+-]?\d+(?:\.\d+)?)%|([+-]?\d+(?:\.\d+)?)%\s*(?:火焰|冰冷|[閃闪][電电]|元素(?:[和與与]腐[蝕蚀])?|腐[蝕蚀]|侵[蝕蚀])?\s*(?:抗性穿透|穿透)|(?:[傷伤]害)?穿透\s*([+-]?\d+(?:\.\d+)?)%\s*(?:火焰|冰冷|[閃闪][電电]|元素(?:[和與与]腐[蝕蚀])?|腐[蝕蚀]|侵[蝕蚀]|全部|所有)?\s*抗性|(?:[護护]甲[減减][傷伤]穿透)\s*([+-]?\d+(?:\.\d+)?)%|([+-]?\d+(?:\.\d+)?)%\s*[護护]甲[減减][傷伤]穿透|([+-]?\d+(?:\.\d+)?)%\s*(?:Fire|Cold|Lightning|Elemental|Erosion|Armor)?\s*Penetration)"
            ).unwrap(),
        },
        // 15. 基礎屬性百分比（+% 力量/敏捷/智慧/全屬性）
        PatternRule {
            stat_id: "attr_pct",
            bucket: DamageBucket::AttributePct,
            regex: Regex::new(
                r"(?i)([+-]?\d+(?:\.\d+)?)%\s*(?:力量|敏捷|智慧|全[屬属]性|所有[屬属]性|Strength|Dexterity|Intelligence|All Attributes)"
            ).unwrap(),
        },
        // 16. 基礎屬性點數（+50 力量/敏捷/智慧/全屬性；% 規則已在上方先匹配）
        PatternRule {
            stat_id: "attr_flat",
            bucket: DamageBucket::AttributeFlat,
            regex: Regex::new(
                r"(?i)([+-]?\d+(?:\.\d+)?)\s*(?:[點点])?(?:力量|敏捷|智慧|全[屬属]性|所有[屬属]性|Strength|Dexterity|Intelligence|All Attributes)"
            ).unwrap(),
        },
        // 17. 抗性上限
        PatternRule {
            stat_id: "max_resistance",
            bucket: DamageBucket::MaxResistance,
            regex: Regex::new(
                r"(?i)([+-]?\d+(?:\.\d+)?)%\s*(?:火焰|冰冷|[閃闪][電电]|腐[蝕蚀]|侵[蝕蚀]|元素|全部|所有)?\s*抗性上限"
            ).unwrap(),
        },
        // 18. 元素/腐蝕抗性
        PatternRule {
            stat_id: "resistance",
            bucket: DamageBucket::Resistance,
            regex: Regex::new(
                r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*(?:火焰|冰冷|[閃闪][電电]|腐[蝕蚀]|侵[蝕蚀]|元素|全部|所有)\s*抗性|(?:火焰|冰冷|[閃闪][電电]|腐[蝕蚀]|侵[蝕蚀]|元素|全部|所有)\s*抗性\s*([+-]?\d+(?:\.\d+)?)%)"
            ).unwrap(),
        },
        // 19. 生命（More / Inc / Flat）
        PatternRule {
            stat_id: "life_more",
            bucket: DamageBucket::LifeMore,
            regex: Regex::new(r"(?i)[額额]外\s*([+-]?\d+(?:\.\d+)?)%\s*最大生命").unwrap(),
        },
        PatternRule {
            stat_id: "life_inc",
            bucket: DamageBucket::LifeInc,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*最大生命").unwrap(),
        },
        PatternRule {
            stat_id: "life_flat",
            bucket: DamageBucket::LifeFlat,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)\s*(?:[點点])?最大生命").unwrap(),
        },
        // 20a. 護盾充能速度 & 淘汰門檻（必須在 es_inc / es_flat 之前攔截，避免「護盾充能速度」誤進最大護盾加成）
        PatternRule {
            stat_id: "es_recharge_speed",
            bucket: DamageBucket::EsRechargeSpeedPct,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*(?:能量)?[護护]盾充能(?:開始|开始)?速度").unwrap(),
        },
        PatternRule {
            stat_id: "cull_threshold",
            bucket: DamageBucket::CullThresholdPct,
            regex: Regex::new(r"(?i)淘汰生命[值]?低[於于]\s*(\d+(?:\.\d+)?)%").unwrap(),
        },
        // 20. 護盾（More / Inc / Flat）
        PatternRule {
            stat_id: "es_more",
            bucket: DamageBucket::EnergyShieldMore,
            regex: Regex::new(r"(?i)[額额]外\s*([+-]?\d+(?:\.\d+)?)%\s*(?:最大|[該该][裝装][備备])?[護护]盾").unwrap(),
        },
        PatternRule {
            stat_id: "es_inc",
            bucket: DamageBucket::EnergyShieldInc,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*(?:最大|[該该][裝装][備备])?[護护]盾").unwrap(),
        },
        PatternRule {
            stat_id: "es_flat",
            bucket: DamageBucket::EnergyShieldFlat,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)\s*(?:[點点])?(?:最大|[該该][裝装][備备])?[護护]盾").unwrap(),
        },
        // 21. 魔力（More / Inc / Flat）
        PatternRule {
            stat_id: "mana_more",
            bucket: DamageBucket::ManaMore,
            regex: Regex::new(r"(?i)[額额]外\s*([+-]?\d+(?:\.\d+)?)%\s*最大魔力").unwrap(),
        },
        PatternRule {
            stat_id: "mana_inc",
            bucket: DamageBucket::ManaInc,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*最大魔力").unwrap(),
        },
        PatternRule {
            stat_id: "mana_flat",
            bucket: DamageBucket::ManaFlat,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)\s*(?:[點点])?最大魔力").unwrap(),
        },
        // 21b. 非物理護甲有效率（必須在一般護甲值之前攔截，避免被 armor_inc 搶先匹配）
        PatternRule {
            stat_id: "non_phys_armor_eff",
            bucket: DamageBucket::NonPhysArmorEffPct,
            regex: Regex::new(r"(?i)(?:[對对]非物理[傷伤]害[，,]?\s*)?([+-]?\d+(?:\.\d+)?)%\s*[護护]甲有效率").unwrap(),
        },
        // 22. 護甲值（More / Inc / Flat）
        PatternRule {
            stat_id: "armor_more",
            bucket: DamageBucket::ArmorMore,
            regex: Regex::new(r"(?i)[額额]外\s*([+-]?\d+(?:\.\d+)?)%\s*(?:[該该][裝装][備备])?[護护]甲值?").unwrap(),
        },
        PatternRule {
            stat_id: "armor_inc",
            bucket: DamageBucket::ArmorInc,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*(?:[該该][裝装][備备])?[護护]甲值?").unwrap(),
        },
        PatternRule {
            stat_id: "armor_flat",
            bucket: DamageBucket::ArmorFlat,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)\s*(?:[點点])?(?:[該该][裝装][備备])?[護护]甲值?").unwrap(),
        },
        // 23. 閃避值（More / Inc / Flat）
        PatternRule {
            stat_id: "evasion_more",
            bucket: DamageBucket::EvasionMore,
            regex: Regex::new(r"(?i)[額额]外\s*([+-]?\d+(?:\.\d+)?)%\s*(?:[該该][裝装][備备])?[閃闪]避值?").unwrap(),
        },
        PatternRule {
            stat_id: "evasion_inc",
            bucket: DamageBucket::EvasionInc,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*(?:[該该][裝装][備备])?[閃闪]避值?").unwrap(),
        },
        PatternRule {
            stat_id: "evasion_flat",
            bucket: DamageBucket::EvasionFlat,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)\s*(?:[點点])?(?:[該该][裝装][備备])?[閃闪]避值?").unwrap(),
        },
        // 24. 格擋率
        PatternRule {
            stat_id: "block_chance",
            bucket: DamageBucket::BlockChance,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*(?:[攻进][擊击]|法[術术])?格[擋挡]率").unwrap(),
        },
        // 25. 功能性屬性（技能範圍 / 投射物數量 / 移動速度 / 收割回復 / 光環效果 / 魔力封印補償）
        PatternRule {
            stat_id: "skill_area",
            bucket: DamageBucket::SkillAreaPct,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*技能[範范][圍围]").unwrap(),
        },
        PatternRule {
            stat_id: "projectile_count",
            bucket: DamageBucket::ProjectileCount,
            regex: Regex::new(r"(?i)(?:([+-]?\d+(?:\.\d+)?)\s*(?:個|个)?投射物[數数]量|投射物[數数]量\s*([+-]?\d+(?:\.\d+)?))").unwrap(),
        },
        PatternRule {
            stat_id: "more_projectile_speed",
            bucket: DamageBucket::MoreProjectileSpeedPct,
            regex: Regex::new(r"(?i)(?:[額额]外\s*([+-]?\d+(?:\.\d+)?)%\s*投射物速度|([+-]?\d+(?:\.\d+)?)%\s*additional\s*Projectile\s*Speed)").unwrap(),
        },
        PatternRule {
            stat_id: "projectile_speed",
            bucket: DamageBucket::ProjectileSpeedPct,
            regex: Regex::new(r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*投射物速度|投射物速度\s*([+-]?\d+(?:\.\d+)?)%|([+-]?\d+(?:\.\d+)?)%\s*(?:increased\s*)?Projectile\s*Speed)").unwrap(),
        },
        PatternRule {
            stat_id: "more_move_speed",
            bucket: DamageBucket::MoreMoveSpeedPct,
            regex: Regex::new(r"(?i)[額额]外\s*([+-]?\d+(?:\.\d+)?)%\s*移[動动]速度").unwrap(),
        },
        PatternRule {
            stat_id: "move_speed",
            bucket: DamageBucket::MoveSpeedPct,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*移[動动]速度").unwrap(),
        },
        PatternRule {
            stat_id: "reap_recovery",
            bucket: DamageBucket::ReapRecoveryPct,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*收割(?:冷[卻却])?[回恢][復复]速度").unwrap(),
        },
        PatternRule {
            stat_id: "aura_effect",
            bucket: DamageBucket::AuraEffectPct,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*光[環环]效果").unwrap(),
        },
        PatternRule {
            stat_id: "sealed_mana_comp",
            bucket: DamageBucket::SealedManaCompPct,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*魔力封印[補补][償偿]").unwrap(),
        },
        // 25b. 格擋比例 / 受傷緩衝 / 防禦值加成 / 非物理護甲有效率 / 避免元素異常狀態
        PatternRule {
            stat_id: "block_ratio",
            bucket: DamageBucket::BlockRatioPct,
            regex: Regex::new(r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*格[擋挡]比例|格[擋挡]比例\s*([+-]?\d+(?:\.\d+)?)%)").unwrap(),
        },
        PatternRule {
            stat_id: "damage_buffer",
            bucket: DamageBucket::DamageBufferPct,
            regex: Regex::new(r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*受[傷伤][緩缓][衝冲]|受[傷伤][緩缓][衝冲]\s*([+-]?\d+(?:\.\d+)?)%)").unwrap(),
        },
        PatternRule {
            stat_id: "defense_pct",
            bucket: DamageBucket::DefensePct,
            regex: Regex::new(r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*防[禦御]值|防[禦御]值\s*([+-]?\d+(?:\.\d+)?)%)").unwrap(),
        },
        PatternRule {
            stat_id: "ailment_avoid",
            bucket: DamageBucket::AilmentAvoidPct,
            regex: Regex::new(r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*(?:[機机幾几]率)?避免(?:元素)?[異异]常[狀状][態态]|避免(?:元素)?[異异]常[狀状][態态]\s*([+-]?\d+(?:\.\d+)?)%)").unwrap(),
        },
        PatternRule {
            stat_id: "ailment_immune",
            bucket: DamageBucket::AilmentAvoidPct,
            regex: Regex::new(r"(?i)免疫(?:元素)?[異异]常[狀状][態态]").unwrap(),
        },
        // 25c. 技能等級 / 冷卻恢復速度 / 技能效果持續時間
        PatternRule {
            stat_id: "skill_level",
            bucket: DamageBucket::SkillLevel,
            regex: Regex::new(r"(?i)(?:([+-]?\d+(?:\.\d+)?)\s*(?:級|级)?\s*(?:所有|全部|火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素|法[術术]|[攻进][擊击]|投射物|核心|被[動动]|主[動动]|[輔辅]助|位移|射[線线]|激[發发]|防[護护]|地面|召喚|召唤)?技能等[級级]|(?:所有|全部|火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素|法[術术]|[攻进][擊击]|投射物|核心|被[動动]|主[動动]|[輔辅]助|位移|射[線线]|激[發发]|防[護护]|地面|召喚|召唤)?技能等[級级]\s*([+-]?\d+(?:\.\d+)?))").unwrap(),
        },
        PatternRule {
            stat_id: "skill_cooldown",
            bucket: DamageBucket::SkillCooldownPct,
            regex: Regex::new(r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*冷[卻却]恢[復复]速度|冷[卻却]恢[復复]速度\s*([+-]?\d+(?:\.\d+)?)%)").unwrap(),
        },
        PatternRule {
            stat_id: "skill_duration",
            bucket: DamageBucket::SkillDurationPct,
            regex: Regex::new(r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*(?:技能效果)?持[續续][時时][間间]|(?:技能效果)?持[續续][時时][間间]\s*([+-]?\d+(?:\.\d+)?)%)").unwrap(),
        },
        // 25d. 幸運效果（暴擊幸運 / 傷害非常幸運(三生有幸) / 傷害幸運 / 傷害不幸 / 格擋幸運）
        PatternRule {
            stat_id: "lucky_effect",
            bucket: DamageBucket::LuckyEffect,
            regex: Regex::new(
                r"(?i)(暴[擊击]幸運|暴[击击]幸运|[傷伤]害非常幸運|[伤]害非常幸运|三生有幸|[傷伤]害幸運|[伤]害幸运|[傷伤]害不幸|[伤]害不幸|格[擋挡]幸運|格[挡]幸运)"
            ).unwrap(),
        },
        // 26. 非額外百分比傷害加成（Increased Damage — 嚴格加算 Inc！）
        // 必須放在最後，且 parse_affix_line 會額外防護避免「額外 / 受到 / 減免 / 反射 / 轉化」被誤判
        PatternRule {
            stat_id: "increased_damage",
            bucket: DamageBucket::IncreasedDamage,
            regex: Regex::new(
                r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*(?:[攻进][擊击][和與与]法[術术]|法[術术][和與与][攻进][擊击]|火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素|法[術术]|[攻进][擊击]|近[戰战]|[遠远]程|投射物|[範范][圍围]|持[續续]|[擊击]中|[異异]常|召喚物|召唤物|技能)*[傷伤]害|([+-]?\d+(?:\.\d+)?)%\s*(?:increased\s*)?(?:Attack\s*(?:and|&)\s*Spell|Fire|Cold|Lightning|Physical|Erosion|Elemental|Spell|Attack|Melee|Projectile|Area)?\s*Damage)"
            ).unwrap(),
        },
    ]
}

fn refine_stat_id(base_id: &str, bucket: DamageBucket, text: &str) -> String {
    match bucket {
        DamageBucket::IncreasedDamage => classify_damage_stat_id("inc", text),
        DamageBucket::MoreDamage => classify_damage_stat_id("more", text),
        DamageBucket::FlatDamage => classify_damage_stat_id("flat", text),
        DamageBucket::CritRating | DamageBucket::FlatCritRating | DamageBucket::MoreCritRating
        | DamageBucket::CritDamage => {
            if matches!(bucket, DamageBucket::CritRating | DamageBucket::FlatCritRating)
                && (text.contains("該裝備") || text.contains("该装备"))
            {
                return format!("{}_local", base_id);
            }
            let lower = text.to_ascii_lowercase();
            let has_spell = text.contains("法術") || text.contains("法术") || lower.contains("spell");
            let has_atk = text.contains("攻擊") || text.contains("攻击") || lower.contains("attack");
            if has_spell && !has_atk {
                format!("{}_spell", base_id)
            } else if has_atk && !has_spell {
                format!("{}_attack", base_id)
            } else {
                base_id.to_string()
            }
        }
        DamageBucket::AttackCastSpeed | DamageBucket::MoreSpeed => {
            let lower = text.to_ascii_lowercase();
            let is_minion_only = (text.contains("召喚物") || text.contains("召唤物") || lower.contains("minion"))
                && !(text.contains("你和召喚物") || text.contains("自身和召喚物") || text.contains("你與召喚物"));
            let has_atk = text.contains("攻擊") || text.contains("攻击") || text.contains("攻速") || lower.contains("attack");
            let has_cast = text.contains("施法") || lower.contains("cast");
            let mut id = if has_atk && !has_cast {
                format!("{}_attack", base_id)
            } else if has_cast && !has_atk {
                format!("{}_cast", base_id)
            } else {
                base_id.to_string()
            };
            if is_minion_only {
                id.push_str("_minion");
            }
            id
        }
        DamageBucket::Penetration => {
            if text.contains("護甲") || text.contains("护甲") || text.to_ascii_lowercase().contains("armor") {
                "pen_armor".to_string()
            } else if text.contains("元素")
                && (text.contains("腐蝕") || text.contains("腐蚀") || text.contains("侵蝕") || text.contains("侵蚀"))
            {
                "pen_all".to_string()
            } else {
                format!("pen_{}", classify_element_tag(text))
            }
        }
        DamageBucket::AttributeFlat | DamageBucket::AttributePct => {
            let suffix = if text.contains("全屬性") || text.contains("全属性") || text.contains("所有屬性") || text.contains("所有属性")
                || text.to_ascii_lowercase().contains("all attributes")
            {
                "all"
            } else if text.contains("力量") || text.to_ascii_lowercase().contains("strength") {
                "str"
            } else if text.contains("敏捷") || text.to_ascii_lowercase().contains("dexterity") {
                "dex"
            } else {
                "int"
            };
            format!("{}_{}", base_id, suffix)
        }
        DamageBucket::Resistance | DamageBucket::MaxResistance => {
            format!("{}_{}", base_id, classify_element_tag(text))
        }
        DamageBucket::BlockChance => {
            if text.contains("攻擊") || text.contains("攻击") {
                "block_attack".to_string()
            } else if text.contains("法術") || text.contains("法术") {
                "block_spell".to_string()
            } else {
                "block_all".to_string()
            }
        }
        DamageBucket::DamageMitigation => {
            if text.contains("物理") {
                "dr_phys".to_string()
            } else if text.contains("元素") {
                "dr_elem".to_string()
            } else if text.contains("擊中") || text.contains("击中") {
                "dr_hit".to_string()
            } else if text.contains("持續") || text.contains("持续") {
                "dr_dot".to_string()
            } else {
                "dr_global".to_string()
            }
        }
        DamageBucket::DamageConversion | DamageBucket::IncomingDamageConversion | DamageBucket::GainAsExtra => {
            // 擷取來源與目標元素，例如 conv_phys_to_fire / conv_elem_to_erosion / inconv_phys_to_fire / gain_phys_to_fire
            let prefix = match bucket {
                DamageBucket::DamageConversion => "conv",
                DamageBucket::IncomingDamageConversion => "inconv",
                _ => "gain",
            };
            let split_kw = if text.contains("轉化為") {
                "轉化為"
            } else if text.contains("转化为") {
                "转化为"
            } else if text.contains("附加為") {
                "附加為"
            } else if text.contains("附加为") {
                "附加为"
            } else if text.contains("傷害的") {
                "傷害的"
            } else if text.contains("伤害的") {
                "伤害的"
            } else if text.contains("% 的") {
                "% 的"
            } else {
                "%的"
            };
            if let Some((lhs, rhs)) = text.split_once(split_kw) {
                format!("{}_{}_to_{}", prefix, classify_element_tag(lhs), classify_element_tag(rhs))
            } else {
                base_id.to_string()
            }
        }
        DamageBucket::SkillLevel => {
            if text.contains("所有") || text.contains("全部") {
                "skill_lv_all".to_string()
            } else if text.contains("主動") || text.contains("主动") {
                "skill_lv_active".to_string()
            } else if text.contains("法術") || text.contains("法术") {
                "skill_lv_spell".to_string()
            } else if text.contains("攻擊") || text.contains("攻击") {
                "skill_lv_attack".to_string()
            } else if text.contains("投射物") {
                "skill_lv_proj".to_string()
            } else if text.contains("核心") {
                "skill_lv_core".to_string()
            } else if text.contains("輔助") || text.contains("辅助") {
                "skill_lv_support".to_string()
            } else if text.contains("被動") || text.contains("被动") {
                "skill_lv_passive".to_string()
            } else if text.contains("火焰") {
                "skill_lv_fire".to_string()
            } else if text.contains("冰冷") {
                "skill_lv_cold".to_string()
            } else if text.contains("閃電") || text.contains("闪电") {
                "skill_lv_lightning".to_string()
            } else if text.contains("物理") {
                "skill_lv_phys".to_string()
            } else if text.contains("腐蝕") || text.contains("腐蚀") || text.contains("侵蝕") {
                "skill_lv_erosion".to_string()
            } else if text.contains("元素") {
                "skill_lv_elem".to_string()
            } else {
                "skill_lv_other".to_string()
            }
        }
        DamageBucket::LuckyEffect => {
            if text.contains("暴擊") || text.contains("暴击") {
                "lucky_crit".to_string()
            } else if text.contains("格擋") || text.contains("格挡") {
                "lucky_block".to_string()
            } else if text.contains("非常幸運") || text.contains("非常幸运") || text.contains("三生有幸") {
                "very_lucky_damage".to_string()
            } else if text.contains("不幸") {
                "unlucky_damage".to_string()
            } else {
                "lucky_damage".to_string()
            }
        }
        DamageBucket::DamageTaken => {
            if text.contains("非腐蝕") || text.contains("非腐蚀") {
                "taken_non_erosion".to_string()
            } else if text.contains("持續") || text.contains("持续") || text.contains("點燃") || text.contains("創傷") || text.contains("凋零") {
                "taken_dot".to_string()
            } else if text.contains("法術") || text.contains("法术") {
                "taken_spell".to_string()
            } else if text.contains("物理") {
                "taken_phys".to_string()
            } else if text.contains("火焰") {
                "taken_fire".to_string()
            } else if text.contains("冰冷") {
                "taken_cold".to_string()
            } else if text.contains("閃電") || text.contains("闪电") {
                "taken_lightning".to_string()
            } else if text.contains("腐蝕") || text.contains("腐蚀") {
                "taken_erosion".to_string()
            } else if text.contains("元素") {
                "taken_elem".to_string()
            } else {
                base_id.to_string()
            }
        }
        _ => base_id.to_string(),
    }
}

/// 移除兩個中文字元之間因網頁超連結切詞產生的多餘空白（例如「+2.5% 元素 抗性」→「+2.5% 元素抗性」、「+12% 元素 傷害」→「+12% 元素傷害」），
/// 同時保留數字、符號與英文單字旁的空白。
fn collapse_cjk_spaces(input: &str) -> String {
    let is_cjk = |c: char| ('\u{4E00}'..='\u{9FFF}').contains(&c);
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_whitespace() {
            let prev_cjk = out.chars().last().map_or(false, is_cjk);
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            let next_cjk = chars.get(j).copied().map_or(false, is_cjk);
            if prev_cjk && next_cjk {
                i = j;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn parse_affix_line(raw_text: &str, confidence: f32, threshold: f32) -> ParsedAffix {
    let normalized_owned = collapse_cjk_spaces(
        &raw_text.trim().replace("爆擊", "暴擊").replace("爆击", "暴击"),
    );
    let text = normalized_owned.as_str();
    if text.is_empty() {
        return ParsedAffix {
            raw_text: String::new(),
            stat_id: None,
            bucket: DamageBucket::Unclassified,
            values: vec![],
            confidence: 0.0,
            verification_status: VerificationStatus::Unverified,
            notes: Some("空白詞條".to_string()),
        };
    }

    for rule in rules() {
        // 防誤判：屬性連動描述（「同樣作用於...」）由 calculator 專門結算，不可被靜態 regex 誤抓為固定常數
        if text.contains("同樣作用於") || text.contains("同样作用于") {
            continue;
        }
        // 防誤判：召喚物專用投射物速度不可計入角色本體投射物速度
        if matches!(rule.bucket, DamageBucket::ProjectileSpeedPct | DamageBucket::MoreProjectileSpeedPct) {
            let lower = text.to_ascii_lowercase();
            let is_minion_only = (text.contains("召喚物") || text.contains("召唤物") || lower.contains("minion"))
                && !(text.contains("你和召喚物") || text.contains("自身和召喚物") || text.contains("你與召喚物"));
            if is_minion_only {
                continue;
            }
        }
        // 防誤判：法術迸發詞條不可誤抓召喚物專用、縮放條件（「每有 1 層...」/「每 +50%...」）或轉化說明（「同樣作用於...」）
        if matches!(
            rule.bucket,
            DamageBucket::SpellBurstMax
                | DamageBucket::SpellBurstChargeSpeed
                | DamageBucket::MoreSpellBurstChargeSpeed
        ) {
            let lower = text.to_ascii_lowercase();
            let is_minion_only = (text.contains("召喚物") || text.contains("召唤物") || lower.contains("minion"))
                && !(text.contains("你和召喚物") || text.contains("自身和召喚物") || text.contains("你與召喚物"));
            if is_minion_only
                || text.contains("每有")
                || text.contains("每 ")
                || text.contains("每+")
                || text.contains("每 +")
                || text.contains("至少")
                || text.contains("每消耗")
                || text.contains("同樣作用於")
                || text.contains("同样作用于")
                || text.contains("不低於")
                || text.contains("不低于")
                || text.contains("魷型大爆發")
                || text.contains("鱿型大爆發")
                || text.contains("鱿型大爆发")
            {
                continue;
            }
            if rule.bucket == DamageBucket::SpellBurstChargeSpeed
                && (text.contains("額外") || text.contains("额外") || lower.contains("additional"))
            {
                continue;
            }
        }
        // 彩墨朵朵「擁有魷型大爆發時，額外 +4%/+8% 法術傷害」由 calculator 依「至少 4 層法術迸發上限」門檻統一結算
        if rule.bucket == DamageBucket::MoreDamage
            && (text.contains("魷型大爆發") || text.contains("鱿型大爆發") || text.contains("鱿型大爆发"))
        {
            continue;
        }
        // 防誤判：DamageConversion 不可匹配「受到的/承受的」承受傷害轉化
        if rule.bucket == DamageBucket::DamageConversion
            && (text.contains("受到") || text.contains("承受"))
        {
            continue;
        }
        // 防誤判：召喚物 / 哨衛專用暴擊詞綴不可誤套至角色本體技能
        if matches!(
            rule.bucket,
            DamageBucket::CritRating | DamageBucket::FlatCritRating | DamageBucket::MoreCritRating
        ) && (text.contains("召喚物")
            || text.contains("召唤物")
            || text.contains("哨衛")
            || text.contains("哨卫"))
            && !(text.contains("暴擊值") && (text.contains("+") || text.contains("-")) && text.split("召喚物").next().unwrap_or("").contains("暴擊值"))
        {
            continue;
        }
        // 防誤判：若詞條含 %，不可掉入 FlatCritRating（避免百分比暴擊值誤判為定值）
        if rule.bucket == DamageBucket::FlatCritRating && text.contains('%') {
            continue;
        }
        // 防誤判：若規則是 IncreasedDamage，嚴禁匹配含有「額外 / additional / 受到 / 反射 / 轉化 / 減免」的詞綴
        if rule.bucket == DamageBucket::IncreasedDamage {
            let lower = text.to_ascii_lowercase();
            if text.contains("額外")
                || text.contains("额外")
                || lower.contains("additional")
                || text.contains("受到")
                || text.contains("承受")
                || text.contains("減免")
                || text.contains("减免")
                || text.contains("反射")
                || text.contains("轉化")
                || text.contains("转化")
                || text.contains("轉移")
                || text.contains("转移")
            {
                continue;
            }
        }

        // 防誤判：任何包含「穿透」的詞綴絕不可掉入自身 Resistance
        if rule.bucket == DamageBucket::Resistance && text.contains("穿透") {
            continue;
        }
        // 防誤判：護盾充能 / 護盾退還 / 護盾返還 不可誤判為最大護盾加成或護盾平值
        if matches!(
            rule.bucket,
            DamageBucket::EnergyShieldMore
                | DamageBucket::EnergyShieldInc
                | DamageBucket::EnergyShieldFlat
        ) && (text.contains("充能") || text.contains("退還") || text.contains("退还") || text.contains("返還") || text.contains("返还"))
        {
            continue;
        }
        // 防誤判：資源消耗／優先抵扣／動態計數條件句（「每消耗 2% 最大魔力，獲得...」「每裝備一個主動防護技能，額外 +13% 最大魔力」）不可當成最大魔力／生命／護盾常駐加成
        if matches!(
            rule.bucket,
            DamageBucket::ManaFlat
                | DamageBucket::ManaInc
                | DamageBucket::ManaMore
                | DamageBucket::LifeFlat
                | DamageBucket::LifeInc
                | DamageBucket::LifeMore
                | DamageBucket::EnergyShieldFlat
                | DamageBucket::EnergyShieldInc
                | DamageBucket::EnergyShieldMore
        ) && (text.contains("每消耗")
            || text.contains("消耗")
            || text.contains("失去")
            || text.contains("抵扣")
            || text.contains("每裝備")
            || text.contains("每装备"))
        {
            continue;
        }
        // 防誤判：神機妙算等「每裝備一個主動…技能」由 calculator 專用邏輯結算，避免被靜態正則重複計入一次基礎值
        if text.contains("每裝備") || text.contains("每装备") {
            continue;
        }

        if let Some(caps) = rule.regex.captures(text) {
            let mut values: Vec<f64> = if rule.bucket == DamageBucket::LuckyEffect {
                vec![1.0]
            } else {
                caps.iter()
                    .skip(1)
                    .flatten()
                    .filter_map(|m| m.as_str().parse::<f64>().ok())
                    .collect()
            };

            // 敵人抗性詞條（如「12米內敵人元素抗性 +20%」或「敵人火焰抗性 -15%」）作用於敵人抗性，
            // 等效於對敵人穿透取負號（敵抗 +20% → 等效穿透 -20%），絕不計入角色自身抗性！
            let mut resolved_bucket = rule.bucket;
            let mut resolved_stat_id = rule.stat_id;
            if rule.bucket == DamageBucket::Resistance
                && (text.contains("敵人") || text.contains("敌人"))
            {
                resolved_bucket = DamageBucket::Penetration;
                resolved_stat_id = "penetration";
                for v in &mut values {
                    *v = -*v;
                }
            }
            if rule.stat_id == "ailment_immune" && values.is_empty() {
                values.push(100.0);
            }

            let is_verified = confidence >= threshold && !values.is_empty();
            let refined_id = refine_stat_id(resolved_stat_id, resolved_bucket, text);
            return ParsedAffix {
                raw_text: text.to_string(),
                stat_id: Some(refined_id),
                bucket: resolved_bucket,
                values,
                confidence,
                verification_status: if is_verified {
                    VerificationStatus::Verified
                } else {
                    VerificationStatus::Unverified
                },
                notes: if is_verified {
                    None
                } else {
                    Some(format!("OCR 信心度 ({:.2}) 低於門檻 ({:.2})", confidence, threshold))
                },
            };
        }
    }

    ParsedAffix {
        raw_text: text.to_string(),
        stat_id: None,
        bucket: DamageBucket::Unclassified,
        values: vec![],
        confidence,
        verification_status: VerificationStatus::Unverified,
        notes: Some("未匹配已知詞綴格式，需人工確認".to_string()),
    }
}

/// 判斷是否為防具／盾牌「該裝備…」局部防禦詞綴（必須先在該件防具本地結算，不可直接當全域 %）
pub fn is_local_armor_affix_line(text: &str) -> bool {
    let t = text.trim();
    t.contains("該裝備護甲")
        || t.contains("该装备护甲")
        || t.contains("該裝備閃避")
        || t.contains("该装备闪避")
        || t.contains("該裝備護盾")
        || t.contains("该装备护盾")
}

/// 判斷詞條是否為動態縮放詞綴（例如「每 10 點力量，額外 +8% 火焰傷害」），
/// 避免被靜態 regex 誤當成常駐固定數值。
pub fn is_scaling_affix_line(text: &str) -> bool {
    let t = text.trim();
    t.contains("每 ")
        || t.contains("每擁有")
        || t.contains("每有")
        || t.contains("每層")
        || t.contains("每1")
        || t.contains("每封印")
        || t.contains("每+1")
        || t.contains("每 +1")
        || t.contains("每消耗")
        || t.contains("每裝備")
        || t.contains("每装备")
}

/// 判斷詞條是否為「條件觸發」詞條（應顯示在右側「條件」面板供手動勾選生效，不可無條件常駐套用）
pub fn is_conditional_affix_line(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() {
        return false;
    }
    // 動態公式（「每 10 點力量」/「每擁有 27% 有效元素抗性」/「最近每消耗 X 魔力/生命」）由 calculator 依角色屬性或實戰消耗自動計算，不當作勾選開關
    if t.contains("每消耗") && (t.contains("魔力") || t.contains("生命")) {
        return false;
    }
    if (t.contains("每 ") || t.contains("每擁有"))
        && !t.contains("移動")
        && !t.contains("靜止")
        && !t.contains("消耗")
        && !t.contains("擊殺")
        && !t.contains("敵人")
    {
        return false;
    }
    let triggers = [
        "如果最近", "最近", "滿血時", "低血時", "滿護盾時", "非滿魔時", "空手時",
        "只裝備了一個", "副手為空", "格擋過", "使用位移技能後", "持續期間",
        "對冰結", "對麻痺", "對點燃", "對創傷", "對致盲", "周圍有", "周圍沒有",
        "引導時", "連續攻擊", "輪流獲得", "至少擁有", "處於", "移動時", "靜止時",
        "受到傷害後", "造成暴擊後", "擊殺後", "使用技能後", "消耗生命後", "擊中時",
        "攻擊時", "施法時", "暴擊時", "格擋時", "閃避時", "擁有戰意", "具有迷蹤",
        "擁有屏障", "每移動", "每靜止", "每消耗", "每有一種",
    ];
    if (t.contains("生命低於") || t.contains("生命值低於") || t.contains("生命低于")) && t.contains('時') {
        return true;
    }
    triggers.iter().any(|kw| t.contains(kw))
}

/// 將複合多屬性詞條拆解為獨立單項詞條（例如「+20 力量與智慧」→ 兩條獨立詞條）
pub fn expand_affix_lines(raw_text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let normalized_all = raw_text.replace("爆擊", "暴擊").replace("爆击", "暴击");
    for raw_line in normalized_all.lines() {
        let line_trim = raw_line.trim();
        if line_trim.is_empty() {
            continue;
        }
        // 支援分號分隔的多子句（但保留含「同樣作用於」的完整連動句不被截斷）
        let raw_subs: Vec<&str> = if (line_trim.contains('；') || line_trim.contains(';'))
            && !line_trim.contains("同樣作用於")
            && !line_trim.contains("同样作用于")
        {
            line_trim.split(|c| c == '；' || c == ';').collect()
        } else {
            vec![line_trim]
        };
        // 拆解無空白相連的雙段詞條（例如「+16% 元素抗性+16% 腐蝕抗性」、「+19% 護甲值+143 最大生命」）
        let mut sub_lines: Vec<String> = Vec::with_capacity(raw_subs.len());
        for s in raw_subs {
            let mut start = 0usize;
            let chars: Vec<(usize, char)> = s.char_indices().collect();
            for idx in 1..chars.len() {
                let (byte_pos, ch) = chars[idx];
                if ch != '+' && ch != '-' {
                    continue;
                }
                let prev = chars[idx - 1].1;
                let next = chars.get(idx + 1).map(|(_, c)| *c);
                let prev_is_cjk = ('\u{4E00}'..='\u{9FFF}').contains(&prev);
                let prev_is_prefix = matches!(
                    prev,
                    '每' | '外' | '加' | '為' | '为' | '至' | '於' | '于' | '到' | '得' | '予'
                        | '有' | '達' | '达' | '高' | '低' | '少' | '多' | '超' | '內' | '内'
                        | '上' | '下' | '前' | '後' | '后' | '約' | '约' | '與' | '和' | '或'
                        | '及' | '成' | '是' | '的'
                );
                let next_starts_num = matches!(next, Some('0'..='9' | '('));
                if prev_is_cjk && !prev_is_prefix && next_starts_num {
                    let right = &s[byte_pos..];
                    if right.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)) {
                        let left = s[start..byte_pos].trim();
                        if !left.is_empty() {
                            sub_lines.push(left.to_string());
                        }
                        start = byte_pos;
                    }
                }
            }
            let tail = s[start..].trim();
            if !tail.is_empty() {
                sub_lines.push(tail.to_string());
            }
        }
        for sub in &sub_lines {
            let t = sub.trim();
            if t.is_empty() {
                continue;
            }
            // 0. 拆解「+8% 元素和腐蝕抗性穿透 召喚物 +8% 元素和腐蝕抗性穿透」等主體+召喚物雙段詞條
            let t = if let Some(pos) = t.find(" 召喚物 ") {
                let left = t[..pos].trim();
                if !left.is_empty() && !left.contains("你與召喚物") && !left.contains("你和召喚物") {
                    left
                } else {
                    t
                }
            } else {
                t
            };
            // 0b. 拆解「+8% 元素和腐蝕抗性穿透」→ 兩條獨立穿透詞條
            if (t.contains("元素和腐蝕抗性穿透") || t.contains("元素與腐蝕抗性穿透"))
                && !t.contains("召喚物")
            {
                let elem_line = t.replace("元素和腐蝕抗性穿透", "元素抗性穿透").replace("元素與腐蝕抗性穿透", "元素抗性穿透");
                let eros_line = t.replace("元素和腐蝕抗性穿透", "腐蝕抗性穿透").replace("元素與腐蝕抗性穿透", "腐蝕抗性穿透");
                out.push(elem_line);
                out.push(eros_line);
                continue;
            }
        // 1. 複合屬性: +16 力量與智慧 / +10 點敏捷與智慧 / +20 力量與敏捷
        static COMP_ATTR_RE: OnceLock<Regex> = OnceLock::new();
        let attr_re = COMP_ATTR_RE.get_or_init(|| {
            Regex::new(r"^([+-]?\d+(?:\.\d+)?)\s*(?:點|点)?\s*(力量|敏捷|智慧)[與和与](力量|敏捷|智慧)$").unwrap()
        });
        if let Some(c) = attr_re.captures(t) {
            out.push(format!("{} {}", &c[1], &c[2]));
            out.push(format!("{} {}", &c[1], &c[3]));
            continue;
        }
        // 2. 複合生命/魔力/護盾 & 雙抗性 & 元素+腐蝕抗性上限
        static COMP_POOL_RE: OnceLock<Regex> = OnceLock::new();
        let pool_re = COMP_POOL_RE.get_or_init(|| {
            Regex::new(r"^([+-]?\d+(?:\.\d+)?%)\s*(.+)$").unwrap()
        });
        if let Some(c) = pool_re.captures(t) {
            let pct = &c[1];
            let rest = &c[2];
            if (rest.contains("最大生命") && (rest.contains("最大護盾") || rest.contains("最大魔力")))
                || (rest.contains("最大護盾") && rest.contains("最大魔力"))
            {
                if rest.contains("最大生命") { out.push(format!("{} 最大生命", pct)); }
                if rest.contains("最大魔力") { out.push(format!("{} 最大魔力", pct)); }
                if rest.contains("最大護盾") { out.push(format!("{} 最大護盾", pct)); }
                continue;
            }
            if rest.contains("抗性上限") && rest.contains("元素") && (rest.contains("腐蝕") || rest.contains("腐蚀")) {
                out.push(format!("{} 元素抗性上限", pct));
                out.push(format!("{} 腐蝕抗性上限", pct));
                continue;
            }
            if rest.contains("抗性")
                && !rest.contains("抗性上限")
                && !rest.contains("穿透")
                && !t.contains("敵人")
                && !t.contains("敌人")
                && (rest.contains("和") || rest.contains("與") || rest.contains("与"))
            {
                let mut elems = Vec::new();
                if rest.contains("火焰") { elems.push("火焰抗性"); }
                if rest.contains("冰冷") { elems.push("冰冷抗性"); }
                if rest.contains("閃電") || rest.contains("闪电") { elems.push("閃電抗性"); }
                if rest.contains("元素") { elems.push("元素抗性"); }
                if rest.contains("腐蝕") || rest.contains("腐蚀") { elems.push("腐蝕抗性"); }
                if elems.len() >= 2 {
                    for e in elems {
                        out.push(format!("{} {}", pct, e));
                    }
                    continue;
                }
            }
        }
        // 3. 複合護甲和閃避值: +2080 點護甲和閃避值
        static COMP_DEF_RE: OnceLock<Regex> = OnceLock::new();
        let def_re = COMP_DEF_RE.get_or_init(|| {
            Regex::new(r"^([+-]?\d+(?:\.\d+)?)\s*(?:點|点)?\s*[護护]甲[與和与][閃闪]避值?$").unwrap()
        });
        if let Some(c) = def_re.captures(t) {
            out.push(format!("{} 護甲值", &c[1]));
            out.push(format!("{} 閃避值", &c[1]));
            continue;
        }
        // 4. 複合多元素點傷: 法術附加 48 - 60 點冰冷，火焰，閃電和物理傷害 / 攻擊和法術附加...
        static COMP_FLAT_RE: OnceLock<Regex> = OnceLock::new();
        let flat_re = COMP_FLAT_RE.get_or_init(|| {
            Regex::new(r"(?i)^(攻擊[和與与]法術|法術[和與与]攻擊|法術|攻擊)?附加\s*(\d+(?:\.\d+)?)\s*[-~到至]\s*(\d+(?:\.\d+)?)\s*[點点]?(.+)[傷伤]害$").unwrap()
        });
        if let Some(c) = flat_re.captures(t) {
            let prefix = c.get(1).map(|m| m.as_str()).unwrap_or("");
            let min_v = &c[2];
            let max_v = &c[3];
            let elems_s = &c[4];
            let mut elems = Vec::new();
            if elems_s.contains("物理") { elems.push("物理"); }
            if elems_s.contains("火焰") { elems.push("火焰"); }
            if elems_s.contains("冰冷") { elems.push("冰冷"); }
            if elems_s.contains("閃電") || elems_s.contains("闪电") { elems.push("閃電"); }
            if elems_s.contains("腐蝕") || elems_s.contains("腐蚀") { elems.push("腐蝕"); }
            if elems.len() >= 2 {
                let effective_prefix = if !prefix.is_empty() {
                    prefix
                } else if (elems_s.contains("攻擊") || elems_s.contains("攻击"))
                    && (elems_s.contains("法術") || elems_s.contains("法术"))
                {
                    "攻擊和法術"
                } else {
                    ""
                };
                for e in elems {
                    out.push(format!("{}附加 {} - {} 點{}傷害", effective_prefix, min_v, max_v, e));
                }
                continue;
            }
        }
        // 5. 複合三速詞條（例如「擁有迅捷時， +18% 攻擊速度、施法速度和移動速度」或「+10% 攻擊速度、施法速度和移動速度」）
        static COMP_TRISPEED_RE: OnceLock<Regex> = OnceLock::new();
        let trispeed_re = COMP_TRISPEED_RE.get_or_init(|| {
            Regex::new(r"([+-]?\d+(?:\.\d+)?)%\s*[攻进][擊击]速度[、,，]\s*施法速度[和與与]移[動动]速度").unwrap()
        });
        if let Some(c) = trispeed_re.captures(t) {
            let prefix = &t[..c.get(0).unwrap().start()];
            let pct = &c[1];
            out.push(format!("{}{}% 攻擊與施法速度", prefix, pct));
            out.push(format!("{}{}% 移動速度", prefix, pct));
            continue;
        }
        // 5b. 分號串接的核心天賦／調香複合詞條（例如「[穩紮穩打] ...；額外 -33% 法術迸發充能速度；法術迸發釋放的技能額外 +40% 擊中傷害」）
        if (t.contains('；') || t.contains(';'))
            && (t.contains("法術迸發") || t.contains("法术迸发") || t.contains("穩紮穩打") || t.contains("稳扎稳打"))
        {
            for part in t.split(|c| c == '；' || c == ';') {
                let p = part.trim();
                if !p.is_empty() {
                    out.push(p.to_string());
                }
            }
            continue;
        }
        // 5c. 黏連的法術迸發雙段詞條（例如「法術迸發上限 +1法術迸發釋放的技能額外 +13% 擊中傷害」、「[燈塔] 法術迸發上限 +2額外 +8% 傷害」）
        // 注意：不可誤切「每有 1 層法術迸發上限， +60% 投射物速度，最多 +240%」這類含上限裁切的縮放句！
        if (t.contains("法術迸發上限") || t.contains("法术迸发上限"))
            && !(t.contains("每有") || t.contains("最多"))
        {
            let split_kws = ["法術迸發釋放", "法術迸發施放", "法术迸发释放", "法术迸发施放", "額外", "额外", "+("];
            let mut did_split = false;
            for kw in split_kws {
                if let Some(pos) = t.find(kw) {
                    if pos > 0 {
                        let left = t[..pos].trim();
                        let right = t[pos..].trim();
                        if !left.is_empty() && !right.is_empty() {
                            out.push(left.to_string());
                            out.push(right.to_string());
                            did_split = true;
                            break;
                        }
                    }
                }
            }
            if did_split {
                continue;
            }
            // 例：「[燈塔] 法術迸發上限 +2+35% 法術迸發充能速度」
            if let Some(first_plus) = t.find('+') {
                if let Some(rel) = t[first_plus + 1..].find('+') {
                    let pos = first_plus + 1 + rel;
                    let left = t[..pos].trim();
                    let right = t[pos..].trim();
                    if !left.is_empty() && !right.is_empty() {
                        out.push(left.to_string());
                        out.push(right.to_string());
                        continue;
                    }
                }
            }
        }
        if (t.contains("法術迸發充能速度") || t.contains("法术迸发充能速度")) && t.contains("使用技能時") {
            if let Some(pos) = t.find("使用技能時") {
                if pos > 0 {
                    let left = t[..pos].trim();
                    let right = t[pos..].trim();
                    if !left.is_empty() && !right.is_empty() {
                        out.push(left.to_string());
                        out.push(right.to_string());
                        continue;
                    }
                }
            }
        }
        // 6. 黏連的雙段詞條（例如「+6% 攻擊與施法速度+6% 召喚物攻擊與施法速度」、「...技能等級額外 +21% 元素傷害」）
        if let Some(pos) = t.find("技能等級額外") {
            let split_at = pos + "技能等級".len();
            let left = t[..split_at].trim();
            let right = t[split_at..].trim();
            if !left.is_empty() && !right.is_empty() {
                out.push(left.to_string());
                out.push(right.to_string());
                continue;
            }
        }
        if let Some(pos) = t.find('+').and_then(|first| {
            t[first + 1..].find('+').map(|rel| first + 1 + rel)
        }) {
            let right = &t[pos..];
            if right.contains("召喚物") || right.contains("召唤物") {
                let mut left = t[..pos].trim();
                let mut right_str = right.trim().to_string();
                for kw in ["額外", "额外"] {
                    if let Some(stripped) = left.strip_suffix(kw) {
                        left = stripped.trim_end();
                        right_str = format!("{} {}", kw, right_str);
                        break;
                    }
                }
                if !left.is_empty() {
                    out.push(left.to_string());
                    out.push(right_str);
                    continue;
                }
            }
        }
        out.push(t.to_string());
        }
    }
    out
}

pub fn parse_affix_block(text: &str, confidence: f32, threshold: f32) -> Vec<ParsedAffix> {
    expand_affix_lines(text)
        .into_iter()
        .map(|l| parse_affix_line(&l, confidence, threshold))
        .collect()
}
