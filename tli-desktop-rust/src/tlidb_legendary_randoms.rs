// Auto-generated from TLIDB — all 24 Legendary Gear <...> random affix pools (Normal + Corroded)

#[derive(Debug, Clone, Copy)]
pub struct LegendaryRandomOption {
    pub normal: &'static str,
    pub corroded: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct LegendaryRandomPool {
    pub item_name: &'static str,
    pub placeholder: &'static str,
    pub options: &'static [LegendaryRandomOption],
}

pub const TLIDB_LEGENDARY_RANDOM_POOLS: &[LegendaryRandomPool] = &[
    LegendaryRandomPool {
        item_name: "刎頸之刻",
        placeholder: "<隨機一條爆擊或退還詞綴>",
        options: &[
            LegendaryRandomOption { normal: "+(1–100)% 該裝備攻擊暴擊值", corroded: "+123% 該裝備攻擊暴擊值" },
            LegendaryRandomOption { normal: "+(1–20)% 生命返還", corroded: "+25% 生命返還" },
            LegendaryRandomOption { normal: "若最近未使用過核心技能， +100 攻擊爆擊值", corroded: "若最近未使用過核心技能， +150 攻擊爆擊值" },
            LegendaryRandomOption { normal: "若最近未使用過核心技能，額外 -20% 生命退還間隔", corroded: "若最近未使用過核心技能，額外 -30% 生命退還間隔" },
        ],
    },
    LegendaryRandomPool {
        item_name: "無上權柄",
        placeholder: "<隨機一條引導層數上限或下限詞綴>",
        options: &[
            LegendaryRandomOption { normal: "+1 引導層數下限", corroded: "+2 引導層數下限" },
            LegendaryRandomOption { normal: "+1 引導層數上限", corroded: "+2 引導層數上限" },
        ],
    },
    LegendaryRandomPool {
        item_name: "皇家鐵衛",
        placeholder: "<隨機一條攻擊哨衛或法術哨衛詞綴>",
        options: &[
            LegendaryRandomOption { normal: "哨衛可以進行連續攻擊 放置的哨衛連續攻擊時，其額外 +(60–70)% 傷害", corroded: "哨衛可以進行連續攻擊 放置的哨衛連續攻擊時，其額外 +(95–105)% 傷害" },
            LegendaryRandomOption { normal: "哨衛可以進行法術迸發 放置的哨衛額外 -20% 法術迸發充能速度，法術迸發施放的技能額外 +(100–110)% 擊中傷害", corroded: "哨衛可以進行法術迸發 放置的哨衛額外 -20% 法術迸發充能速度，法術迸發施放的技能額外 +(145–155)% 擊中傷害" },
        ],
    },
    LegendaryRandomPool {
        item_name: "未果的權衡",
        placeholder: "<隨機一條屬性詞綴>",
        options: &[
            LegendaryRandomOption { normal: "+(165–230) 力量， -100 敏捷和智慧", corroded: "+(250–300) 力量， -100 敏捷和智慧" },
            LegendaryRandomOption { normal: "+(165–230) 敏捷， -100 力量和智慧", corroded: "+(250–300) 敏捷， -100 力量和智慧" },
            LegendaryRandomOption { normal: "+(165–230) 智慧， -100 敏捷和力量", corroded: "+(250–300) 智慧， -100 敏捷和力量" },
        ],
    },
    LegendaryRandomPool {
        item_name: "邪心護甲",
        placeholder: "<隨機一條詛咒詞綴>",
        options: &[
            LegendaryRandomOption { normal: "周圍 15 米內敵人受到 20 級不祥詛咒", corroded: "周圍 20 米內敵人受到 40 級不祥詛咒" },
            LegendaryRandomOption { normal: "周圍 15 米內敵人受到 20 級苦痛糾纏詛咒", corroded: "周圍 20 米內敵人受到 40 級苦痛糾纏詛咒" },
        ],
    },
    LegendaryRandomPool {
        item_name: "邪心護甲",
        placeholder: "<隨機一條異常基礎傷害詞綴>",
        options: &[
            LegendaryRandomOption { normal: "獲得附加點傷 (145–170)% - (355–385)% 的基礎創傷傷害 額外 -99% 附加的異常基礎傷害", corroded: "獲得附加點傷 (190–220)% - (460–505)% 的基礎創傷傷害 額外 -99% 附加的異常基礎傷害" },
            LegendaryRandomOption { normal: "獲得附加點傷 (105–125)% - (195–225)% 的基礎點燃傷害 額外 -99% 附加的異常基礎傷害", corroded: "獲得附加點傷 (135–160)% - (250–295)% 的基礎點燃傷害 額外 -99% 附加的異常基礎傷害" },
            LegendaryRandomOption { normal: "獲得附加點傷 (20–22)% - (24–25)% 的基礎凋零傷害 額外 -99% 附加的異常基礎傷害", corroded: "獲得附加點傷 25% - 30% 的基礎凋零傷害 額外 -99% 附加的異常基礎傷害" },
        ],
    },
    LegendaryRandomPool {
        item_name: "凶神之手",
        placeholder: "<隨機一條爆擊或武器傷害詞綴>",
        options: &[
            LegendaryRandomOption { normal: "+(90–100)% 暴擊值", corroded: "+(190–210)% 暴擊值" },
            LegendaryRandomOption { normal: "主手武器 附加 (58–60) - (71–73) 點物理傷害", corroded: "主手武器 附加 (103–105) - (126–128) 點物理傷害" },
            LegendaryRandomOption { normal: "+(70–90)% 暴擊傷害", corroded: "+(120–150)% 暴擊傷害" },
        ],
    },
    LegendaryRandomPool {
        item_name: "趨光之翼",
        placeholder: "<隨機一條免疫控制詞綴>",
        options: &[
            LegendaryRandomOption { normal: "免疫減速", corroded: "+(15–20)% 控制類狀態效果" },
            LegendaryRandomOption { normal: "免疫癱瘓", corroded: "+(15–20)% 控制類狀態效果" },
            LegendaryRandomOption { normal: "免疫虛弱", corroded: "+(15–20)% 控制類狀態效果" },
            LegendaryRandomOption { normal: "免疫嘲諷", corroded: "+(15–20)% 控制類狀態效果" },
            LegendaryRandomOption { normal: "免疫致盲", corroded: "+(15–20)% 控制類狀態效果" },
        ],
    },
    LegendaryRandomPool {
        item_name: "神意恩典",
        placeholder: "<隨機一條祝福層數上限詞綴>",
        options: &[
            LegendaryRandomOption { normal: "+1 堅韌祝福層數上限", corroded: "+1 堅韌祝福層數上限 額外 +(5–10)% 傷害" },
            LegendaryRandomOption { normal: "+1 靈動祝福層數上限", corroded: "+1 靈動祝福層數上限 額外 +(5–10)% 傷害" },
            LegendaryRandomOption { normal: "+1 聚能祝福層數上限", corroded: "+1 聚能祝福層數上限 額外 +(5–10)% 傷害" },
        ],
    },
    LegendaryRandomPool {
        item_name: "幻造奇美拉",
        placeholder: "<隨機一條傳奇詞綴>",
        options: &[
            LegendaryRandomOption { normal: "+1 射線條數 +1 射線技能等級", corroded: "+(1–2) 射線條數 +(1–2) 射線技能等級" },
            LegendaryRandomOption { normal: "造成傷害時，獲得 1 層隨機祝福，間隔 1 秒", corroded: "+1 堅韌祝福層數上限 +1 聚能祝福層數上限 +1 靈動祝福層數上限" },
            LegendaryRandomOption { normal: "100% 閃電傷害轉化為冰冷傷害", corroded: "99% 閃電傷害轉化為冰冷傷害" },
            LegendaryRandomOption { normal: "每 1 等級， +10 最大生命", corroded: "每 1 等級， +13 最大生命" },
            LegendaryRandomOption { normal: "每 1 等級， +2 %火焰傷害", corroded: "每 1 等級， +3 %火焰傷害" },
            LegendaryRandomOption { normal: "最近每造成 1 種異常狀態或控制類狀態，額外 +4% 傷害（疊乘）", corroded: "最近每造成 1 種異常狀態或控制類狀態，額外 +5% 傷害（疊乘）" },
            LegendaryRandomOption { normal: "敵人每擁有 1 種異常狀態或控制類狀態，額外 -4% 傷害（疊乘）", corroded: "敵人每擁有 1 種異常狀態或控制類狀態，額外 -5% 傷害（疊乘）" },
            LegendaryRandomOption { normal: "輪流獲得以下增益，每種增益持續 8 秒： 額外 +50% 腐蝕傷害 額外 +50% 元素傷害 額外 +50% 物理傷害", corroded: "輪流獲得以下增益，每種增益持續 8 秒： 額外 +65% 腐蝕傷害 額外 +65% 元素傷害 額外 +65% 物理傷害" },
            LegendaryRandomOption { normal: "周圍 10 米內敵人加劇值達到上限時，收割其具有的 0.4 秒持續傷害，該效果對同一目標有 2 秒恢復時間", corroded: "周圍 15 米內敵人加劇值達到上限時，收割其具有的 0.5 秒持續傷害，該效果對同一目標有 2 秒恢復時間" },
            LegendaryRandomOption { normal: "你擁有 20 級堅固", corroded: "你擁有 30 級堅固" },
            LegendaryRandomOption { normal: "額外 +40% 雷霆貫注傷害", corroded: "額外 +60% 雷霆貫注傷害" },
            LegendaryRandomOption { normal: "擊敗被冰封的敵人時 20% 機率爆炸，對半徑 6 米內的敵人造成被擊敗的敵人最大生命 150% 的真實傷害", corroded: "擊敗被冰封的敵人時 20% 機率爆炸，對半徑 6 米內的敵人造成被擊敗的敵人最大生命 250% 的真實傷害" },
            LegendaryRandomOption { normal: "召喚物 100% 物理傷害轉化為腐蝕傷害;召喚物附加 25% 物理傷害的腐蝕傷害", corroded: "召喚物 100% 物理傷害轉化為腐蝕傷害;召喚物附加 40% 物理傷害的腐蝕傷害" },
            LegendaryRandomOption { normal: "釋放激發技能時，召喚物 +200% 爆擊值和 100% 爆擊傷害，持續 6 秒", corroded: "釋放激發技能時，召喚物 +300% 爆擊值和 150% 爆擊傷害，持續 6 秒" },
            LegendaryRandomOption { normal: "+3 引導層數下限", corroded: "+4 引導層數下限" },
            LegendaryRandomOption { normal: "引導時， +40% 機率造成雙倍傷害", corroded: "引導時， +50% 機率造成雙倍傷害" },
            LegendaryRandomOption { normal: "+3 引導上限", corroded: "+4 引導上限" },
            LegendaryRandomOption { normal: "引導時， +20% 機率避免傷害", corroded: "引導時， +25% 機率避免傷害" },
            LegendaryRandomOption { normal: "失去迷蹤 0.1 秒後獲得迷蹤 每秒獲得 20 點迷蹤值", corroded: "失去迷蹤 0.1 秒後獲得迷蹤 每秒獲得 30 點迷蹤值" },
            LegendaryRandomOption { normal: "迷蹤獲得額外效果：每 1 點迷蹤值， +2% 持續傷害", corroded: "迷蹤獲得額外效果：每 1 點迷蹤值， +2.5% 持續傷害" },
            LegendaryRandomOption { normal: "擊中敵人時， +80% 機率觸發 20 級寒冰盾和痛覺延遲，冷卻 4 秒", corroded: "擊中敵人時， +80% 機率觸發 30 級寒冰盾和痛覺延遲，冷卻 4 秒" },
            LegendaryRandomOption { normal: "+10 防護技能等級", corroded: "+15 防護技能等級" },
            LegendaryRandomOption { normal: "擊中敵人時， +80% 機率觸發 20 級公牛之怒和怒火狂飆，冷卻 4 秒", corroded: "擊中敵人時， +80% 機率觸發 30 級公牛之怒和怒火狂飆，冷卻 4 秒" },
            LegendaryRandomOption { normal: "+10 激發技能等級", corroded: "+15 激發技能等級" },
            LegendaryRandomOption { normal: "靈動祝福達到上限時，擁有迅捷", corroded: "靈動祝福達到上限時，擁有迅捷 擁有迅捷時， +10% 攻擊速度、施法速度和移動速度" },
            LegendaryRandomOption { normal: "靜止時， 觸發 20 級瞄準，間隔 1 秒 +50% 瞄準技能持續時間", corroded: "靜止時， 觸發 30 級瞄準，間隔 1 秒 +50% 瞄準技能持續時間" },
            LegendaryRandomOption { normal: "近處存在勁敵時， 每0.1秒獲得一層基礎傷害為 30 點的 凋零", corroded: "近處存在勁敵時， 每0.1秒獲得一層基礎傷害為 30 點的 凋零 免疫凋零傷害" },
            LegendaryRandomOption { normal: "每秒自然恢復 5% 生命 在受到持續傷害時，每秒自然恢復 5% 生命 免疫減速", corroded: "每秒自然恢復 7% 生命 在受到持續傷害時，每秒自然恢復 7% 生命 免疫減速" },
            LegendaryRandomOption { normal: "對點燃敵人的火焰傷害 +(70–100)% 免疫點燃", corroded: "對點燃敵人的火焰傷害 +(120–180)% 免疫點燃" },
            LegendaryRandomOption { normal: "法術迸發上限 +1", corroded: "法術迸發上限 +2" },
            LegendaryRandomOption { normal: "移動時，觸發 20 級石膚術，間隔 1 秒", corroded: "移動時，觸發 30 級石膚術，間隔 0.5 秒" },
            LegendaryRandomOption { normal: "間隔 10 秒，輪流獲得以下效果：核心技能被 15 級致盲和疾風投射輔助；核心技能被 15 級範圍擴大和慢速投射輔助", corroded: "間隔 10 秒，輪流獲得以下效果：核心技能被 25 級致盲和疾風投射輔助；核心技能被 25 級範圍擴大和慢速投射輔助" },
            LegendaryRandomOption { normal: "你和召喚物造成傷害時， +30% 機率造成癱瘓、虛弱、減速和致盲", corroded: "你和召喚物造成傷害時， +50% 機率造成癱瘓、虛弱、減速和致盲" },
            LegendaryRandomOption { normal: "獲得屏障時，同時獲得興奮屏障和硬化屏障，持續 5 秒", corroded: "獲得屏障時，同時獲得興奮屏障和硬化屏障，持續 8 秒" },
            LegendaryRandomOption { normal: "滿護盾時， +20% 移動速度 護盾充能時， 額外 -15% 受到的傷害 當前護盾低於 50% 時，護盾充能無法被打斷", corroded: "滿護盾時， +25% 移動速度 護盾充能時， 額外 -20% 受到的傷害 當前護盾低於 65% 時，護盾充能無法被打斷" },
            LegendaryRandomOption { normal: "至少溢出 3 層引導層數下限時，免疫異常狀態", corroded: "至少溢出 2 層引導層數下限時，免疫異常狀態" },
            LegendaryRandomOption { normal: "至少溢出 3 層引導層數下限時，額外 +50% 引導技能傷害", corroded: "至少溢出 2 層引導層數下限時，額外 +60% 引導技能傷害" },
            LegendaryRandomOption { normal: "最近 60 秒內每閃避 1 次， -5% 體型，額外 +8% 傷害（疊乘），上限 5 層", corroded: "最近 60 秒內每閃避 1 次， -5% 體型，額外 +10% 傷害（疊乘），上限 5 層" },
            LegendaryRandomOption { normal: "收割恢復速度固定為預設值的 375%", corroded: "收割恢復速度固定為預設值的 450%" },
            LegendaryRandomOption { normal: "在收割時，獲得 10 層偏斜，間隔 1 秒", corroded: "在收割時，獲得 10 層偏斜，間隔 0.5 秒" },
            LegendaryRandomOption { normal: "+1000 最大生命", corroded: "+1500 最大生命" },
            LegendaryRandomOption { normal: "至少擁有 5 層聚能祝福時，召喚物 +40% 機率造成雙倍傷害", corroded: "至少擁有 5 層聚能祝福時，召喚物 +55% 機率造成雙倍傷害" },
            LegendaryRandomOption { normal: "非滿魔時，你擁有 20 級法術增幅", corroded: "非滿魔時，你擁有 40 級法術增幅" },
            LegendaryRandomOption { normal: "最近每消耗 100 魔力， +(3–6)% 法術傷害，最高 216%", corroded: "最近每消耗 100 魔力， +(3–6)% 法術傷害，最高 300%" },
            LegendaryRandomOption { normal: "+1500 最大護盾", corroded: "+2000 最大護盾" },
            LegendaryRandomOption { normal: "當前每擁有 5% 護盾，護盾充能速度額外 -6% 護盾充能無法被打斷", corroded: "當前每擁有 5% 護盾，護盾充能速度額外 +3% 護盾充能無法被打斷" },
            LegendaryRandomOption { normal: "最近每施放一次靈藥技能， +12% 靈藥技能效果，上限 3 次", corroded: "最近每施放一次靈藥技能， +16% 靈藥技能效果，上限 3 次" },
            LegendaryRandomOption { normal: "靈藥技能持續期間，造成傷害時必定造成凋零", corroded: "靈藥技能持續期間，造成傷害時必定造成凋零 如果最近施放過靈藥技能， +30% 機率額外造成一層凋零" },
            LegendaryRandomOption { normal: "附加 10 - 10 異常基礎傷害 +(20–30)% 異常傷害加深", corroded: "附加 10 - 10 異常基礎傷害 +(40–50)% 異常傷害加深" },
            LegendaryRandomOption { normal: "對麻痺的敵人， +1 點燃上限 +40% 麻痺效果", corroded: "對麻痺的敵人， +1 點燃上限 +60% 麻痺效果" },
            LegendaryRandomOption { normal: "對被點燃敵人，閃電傷害幸運 +50% 點燃持續時間", corroded: "對被點燃敵人，閃電傷害幸運 +80% 點燃持續時間" },
            LegendaryRandomOption { normal: "迷蹤獲得額外效果：每點迷蹤值，+0.3% 移動速度", corroded: "迷蹤獲得額外效果：每點迷蹤值，+0.3% 移動速度 失去迷蹤時， +20% 移動速度，持續 2 秒" },
            LegendaryRandomOption { normal: "使用哨衛技能時， 獲得破擊蓄能，間隔 0.25 秒", corroded: "使用哨衛技能時， 獲得破擊蓄能，間隔 0.25 秒 +100% 破擊技能傷害" },
            LegendaryRandomOption { normal: "每釋放 5 次火焰技能，獲得餘燼，持續 2 秒", corroded: "每釋放 3 次火焰技能，獲得餘燼，持續 3 秒" },
            LegendaryRandomOption { normal: "靜止時，擁有 40 級精密 再生", corroded: "靜止時，擁有 40 級精密 再生 靜止狀態下，每 1 秒獲得一層堅韌祝福" },
            LegendaryRandomOption { normal: "連攜終結技爆擊時，每消耗 1 點連攜點，額外 +(4–5)% 傷害", corroded: "連攜終結技爆擊時，每消耗 1 點連攜點，額外 +(6–7)% 傷害" },
            LegendaryRandomOption { normal: "每隔 0.6 秒，觸發一次核心主動技能 -50% 機率造成傷害型異常狀態", corroded: "每隔 0.6 秒，觸發一次核心主動技能 +50% 機率造成傷害型異常狀態" },
            LegendaryRandomOption { normal: "法術迸發充能時，每秒自然恢復 5% 生命 法術迸發充能時，每秒恢復 5% 護盾", corroded: "法術迸發充能時，每秒自然恢復 7% 生命 法術迸發充能時，每秒恢復 7% 護盾" },
            LegendaryRandomOption { normal: "防護技能效果持續期間， +8000 閃避值", corroded: "防護技能效果持續期間， +10000 閃避值" },
            LegendaryRandomOption { normal: "技能範圍的增加和減少的 50% 同樣作用於範圍傷害，最多 + 200%", corroded: "技能範圍的增加和減少的 60% 同樣作用於範圍傷害，最多 + 300%" },
            LegendaryRandomOption { normal: "低血時，恢復 65% 最大生命並擊退周圍敵人，間隔 10 秒", corroded: "低血時，恢復 65% 最大生命並擊退周圍敵人，間隔 6 秒" },
            LegendaryRandomOption { normal: "恢復技能 +50% 恢復效果 +3 恢復技能充能點數上限", corroded: "恢復技能 +70% 恢復效果 +4 恢復技能充能點數上限" },
            LegendaryRandomOption { normal: "最近每造成一次 麻痺， 20% 受到的物理傷害轉化為閃電傷害，上限 40% 最近每造成一次點燃， 20% 受到的物理傷害轉化為火焰傷害，上限 40%", corroded: "最近每造成一次 麻痺， 25% 受到的物理傷害轉化為閃電傷害，上限 50% 最近每造成一次點燃， 25% 受到的物理傷害轉化為火焰傷害，上限 50%" },
            LegendaryRandomOption { normal: "每 (2–3) 點戰意值，額外 +1% 傷害", corroded: "每 (5–6) 點戰意值，額外 +3% 傷害" },
            LegendaryRandomOption { normal: "固定擁有 80 點戰意值", corroded: "固定擁有 90 點戰意值" },
        ],
    },
    LegendaryRandomPool {
        item_name: "獨行者之靴",
        placeholder: "<你擁有隨機 20 級精密增傷光環>",
        options: &[
            LegendaryRandomOption { normal: "你擁有 20 級精密 法術增幅", corroded: "你擁有 (25–30) 級精密 法術增幅" },
            LegendaryRandomOption { normal: "你擁有 20 級精密 暴虐", corroded: "你擁有 (25–30) 級精密 暴虐" },
            LegendaryRandomOption { normal: "你擁有 20 級精密 深層苦痛", corroded: "你擁有 (25–30) 級精密 深層苦痛" },
            LegendaryRandomOption { normal: "你擁有 20 級精密 激進號令", corroded: "你擁有 (25–30) 級精密 激進號令" },
        ],
    },
    LegendaryRandomPool {
        item_name: "森羅行跡",
        placeholder: "<隨機一條魔靈之源詞綴>",
        options: &[
            LegendaryRandomOption { normal: "同時受到寒冰之源、火焰之源和雷霆之源影響時，你和召喚物免疫元素異常", corroded: "同時受到寒冰之源、火焰之源和雷霆之源影響時，你和召喚物免疫元素異常 +(15–30)% 魔靈之源效果" },
            LegendaryRandomOption { normal: "同時受到磐石之源和腐化之源影響時，你和召喚物免疫凋零和創傷", corroded: "同時受到磐石之源和腐化之源影響時，你和召喚物免疫凋零和創傷 +(15–30)% 魔靈之源效果" },
            LegendaryRandomOption { normal: "雷霆之源獲得額外效果： (12–13)% 受到的非閃電傷害轉化為閃電傷害", corroded: "雷霆之源獲得額外效果： (15–16)% 受到的非閃電傷害轉化為閃電傷害" },
            LegendaryRandomOption { normal: "寒冰之源獲得額外效果： (12–13)% 受到的非冰冷傷害轉化為冰冷傷害", corroded: "寒冰之源獲得額外效果： (15–16)% 受到的非冰冷傷害轉化為冰冷傷害" },
            LegendaryRandomOption { normal: "火焰之源獲得額外效果： (12–13)% 受到的非火焰傷害轉化為火焰傷害", corroded: "火焰之源獲得額外效果： (15–16)% 受到的非火焰傷害轉化為火焰傷害" },
            LegendaryRandomOption { normal: "磐石之源獲得額外效果：你和召喚物額外 +(6–8)% 物理傷害", corroded: "磐石之源獲得額外效果：你和召喚物額外 +(10–12)% 物理傷害" },
            LegendaryRandomOption { normal: "雷霆之源獲得額外效果：你和召喚物額外 +(6–8)% 閃電傷害", corroded: "雷霆之源獲得額外效果：你和召喚物額外 +(10–12)% 閃電傷害" },
            LegendaryRandomOption { normal: "寒冰之源獲得額外效果：你和召喚物額外 +(6–8)% 冰冷傷害", corroded: "寒冰之源獲得額外效果：你和召喚物額外 +(10–12)% 冰冷傷害" },
            LegendaryRandomOption { normal: "火焰之源獲得額外效果：你和召喚物額外 +(6–8)% 火焰傷害", corroded: "火焰之源獲得額外效果：你和召喚物額外 +(10–12)% 火焰傷害" },
            LegendaryRandomOption { normal: "腐化之源獲得額外效果：你和召喚物額外 +(6–8)% 腐蝕傷害", corroded: "腐化之源獲得額外效果：你和召喚物額外 +(10–12)% 腐蝕傷害" },
        ],
    },
    LegendaryRandomPool {
        item_name: "泛泛傾心",
        placeholder: "<隨機一條技能欄位相關詞綴>",
        options: &[
            LegendaryRandomOption { normal: "第二欄位裝備攻擊技能時， +(50–150)% 傷害", corroded: "第二欄位裝備攻擊技能時， +(50–200)% 傷害" },
            LegendaryRandomOption { normal: "第三欄位裝備攻擊技能時， +(50–150)% 傷害", corroded: "第三欄位裝備攻擊技能時， +(50–200)% 傷害" },
            LegendaryRandomOption { normal: "第四欄位裝備攻擊技能時， +(50–150)% 傷害", corroded: "第四欄位裝備攻擊技能時， +(50–200)% 傷害" },
            LegendaryRandomOption { normal: "第五欄位裝備攻擊技能時， +(50–150)% 傷害", corroded: "第五欄位裝備攻擊技能時， +(50–200)% 傷害" },
            LegendaryRandomOption { normal: "第二欄位裝備法術技能時， +(50–150)% 傷害", corroded: "第二欄位裝備法術技能時， +(50–200)% 傷害" },
            LegendaryRandomOption { normal: "第三欄位裝備法術技能時， +(50–150)% 傷害", corroded: "第三欄位裝備法術技能時， +(50–200)% 傷害" },
            LegendaryRandomOption { normal: "第四欄位裝備法術技能時， +(50–150)% 傷害", corroded: "第四欄位裝備法術技能時， +(50–200)% 傷害" },
            LegendaryRandomOption { normal: "第五欄位裝備法術技能時， +(50–150)% 傷害", corroded: "第五欄位裝備法術技能時， +(50–200)% 傷害" },
            LegendaryRandomOption { normal: "第二欄位裝備位移技能時， +(5–25)% 移動速度", corroded: "第二欄位裝備位移技能時， +(10–30)% 移動速度" },
            LegendaryRandomOption { normal: "第三欄位裝備位移技能時， +(5–25)% 移動速度", corroded: "第三欄位裝備位移技能時， +(10–30)% 移動速度" },
            LegendaryRandomOption { normal: "第四欄位裝備位移技能時， +(5–25)% 移動速度", corroded: "第四欄位裝備位移技能時， +(10–30)% 移動速度" },
            LegendaryRandomOption { normal: "第五欄位裝備位移技能時， +(5–25)% 移動速度", corroded: "第五欄位裝備位移技能時， +(10–30)% 移動速度" },
            LegendaryRandomOption { normal: "第二欄位裝備防護技能時， +(5–25)% 元素抗性", corroded: "第二欄位裝備防護技能時， +(10–30)% 元素抗性" },
            LegendaryRandomOption { normal: "第三欄位裝備防護技能時， +(5–25)% 元素抗性", corroded: "第三欄位裝備防護技能時， +(10–30)% 元素抗性" },
            LegendaryRandomOption { normal: "第四欄位裝備防護技能時， +(5–25)% 元素抗性", corroded: "第四欄位裝備防護技能時， +(10–30)% 元素抗性" },
            LegendaryRandomOption { normal: "第五欄位裝備防護技能時， +(5–25)% 元素抗性", corroded: "第五欄位裝備防護技能時， +(10–30)% 元素抗性" },
            LegendaryRandomOption { normal: "第二欄位裝備恢復技能時，每秒恢復 (1–4)% 最大生命和最大護盾", corroded: "第二欄位裝備恢復技能時，每秒恢復 (2–5)% 最大生命和最大護盾" },
            LegendaryRandomOption { normal: "第三欄位裝備恢復技能時，每秒恢復 (1–4)% 最大生命和最大護盾", corroded: "第三欄位裝備恢復技能時，每秒恢復 (2–5)% 最大生命和最大護盾" },
            LegendaryRandomOption { normal: "第四欄位裝備恢復技能時，每秒恢復 (1–4)% 最大生命和最大護盾", corroded: "第四欄位裝備恢復技能時，每秒恢復 (2–5)% 最大生命和最大護盾" },
            LegendaryRandomOption { normal: "第五欄位裝備恢復技能時，每秒恢復 (1–4)% 最大生命和最大護盾", corroded: "第五欄位裝備恢復技能時，每秒恢復 (2–5)% 最大生命和最大護盾" },
            LegendaryRandomOption { normal: "第二欄位裝備激發技能時， +(20–100)% 爆擊值和爆擊傷害", corroded: "第二欄位裝備激發技能時， +(40–120)% 爆擊值和爆擊傷害" },
            LegendaryRandomOption { normal: "第三欄位裝備激發技能時， +(20–100)% 爆擊值和爆擊傷害", corroded: "第三欄位裝備激發技能時， +(40–120)% 爆擊值和爆擊傷害" },
            LegendaryRandomOption { normal: "第四欄位裝備激發技能時， +(20–100)% 爆擊值和爆擊傷害", corroded: "第四欄位裝備激發技能時， +(40–120)% 爆擊值和爆擊傷害" },
            LegendaryRandomOption { normal: "第五欄位裝備激發技能時， +(20–100)% 爆擊值和爆擊傷害", corroded: "第五欄位裝備激發技能時， +(40–120)% 爆擊值和爆擊傷害" },
            LegendaryRandomOption { normal: "非核心技能欄位內每裝備 1 個攻擊技能，額外 +(4–10)% 傷害（疊乘）", corroded: "非核心技能欄位內每裝備 1 個攻擊技能，額外 +(4–12)% 傷害（疊乘）" },
            LegendaryRandomOption { normal: "非核心技能欄位內每裝備 1 個法術技能，額外 +(4–10)% 傷害（疊乘）", corroded: "非核心技能欄位內每裝備 1 個法術技能，額外 +(4–12)% 傷害（疊乘）" },
            LegendaryRandomOption { normal: "非核心技能欄位內每裝備 1 個位移技能，額外 +(4–10)% 傷害（疊乘）", corroded: "非核心技能欄位內每裝備 1 個位移技能，額外 +(4–12)% 傷害（疊乘）" },
            LegendaryRandomOption { normal: "非核心技能欄位內每裝備 1 個防護技能，額外 +(4–10)% 傷害（疊乘）", corroded: "非核心技能欄位內每裝備 1 個防護技能，額外 +(4–12)% 傷害（疊乘）" },
            LegendaryRandomOption { normal: "非核心技能欄位內每裝備 1 個恢復技能，額外 +(4–10)% 傷害（疊乘）", corroded: "非核心技能欄位內每裝備 1 個恢復技能，額外 +(4–12)% 傷害（疊乘）" },
        ],
    },
    LegendaryRandomPool {
        item_name: "破曉",
        placeholder: "<隨機一條屬性詞綴>",
        options: &[
            LegendaryRandomOption { normal: "+(50–100) 力量", corroded: "+(120–150) 力量" },
            LegendaryRandomOption { normal: "+(50–100) 敏捷", corroded: "+(120–150) 敏捷" },
            LegendaryRandomOption { normal: "+(50–100) 智慧", corroded: "+(120–150) 智慧" },
        ],
    },
    LegendaryRandomPool {
        item_name: "達摩腰帶",
        placeholder: "<隨機一條連攜起手技或終結技詞綴>",
        options: &[
            LegendaryRandomOption { normal: "連攜起手技額外 +(12–16)% 攻擊和施法速度", corroded: "連攜起手技額外 +(17–20)% 攻擊和施法速度" },
            LegendaryRandomOption { normal: "連攜終結技額外 +(20–24)% 攻擊和施法速度", corroded: "連攜終結技額外 +(25–30)% 攻擊和施法速度" },
        ],
    },
    LegendaryRandomPool {
        item_name: "悼神",
        placeholder: "<隨機六神的悼言>",
        options: &[
            LegendaryRandomOption {
                normal: "巨力之神的悼言：額外 +60% 最大生命和防禦值，+40% 體型",
                corroded: "巨力之神的悼言：額外 +60% 最大生命和防禦值，+40% 體型\n額外 +(15–20)% 技能範圍",
            },
            LegendaryRandomOption {
                normal: "狩獵之神的悼言：精密疾速獲得額外效果：+120% 攻擊和施法速度",
                corroded: "狩獵之神的悼言：精密疾速獲得額外效果：+120% 攻擊和施法速度\n+(100–200)% 迅捷效果",
            },
            LegendaryRandomOption {
                normal: "知識之神的悼言：主屬性基礎不再額外增加傷害；每 3 點力量、敏捷和智慧中最低的屬性，額外 +2% 傷害（上限 80%，若最低屬性相等則疊乘計算）",
                corroded: "知識之神的悼言：主屬性基礎不再額外增加傷害；每 3 點力量、敏捷和智慧中最低的屬性，額外 +2% 傷害（上限 80%，若最低屬性相等則疊乘計算）\n+(50–100) 全屬性",
            },
            LegendaryRandomOption {
                normal: "征戰之神的悼言：必定爆擊",
                corroded: "征戰之神的悼言：必定爆擊\n爆擊時，額外 +(15–20)% 傷害",
            },
            LegendaryRandomOption {
                normal: "欺詐之神的悼言：攻擊或法術擊敗敵人時 50% 機率爆炸，造成被擊敗敵人最大生命 200% 真實傷害；固定擁有 120 點迷蹤值",
                corroded: "欺詐之神的悼言：攻擊或法術擊敗敵人時 50% 機率爆炸，造成被擊敗敵人最大生命 200% 真實傷害；固定擁有 120 點迷蹤值\n擊敗時，恢復 2% 最大生命和護盾",
            },
            LegendaryRandomOption {
                normal: "機械之神的悼言：持續觸發核心主動技能，間隔 0.2 秒",
                corroded: "機械之神的悼言：持續觸發核心主動技能，間隔 0.2 秒\n+(2–4) 核心技能等級",
            },
        ],
    },
    LegendaryRandomPool {
        item_name: "悼神",
        placeholder: "<隨機六神及次級神明的悼言>",
        options: &[
            LegendaryRandomOption {
                normal: "巨力之神的悼言：額外 +60% 最大生命和防禦值，+40% 體型",
                corroded: "巨力之神的悼言：額外 +60% 最大生命和防禦值，+40% 體型\n額外 +(15–20)% 技能範圍",
            },
            LegendaryRandomOption {
                normal: "狩獵之神的悼言：精密疾速獲得額外效果：+120% 攻擊和施法速度",
                corroded: "狩獵之神的悼言：精密疾速獲得額外效果：+120% 攻擊和施法速度\n+(100–200)% 迅捷效果",
            },
            LegendaryRandomOption {
                normal: "知識之神的悼言：主屬性基礎不再額外增加傷害；每 3 點力量、敏捷和智慧中最低的屬性，額外 +2% 傷害（上限 80%，若最低屬性相等則疊乘計算）",
                corroded: "知識之神的悼言：主屬性基礎不再額外增加傷害；每 3 點力量、敏捷和智慧中最低的屬性，額外 +2% 傷害（上限 80%，若最低屬性相等則疊乘計算）\n+(50–100) 全屬性",
            },
            LegendaryRandomOption {
                normal: "征戰之神的悼言：必定爆擊",
                corroded: "征戰之神的悼言：必定爆擊\n爆擊時，額外 +(15–20)% 傷害",
            },
            LegendaryRandomOption {
                normal: "欺詐之神的悼言：攻擊或法術擊敗敵人時 50% 機率爆炸，造成被擊敗敵人最大生命 200% 真實傷害；固定擁有 120 點迷蹤值",
                corroded: "欺詐之神的悼言：攻擊或法術擊敗敵人時 50% 機率爆炸，造成被擊敗敵人最大生命 200% 真實傷害；固定擁有 120 點迷蹤值\n擊敗時，恢復 2% 最大生命和護盾",
            },
            LegendaryRandomOption {
                normal: "機械之神的悼言：持續觸發核心主動技能，間隔 0.2 秒",
                corroded: "機械之神的悼言：持續觸發核心主動技能，間隔 0.2 秒\n+(2–4) 核心技能等級",
            },
            LegendaryRandomOption {
                normal: "勇者的悼言：進入低血狀態時，額外 +30% 傷害，持續 2 秒；失去低血狀態時，額外 -20% 受到的傷害，持續 2 秒",
                corroded: "勇者的悼言：進入低血狀態時，額外 +30% 傷害，持續 2 秒；失去低血狀態時，額外 -20% 受到的傷害，持續 2 秒\n+6 戰吼至少影響的敵人數量",
            },
            LegendaryRandomOption {
                normal: "猛襲者的悼言：持雙手武器時，周圍 15 公尺內敵人受到 25 級膽怯詛咒，且免疫詛咒",
                corroded: "猛襲者的悼言：持雙手武器時，周圍 15 公尺內敵人受到 25 級膽怯詛咒，且免疫詛咒\n+15% 主手武器攻擊速度",
            },
            LegendaryRandomOption {
                normal: "督軍的悼言：對火焰抗性上限增加或減少的 100% 同樣作用於冰冷和閃電抗性上限",
                corroded: "督軍的悼言：對火焰抗性上限增加或減少的 100% 同樣作用於冰冷和閃電抗性上限\n+6% 火焰抗性上限",
            },
            LegendaryRandomOption {
                normal: "刀鋒行者的悼言：持爪時額外 +10% 攻速；持劍時連續攻擊傷害遞增 40%；持斧時 +100% 技能範圍；持錘時額外 +15% 爆擊值；持匕首時 +100% 爆擊傷害",
                corroded: "刀鋒行者的悼言：持爪時額外 +10% 攻速；持劍時連續攻擊傷害遞增 40%；持斧時 +100% 技能範圍；持錘時額外 +15% 爆擊值；持匕首時 +100% 爆擊傷害\n雙持時，每裝備一把不同類型的武器，額外 +8% 攻擊傷害",
            },
            LegendaryRandomOption {
                normal: "德魯伊的悼言：額外 -25% 受到的傷害；每秒失去 15% 當前生命與護盾",
                corroded: "德魯伊的悼言：額外 -25% 受到的傷害；每秒失去 15% 當前生命與護盾\n額外 -25% 返還間隔",
            },
            LegendaryRandomOption {
                normal: "刺客的悼言：麻痺基礎效果轉換為：額外 +8% 受到的傷害",
                corroded: "刺客的悼言：麻痺基礎效果轉換為：額外 +8% 受到的傷害\n額外施加 3 層麻痺",
            },
            LegendaryRandomOption {
                normal: "魔導師的悼言：造成傷害時護盾立即充能（間隔 0.2 秒）；滿護盾時失去 40% 最大護盾；最近失去滿護盾狀態時，額外 +6% 最大護盾（上限 4 層疊乘）",
                corroded: "魔導師的悼言：造成傷害時護盾立即充能（間隔 0.2 秒）；滿護盾時失去 40% 最大護盾；最近失去滿護盾狀態時，額外 +6% 最大護盾（上限 4 層疊乘）\n擁有護盾時，免疫冰封",
            },
            LegendaryRandomOption {
                normal: "元素師的悼言：周圍 20 公尺內的敵人 -35% 元素抗性",
                corroded: "元素師的悼言：周圍 20 公尺內的敵人 -35% 元素抗性\n+35% 機率避免元素異常狀態",
            },
            LegendaryRandomOption {
                normal: "先知的悼言：造成傷害時造成冰結；近期每造成一種物理/元素/腐蝕傷害類型，+20 冰結值上限",
                corroded: "先知的悼言：造成傷害時造成冰結；近期每造成一種物理/元素/腐蝕傷害類型，+20 冰結值上限\n+40% 冰結效果",
            },
            LegendaryRandomOption {
                normal: "遊俠的悼言：近處沒有敵人時失去戰意；擁有戰意時獲得攻擊激進和法術激進，+200% 攻擊激進和法術激進效果",
                corroded: "遊俠的悼言：近處沒有敵人時失去戰意；擁有戰意時獲得攻擊激進和法術激進，+200% 攻擊激進和法術激進效果\n額外 +30% 近處敵人受到的傷害",
            },
            LegendaryRandomOption {
                normal: "影舞者的悼言：額外 +20% 物理傷害；周圍 10 米內的敵人受到的物理傷害轉化為閃電傷害",
                corroded: "影舞者的悼言：額外 +20% 物理傷害；周圍 10 米內的敵人受到的物理傷害轉化為閃電傷害\n額外 -25% 受到的物理傷害",
            },
            LegendaryRandomOption {
                normal: "鐵衛的悼言：烈火神盾持續期間 +20% 格擋比例，20% 受到的物理傷害轉化為火焰傷害",
                corroded: "鐵衛的悼言：烈火神盾持續期間 +20% 格擋比例，20% 受到的物理傷害轉化為火焰傷害\n+20% 防護技能效果",
            },
            LegendaryRandomOption {
                normal: "異能者的悼言：每 +1% 加劇效果，+1% 收割時間（上限 300%）；額外 -10% 收割恢復速度",
                corroded: "異能者的悼言：每 +1% 加劇效果，+1% 收割時間（上限 300%）；額外 -10% 收割恢復速度\n+100 每秒施加加劇值",
            },
            LegendaryRandomOption {
                normal: "暗影術士的悼言：+100% 機率造成傷害型異常狀態；附加 1 - 1 異常基礎傷害",
                corroded: "暗影術士的悼言：+100% 機率造成傷害型異常狀態；附加 1 - 1 異常基礎傷害\n+40% 控制類狀態效果",
            },
            LegendaryRandomOption {
                normal: "巫妖的悼言：每剩餘 1 點能量值額外 -2% 傷害（最多 -50%）；每裝備 1 個非專屬輔助技能 +2% 光環效果（上限 50%）；輔助技能魔力倍率固定為 88%",
                corroded: "巫妖的悼言：每剩餘 1 點能量值額外 -2% 傷害（最多 -50%）；每裝備 1 個非專屬輔助技能 +2% 光環效果（上限 50%）；輔助技能魔力倍率固定為 88%\n+1 全部技能等級",
            },
            LegendaryRandomOption {
                normal: "機械師的悼言：智械召喚物造成雙倍傷害時，轉而造成三倍傷害",
                corroded: "機械師的悼言：智械召喚物造成雙倍傷害時，轉而造成三倍傷害\n智械召喚物 +18% 機率造成雙倍傷害",
            },
            LegendaryRandomOption {
                normal: "鋼鐵先鋒的悼言：你擁有 20 級疾速滴露和抵抗滴露",
                corroded: "鋼鐵先鋒的悼言：你擁有 20 級疾速滴露和抵抗滴露\n額外 +20% 靈藥技能效果持續時間",
            },
            LegendaryRandomOption {
                normal: "煉金術士的悼言：魔靈擊敗的敵人有 20% 機率爆炸，造成被擊敗敵人最大生命 300% 真實傷害；每 5 等級 +8% 魔靈技能範圍",
                corroded: "煉金術士的悼言：魔靈擊敗的敵人有 20% 機率爆炸，造成被擊敗敵人最大生命 300% 真實傷害；每 5 等級 +8% 魔靈技能範圍\n15% 受到的傷害轉移至隨機召喚物",
            },
        ],
    },
    LegendaryRandomPool {
        item_name: "五芒星盤",
        placeholder: "<隨機一條攻擊或法術物理點傷>",
        options: &[
            LegendaryRandomOption { normal: "攻擊附加 (5–7) - (7–9) 點物理傷害", corroded: "攻擊附加 (11–13) - (13–15) 點物理傷害" },
            LegendaryRandomOption { normal: "法術附加 (5–7) - (7–9) 點物理傷害", corroded: "法術附加 (11–13) - (13–15) 點物理傷害" },
        ],
    },
    LegendaryRandomPool {
        item_name: "五芒星盤",
        placeholder: "<隨機一條攻擊或法術火焰點傷>",
        options: &[
            LegendaryRandomOption { normal: "攻擊附加 (5–7) - (7–9) 點火焰傷害", corroded: "攻擊附加 (11–13) - (13–15) 點火焰傷害" },
            LegendaryRandomOption { normal: "法術附加 (5–7) - (7–9) 點火焰傷害", corroded: "法術附加 (11–13) - (13–15) 點火焰傷害" },
        ],
    },
    LegendaryRandomPool {
        item_name: "五芒星盤",
        placeholder: "<隨機一條攻擊或法術冰冷點傷>",
        options: &[
            LegendaryRandomOption { normal: "攻擊附加 (5–7) - (7–9) 點閃電傷害", corroded: "攻擊附加 (11–13) - (13–15) 點閃電傷害" },
            LegendaryRandomOption { normal: "法術附加 (5–7) - (7–9) 點閃電傷害", corroded: "法術附加 (11–13) - (13–15) 點閃電傷害" },
        ],
    },
    LegendaryRandomPool {
        item_name: "五芒星盤",
        placeholder: "<隨機一條攻擊或法術閃電點傷>",
        options: &[
            LegendaryRandomOption { normal: "攻擊附加 (5–7) - (7–9) 點冰冷傷害", corroded: "攻擊附加 (11–13) - (13–15) 點冰冷傷害" },
            LegendaryRandomOption { normal: "法術附加 (5–7) - (7–9) 點冰冷傷害", corroded: "法術附加 (11–13) - (13–15) 點冰冷傷害" },
        ],
    },
    LegendaryRandomPool {
        item_name: "五芒星盤",
        placeholder: "<隨機一條攻擊或法術腐蝕點傷>",
        options: &[
            LegendaryRandomOption { normal: "攻擊附加 (5–7) - (7–9) 點腐蝕傷害", corroded: "攻擊附加 (11–13) - (13–15) 點腐蝕傷害" },
            LegendaryRandomOption { normal: "法術附加 (5–7) - (7–9) 點腐蝕傷害", corroded: "法術附加 (11–13) - (13–15) 點腐蝕傷害" },
        ],
    },
    LegendaryRandomPool {
        item_name: "我即是真理",
        placeholder: "<隨機一條屬性詞綴>",
        options: &[
            LegendaryRandomOption { normal: "+(88–99) 力量", corroded: "+(188–199) 力量" },
            LegendaryRandomOption { normal: "+(88–99) 敏捷", corroded: "+(188–199) 敏捷" },
            LegendaryRandomOption { normal: "+(88–99) 智慧", corroded: "+(188–199) 智慧" },
        ],
    },
    LegendaryRandomPool {
        item_name: "我即是真理",
        placeholder: "<冷卻回復速度或持續時間加成>",
        options: &[
            LegendaryRandomOption { normal: "+(30–40)% 冷卻恢復速度", corroded: "+(50–60)% 冷卻恢復速度" },
            LegendaryRandomOption { normal: "+(30–40)% 技能效果持續時間", corroded: "+(50–60)% 技能效果持續時間" },
        ],
    },
    LegendaryRandomPool {
        item_name: "典獄官的胸針",
        placeholder: "<隨機一條召喚物傷害類型詞綴>",
        options: &[
            LegendaryRandomOption { normal: "你的召喚物只能造成物理傷害", corroded: "你的召喚物只能造成物理傷害 額外 +(8–10)% 召喚物物理傷害" },
            LegendaryRandomOption { normal: "你的召喚物只能造成元素傷害", corroded: "你的召喚物只能造成元素傷害 額外 +(8–10)% 召喚物元素傷害" },
            LegendaryRandomOption { normal: "你的召喚物只能造成腐蝕傷害", corroded: "你的召喚物只能造成腐蝕傷害 額外 +(8–10)% 召喚物腐蝕傷害" },
        ],
    },
    LegendaryRandomPool {
        item_name: "幻影",
        placeholder: "<隨機一條光環詞綴>",
        options: &[
            LegendaryRandomOption { normal: "滿魔時，你擁有 (15–20) 級深層苦痛", corroded: "滿魔時，你擁有 (25–30) 級深層苦痛" },
            LegendaryRandomOption { normal: "滿魔時，你擁有 (15–20) 級武器增幅", corroded: "滿魔時，你擁有 (25–30) 級武器增幅" },
            LegendaryRandomOption { normal: "滿魔時，你擁有 (15–20) 級元素抵抗", corroded: "滿魔時，你擁有 (25–30) 級元素抵抗" },
            LegendaryRandomOption { normal: "滿魔時，你擁有 (15–20) 級法術增幅", corroded: "滿魔時，你擁有 (25–30) 級法術增幅" },
            LegendaryRandomOption { normal: "滿魔時，你擁有 (15–20) 級腐蝕增幅", corroded: "滿魔時，你擁有 (25–30) 級腐蝕增幅" },
        ],
    },
    LegendaryRandomPool {
        item_name: "破碎日環",
        placeholder: "<隨機一條斬擊、破擊、影襲詞綴>",
        options: &[
            LegendaryRandomOption { normal: "額外 +(20–30)% 斬擊傷害", corroded: "額外 +(40–52)% 斬擊傷害" },
            LegendaryRandomOption { normal: "額外 +(24–32)% 幻影傷害", corroded: "額外 +(40–54)% 幻影傷害" },
            LegendaryRandomOption { normal: "消耗破擊蓄能時，該次技能額外 +(34–45)% 範圍傷害", corroded: "消耗破擊蓄能時，該次技能額外 +(57–70)% 範圍傷害" },
        ],
    },
    LegendaryRandomPool {
        item_name: "偽神之蛻",
        placeholder: "<隨機一條屬性增益詞綴>",
        options: &[
            LegendaryRandomOption { normal: "最低的屬性，每 (16–18) 點， +1% 傷害", corroded: "+(12–15)% 全屬性" },
            LegendaryRandomOption { normal: "最低的屬性，每 (16–18) 點， +1% 暴擊傷害", corroded: "+(12–15)% 全屬性" },
            LegendaryRandomOption { normal: "最低的屬性，每 (16–18) 點， +1% 技能範圍", corroded: "+(12–15)% 全屬性" },
            LegendaryRandomOption { normal: "每 4 等級， +3 力量", corroded: "+(12–15)% 全屬性" },
            LegendaryRandomOption { normal: "每 4 等級， +3 敏捷", corroded: "+(12–15)% 全屬性" },
            LegendaryRandomOption { normal: "每 4 等級， +3 智慧", corroded: "+(12–15)% 全屬性" },
        ],
    },
    LegendaryRandomPool {
        item_name: "焚燒不完的世界",
        placeholder: "<隨機一條祝福增益詞綴>",
        options: &[
            LegendaryRandomOption { normal: "每擁有一層堅韌祝福，額外 +(6–8)% 冰冷傷害，上限 8 層", corroded: "每擁有一層堅韌祝福，額外 +(10–12)% 冰冷傷害，上限 8 層" },
            LegendaryRandomOption { normal: "每擁有一層聚能祝福，額外 (-6–-5)% 受到的火焰傷害（疊乘），上限 8 層", corroded: "每擁有一層聚能祝福，額外 (-8–-7)% 受到的火焰傷害（疊乘），上限 8 層" },
        ],
    },
    LegendaryRandomPool {
        item_name: "前人未抵之境",
        placeholder: "<隨機一條項鍊災燼基礎詞綴>",
        options: &[
            LegendaryRandomOption { normal: "你可以施加 1 個額外詛咒", corroded: "你可以施加 2 個額外詛咒" },
            LegendaryRandomOption { normal: "免疫元素異常狀態", corroded: "免疫異常狀態" },
            LegendaryRandomOption { normal: "+(60–80) 攻擊和法術暴擊值", corroded: "+(95–110) 攻擊和法術暴擊值" },
            LegendaryRandomOption { normal: "+(50–70)% 傷害", corroded: "+(85–100)% 傷害" },
            LegendaryRandomOption { normal: "+(8–10)% 元素抗性", corroded: "+(12–15)% 元素抗性" },
            LegendaryRandomOption { normal: "+(30–40)% 技能範圍", corroded: "+(50–55)% 技能範圍" },
            LegendaryRandomOption { normal: "+(15–20)% 技能效果持續時間", corroded: "+(25–30)% 技能效果持續時間" },
        ],
    },
    LegendaryRandomPool {
        item_name: "前人未抵之境",
        placeholder: "<隨機一種星座詞綴>",
        options: &[
            LegendaryRandomOption { normal: "裝備的傳奇裝備中每包含 1 條侵蝕詞綴，獲得 1 層寶瓶座；至少擁有 (6–8) 層寶瓶座時，獲得寶瓶座星耀", corroded: "裝備的傳奇裝備中每包含 1 條侵蝕詞綴，獲得 1 層寶瓶座；至少擁有 5 層寶瓶座時，獲得寶瓶座星耀 +20% 技能效果持續時間" },
            LegendaryRandomOption { normal: "裝備的傳奇裝備中每包含 1 條侵蝕詞綴，獲得 1 層武仙座；至少擁有 (6–8) 層武仙座時，獲得武仙座星耀", corroded: "裝備的傳奇裝備中每包含 1 條侵蝕詞綴，獲得 1 層武仙座；至少擁有 5 層武仙座時，獲得武仙座星耀 +20% 技能效果持續時間" },
            LegendaryRandomOption { normal: "裝備的傳奇裝備中每包含 1 條侵蝕詞綴，獲得 1 層盾牌座；至少擁有 (6–8) 層盾牌座時，獲得盾牌座星耀", corroded: "裝備的傳奇裝備中每包含 1 條侵蝕詞綴，獲得 1 層盾牌座；至少擁有 5 層盾牌座時，獲得盾牌座星耀 +20% 技能效果持續時間" },
        ],
    },
    LegendaryRandomPool {
        item_name: "混亂終焉",
        placeholder: "<隨機一條六神的恩澤詞綴>",
        options: &[
            LegendaryRandomOption { normal: "每 1 層堅韌祝福， +5% 近戰傷害", corroded: "每 1 層堅韌祝福， +(6–7)% 近戰傷害" },
            LegendaryRandomOption { normal: "堅韌祝福達到上限時，擊中 +50% 機率造成癱瘓", corroded: "堅韌祝福達到上限時，擊中 +70% 機率造成癱瘓" },
            LegendaryRandomOption { normal: "每有 1 層堅韌祝福，每秒自然恢復 0.2% 生命", corroded: "每有 1 層堅韌祝福，每秒自然恢復 (0.2–0.3)% 生命" },
            LegendaryRandomOption { normal: "擁有堅韌祝福時， +(2800–3200) 護甲值", corroded: "擁有堅韌祝福時， +(4000–4400) 護甲值" },
            LegendaryRandomOption { normal: "受擊時， +50% 機率獲得一層堅韌祝福", corroded: "受擊時， +70% 機率獲得一層堅韌祝福" },
            LegendaryRandomOption { normal: "當你處於屏障狀態時， +(7–9)% 護盾返還", corroded: "當你處於屏障狀態時， +(11–13)% 護盾返還" },
            LegendaryRandomOption { normal: "當你處於屏障狀態時， +(70–75)% 持續傷害", corroded: "當你處於屏障狀態時， +(90–100)% 持續傷害" },
            LegendaryRandomOption { normal: "當你處於屏障狀態時， +(45–54)% 腐蝕抗性", corroded: "當你處於屏障狀態時， +(60–72)% 腐蝕抗性" },
            LegendaryRandomOption { normal: "+(40–45)% 屏障吸收量", corroded: "+(50–60)% 屏障吸收量" },
            LegendaryRandomOption { normal: "+40% 迷蹤效果", corroded: "+60% 迷蹤效果" },
            LegendaryRandomOption { normal: "具有迷蹤時，攻擊和法術附加 (6–7) - (95–102) 點閃電傷害", corroded: "具有迷蹤時，攻擊和法術附加 (8–9) - (125–132) 點閃電傷害" },
            LegendaryRandomOption { normal: "具有迷蹤時， +(3600–3900) 閃避值", corroded: "具有迷蹤時， +(4500–5000) 閃避值" },
            LegendaryRandomOption { normal: "每有 1 層靈動祝福， +(8–10)% 投射物傷害", corroded: "每有 1 層靈動祝福， +(13–16)% 投射物傷害" },
            LegendaryRandomOption { normal: "靈動祝福達到上限時，免疫麻痺", corroded: "靈動祝福達到上限時，免疫麻痺 爆擊必定造成麻痺" },
            LegendaryRandomOption { normal: "擁有靈動祝福時， +(8–10)% 機率避免傷害", corroded: "擁有靈動祝福時， +(11–12)% 機率避免傷害" },
            LegendaryRandomOption { normal: "每移動 2 米，有 30% 機率獲得靈動祝福", corroded: "每移動 2 米，有 50% 機率獲得靈動祝福" },
            LegendaryRandomOption { normal: "聚能祝福達到上限時，免疫冰封", corroded: "聚能祝福達到上限時，免疫冰封 造成冰冷傷害時，造成冰結" },
            LegendaryRandomOption { normal: "每有 1 層聚能祝福， +5% 法術傷害", corroded: "每有 1 層聚能祝福， +(6–7)% 法術傷害" },
            LegendaryRandomOption { normal: "每有 1 層聚能祝福， +4% 暴擊傷害", corroded: "每有 1 層聚能祝福， +(5–6)% 暴擊傷害" },
            LegendaryRandomOption { normal: "暴擊時， +(12–20)% 機率獲得 1 層聚能祝福", corroded: "暴擊時， +(25–30)% 機率獲得 1 層聚能祝福" },
            LegendaryRandomOption { normal: "擁有聚能祝福時， +(20–25)% 施法速度", corroded: "擁有聚能祝福時， +(30–34)% 施法速度" },
            LegendaryRandomOption { normal: "+40% 戰意效果", corroded: "+60% 戰意效果" },
            LegendaryRandomOption { normal: "非暴擊時，獲得 3 點戰意值", corroded: "暴擊時，獲得 3 點戰意值" },
            LegendaryRandomOption { normal: "每 (9–10) 點戰意值， +7% 傷害", corroded: "每 (9–10) 點戰意值， +(9–10)% 傷害" },
            LegendaryRandomOption { normal: "擁有戰意時，免疫創傷", corroded: "擁有戰意時， +20% 體型" },
        ],
    },
    LegendaryRandomPool {
        item_name: "不軌律",
        placeholder: "<隨機一條法術迸發上限詞綴>",
        options: &[
            LegendaryRandomOption {
                normal: "每有 1 層法術迸發上限， +(60–80)% 傷害，最多 +320%",
                corroded: "每有 1 層法術迸發上限， +(90–100)% 傷害，最多 +400%",
            },
            LegendaryRandomOption {
                normal: "每有 1 層法術迸發上限， +(40–60)% 技能範圍，最多 +240%",
                corroded: "每有 1 層法術迸發上限， +(70–100)% 技能範圍，最多 +320%",
            },
            LegendaryRandomOption {
                normal: "每有 1 層法術迸發上限， +(40–50)% 投射物速度，最多 +200%",
                corroded: "每有 1 層法術迸發上限， +(55–60)% 投射物速度，最多 +240%",
            },
        ],
    },
];

pub fn legendary_random_pool(item_name: &str, placeholder: &str) -> Option<&'static LegendaryRandomPool> {
    TLIDB_LEGENDARY_RANDOM_POOLS
        .iter()
        .find(|p| p.item_name == item_name && p.placeholder == placeholder)
        .or_else(|| {
            TLIDB_LEGENDARY_RANDOM_POOLS
                .iter()
                .find(|p| p.placeholder == placeholder)
        })
}
