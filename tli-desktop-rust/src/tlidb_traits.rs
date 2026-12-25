#[derive(Debug, Clone)]
pub struct TraitNodeEntry {
    pub name: &'static str,
    pub desc: &'static str,
    pub calc_mod_text: &'static str,
    pub icon_url: &'static str,
}

#[derive(Debug, Clone)]
pub struct HeroTraitSpec {
    pub hero_name: &'static str,
    pub trait_name: &'static str,
    pub lv1: TraitNodeEntry,
    pub lv45: &'static [TraitNodeEntry],
    pub lv60: &'static [TraitNodeEntry],
    pub lv75: &'static [TraitNodeEntry],
}

impl HeroTraitSpec {
    pub fn tier_nodes(&self, tier_idx: usize) -> &'static [TraitNodeEntry] {
        match tier_idx {
            0 => self.lv45,
            1 => self.lv60,
            2 => self.lv75,
            _ => &[],
        }
    }
}

pub const HERO_TRAIT_SPECS: &[HeroTraitSpec] = &[
    HeroTraitSpec {
        hero_name: "狂人 雷恩",
        trait_name: "怒火",
        lv1: TraitNodeEntry { name: "怒火", desc: "未暴氣時使用近戰攻擊生成 10 點怒氣（引導每層 5 點）；每 1 點怒氣額外 +0.22% 傷害、+0.1% 移速；怒氣滿自動暴氣（每秒耗 15 點怒氣，攻擊擊中觸發 0.3 秒冷卻爆裂，每級額外 +3.7% 爆裂傷害；人造月亮：每 10 點怒氣 +1.5% 爆裂冷卻恢復速度）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rehan/YeManRen502.webp" },
        lv45: &[
            TraitNodeEntry { name: "義憤填膺", desc: "暴氣時不再自然消耗怒氣，轉而每秒生成 40 點怒氣；觸發爆裂時消耗 4 點怒氣", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rehan/YeManRen301.webp" },
            TraitNodeEntry { name: "怒不可遏", desc: "每擁有 1 點怒氣 +1.1% 暴擊值；爆裂暴擊時生成 3 點怒氣（間隔 0.03 秒）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rehan/YeManRen302.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "顧此失彼", desc: "非爆裂技能額外 -80% 傷害；額外 +110% 爆裂傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rehan/YeManRen501.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "盡情揮發", desc: "對攻擊速度的加成與額外加成的 110% 同樣作用於爆裂冷卻恢復速度", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rehan/YeManRenRagePlus.webp" },
            TraitNodeEntry { name: "暴怒原罪", desc: "額外 +200% 爆裂範圍；每 +2% 技能範圍額外 +1% 爆裂傷害（最多 +90%）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rehan/YeManRen602.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "狂人 雷恩",
        trait_name: "怒影",
        lv1: TraitNodeEntry { name: "怒影", desc: "未暴氣時近戰攻擊生成 10 點怒氣，每 5 點怒氣 +1% 攻速；怒氣滿自動暴氣：+20% 移速、雙倍最大怒氣收益、每秒耗 10 怒氣、近戰消耗 10 怒氣、+45% 技能範圍、額外 +34% 傷害（人造月亮：每 5 點怒氣 +1% 雙倍傷害機率）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rehan/YeManRen1.webp" },
        lv45: &[
            TraitNodeEntry { name: "獻身儀典", desc: "擁有慍怒之靈；暴氣時慍怒之靈常駐自動攻擊、玩家被繳械、-30% 移速、每 0.2 秒受 1% 當前生命間接物理傷害；額外 +40% 慍怒之靈傷害", calc_mod_text: "額外 +40% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rehan/YeManRen505.webp" },
            TraitNodeEntry { name: "盛怒之下", desc: "擁有慍怒之靈；暴氣時使用近戰核心技能召喚慍怒之靈 2 秒（可刷新），額外 -30% 慍怒之靈攻速；暴氣不再自然耗怒且近戰耗怒減半，玩家自身額外 +68% 傷害", calc_mod_text: "額外 +68% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rehan/YeManRen605.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "歇斯底里", desc: "每受相當於 3% 最大生命與護盾之和傷害或每消耗 3% 最大生命生成 1 點怒氣；每 1% 已損生命額外 +0.7% 攻擊傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rehan/YeManRenHatred.webp" },
            TraitNodeEntry { name: "孕育揮發", desc: "慍怒之靈使用技能時額外獲得 13 點怒氣，造成雙倍傷害時翻倍（間隔 0.03 秒）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rehan/YeManRen504.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "分裂之形", desc: "生命返還不再需要擊中；額外 +5% 最大生命；每 40 最大生命 +2% 怒氣獲取", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rehan/YeManRen503.webp" },
            TraitNodeEntry { name: "鬥氣化形", desc: "最近每獲 25 點怒氣額外 +5% 傷害（最多 8 層）；維持暴氣 5 秒後不再被繳械，+40% 怒氣獲取", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rehan/YeManRen506.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "聖槍 卡里諾",
        trait_name: "榮光遊俠",
        lv1: TraitNodeEntry { name: "榮光遊俠", desc: "投射物消耗彈藥，消耗時額外 +63% 投射物傷害；+6 初始彈匣；可點擊特性裝填（基礎 0.6 秒，攻/施速加成最大值 150% 作用於裝填，裝填中 +45% 移速，自動嘗試裝填）（人造月亮：+20% 機率填裝特殊彈藥；+20% 魔術射擊持續時間）", calc_mod_text: "額外 +63% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiangPistol.webp" },
        lv45: &[
            TraitNodeEntry { name: "彈藥專家", desc: "+2 特殊彈藥槽位；+30% 機率裝填特殊彈藥；消耗特殊彈藥額外 +47% 該次投射物傷害，且 50% 機率獲得 4 秒魔術射擊（間隔 8 秒）", calc_mod_text: "額外 +47% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiangPistolPlus.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "傾瀉", desc: "魔術射擊期間每次使用/觸發投射物消耗所有彈藥；每消耗 1 枚特殊彈藥額外 +17% 傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiang603.webp" },
            TraitNodeEntry { name: "裂風扳機", desc: "攻施速增減的 31% 作用於特殊彈藥裝填機率；特殊彈藥按槽位順序裝填", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiang504.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "永不停歇", desc: "魔術射擊期間每消耗 1 枚特殊彈藥，延長 0.1 秒魔術射擊持續時間", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiang503.webp" },
            TraitNodeEntry { name: "有備無患", desc: "+1 特殊彈藥槽位（可裝投射物專屬華貴/崇高輔助）；消耗特殊彈藥時額外 +35% 該次投射物傷害", calc_mod_text: "額外 +35% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiang604.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "聖槍 卡里諾",
        trait_name: "致命掠影",
        lv1: TraitNodeEntry { name: "致命掠影", desc: "投射物消耗彈藥，消耗時額外 +82% 傷害；+12 初始彈匣、+2 投射物數量；自動裝填（0.6 秒裝 2 枚，施放技能打斷裝填）（人造月亮：核心技能被 1 級散射輔助）", calc_mod_text: "額外 +82% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiang301.webp" },
        lv45: &[
            TraitNodeEntry { name: "銜尾惡蛇", desc: "投射物達最大飛行距離後返回自身並再飛 75% 距離且可再次擊中敵人；額外 -30% 投射物技能傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiangShotgun.webp" },
            TraitNodeEntry { name: "絕境迫近", desc: "-70% 投射物射程；額外 +77% 遠距離攻擊直射投射物傷害；施放投射物技能獲得一層強硬", calc_mod_text: "額外 +77% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiang302.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "掠影彈匣", desc: "每 1% 投射物速度 +4% 裝填速度；每 70% 投射物速度 +1 裝彈數；消耗彈藥時額外 +27% 傷害", calc_mod_text: "額外 +27% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiang501.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "擲地無聲", desc: "投射物可向地面彈射（無法對已擊中敵人再彈射），彈射後射程固定 9 公尺，+1 彈射次數；額外 +55% 投射物技能傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiang601.webp" },
            TraitNodeEntry { name: "向影而生", desc: "擁有偏斜時額外 +56% 投射物傷害；沒有偏斜時額外 -37% 受到的傷害", calc_mod_text: "額外 +56% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiang502.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "聖槍 卡里諾",
        trait_name: "戰火狂徒",
        lv1: TraitNodeEntry { name: "戰火狂徒", desc: "投射物消耗彈藥；+6 初始彈匣、基礎填裝 0.8 秒、+2 投射物數量；每 +1 投射物或 +1 分裂 +3 彈匣容量；額外 +38% 傷害（人造月亮：+50% 升溫效果）", calc_mod_text: "額外 +38% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiang605.webp" },
        lv45: &[
            TraitNodeEntry { name: "焚盡榮光", desc: "允許空彈射擊；有彈藥時每消耗 1 枚獲 1 層升溫，空彈射擊獲過熱；每層升溫額外 +3% 投射物傷害與 0.1 最大偏轉角；過熱持續 10 秒強制填裝並清空層數", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiangMachinegunPlus.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "止戰之息", desc: "初始不再填裝彈藥且立即滿層升溫；進入過熱後一直維持不再強制填裝；額外 +21% 傷害", calc_mod_text: "額外 +21% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiangMachinegun.webp" },
            TraitNodeEntry { name: "極端溫差", desc: "升溫滿層後改為進入紅溫（結束時立即填裝）；擊敗勁敵延長 5 秒紅溫並恢復 3% 最大生命與護盾；額外 +16% 傷害", calc_mod_text: "額外 +16% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiang505.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "狂戰無止", desc: "每 +1% 擊退距離額外 +0.6% 傷害、-0.1 投射物最大偏轉角（最多疊加 100 次）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiang506.webp" },
            TraitNodeEntry { name: "戰火永燃", desc: "升溫額外效果：每層升溫額外 +0.4% 攻擊與施法速度；額外 +21% 傷害", calc_mod_text: "額外 +21% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Carino/NanHuoQiang306.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "貓眼 艾瑞卡",
        trait_name: "疾風追獵",
        lv1: TraitNodeEntry { name: "疾風追獵", desc: "+26% 移速；每移動 1 米獲 1 層追獵；追獵期間連續攻擊計數不中斷；額外 +20% 攻擊傷害（人造月亮：追獵期間標記 +8 米內所有敵人，+30% 標記效果）", calc_mod_text: "額外 +20% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv021.webp" },
        lv45: &[
            TraitNodeEntry { name: "遊興", desc: "移速增減的 36% 同時作用於額外攻擊傷害（最多額外 +54% 攻擊傷害）", calc_mod_text: "額外 +54% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv032.webp" },
            TraitNodeEntry { name: "嬉戲", desc: "核心技能被 10 級連續攻擊輔助；額外 +24% 攻擊速度", calc_mod_text: "額外 +24% 攻擊與施法速度", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv031.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "貓眼視界", desc: "達最大連續攻擊計數時 +1 追獵上限（最多 +3，至失去追獵）；額外 +20% 傷害", calc_mod_text: "額外 +20% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv062.webp" },
            TraitNodeEntry { name: "貓爪無影", desc: "達最大連續攻擊計數後 4 秒內，+55% 連續攻擊傷害額外遞增", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv061.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "貓爪連彈", desc: "達最大連續攻擊計數時獲 1 層追獵；每 3 層追獵 +1 初始連續攻擊計數；額外 +6% 傷害", calc_mod_text: "額外 +6% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv041.webp" },
            TraitNodeEntry { name: "貓貓俯衝", desc: "連續攻擊時每有 +1% 移速，0.36% 機率使該次攻擊造成相當於最大連續攻擊計數的傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv052.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "貓眼 艾瑞卡",
        trait_name: "電光貓影",
        lv1: TraitNodeEntry { name: "電光貓影", desc: "移動或點擊特性後 1 秒內每移 3 米獲 1 層電光（上限 3 層，持續 10 秒）；有電光時對 10 米內最多 3 敵人觸發貓貓靈影（冷卻 0.4 秒），每層電光施加 1 層麻痺；額外 +68% 麻痺效果（人造月亮：近期施加過麻痺則 +15% 移速）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv033.webp" },
        lv45: &[
            TraitNodeEntry { name: "電光閃閃", desc: "+4 電光層數上限；每有 1 層電光 +7% 移動速度", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv064.webp" },
            TraitNodeEntry { name: "電鍍狸紋", desc: "貓貓靈影施加的麻痺持續時間翻倍；額外 +40% 麻痺效果", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv063.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "野性電光", desc: "每有 +1% 移動速度額外 +0.4% 麻痺效果（最多 +120%）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv022.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "貓馳電掣", desc: "每對敵人施加 4 層麻痺：+2% 移速、額外 +3% 傷害、+7% 貓貓靈影範圍（最多疊加 10 層，持續 10 秒）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv042.webp" },
            TraitNodeEntry { name: "蓄電方程", desc: "貓貓靈影改為施加麻痺時觸發（單體 1 秒冷卻）；貓貓靈影施加麻痺時敵人每有 1 層麻痺，額外 +5% 麻痺效果（最多 10 層）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv054.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "貓眼 艾瑞卡",
        trait_name: "尋仇之刺",
        lv1: TraitNodeEntry { name: "尋仇之刺", desc: "施放尋仇獲凌厲；技能範圍加成 100% 作用於尋仇（上限 200%）；被尋仇觸發的技能額外 +25% 攻擊傷害；第三技能欄替換為尋仇（人造月亮：+20% 尋仇範圍；尋仇觸發技能額外 +10% 攻擊傷害）", calc_mod_text: "額外 +25% 傷害 額外 +10% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv301.webp" },
        lv45: &[
            TraitNodeEntry { name: "雙刃齊下", desc: "雙持時不再提供額外攻速，改為額外 +30% 攻擊傷害；雙持不再提供攻擊格擋率，將 50% 生命/護盾退還轉為持續恢復", calc_mod_text: "額外 +30% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv332.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "袖手悠遊", desc: "擁有迅捷時尋仇無冷卻且額外 +20% 攻速；凌厲期間手動核心技能額外 -80% 傷害且核心技能無法被觸媒輔助", calc_mod_text: "額外 +20% 攻擊與施法速度", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv321.webp" },
            TraitNodeEntry { name: "疾影潛蹤", desc: "尋仇替換為無盡尋仇（對勁敵尋仇觸發技能額外 +90% 傷害）；額外 +333% 凌厲持續時間、+99% 凌厲效果", calc_mod_text: "額外 +90% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv322.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "貓不可忍", desc: "雙持同類武器 +150 攻擊暴擊值，異類武器暴擊額外 +20% 攻擊傷害；每 2% 有效暴擊率 1% 機率額外觸發 1 次核心近戰；每 0.6% 溢出暴擊率 1% 機率使觸發技能額外 +100% 攻擊傷害", calc_mod_text: "額外 +20% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv331.webp" },
            TraitNodeEntry { name: "命懸一線", desc: "凌厲額外基礎效果：5 米內距離敵人越近受傷害越高（2 米處至多額外 +5%）；每層靈動祝福 +40% 凌厲效果（上限 10 層）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Erika/UI_MaoNv311.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "逃脫者 賓",
        trait_name: "爆破新星",
        lv1: TraitNodeEntry { name: "爆破新星", desc: "+2 投射物；非引導非哨衛核心攻擊投射物改為投擲 2 枚炸彈（1 秒後引爆向四周發射投射物，上限 10 枚，基礎投擲 1 次/秒，攻速 100% 作用於投擲速度）；額外 +20% 炸彈傷害（人造月亮：炸彈 10 米內敵人持續癱瘓與減速）", calc_mod_text: "額外 +20% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bing031.webp" },
        lv45: &[
            TraitNodeEntry { name: "火力覆蓋", desc: "+50% 投射物尺寸、-30% 移速；移動時額外 -27% 炸彈投擲速度；無法使用核心技能，自動向周圍敵人投擲炸彈", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bing021.webp" },
            TraitNodeEntry { name: "危險逃亡", desc: "最近每投擲 1 枚炸彈額外 +3% 炸彈傷害（上限 27%）；投擲炸彈時恢復 14% 最大生命與護盾（間隔 2 秒）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bing032.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "爆風彈襲", desc: "炸彈落地後立即爆炸；投擲炸彈時 40% 機率 +2 炸彈數量", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bing041.webp" },
            TraitNodeEntry { name: "虛實投遞", desc: "炸彈未達上限不再自動爆炸；引爆時場上每有 1 個炸彈額外 +6% 傷害（最多 +60%）；開始/停止移動時引爆所有已落地炸彈", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bing052.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "輻射效應", desc: "額外 +40% 炸彈投擲速度；炸彈引爆時發射的投射物不再向四周發射", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bing061.webp" },
            TraitNodeEntry { name: "狂暴獵犬", desc: "炸彈引爆時對周圍 10 米內敵人額外 +55% 傷害", calc_mod_text: "額外 +55% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bing062.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "逃脫者 賓",
        trait_name: "創想鬼才",
        lv1: TraitNodeEntry { name: "創想鬼才", desc: "法術迸發上限 +1；獲得雙靈感機（奇思素每秒恢復 20 點、滿 100 造法傷施放奇思爆破並施加奇思訊號；妙想素滿 100 點擊特性施放妙想超載）；除基礎外每階可額外多選 1 個特性點；額外 +20% 法術傷害（人造月亮：+1 非基礎英雄特性等級）", calc_mod_text: "法術迸發上限 +1\n額外 +20% 法術傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bin201.webp" },
        lv45: &[
            TraitNodeEntry { name: "靈感狂潮", desc: "啟動法術迸發立即恢復 5 點奇思素，每消耗 2 層充能額外恢復 6 點（間隔 1 秒）；法術迸發釋放技能額外 +30% 擊中傷害；進關卡或復活恢復 80 點妙想素", calc_mod_text: "法術迸發釋放的技能額外 +30% 擊中傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bin211.webp" },
            TraitNodeEntry { name: "超音速協議", desc: "施放妙想超載時 +80% 移動速度（4 秒內衰減至 0）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bin212.webp" },
            TraitNodeEntry { name: "超防護模組", desc: "施放妙想超載時額外 -60% 受到的傷害（持續 1 秒）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bin213.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "思維領域", desc: "奇思爆破生成能量場，停留每 0.5 秒獲得 1 層奇思（上限 7 層）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bin221.webp" },
            TraitNodeEntry { name: "危機創造", desc: "奇思爆破擊中自己時失去 10% 最大生命與護盾；奇思訊號效果提升為額外 +80% 承受法術傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bin222.webp" },
            TraitNodeEntry { name: "妙手巧得定律", desc: "妙想超載有 40% 機率不消耗妙想素", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bin223.webp" },
            TraitNodeEntry { name: "妙想熵增法則", desc: "每層法術迸發上限 +17% 妙想素恢復量", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bin224.webp" },
            TraitNodeEntry { name: "妙想自動程式", desc: "妙想素達到 100 時自動觸發妙想超載；+10% 奇思素恢復速度", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bin225.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "思想風暴", desc: "奇思爆破 1 秒延遲後額外能量爆炸，淘汰 12 公尺內低於 21% 生命敵人；每擊敗受奇思訊號敵人額外恢復 7 點奇思素", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bin231.webp" },
            TraitNodeEntry { name: "靈光躍遷", desc: "施放核心技能有 30% 機率觸發奇思爆破且不消耗奇思素（間隔 2.5 秒）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bin232.webp" },
            TraitNodeEntry { name: "多元耦合方程式", desc: "每受到 2 個激發或防護技能影響 +1 法術迸發上限（上限 2 層）；+45% 激發和防護技能持續時間", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bin233.webp" },
            TraitNodeEntry { name: "超載共鳴猜想", desc: "釋放妙想超載時獲得增益：額外 +31% 法術迸發充能速度（持續 10 秒）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bin234.webp" },
            TraitNodeEntry { name: "應急靈感投遞", desc: "施放妙想過載時召喚 3 個應急靈感機（技能施放間隔 0.5 秒）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Bing/UI_Bin235.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "冰燄 吉瑪",
        trait_name: "歡愉之焰",
        lv1: TraitNodeEntry { name: "歡愉之焰", desc: "點擊特性釋放跟隨自身的煉獄（半徑 8 米、持續 5 秒、冷卻 8 秒；不在煉獄內且 15 米內有敵時自動施放）；煉獄內敵人額外 +76% 受到的傷害（人造月亮：30% 冰冷與閃電受擊傷害轉為火焰傷害）", calc_mod_text: "敵人承受 +76% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRenFire.webp" },
        lv45: &[
            TraitNodeEntry { name: "絕望迴響", desc: "+1 煉獄充能上限；+2 秒煉獄持續時間；+100% 煉獄技能範圍", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRen302.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "無盡極刑", desc: "淘汰煉獄內生命低於 10% 的敵人；擊敗煉獄內敵人時恢復 2% 最大生命與護盾", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRen601.webp" },
            TraitNodeEntry { name: "獄火沉淪", desc: "煉獄每持續 1 秒額外 +10% 傷害與召喚物傷害（直至失去或重放煉獄）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRen301.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "極樂狂宴", desc: "周圍 1 米內敵人額外 -30% 受到的傷害；煉獄範圍敵人受 40 級熾熱詛咒；+1 額外詛咒上限", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRen501.webp" },
            TraitNodeEntry { name: "裙下之臣", desc: "20% 自身受到物理傷害轉為火焰傷害；煉獄內敵人 100% 所受物理傷害轉為火焰傷害、額外 +50% 受到的傷害、額外 +30% 火焰傷害", calc_mod_text: "20% 受到的物理傷害轉化為火焰傷害\n敵人承受 +50% 傷害\n額外 +30% 火焰傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRen502.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "冰燄 吉瑪",
        trait_name: "冰結之心",
        lv1: TraitNodeEntry { name: "冰結之心", desc: "造成冰冷傷害時在敵人位置觸發冰霜脈衝（間隔 4 秒），擊中施加冰結並使你和召喚物額外 +44% 冰冷傷害 6 秒（人造月亮：+10 冰結值上限；額外 +50% 冰霜脈衝技能範圍）", calc_mod_text: "額外 +44% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRenIce.webp" },
        lv45: &[
            TraitNodeEntry { name: "雪上加霜", desc: "冰結值可突破最大上限最高 200 點；+80% 冰結效果；你和召喚物額外 +10% 冰冷傷害", calc_mod_text: "額外 +10% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRen607.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "寒夜凝冰", desc: "敵人獲得凝冰；+100% 凝冰效果", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRen303.webp" },
            TraitNodeEntry { name: "霜染舞步", desc: "-2 秒冰霜脈衝間隔；敵人最近每被冰霜脈衝擊中 1 次額外 +18% 所受冰冷傷害 8 秒（最多 4 層）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRen304.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "苦寒浸染", desc: "敵人被冰霜脈衝擊中時 -45% 冰冷抗性 6 秒；額外 +100% 冰霜脈衝技能範圍", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRen604.webp" },
            TraitNodeEntry { name: "冰花盛放", desc: "造成冰結時在目標處額外施放一次冰霜脈衝（同目標間隔 2 秒）；+75 冰結值上限", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRen603.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "冰燄 吉瑪",
        trait_name: "冰火融合",
        lv1: TraitNodeEntry { name: "冰火融合", desc: "累計釋放 5 次火焰或冰冷技能進入冰火暴走 5 秒（冷卻 10 秒），期間額外 +33% 火焰與冰冷傷害（人造月亮：額外 +100% 冰火暴走冷卻恢復速度）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRen1.webp" },
        lv45: &[
            TraitNodeEntry { name: "冰火相擁", desc: "最近造成過火焰傷害額外 +22% 冰冷傷害；造成過冰冷傷害額外 +22% 火焰傷害；+10% 火焰與冰冷抗性", calc_mod_text: "額外 +22% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRenDual.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "躁動冰火", desc: "冰火暴走時 +24% 元素穿透、+20% 移速；+60% 冰火暴走冷卻恢復速度", calc_mod_text: "+24% 元素抗性穿透", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRen306.webp" },
            TraitNodeEntry { name: "冰火輝映", desc: "-50% 冰火暴走持續時間；進入時每秒恢復 10% 生命魔力（3 秒衰減至 0）；失去時額外 +100% 火焰與冰冷傷害（3 秒衰減至 0）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRenDualPlus.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "刺骨灼心", desc: "附加冰冷傷害 54% 的火焰傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRen505.webp" },
            TraitNodeEntry { name: "焚冰繼火", desc: "99% 冰冷傷害轉化為火焰傷害；被冰結敵人火焰抗性固定為 -5%", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Gemma/BingHuoRen506.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "神諭者 希雅",
        trait_name: "眾神之偉智",
        lv1: TraitNodeEntry { name: "眾神之偉智", desc: "每 2 秒依序獲聚能-靈動-堅韌祝福；神賜消耗所有聚能祝福（冷卻 15 秒，滿層自動觸發），消耗滿層時額外 +52% 傷害 10 秒（人造月亮：神賜每耗 1 層聚能 +10% 技能範圍、持續 +10 秒，最多 5 層）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv011.webp" },
        lv45: &[
            TraitNodeEntry { name: "真知預言", desc: "每分配一個傳奇中型天賦額外 +3% 傷害（上限 20 個）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv021.webp" },
            TraitNodeEntry { name: "公正預言", desc: "對靈動或堅韌祝福上限加成的最大值同樣作用於聚能祝福上限；額外 -5% 神賜冷卻恢復速度", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv052.webp" },
            TraitNodeEntry { name: "輪迴預言", desc: "額外 +50% 神賜冷卻恢復速度；神賜每消耗 1 層聚能祝福額外 +11% 傷害 10 秒（最多 5 層）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv032.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "啟示預言", desc: "同時擁有三種祝福時額外 +24% 傷害；替換第 4 塊天賦板（巨力/知識/狩獵）部分天賦與祝福相關", calc_mod_text: "額外 +24% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv062.webp" },
            TraitNodeEntry { name: "庇護預言", desc: "堅韌等於聚能層數時，每層堅韌額外 +5% 防禦值", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv031.webp" },
            TraitNodeEntry { name: "懲戒預言", desc: "靈動等於聚能層數時傷害幸運，且每層靈動額外 +5% 最大傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv041.webp" },
            TraitNodeEntry { name: "告別預言", desc: "神賜每消耗 1 層聚能祝福 +8% 雙倍傷害機率 10 秒（最多 8 次）；每 1% 溢出雙倍機率有 1% 機率造成四倍傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv051.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "無瑕預言", desc: "神賜獲得的增益可以額外疊加 1 次；+25% 技能效果持續時間", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv061.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "神諭者 希雅",
        trait_name: "眾神之化身",
        lv1: TraitNodeEntry { name: "眾神之化身", desc: "每 2 秒獲聚能-靈動-堅韌祝福；釋放神域持續 8 秒冷卻 8 秒（每層祝福額外 +6% 傷害，上限 8 層）；神域外堅韌與其上限轉靈動；神域內靈動與其上限轉堅韌（人造月亮：每層堅韌或靈動額外 +1% 傷害，上限 15%）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv022.webp" },
        lv45: &[
            TraitNodeEntry { name: "神權穩固", desc: "每 +1 任意祝福上限額外 +16% 神域範圍（上限 6 層）；每 0.4 秒預備神域（優先近敵）；至少 6 層堅韌額外 +38% 傷害（達 10 層改為每層對低血敵人額外 +11% 傷害，上限 17 層）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv033.webp" },
            TraitNodeEntry { name: "神性空靈", desc: "每 +1 任意祝福上限額外 -16% 神域範圍（上限 6 層）；每 8 秒預備神域（優先遠敵）；至少 6 層靈動額外 +34% 攻施速（達 10 層改為低血時每層額外 +4% 傷害，上限 17 層）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv033.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "神力流轉", desc: "神域外每層祝福額外 +0.75% 攻施速（上限 15%）、額外 +1.7% 傷害（上限 34%）；神域內每層祝福額外 -1.8% 所受傷害（最多 -38%）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv054.webp" },
            TraitNodeEntry { name: "神域威能", desc: "神域內對神域敵人額外 +45% 傷害；神域外神域持續時 +65% 攻施速、擊敗 +1% 移速（上限 20 層）；神域無敵人時刷新冷卻", calc_mod_text: "額外 +45% 傷害 +65% 攻擊與施法速度", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv064.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "化身降身", desc: "造成傷害時 6.5 秒內視敵人處於低血（同目標 10 秒冷卻）；對神域內敵人額外 +25% 傷害", calc_mod_text: "額外 +25% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv063.webp" },
            TraitNodeEntry { name: "聖者神行", desc: "神域外每 3% 已損生命額外 +2.3% 傷害、額外 +0.6% 受到的傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv034.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "神諭者 希雅",
        trait_name: "瀆神",
        lv1: TraitNodeEntry { name: "瀆神", desc: "每 2 秒獲祝福；點擊特性（及獲得任意祝福時自動觸發，間隔 0.3 秒）對 15 米內最高稀有度敵人施加 1/3 上限的褻瀆；提高祝福上限詞綴轉為降低上限並每種祝福最多轉 +4 層褻瀆上限；額外 +20% 腐蝕傷害（人造月亮：30% 受擊物理轉腐蝕）", calc_mod_text: "額外 +20% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv301.webp" },
        lv45: &[
            TraitNodeEntry { name: "污穢洗禮", desc: "額外 +25% 腐蝕傷害；褻瀆目標 6 米內敵人被擊敗時 30% 機率對 5 米內造成該敵人最大生命 125% 真實傷害", calc_mod_text: "額外 +25% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv311.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "玷辱孤臣", desc: "褻瀆僅影響勁敵；目標 6 米內無其他敵人時目標獲「棄子」；+30% 腐蝕抗性、+5% 腐蝕抗性上限", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv321.webp" },
            TraitNodeEntry { name: "群賢蒙垢", desc: "褻瀆目標 6 米內最多 2 個勁敵同受褻瀆；擊敗褻瀆目標恢復 9% 最大生命護盾魔力；傷害褻瀆目標時 +60% 攻施速 5 秒", calc_mod_text: "+60% 攻擊與施法速度", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv322.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "墮落之始", desc: "對勁敵首次施加褻瀆時造成 15% 最大生命真實傷害；褻瀆目標有控制類狀態時獲得「如山罪愆」", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv331.webp" },
            TraitNodeEntry { name: "褻瀆已極", desc: "所有祝福上限均為 0 時，提高祝福上限詞綴繼續提高褻瀆上限（最多 25 層）；目標每損 5% 生命額外 +0.4% 所受腐蝕傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Thea/UI_YueNv332.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "時空見證者 尤加",
        trait_name: "時空幻象",
        lv1: TraitNodeEntry { name: "時空幻象", desc: "擁有時空幻象，每 1.5 秒施放你的核心技能（視為自身施法）；點擊特性召回幻象；額外 +20% 法術傷害（人造月亮：你與幻象每次施法 +1.5% 冷卻恢復速度 8 秒，上限 10 層）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_NanFaShi054.webp" },
        lv45: &[
            TraitNodeEntry { name: "我們兩個真棒", desc: "+60% 時空幻象施法頻率；每 +5% 冷卻恢復速度或額外 2.5% 冷卻恢復速度，+13% 幻象施法頻率", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_NanFaShi034.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "快一點快一點", desc: "幻象不再有施法動作，只受施法頻率限制；施法速度加成的 70% 作用於幻象額外傷害（上限 300%）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_NanFaShi053.webp" },
            TraitNodeEntry { name: "去碼頭弄點藍條", desc: "封印 25% 最大魔力，幻象不再受施法頻率限制；每 +4% 幻象施法頻率額外 +1.6% 幻象傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_NanFaShi033.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "我成幻象了", desc: "無法釋放核心技能；+1 時空幻象上限；額外 +11% 時空幻象傷害；-30% 移動速度", calc_mod_text: "額外 +11% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_NanFaShi022.webp" },
            TraitNodeEntry { name: "我沒藍了", desc: "幻象施法消耗你的魔力；最近幻象每次耗魔額外 +10% 你與幻象傷害（最多疊加 10 次）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_NanFaShi063.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "時空見證者 尤加",
        trait_name: "時空流逝",
        lv1: TraitNodeEntry { name: "時空流逝", desc: "點擊特性或造成持續傷害釋放扭曲時空 6 秒（間隔 2 秒），重放會移動並延長 2 秒；記錄期間 50% 持續/收割/結算傷害，移動時施加時空亂流均攤所記錄傷害並清空（人造月亮：額外 +25% 時空亂流持續時間）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/NanFaShiImagePlus.webp" },
        lv45: &[
            TraitNodeEntry { name: "時空加速", desc: "擊敗時減少 1 秒扭曲時空間隔；扭曲時空每存在 1 秒 +11% 記錄的所有傷害（最多 5 層）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/NanFaShi502.webp" },
            TraitNodeEntry { name: "時空劇變", desc: "扭曲時空期間額外 +58% 持續傷害；僅對範圍內勁敵施加時空亂流，無勁敵時不清空記錄", calc_mod_text: "額外 +58% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/NanFaShi301.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "時空切割", desc: "造成持續傷害時獲得一層折磨；扭曲時空期間額外 -24% 受到的傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/NanFaShiImage.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "時空停滯", desc: "額外 -50% 時空亂流持續時間；+100% 扭曲時空記錄的所有傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/NanFaShi601.webp" },
            TraitNodeEntry { name: "時空膨脹", desc: "額外 +98% 扭曲時空與時空亂流持續時間；擁有時空亂流的敵人也視為在扭曲時空中", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/NanFaShi302.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "時空見證者 尤加",
        trait_name: "最終之人",
        lv1: TraitNodeEntry { name: "我即最終之人", desc: "冷卻恢復速度或技能持續時間加成的 180% 作用於發條核心額外傷害（上限 48%）；非核心技能無法糾纏化或法術迸發（人造月亮：每 +1 哨衛上限 +1 糾纏上限並額外 +20% 發條核心傷害；可糾纏核心法術獲發條核心輔助替代第 2 輔助位）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_Nanfashi301.webp" },
        lv45: &[
            TraitNodeEntry { name: "我的掌中之物", desc: "召還的投射物額外 +28% 傷害（時空獨裁者 / 靜滯天穹）", calc_mod_text: "額外 +28% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_Nanfashi313.webp" },
            TraitNodeEntry { name: "我與命運一同降臨", desc: "+28% 冷卻恢復速度（時空征服者 / 至高降臨）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_Nanfashi321.webp" },
            TraitNodeEntry { name: "我與諸我的會晤", desc: "+28% 技能效果持續時間（時空支配者 / 諸我之我, 異時空尤加）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_Nanfashi331.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "我會讓你無處可藏", desc: "靜滯天穹期間額外 -50% 發條核心施速；召還投射物追蹤敵人；每 +1 彈射 +1 最大召還次數（上限 +2）；每 +1 穿透額外 +45% 召還投射物傷害（上限 +180%）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_Nanfashi311.webp" },
            TraitNodeEntry { name: "我將收攏因果之線", desc: "+2 奴役之索最大連結數；當前連結越低於上限，冷卻減少額外提高（最多 +60%）、傳遞傷害額外提高（最多 +500%）；傳遞比例提至 18%", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_Nanfashi322.webp" },
            TraitNodeEntry { name: "我要萬物服從於我", desc: "擊敗或擊中奴役之索勁敵獲 2 層統攝（上限 36 層）；至少 16 層時至高降臨對 15 米敵人施加絕對統治權", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_Nanfashi333.webp" },
            TraitNodeEntry { name: "我即所有時間的尺度", desc: "冷卻恢復加成改為延長諸我之我冷卻；每 +2% 冷卻恢復使諸我之我效果 +8%（上限 +160%）；持續延長以 200% 作用於諸我之我持續時間", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_Nanfashi332.webp" },
            TraitNodeEntry { name: "我何須親自動手", desc: "-30% 移速；諸我之我期間及結束後 4 秒內若 10 米無發條核心自動召喚（間隔 0.1 秒）、擊敗敵人回 3% 生/盾/魔、額外 +27% 發條核心傷害", calc_mod_text: "額外 +27% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_Nanfashi334.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "我看今日不是末日", desc: "靜滯天穹期間所受擊中傷害 70% 延遲 4 秒後僅結算 50%；受致命一擊時發條核心發動時空倒轉（冷卻 16 秒）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_Nanfashi312.webp" },
            TraitNodeEntry { name: "我來收取我的報償", desc: "投射物召還時獲 2 層集權（上限 54 層）；至少 20 層時延長靜滯天穹 1 秒（間隔 0.5 秒）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Youga/UI_Nanfashi314.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "指揮官 莫托",
        trait_name: "號令徵召",
        lv1: TraitNodeEntry { name: "號令徵召", desc: "釋放召喚技能後 4 秒內所有召喚物獲超載（冷卻 12 秒，額外 +60% 傷害）；召喚物擁有超載時額外 +22% 傷害（人造月亮：+30% 超載持續時間；模組化技能冷卻降至 0.1 秒）", calc_mod_text: "額外 +60% 傷害 額外 +22% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Moto/ZhiHuiGuan011.webp" },
        lv45: &[
            TraitNodeEntry { name: "百戰老兵", desc: "額外 +180% 超載持續時間；召喚物有超載時 +20% 攻施速", calc_mod_text: "+20% 攻擊與施法速度", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Moto/ZhiHuiGuan031.webp" },
            TraitNodeEntry { name: "一鼓作氣", desc: "召喚物首次獲得的超載額外 +140% 超載效果", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Moto/ZhiHuiGuan041.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "自主重構", desc: "每 5 點統御值，超載召喚物每秒回 1% 最大生命；超載且非低血召喚物額外 +60% 傷害", calc_mod_text: "額外 +60% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Moto/ZhiHuiGuan061.webp" },
            TraitNodeEntry { name: "過載程式", desc: "智械出生時獲 6 秒超載並在 6 秒後被擊敗；額外 +30% 超載效果", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Moto/ZhiHuiGuan052.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "衝鋒陷陣", desc: "每 5 點統御值 +18% 超載效果（上限 +180%）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Moto/ZhiHuiGuan062.webp" },
            TraitNodeEntry { name: "廣域輻射", desc: "+100% 光環範圍；受光環影響時你與召喚物額外 +10% 攻施速，每受 1 個光環影響額外 +8% 傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Moto/ZhiHuiGuan021.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "指揮官 莫托",
        trait_name: "衝鋒徵召",
        lv1: TraitNodeEntry { name: "衝鋒徵召", desc: "點擊特性進入衝鋒徵召 6 秒（冷卻 6 秒）：+1 一次召喚智械數，所有智械啟動自毀程序 1 秒內衝鋒自爆造成攻擊物理傷害；額外 +44% 自爆傷害（人造月亮：近期拾取機械零件額外 +12% 召喚物傷害；自毀程序 +40% 技能範圍）", calc_mod_text: "額外 +44% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Moto/UI_ZhiHuiGuan22.webp" },
        lv45: &[
            TraitNodeEntry { name: "前仆後繼", desc: "自毀程序 +30% 機率掉落機械零件（自動拾取）；近期每拾取 1 個額外 +5% 召喚物傷害（最多 10 層）；獲 1 個可裝輔助/觸媒的技能槽輔助衝鋒徵召", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Moto/UI_ZhiHuiGuan23.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "捐軀赴難", desc: "智械召喚物每有 40 最大生命和護盾，自毀自爆額外 +1% 傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Moto/UI_ZhiHuiGuan24.webp" },
            TraitNodeEntry { name: "游擊戰術", desc: "+50% 零件拾取半徑；近期每拾 1 個零件額外 +2% 自毀衝鋒速度與額外 +3% 自毀傷害（最多 20 層）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Moto/UI_ZhiHuiGuan26.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "以戰養戰", desc: "每 0.1 秒對 20 米內最近敵人觸發核心召喚技能（無視模組化冷卻）；-30% 移動速度", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Moto/UI_ZhiHuiGuan29.webp" },
            TraitNodeEntry { name: "兵貴神速", desc: "召喚物攻速加成與額外加成的 45% 同樣作用於自毀程序傷害加成與額外加成", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Moto/UI_ZhiHuiGuan28.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "光曜 羅莎",
        trait_name: "聖庭戰車",
        lv1: TraitNodeEntry { name: "聖庭戰車", desc: "+30% 攻擊與法術格擋率；每秒回 4 殺意、格擋回 10 殺意；消耗 15 殺意釋放聖光領域拉入 8 米內敵人，領域內額外 +44% 傷害（人造月亮：每 10 殺意 +2% 聖光領域半徑、+1% 雙格擋率）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rosa/UI_Rosa022.webp" },
        lv45: &[
            TraitNodeEntry { name: "以一敵百", desc: "聖光領域內每有 1 個敵人額外 +10% 傷害（最多 +90%）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rosa/UI_Rosa033.webp" },
            TraitNodeEntry { name: "狂飆突進", desc: "處於或離開聖光領域 8 秒內 +50% 移速；擊敗領域內敵人回 8 殺意", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rosa/UI_Rosa034.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "刀槍不入", desc: "領域內 +15% 格擋比例與上限；每 1% 格擋比例 +2% 殺意恢復量；獲 1 個輔助聖光領域的技能槽", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rosa/UI_Rosa042.webp" },
            TraitNodeEntry { name: "天降神兵", desc: "當前每 1 點殺意對領域敵人額外 +0.58% 傷害、+1% 殺意恢復量；獲 1 個輔助聖光領域的技能槽", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rosa/UI_Rosa064.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "鋌而走險", desc: "可持續引導聖光領域跟隨移動（最多 2 層，不耗殺意），滿層重放並施加卸甲 8 秒；每 1% 格擋比例額外 +2.8% 敵人所受卸甲、-1.2% 自身所受卸甲；-30% 半徑", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rosa/UI_Rosa053.webp" },
            TraitNodeEntry { name: "臨機制變", desc: "聖光領域內格擋時額外 +20% 傷害 10 秒（最多額外 +80%）", calc_mod_text: "額外 +20% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rosa/UI_Rosa054.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "光曜 羅莎",
        trait_name: "無垢之刃",
        lv1: TraitNodeEntry { name: "無垢之刃", desc: "獲秘銀姿態（非引導攻擊獲秘銀值，滿值轉秘銀淨土並每秒耗 30 點）；僅能通過姿態耗魔、僅能通過淨土回魔；法傷加成作用於攻擊傷害；額外 +20% 法術傷害（人造月亮：淨土期間每次秘銀洗禮額外 +2% 攻速 8 秒，上限 4 層疊乘）", calc_mod_text: "額外 +20% 法術傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rosa/UI_Rosa201.webp" },
        lv45: &[
            TraitNodeEntry { name: "純淨施洗", desc: "額外 +20% 最大魔力；淨土內記錄最高稀有度敵人 44% 非引導元素擊中傷害，每 0.5 秒全淨土秘銀洗禮並獲 7 秘銀值，依最高傷害類型施加對應元素滲透", calc_mod_text: "額外 +20% 最大魔力", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rosa/UI_Rosa232.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "滌瑕蕩穢", desc: "淨土期間 25% 傷害優先抵扣魔力；每 1000 最大魔力額外 +4% 元素傷害（最多 +80%）", calc_mod_text: "每擁有 1000 點最大魔力，額外 +4% 元素傷害，最多 +80%", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rosa/UI_Rosa221.webp" },
            TraitNodeEntry { name: "無疆淨土", desc: "每 90 最大魔力 +10% 淨土範圍（最多 +100%）；淨土每有 1 敵人額外 +8% 元素傷害（最多 +80%）；擊敗淨土敵人獲 4 點秘銀值", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rosa/UI_Rosa222.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "竭誠奉聖", desc: "允許姿態外耗魔，每耗 2600 魔力獲 10% 秘銀值；每 1000 最大魔力 +10% 秘銀上限（最多 +400%）；每點秘銀額外 +0.1% 元素傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rosa/UI_Rosa231.webp" },
            TraitNodeEntry { name: "無垢無我", desc: "額外 -30% 淨土魔力恢復；秘銀姿態額外 +25% 元素傷害（淨土期間保留 40% 效果）且額外 +34% 主手武器傷害", calc_mod_text: "額外 +25% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Rosa/UI_Rosa211.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "遺世魔靈 伊瑞斯",
        trait_name: "生長的微風",
        lv1: TraitNodeEntry { name: "生長的微風", desc: "主動魔靈技也視為特性；施放特性對所有魔靈施 4 層潤物（冷卻 5 秒，每層 +30% 該次技能傷害，受激發效果加成；魔靈使用技能有機率消耗層數）；額外 +20% 召喚物傷害（人造月亮：額外施 1 層潤物；主動槽可裝魔靈技）", calc_mod_text: "額外 +20% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Iris/UI_Iris022.webp" },
        lv45: &[
            TraitNodeEntry { name: "很多的朋友", desc: "+1 魔靈最大數量上限；+1 魔靈技能召喚數量上限；魔靈釋放技能 +2% 機率失去 1 層潤物", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Iris/UI_Iris053.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "懷中世界", desc: "每 1% 火/冰/電/腐蝕抗性或 500 護甲，對應魔靈 +1% 強化技能使用機率（上限 +60%）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Iris/UI_Iris033.webp" },
            TraitNodeEntry { name: "化雨微風", desc: "魔靈強化技能機率固定 0%；非終極技不消耗也不受潤物加成；累計獲 10 層潤物獲「怒放」12 秒（每層潤物額外 +14% 終極技能冷卻恢復速度）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Iris/UI_Iris034.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "和風一起奔跑", desc: "基礎特性改為長按引導「乘風」，引導可移動，引導期間額外 +5% 受到的傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Iris/UI_Iris063.webp" },
            TraitNodeEntry { name: "它們一起長大", desc: "總是自動觸發特性生長的微風；魔靈之源效果加成的 60% 作用於魔靈潤物", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Iris/UI_Iris064.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "遺世魔靈 伊瑞斯",
        trait_name: "守望的暖風",
        lv1: TraitNodeEntry { name: "守望的暖風", desc: "主動魔靈技視為特性；釋放特性與魔靈融合進入守望狀態（獲 5 層暖風，非重聚每秒耗 20% 生命並每 1 秒獲 1 層暖風上限 10 層）；額外 +20% 召喚物傷害（人造月亮：每層暖風 +6 生長值；主動槽可裝魔靈技）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Iris/UI_Iris212.webp" },
        lv45: &[
            TraitNodeEntry { name: "同烈風共舞", desc: "被融合魔靈終極技能無冷卻；每次釋放終極技能消耗 6% 最大生命並獲 4 層暖風；額外 -60% 魔靈技能傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Iris/UI_Iris211.webp" },
            TraitNodeEntry { name: "讓清風吹拂", desc: "魔靈 +30% 強化技能使用機率；被融合魔靈放強化技能回 5% 最大生命並 +1 暖風上限（最多 +8 層至重聚）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Iris/UI_Iris201.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "最喜悅的重逢", desc: "+1 魔靈最大上限；守望期間所有魔靈視為被融合；每有 1 魔靈額外 +5% 傷害（疊乘），非重聚 +6% 每秒耗血", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Iris/UI_Iris221.webp" },
            TraitNodeEntry { name: "最溫暖的守望", desc: "被融合魔靈每耗 3.5% 最大生命 +1 暖風上限（最多 +23）；擊敗敵人獲 1 層暖風", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Iris/UI_Iris222.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "匯入本源的河流", desc: "伊瑞斯不受魔靈之源影響，所有基礎魔靈之源轉而作用於所有魔靈；魔靈每 2 點生長值額外 +0.3% 所受魔靈之源效果", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Iris/UI_Iris231.webp" },
            TraitNodeEntry { name: "化身萬物的暖風", desc: "守望期間伊瑞斯額外 -36% 所受傷害；生命自然恢復加成 100%、生命/護盾退還相關加成 200% 作用於被融合魔靈", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Iris/UI_Iris232.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "汐語 賽琳娜",
        trait_name: "與海潮同歌",
        lv1: TraitNodeEntry { name: "與海潮同歌", desc: "點擊切換吟遊/高歌；吟遊時移動自動引導轉化的吟遊之歌，滿層放泡沫破裂放技能並留海潮 6 秒；高歌時額外 -20% 攻施速與移速、額外 +80% 海潮效果；海潮上額外 +15% 傷害、敵人額外 +20% 受傷害（人造月亮：海潮上 +10% 技能範圍、+15% 持續時間）", calc_mod_text: "額外 +15% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena011.webp" },
        lv45: &[
            TraitNodeEntry { name: "海面下的抒情曲", desc: "海潮範圍不再受技能範圍影響；技能範圍增減的 100% 作用於海潮效果（最多 +130%）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena021.webp" },
            TraitNodeEntry { name: "水波上的詠嘆調", desc: "海潮對海潮上敵人額外 +22% 傷害；吟遊時泡沫不留海潮，改為自身路徑與碰撞敵人腳下留海潮 4 秒", calc_mod_text: "額外 +22% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena022.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "海沫的夜曲", desc: "每 +1 引導上下限 +20% 泡沫飛速、額外 +24% 海潮效果（最多 5 次）；引導下限對吟遊之歌生效兩次", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena031.webp" },
            TraitNodeEntry { name: "海潮的牧歌", desc: "每在海潮移動 1 米，海潮上額外 +2.2% 傷害（最多 15 層，失去海潮則自動切回吟遊）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena032.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "沉沒一切的船歌", desc: "每在高歌持續 1 秒 +75% 海潮範圍與 +75% 海潮效果（最多 2 次至離開高歌）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena041.webp" },
            TraitNodeEntry { name: "流向遠方的汐語", desc: "吟遊下 -40% 海潮持續時間，額外 +100% 海潮效果", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena042.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "汐語 賽琳娜",
        trait_name: "與深海共舞",
        lv1: TraitNodeEntry { name: "與深海共舞", desc: "額外 +1% 地面技能傷害；核心地面技能總是以玩家為中心並跟隨移動；非核心地面技能無法造成傷害（人造月亮：地面技能每消耗 1 地面蓄能提供的傷害加成提至 32%）", calc_mod_text: "額外 +1% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena211.webp" },
        lv45: &[
            TraitNodeEntry { name: "碎夢的螺旋", desc: "核心地面技能持續時生成赤潮，受赤潮影響敵人額外 +75% 受到的傷害", calc_mod_text: "敵人承受 +75% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena221.webp" },
            TraitNodeEntry { name: "絕音斷骨", desc: "+1 地面蓄能上限；核心地面被觸媒：地面輔助（無法被其他觸媒輔助）；+20% 魔力封印補償", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena231.webp" },
            TraitNodeEntry { name: "我所詛咒的樂園", desc: "核心地面技能範圍內敵人受 1 級不祥詛咒；對被詛咒敵人額外 +30% 傷害", calc_mod_text: "額外 +30% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena241.webp" },
            TraitNodeEntry { name: "深紅的無盡之舞", desc: "施放核心地面技能時隨機進入一種舞步狀態 9 秒（間隔 4 秒）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena251.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "層染的裙裾", desc: "+150% 地面蓄能恢復速度；法術迸發上限增減作用於地面蓄能上限（最多 +3）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena222.webp" },
            TraitNodeEntry { name: "緋浸裙鋒", desc: "觸媒：地面改為封印生命；每封印 3% 生命額外 +1.8% 傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena232.webp" },
            TraitNodeEntry { name: "我所抗爭的輪回", desc: "暴擊值增減的 25% 作用於地面技能持續時間；重放未結束時收割範圍敵人等同剩餘持續時間 10% 的持續傷害", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena242.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "孤獨的群舞", desc: "施放核心地面技能時每層法術迸發上限喚 1 個赤影（上限 3，間隔 1 秒，赤影地面額外 -40% 傷害）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Selena/UI_Selena223.webp" },
        ],
    },
    HeroTraitSpec {
        hero_name: "藥香師 賽琪",
        trait_name: "甘草前調",
        lv1: TraitNodeEntry { name: "甘草前調", desc: "靈藥恢復不移除；第 2 主動欄位視為基礎藥香瓶（可附加 2 種傷害/防禦藥材，如銳葉草爆擊額外 +12%、雙棘花雙倍收割機率 +14%、彌散孢子使敵額外 +9% 受傷害等）（人造月亮：藥香瓶靈藥額外 +12% 靈藥技能效果）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Sage/UI_Sage001.webp" },
        lv45: &[
            TraitNodeEntry { name: "辛味通竅鹽", desc: "靈藥可額外附加 1 種功能藥材獲得充能恢復；基礎藥香瓶持續期間每 4 秒預備 1 個激發或詛咒技能，靈藥效果加成的 320% 作用於被預備的激發（上限 +160%）與詛咒（上限 +110%）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Sage/UI_Sage011.webp" },
        ],
        lv60: &[
            TraitNodeEntry { name: "長生不老藥", desc: "最近每 3 點溢出生命/魔力回復轉為 2 點臨時生命/魔力（上限基礎最大生命/魔力 50%）；每 5% 臨時生命或魔力額外 +3% 傷害（上限 +25%）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Sage/UI_Sage021.webp" },
            TraitNodeEntry { name: "野心家香氣", desc: "施放 3 次靈藥後額外 +30% 靈藥技能效果 4 秒；額外 -30% 靈藥持續時間", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Sage/UI_Sage022.webp" },
        ],
        lv75: &[
            TraitNodeEntry { name: "不凋花蜜露", desc: "最大生命或最大魔力加成的 180% 作用於靈藥技能效果（上限 +70%）", calc_mod_text: "", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Sage/UI_Sage031.webp" },
            TraitNodeEntry { name: "複調甘草酊", desc: "第 3 主動欄位視為特殊藥香瓶（可附加 1 種特殊藥材：妖精眼淚護盾轉化與每 400 護盾額外 1.8% 傷害上限 +70%；雷龍鱗片擊敗 30% 爆炸 250% 生命真傷與額外 +20% 傷害；石像鬼犄角格擋機率額外 +150%）", calc_mod_text: "額外 +20% 傷害", icon_url: "https://cdn.tlidb.com/UI/Textures/Common/Icon/Skill/HeroTraits/Sage/UI_Sage032.webp" },
        ],
    },
];

pub fn find_hero_trait_spec(hero_name: &str, trait_name: &str) -> Option<&'static HeroTraitSpec> {
    HERO_TRAIT_SPECS
        .iter()
        .find(|s| s.hero_name == hero_name && s.trait_name == trait_name)
        .or_else(|| HERO_TRAIT_SPECS.iter().find(|s| s.trait_name == trait_name))
        .or_else(|| HERO_TRAIT_SPECS.iter().find(|s| s.hero_name == hero_name))
}
