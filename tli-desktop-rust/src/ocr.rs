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

fn compile_rules() -> Vec<PatternRule> {
    vec![
        PatternRule {
            stat_id: "flat_damage",
            bucket: DamageBucket::FlatDamage,
            regex: Regex::new(
                r"(?i)(?:附加\s*(\d+(?:\.\d+)?)\s*[-~到至]\s*(\d+(?:\.\d+)?)\s*[點点]?(?:火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素)?[傷伤]害|Adds\s*(\d+(?:\.\d+)?)\s*(?:to|-)\s*(\d+(?:\.\d+)?)\s*(?:Fire|Cold|Lightning|Physical|Erosion|Elemental)?\s*Damage)"
            ).unwrap(),
        },
        PatternRule {
            stat_id: "damage_taken",
            bucket: DamageBucket::DamageTaken,
            regex: Regex::new(
                r"(?i)(?:[敵敌]人承受\s*[額额]?外?\s*\+?(\d+(?:\.\d+)?)%\s*(?:火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素)?[傷伤]害|承受[傷伤]害\s*\+?(\d+(?:\.\d+)?)%|Enemies\s*take\s*\+?(\d+(?:\.\d+)?)%\s*(?:increased|additional)?\s*Damage)"
            ).unwrap(),
        },
        PatternRule {
            stat_id: "double_damage_chance",
            bucket: DamageBucket::DoubleDamageChance,
            regex: Regex::new(
                r"(?i)(?:\+?(\d+(?:\.\d+)?)%\s*[雙双]倍[傷伤]害[機机]率|\+?(\d+(?:\.\d+)?)%\s*chance\s*to\s*deal\s*Double\s*Damage)"
            ).unwrap(),
        },
        PatternRule {
            stat_id: "more_speed",
            bucket: DamageBucket::MoreSpeed,
            regex: Regex::new(
                r"(?i)(?:[額额]外\s*\+?(\d+(?:\.\d+)?)%\s*(?:[攻进][擊击][與与]施法速度|[攻进][擊击]速度|施法速度)|\+?(\d+(?:\.\d+)?)%\s*additional\s*(?:Attack and Cast Speed|Attack Speed|Cast Speed))"
            ).unwrap(),
        },
        PatternRule {
            stat_id: "more_damage",
            bucket: DamageBucket::MoreDamage,
            regex: Regex::new(
                r"(?i)(?:[額额]外\s*\+?(\d+(?:\.\d+)?)%\s*(?:火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素|法[術术]|[攻进][擊击])?[傷伤]害|\+?(\d+(?:\.\d+)?)%\s*additional\s*(?:Fire|Cold|Lightning|Physical|Erosion|Elemental|Spell|Attack)?\s*Damage)"
            ).unwrap(),
        },
        PatternRule {
            stat_id: "crit_rating",
            bucket: DamageBucket::CritRating,
            regex: Regex::new(
                r"(?i)(?:\+?(\d+(?:\.\d+)?)%\s*(?:[攻进][擊击]|法[術术])?暴[擊击]值|\+?(\d+(?:\.\d+)?)%\s*(?:Attack|Spell)?\s*Critical Strike Rating)"
            ).unwrap(),
        },
        PatternRule {
            stat_id: "crit_damage",
            bucket: DamageBucket::CritDamage,
            regex: Regex::new(
                r"(?i)(?:\+?(\d+(?:\.\d+)?)%\s*(?:[攻进][擊击]|法[術术])?暴[擊击][傷伤]害|\+?(\d+(?:\.\d+)?)%\s*(?:Attack|Spell)?\s*Critical Strike Damage)"
            ).unwrap(),
        },
        PatternRule {
            stat_id: "attack_cast_speed",
            bucket: DamageBucket::AttackCastSpeed,
            regex: Regex::new(
                r"(?i)(?:\+?(\d+(?:\.\d+)?)%\s*(?:[攻进][擊击][與与]施法速度|[攻进][擊击]速度|施法速度)|\+?(\d+(?:\.\d+)?)%\s*(?:Attack and Cast Speed|Attack Speed|Cast Speed))"
            ).unwrap(),
        },
        PatternRule {
            stat_id: "penetration",
            bucket: DamageBucket::Penetration,
            regex: Regex::new(
                r"(?i)(?:(?:火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])?抗性穿透\s*\+?(\d+(?:\.\d+)?)%|\+?(\d+(?:\.\d+)?)%\s*(?:火焰|冰冷|[閃闪][電电]|元素|腐[蝕蚀])?抗性穿透|\+?(\d+(?:\.\d+)?)%\s*(?:Fire|Cold|Lightning|Elemental|Erosion)?\s*Penetration)"
            ).unwrap(),
        },
        PatternRule {
            stat_id: "increased_damage",
            bucket: DamageBucket::IncreasedDamage,
            regex: Regex::new(
                r"(?i)(?:\+?(\d+(?:\.\d+)?)%\s*(?:火焰|冰冷|[閃闪][電电]|物理|腐[蝕蚀]|元素|法[術术]|[攻进][擊击])?[傷伤]害|\+?(\d+(?:\.\d+)?)%\s*(?:increased\s*)?(?:Fire|Cold|Lightning|Physical|Erosion|Elemental|Spell|Attack)?\s*Damage)"
            ).unwrap(),
        },
    ]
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
        if let Some(caps) = rule.regex.captures(text) {
            let values: Vec<f64> = caps
                .iter()
                .skip(1)
                .flatten()
                .filter_map(|m| m.as_str().parse::<f64>().ok())
                .collect();

            let is_verified = confidence >= threshold && !values.is_empty();
            return ParsedAffix {
                raw_text: text.to_string(),
                stat_id: Some(rule.stat_id.to_string()),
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
