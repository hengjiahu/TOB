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

    // 技能型態作用域
    if text.contains("法術") || text.contains("法术") || text.to_ascii_lowercase().contains("spell") {
        parts.push("spell");
    } else if text.contains("攻擊") || text.contains("攻击") || text.to_ascii_lowercase().contains("attack") {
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
    if text.contains("召喚物") || text.contains("召唤物") || text.to_ascii_lowercase().contains("minion") {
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
    if text.contains("物理") || lower.contains("physical") {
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
        // 1. 傷害轉化（必須在一般傷害加成之前攔截）
        PatternRule {
            stat_id: "damage_conversion",
            bucket: DamageBucket::DamageConversion,
            regex: Regex::new(
                r"(?i)(\d+(?:\.\d+)?)%\s*(?:的)?(?:物理|火焰|冰冷|[閃闪][電电]|腐[蝕蚀])[傷伤]害[轉转]化[為为](?:物理|火焰|冰冷|[閃闪][電电]|腐[蝕蚀])[傷伤]害"
            ).unwrap(),
        },
        // 2. 額外獲得屬性傷害（Gain as Extra，例如「附加 20% 物理傷害的火焰傷害」或「獲得等同於 20% 物理傷害的火焰傷害」）
        PatternRule {
            stat_id: "gain_as_extra",
            bucket: DamageBucket::GainAsExtra,
            regex: Regex::new(
                r"(?i)(?:附加|[獲获]得等同[於于]|造成[額额]外)\s*\+?(\d+(?:\.\d+)?)%\s*(?:物理|火焰|冰冷|[閃闪][電电]|元素)[傷伤]害的(?:火焰|冰冷|[閃闪][電电]|腐[蝕蚀]|元素)[傷伤]害"
            ).unwrap(),
        },
        // 3. 附加點傷（Flat Damage，支援單值或區間）
        PatternRule {
            stat_id: "flat_damage",
            bucket: DamageBucket::FlatDamage,
            regex: Regex::new(
                r"(?i)(?:(?:[攻进][擊击]|法[術术])?附加\s*(\d+(?:\.\d+)?)\s*[-~到至]\s*(\d+(?:\.\d+)?)\s*[點点]?(?:火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素)?[傷伤]害|Adds\s*(\d+(?:\.\d+)?)\s*(?:to|-)\s*(\d+(?:\.\d+)?)\s*(?:Fire|Cold|Lightning|Physical|Erosion|Elemental)?\s*Damage)"
            ).unwrap(),
        },
        // 4. 敵人承受傷害（Damage Taken — 獨立乘區；嚴格避免誤抓「自身受到的傷害減免」）
        PatternRule {
            stat_id: "damage_taken",
            bucket: DamageBucket::DamageTaken,
            regex: Regex::new(
                r"(?i)(?:[敵敌]人承受\s*[額额]?外?\s*([+-]?\d+(?:\.\d+)?)%\s*(?:火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素|持[續续]|[擊击]中)?[傷伤]害|[敵敌]人受到的(?:火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素)?[傷伤]害\s*[額额]?外?\s*([+-]?\d+(?:\.\d+)?)%|承受[傷伤]害\s*([+-]?\d+(?:\.\d+)?)%|Enemies\s*take\s*([+-]?\d+(?:\.\d+)?)%\s*(?:increased|additional)?\s*Damage)"
            ).unwrap(),
        },
        // 5. 防禦減傷（必須在傷害規則前攔截，避免「傷害減免」被當成增傷）
        PatternRule {
            stat_id: "damage_mitigation",
            bucket: DamageBucket::DamageMitigation,
            regex: Regex::new(
                r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*(?:全域|全局|物理|元素|[擊击]中|持[續续]|受到的)?[傷伤]害[減减]免|(?:全域|全局|物理|元素|[擊击]中|持[續续])[傷伤]害[減减]免\s*([+-]?\d+(?:\.\d+)?)%|受到的(?:物理|元素|火焰|冰冷|[閃闪][電电]|腐[蝕蚀])?[傷伤]害\s*[額额]?外?\s*-(\d+(?:\.\d+)?)%)"
            ).unwrap(),
        },
        // 6. 雙倍傷害機率
        PatternRule {
            stat_id: "double_damage_chance",
            bucket: DamageBucket::DoubleDamageChance,
            regex: Regex::new(
                r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*[雙双]倍[傷伤]害[機机幾几]率|([+-]?\d+(?:\.\d+)?)%\s*chance\s*to\s*deal\s*Double\s*Damage)"
            ).unwrap(),
        },
        // 7. 額外攻/施速（More Speed — 疊乘）
        PatternRule {
            stat_id: "more_speed",
            bucket: DamageBucket::MoreSpeed,
            regex: Regex::new(
                r"(?i)(?:[額额]外\s*([+-]?\d+(?:\.\d+)?)%\s*(?:[攻进][擊击][與与]施法速度|[攻进][擊击]速度|施法速度)|([+-]?\d+(?:\.\d+)?)%\s*additional\s*(?:Attack and Cast Speed|Attack Speed|Cast Speed))"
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
                r"(?i)(?:[額额]外(?:造成)?\s*([+-]?\d+(?:\.\d+)?)%\s*(?:火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素|法[術术]|[攻进][擊击]|近[戰战]|[遠远]程|投射物|[範范][圍围]|持[續续]|[擊击]中|[異异]常|召喚物|召唤物|[該该]技能)*[傷伤]害|([+-]?\d+(?:\.\d+)?)%\s*[額额]外(?:火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素|法[術术]|[攻进][擊击]|近[戰战]|投射物|[範范][圍围]|持[續续]|[擊击]中)?[傷伤]害|([+-]?\d+(?:\.\d+)?)%\s*additional\s*(?:Fire|Cold|Lightning|Physical|Erosion|Elemental|Spell|Attack|Melee|Projectile|Area)?\s*Damage)"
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
                r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*(?:[攻进][擊击][與与]施法速度|[攻进][擊击]速度|施法速度)|([+-]?\d+(?:\.\d+)?)%\s*(?:Attack and Cast Speed|Attack Speed|Cast Speed))"
            ).unwrap(),
        },
        // 14. 抗性穿透 & 護甲減傷穿透
        PatternRule {
            stat_id: "penetration",
            bucket: DamageBucket::Penetration,
            regex: Regex::new(
                r"(?i)(?:(?:火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀]|侵[蝕蚀])?(?:抗性穿透|穿透)\s*([+-]?\d+(?:\.\d+)?)%|([+-]?\d+(?:\.\d+)?)%\s*(?:火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀]|侵[蝕蚀])?(?:抗性穿透|穿透)|(?:[護护]甲[減减][傷伤]穿透)\s*([+-]?\d+(?:\.\d+)?)%|([+-]?\d+(?:\.\d+)?)%\s*[護护]甲[減减][傷伤]穿透|([+-]?\d+(?:\.\d+)?)%\s*(?:Fire|Cold|Lightning|Elemental|Erosion|Armor)?\s*Penetration)"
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
                r"(?i)([+-]?\d+(?:\.\d+)?)%\s*(?:火焰|冰冷|[閃闪][電电]|腐[蝕蚀]|侵[蝕蚀]|元素|全部|所有)?抗性上限"
            ).unwrap(),
        },
        // 18. 元素/腐蝕抗性
        PatternRule {
            stat_id: "resistance",
            bucket: DamageBucket::Resistance,
            regex: Regex::new(
                r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*(?:火焰|冰冷|[閃闪][電电]|腐[蝕蚀]|侵[蝕蚀]|元素|全部|所有)抗性|(?:火焰|冰冷|[閃闪][電电]|腐[蝕蚀]|侵[蝕蚀]|元素|全部|所有)抗性\s*([+-]?\d+(?:\.\d+)?)%)"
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
        // 20. 護盾（More / Inc / Flat）
        PatternRule {
            stat_id: "es_more",
            bucket: DamageBucket::EnergyShieldMore,
            regex: Regex::new(r"(?i)[額额]外\s*([+-]?\d+(?:\.\d+)?)%\s*(?:最大)?[護护]盾").unwrap(),
        },
        PatternRule {
            stat_id: "es_inc",
            bucket: DamageBucket::EnergyShieldInc,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*(?:最大)?[護护]盾").unwrap(),
        },
        PatternRule {
            stat_id: "es_flat",
            bucket: DamageBucket::EnergyShieldFlat,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)\s*(?:[點点])?(?:最大)?[護护]盾").unwrap(),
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
        // 22. 護甲值（More / Inc / Flat）
        PatternRule {
            stat_id: "armor_more",
            bucket: DamageBucket::ArmorMore,
            regex: Regex::new(r"(?i)[額额]外\s*([+-]?\d+(?:\.\d+)?)%\s*[護护]甲值?").unwrap(),
        },
        PatternRule {
            stat_id: "armor_inc",
            bucket: DamageBucket::ArmorInc,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*[護护]甲值?").unwrap(),
        },
        PatternRule {
            stat_id: "armor_flat",
            bucket: DamageBucket::ArmorFlat,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)\s*(?:[點点])?[護护]甲值?").unwrap(),
        },
        // 23. 閃避值（More / Inc / Flat）
        PatternRule {
            stat_id: "evasion_more",
            bucket: DamageBucket::EvasionMore,
            regex: Regex::new(r"(?i)[額额]外\s*([+-]?\d+(?:\.\d+)?)%\s*[閃闪]避值?").unwrap(),
        },
        PatternRule {
            stat_id: "evasion_inc",
            bucket: DamageBucket::EvasionInc,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*[閃闪]避值?").unwrap(),
        },
        PatternRule {
            stat_id: "evasion_flat",
            bucket: DamageBucket::EvasionFlat,
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)\s*(?:[點点])?[閃闪]避值?").unwrap(),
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
            regex: Regex::new(r"(?i)(?:([+-]?\d+)\s*(?:個|个)?投射物[數数]量|投射物[數数]量\s*([+-]?\d+))").unwrap(),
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
            regex: Regex::new(r"(?i)([+-]?\d+(?:\.\d+)?)%\s*收割(?:冷[卻却])?回[復复]速度").unwrap(),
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
        // 26. 非額外百分比傷害加成（Increased Damage — 嚴格加算 Inc！）
        // 必須放在最後，且 parse_affix_line 會額外防護避免「額外 / 受到 / 減免 / 反射 / 轉化」被誤判
        PatternRule {
            stat_id: "increased_damage",
            bucket: DamageBucket::IncreasedDamage,
            regex: Regex::new(
                r"(?i)(?:([+-]?\d+(?:\.\d+)?)%\s*(?:火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素|法[術术]|[攻进][擊击]|近[戰战]|[遠远]程|投射物|[範范][圍围]|持[續续]|[擊击]中|[異异]常|召喚物|召唤物|技能)*[傷伤]害|([+-]?\d+(?:\.\d+)?)%\s*(?:increased\s*)?(?:Fire|Cold|Lightning|Physical|Erosion|Elemental|Spell|Attack|Melee|Projectile|Area)?\s*Damage)"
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
            let has_atk = text.contains("攻擊") || text.contains("攻击") || text.to_ascii_lowercase().contains("attack");
            let has_cast = text.contains("施法") || text.to_ascii_lowercase().contains("cast");
            if has_atk && !has_cast {
                format!("{}_attack", base_id)
            } else if has_cast && !has_atk {
                format!("{}_cast", base_id)
            } else {
                base_id.to_string()
            }
        }
        DamageBucket::Penetration => {
            if text.contains("護甲") || text.contains("护甲") || text.to_ascii_lowercase().contains("armor") {
                "pen_armor".to_string()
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
        DamageBucket::DamageConversion | DamageBucket::GainAsExtra => {
            // 擷取來源與目標元素，例如 conv_phys_to_fire / gain_phys_to_fire
            let prefix = if bucket == DamageBucket::DamageConversion { "conv" } else { "gain" };
            let split_kw = if text.contains("轉化為") {
                "轉化為"
            } else if text.contains("转化为") {
                "转化为"
            } else if text.contains("傷害的") {
                "傷害的"
            } else {
                "伤害的"
            };
            if let Some((lhs, rhs)) = text.split_once(split_kw) {
                format!("{}_{}_to_{}", prefix, classify_element_tag(lhs), classify_element_tag(rhs))
            } else {
                base_id.to_string()
            }
        }
        _ => base_id.to_string(),
    }
}

pub fn parse_affix_line(raw_text: &str, confidence: f32, threshold: f32) -> ParsedAffix {
    let text = raw_text.trim();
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

        if let Some(caps) = rule.regex.captures(text) {
            let values: Vec<f64> = caps
                .iter()
                .skip(1)
                .flatten()
                .filter_map(|m| m.as_str().parse::<f64>().ok())
                .collect();

            let is_verified = confidence >= threshold && !values.is_empty();
            let refined_id = refine_stat_id(rule.stat_id, rule.bucket, text);
            return ParsedAffix {
                raw_text: text.to_string(),
                stat_id: Some(refined_id),
                bucket: rule.bucket,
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

pub fn parse_affix_block(text: &str, confidence: f32, threshold: f32) -> Vec<ParsedAffix> {
    text.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .map(|l| parse_affix_line(l, confidence, threshold))
        .collect()
}
