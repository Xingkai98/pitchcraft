//! Football Manager clone — match engine (P0).
//!
//! 纯逻辑、平台无关的事件引擎：数据进、事件流出，不假设文件系统/命令行。
//! 可被 WASM 与 Tauri 内嵌两种方式消费。
//!
//! 设计（对齐 OpenSpec change p0-event-to-pitch）：
//! - 事件 = 一次决策的产物（对齐 FM 切片），不是物理帧。
//! - 坐标 = 球场归一化 (0-1)，x 左门线→右门线，y 下边线→上边线。
//! - 确定性：种子 RNG（同种子同配置 → 同事件流）。
//! - 纯随机事件流 + 简单约束（Q1/Q9）：传球朝队友、射门在对方半场、带球朝对方球门。

mod motion;
mod rng;
#[cfg(target_arch = "wasm32")]
mod wasm;

// C1a S1：时间常量的唯一来源是 `motion.rs`；此处 re-export 给集成测试/调用方。
pub use motion::{BEAT_DT, DECISION_DT, SIM_DT};
use motion::A_MAX;
// C1a S2a：规划目标（归一化）与运动模式；`Target` 暂不迁移米制（S2c）。
use motion::{ArriveMode, MotionMode, MotionState, Target};

/// #15A 比赛行为观察 sidecar（独立模块：不改 `simulate()`、不碰 RNG 与模拟决策）。
pub mod observation;

pub use rng::SeededRng;

/// 事件类型枚举（v2：新增 beat 节拍；v1 类型保留；goal 由 shot.result=goal 表达；
/// 本轮试点：新增 foul——犯规/纪律牌，随后任意球由 detail="free_kick" 的 pass 表达）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventType {
    Lineup,
    Kickoff,
    Whistle,
    Pass,
    Dribble,
    Shot,
    Tackle,
    Interception,
    Substitution,
    OffBallRun,
    Beat,
    Foul,
}

impl EventType {
    pub fn as_str(&self) -> &'static str {
        match self {
            EventType::Lineup => "lineup",
            EventType::Kickoff => "kickoff",
            EventType::Whistle => "whistle",
            EventType::Pass => "pass",
            EventType::Dribble => "dribble",
            EventType::Shot => "shot",
            EventType::Tackle => "tackle",
            EventType::Interception => "interception",
            EventType::Substitution => "substitution",
            EventType::OffBallRun => "off_ball_run",
            EventType::Beat => "beat",
            EventType::Foul => "foul",
        }
    }
}

/// beat 节拍的单个跑位球员（movers 数组元素）。
#[derive(Debug, Clone)]
pub struct Mover {
    pub id: i32,
    pub from_x: f64,
    pub from_y: f64,
    pub to_x: f64,
    pub to_y: f64,
    pub speed: f64,
    pub action: String,
}

/// beat 节拍的 main（带球/控球，carrier 每持球 tick 都发）。
#[derive(Debug, Clone)]
pub struct MainAction {
    pub subject: i32,
    pub x: f64,
    pub y: f64,
    pub x2: f64,
    pub y2: f64,
    pub speed: f64,
    pub touch_freq: f64,
}

/// C1a S3a：一个段边界待发射的 beat。
///
/// 生产段所有 `emit_*` / `finalize_*` / `advance_*` 只写 [`MatchState::pending_beat`]，
/// 由 `emit_segment` 在每个边界统一 push（全生产段唯一 beat 发射点）。同一界面的
/// finalize 与 decision 两个 producer 按字段合并，见 [`MatchState::set_pending_beat`]。
#[derive(Debug, Clone)]
struct BeatPayload {
    main: Option<MainAction>,
    ball: Option<BallState>,
    movers: Vec<Mover>,
    /// C1a S3b：开放比赛段长；legacy producer 写 `None`（本切片非开放状态仍 2Hz）。
    dt: Option<f64>,
}

/// C1a S2a：无球目标/动作分类（mover 的 `action` 字符串的强类型镜像）。
///
/// 值只用于把 planner 的目标与旧 mover 的 `action` 串一一对应；`as_str` 必须逐字保持
/// 旧字符串（`run` / `close_down` / `chase` / `keeper_return`），否则事件流改变。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActionKind {
    Run,
    CloseDown,
    Chase,
    KeeperReturn,
    Dribble,
}

impl ActionKind {
    fn as_str(self) -> &'static str {
        match self {
            ActionKind::Run => "run",
            ActionKind::CloseDown => "close_down",
            ActionKind::Chase => "chase",
            ActionKind::KeeperReturn => "keeper_return",
            ActionKind::Dribble => "dribble",
        }
    }
}

/// C1a：`plan_carrier_target` 的输出（S2c 起 `from`/`target` 均为米制）。
///
/// `target` 是**未按 max_step 截断**的规划目标（目标保持语义）；适配器
/// `carrier_move` 在米制空间按 `speed × DECISION_DT` 截断后转归一化发射。
#[derive(Debug, Clone, Copy)]
struct CarrierTarget {
    subject: i32,
    from: (f64, f64),
    target: (f64, f64),
    speed: f64,
    touch_freq: f64,
}

/// beat 节拍的松散球（beat.ball，滚动轨迹）。
#[derive(Debug, Clone)]
pub struct BallState {
    pub x: f64,
    pub y: f64,
    pub x2: f64,
    pub y2: f64,
    pub speed: f64,
    pub loose: bool,
}

/// 一条事件。字段对齐协议草案 v1。
/// 基础字段（t/type/subject/x/y）必填；类型相关字段可选。
#[derive(Debug, Clone)]
pub struct Event {
    pub t: f64,             // 比赛时间（秒）
    pub type_: EventType,   // 事件类型
    pub subject: i32,       // 主球员 id（0-10 home，11-21 away）
    pub x: f64,             // 发生位置（归一化 0-1）
    pub y: f64,             // 发生位置（归一化 0-1）
    pub from: Option<i32>,  // 来源球员 id（pass 的传球者）
    pub to: Option<i32>,    // 目标球员 id（pass 的接球者）
    pub interceptor: Option<i32>, // 拦截者 id（pass result=intercepted 用：谁断下传球）
    pub carrier: Option<i32>, // 被铲者 id（v2 tackle；v1 的 to 身份语义迁移到 carrier）
    pub x2: Option<f64>,    // 目标位置 x（pass 落点 / shot 方向 / dribble 终点）
    pub y2: Option<f64>,    // 目标位置 y
    pub result: Option<String>, // 结果（success/fail/goal/saved/off_target；v2 shot 三值 goal/saved/off_target）
    pub speed: Option<f64>, // 球速/带球速度（m/s）
    pub touch_freq: Option<f64>, // 带球触球频率（次/秒）
    pub lead: Option<f64>,  // 传球提前量
    pub receiver_x: Option<f64>, // 接球者当前位置 x（pass 用，画面让接球者从这跑到落点，不瞬移）
    pub receiver_y: Option<f64>, // 接球者当前位置 y
    pub loose_x: Option<f64>,    // 抢断弹开点 x（tackle 用，球被捅开后滚向的位置）
    pub loose_y: Option<f64>,    // 抢断弹开点 y
    pub carrier_from_x: Option<f64>, // 被铲者带球起点 x（tackle 用，画面演"带球中被抢"）
    pub carrier_from_y: Option<f64>, // 被铲者带球起点 y
    pub subject_end_x: Option<f64>,  // 抢断者(subject)结算终点 x（tackle 用，高亮末两球员空间分离）
    pub subject_end_y: Option<f64>,  // 抢断者(subject)结算终点 y
    pub carrier_end_x: Option<f64>,  // 被抢者(carrier)结算终点 x
    pub carrier_end_y: Option<f64>,  // 被抢者(carrier)结算终点 y
    pub keeper_x: Option<f64>,   // 门将当前位置 x（shot 用，画面让门将从实位扑救，不瞬移）
    pub keeper_y: Option<f64>,   // 门将当前位置 y
    pub score: Option<String>, // 比分（whistle/goal 时）
    pub detail: Option<String>, // 附加说明
    pub card: Option<String>, // 纪律牌（foul 事件：无牌缺省 / "yellow" / "red"）
    pub h: Option<f64>,         // 球高度（归一化 0-1，P6 批次1；pass/shot 高亮带弧线高度，viewer 用球大小表示）
    // P27（#25 阶段 1）出界 pass 显式字段（仅 result="out" 时出现）：
    pub out_pos: Option<(f64, f64)>, // 真实越界坐标（可 <0 / >1；x2/y2 仍是场内投影点）
    pub out_side: Option<String>,    // 出界边："goal_line"（底线）| "sideline"（边线）
    pub players: Option<Vec<(i32, f64, f64)>>, // lineup 事件的 22 球员站位 (id, x, y)
    // v2 beat 专用字段：beat 事件只输出 movers/main/ball，无顶层 subject/x/y。
    pub movers: Option<Vec<Mover>>, // beat: 并行跑位数组（增量，只含移动球员）
    pub main: Option<MainAction>,   // beat: 持球者带球/控球（carrier，main-only）
    pub ball: Option<BallState>,    // beat: 松散球（loose:true，滚动轨迹）
    /// C1a S3b：beat 段长（秒）。**只有开放比赛（10Hz 段边界 S=B∪D）的 beat 带 dt**；
    /// 本切片非开放状态仍按 2Hz legacy 段推进，字段缺省。`t + dt` == 下一边界
    /// （beat 或同刻非 beat 事件；终场末段 `t + dt == dur`）。design D2.3/D5.2。
    pub dt: Option<f64>,
}

impl Default for Event {
    fn default() -> Self {
        Event {
            t: 0.0, type_: EventType::Lineup, subject: 0, x: 0.0, y: 0.0,
            from: None, to: None, interceptor: None, carrier: None, x2: None, y2: None, result: None,
            speed: None, touch_freq: None, lead: None,
            receiver_x: None, receiver_y: None, loose_x: None, loose_y: None,
            carrier_from_x: None, carrier_from_y: None, subject_end_x: None, subject_end_y: None,
            carrier_end_x: None, carrier_end_y: None, keeper_x: None, keeper_y: None,
            score: None, detail: None, card: None, h: None, players: None,
            out_pos: None, out_side: None,
            movers: None, main: None, ball: None,
            dt: None,
        }
    }
}

impl Event {
    /// 序列化为 JSON 行（简单手写，无 serde 依赖，保持零依赖从零写）。
    /// 只输出非 None 的字段。beat 特判：无顶层 subject/x/y，输出 movers/main/ball。
    pub fn to_json(&self) -> String {
        let mut parts = Vec::new();
        parts.push(format!("\"t\":{:.3}", self.t));
        parts.push(format!("\"type\":\"{}\"", self.type_.as_str()));
        if self.type_ == EventType::Beat {
            // C1a S3b：开放比赛段长（design D2.3）；缺省 = 本切片非开放 legacy beat。
            if let Some(dt) = self.dt {
                parts.push(format!("\"dt\":{:.3}", dt));
            }
            if let Some(movers) = &self.movers {
                let inner: Vec<String> = movers.iter().map(|m| {
                    format!("{{\"id\":{},\"from_x\":{:.4},\"from_y\":{:.4},\"to_x\":{:.4},\"to_y\":{:.4},\"speed\":{:.1},\"action\":\"{}\"}}",
                        m.id, m.from_x, m.from_y, m.to_x, m.to_y, m.speed, m.action)
                }).collect();
                parts.push(format!("\"movers\":[{}]", inner.join(",")));
            }
            if let Some(m) = &self.main {
                parts.push(format!("\"main\":{{\"type\":\"dribble\",\"subject\":{},\"x\":{:.4},\"y\":{:.4},\"x2\":{:.4},\"y2\":{:.4},\"speed\":{:.1},\"touch_freq\":{:.1}}}",
                    m.subject, m.x, m.y, m.x2, m.y2, m.speed, m.touch_freq));
            }
            if let Some(b) = &self.ball {
                parts.push(format!("\"ball\":{{\"x\":{:.4},\"y\":{:.4},\"x2\":{:.4},\"y2\":{:.4},\"speed\":{:.1},\"loose\":{}}}",
                    b.x, b.y, b.x2, b.y2, b.speed, b.loose));
            }
            return format!("{{{}}}", parts.join(","));
        }
        parts.push(format!("\"subject\":{}", self.subject));
        parts.push(format!("\"x\":{:.4}", self.x));
        parts.push(format!("\"y\":{:.4}", self.y));
        if let Some(f) = self.from { parts.push(format!("\"from\":{}", f)); }
        if let Some(t) = self.to { parts.push(format!("\"to\":{}", t)); }
        if let Some(i) = self.interceptor { parts.push(format!("\"interceptor\":{}", i)); }
        if let Some(c) = self.carrier { parts.push(format!("\"carrier\":{}", c)); }
        if let Some(x) = self.x2 { parts.push(format!("\"x2\":{:.4}", x)); }
        if let Some(y) = self.y2 { parts.push(format!("\"y2\":{:.4}", y)); }
        if let Some(r) = &self.result { parts.push(format!("\"result\":\"{}\"", r)); }
        if let Some(s) = self.speed { parts.push(format!("\"speed\":{:.1}", s)); }
        if let Some(t) = self.touch_freq { parts.push(format!("\"touch_freq\":{:.1}", t)); }
        if let Some(l) = self.lead { parts.push(format!("\"lead\":{:.2}", l)); }
        if let Some(rx) = self.receiver_x { parts.push(format!("\"receiver_x\":{:.4}", rx)); }
        if let Some(ry) = self.receiver_y { parts.push(format!("\"receiver_y\":{:.4}", ry)); }
        if let Some(x) = self.loose_x { parts.push(format!("\"loose_x\":{:.4}", x)); }
        if let Some(y) = self.loose_y { parts.push(format!("\"loose_y\":{:.4}", y)); }
        if let Some(x) = self.carrier_from_x { parts.push(format!("\"carrier_from_x\":{:.4}", x)); }
        if let Some(y) = self.carrier_from_y { parts.push(format!("\"carrier_from_y\":{:.4}", y)); }
        if let Some(x) = self.subject_end_x { parts.push(format!("\"subject_end_x\":{:.4}", x)); }
        if let Some(y) = self.subject_end_y { parts.push(format!("\"subject_end_y\":{:.4}", y)); }
        if let Some(x) = self.carrier_end_x { parts.push(format!("\"carrier_end_x\":{:.4}", x)); }
        if let Some(y) = self.carrier_end_y { parts.push(format!("\"carrier_end_y\":{:.4}", y)); }
        if let Some(x) = self.keeper_x { parts.push(format!("\"keeper_x\":{:.4}", x)); }
        if let Some(y) = self.keeper_y { parts.push(format!("\"keeper_y\":{:.4}", y)); }
        if let Some(s) = &self.score { parts.push(format!("\"score\":\"{}\"", s)); }
        if let Some(d) = &self.detail { parts.push(format!("\"detail\":\"{}\"", d)); }
        if let Some(c) = &self.card { parts.push(format!("\"card\":\"{}\"", c)); }
        if let Some(h) = self.h { parts.push(format!("\"h\":{:.2}", h)); }
        // P27 出界字段：out_side（枚举串）+ out_pos（真实越界坐标，**不 clamp**——4 位小数，
        // 可 <0 / >1；viewer 协议对 out_pos 只校验有限数、不做 [0,1] 范围校验）。
        if let Some(side) = &self.out_side { parts.push(format!("\"out_side\":\"{}\"", side)); }
        if let Some((opx, opy)) = self.out_pos { parts.push(format!("\"out_pos\":[{:.4},{:.4}]", opx, opy)); }
        if let Some(players) = &self.players {
            let inner: Vec<String> = players.iter().map(|(id, x, y)| {
                let team = if *id <= 10 { "home" } else { "away" };
                format!("{{\"id\":{},\"team\":\"{}\",\"x\":{:.4},\"y\":{:.4}}}", id, team, x, y)
            }).collect();
            parts.push(format!("\"players\":[{}]", inner.join(",")));
        }
        format!("{{{}}}", parts.join(","))
    }
}

/// 当前引擎/协议模型版本（**当前 = 11**）。
/// v1：P27 之前的出界编码（出界 pass 走 `result:"contested"` + `detail:"out_*"`，落点 clamp01）。
/// v2：P27 出界协议迁移（出界 pass 显式 `result:"out"` + `out_side` + 真实越界 `out_pos`）。
/// v3：P29 射门机会迁移（射门由 hazard 五因子涌现，非槽强制；`shot_setup` 可被抢断打断）——
///     **第一个改变可观测行为的版本**（事件流变、golden 重基线、频率变）。
/// v4：P30 防守接触竞争迁移（抢断/犯规统一打分选一 + 三层 cooldown，删 `same_pair`/`far`）——
///     防守侧与射门侧对称涌现，事件流再次改变（golden 重基线）。
/// v5：P31 删槽位 + 涌现频率（自然 deadline 驱动）。
/// v6：P34（#53）同队米制间距分离（`SAME_TEAM_MIN_DIST_M`）——统一分离提交改变 mover/main
///     终点与部分事件字段（接球点/门将扑救点/开球落点等先与队友分离），事件流再次改变
///     （golden 重基线）。
/// v7：#104 体积重标定（`OPEN_PLAY_SHOT_ENGAGE_SHIFT` −3.4 / `BASE_DEF_TACKLE` −0.65 /
///     `BASE_DEF_FOUL` −0.06）——射门与抢断一起抬到真实量级（7.755→17.095、9.41→30.38/场），
///     事件量级与序列全部改变（golden 重基线）。
/// v8：p143r-v4 四层机制（球导向跑位 / 开放局逼抢 / 事件密度 / 传球选择 + 对抗几何）——
///     事件流再次改变（golden 重基线）。
/// v9：M5 射门分桶重标定（禁区弧 `7/22`→`3/22`、远射 `4/11`→`2/11`）+ `sample_shot_target`
///     禁区内体量 58%→70% + `l3_shot_ratios` 尺子口径由板条改罚球区矩形——事件流改变
///     （golden 重基线）。**同一版本内并入 M1b（门将出/退目标，见常量 `GK_COME_OUT_SLOPE`）**。
/// v10：C3 传球飞行填拍——`tick_filling_flight` 在「原飞行 < 0.95s 且距离 ≥ 0.5m」时把上报
///     `speed` 改写为 `距离 / 0.95`（viewer 的球飞行动画据此填满一拍；出界 pass 同样填拍）。
///     **位置/决策/时间戳逐位不变，只有 `speed` 字段值与 `stream_hash` 变**——机器判据是
///     `tests/realism.rs::gm_v10_is_v9_plus_speed_field_only`（掩掉 `"speed"` 后 v9/v10 逐 seed
///     同哈希；该测试比对的是**两份冻结 golden 文件**，不依赖当前引擎行为）。
/// v11：C1 子拍 + 球程快段（2026-10-28/29 的 goal 循环）——决策拍 1 Hz→2 Hz（全部 tick 常量按
///     `TPF` 重标为秒语义）、射门掷定改每秒率（`per_second_hazard`）并水平重锚、fill 改为
///     `0.95 × DECISION_DT`、移动层近球冲刺 + `FOUL_BEATEN_GAIN`、传球价值加横向转移项、
///     长传拦截加成按前向分量缩放、`OPEN_BOX_SHOT_*` 门前优先档。**行为与事件流全量改变**
///     （golden 重基线到 `tests/golden-v11/`）；逐项出处见 `.scratch/notes/RECORD.md` 的 R2–R5c 节。
/// golden 基线按此版本分目录；旧版本基线保留不覆盖，供逐 seed 回归对比（D6）。
pub const MODEL_VERSION: u32 = 11;

/// 最小 config 形状（S3 修复）：`{ match_duration_seconds }`。
/// P0 演示：`demo_mode: true` 时产出精简事件序列（各类型 1-2 个），便于逐动作观看。
/// P27：`model_version` 标记事件流协议版本（v1 = P27 之前，v2 = P27 出界协议迁移起，
/// v3 = P29 射门机会迁移起，v4 = P30 防守接触竞争起，v5 = P31 删槽位 + 涌现频率起，
/// v6 = P34 同队米制间距分离起）。
/// **当前只用于 golden 目录选择**（v1 `tests/golden/` … v10 `tests/golden-v10/`、
/// v11 `tests/golden-v11/`，旧基线保留不覆盖），
/// **不切换引擎行为**——同一代码对所有版本都产出相同事件流，旧基线是相应时点引擎的冻结产物。
#[derive(Debug, Clone, Copy)]
pub struct MatchConfig {
    pub match_duration_seconds: f64,
    pub demo_mode: bool,
    pub model_version: u32,
}

impl MatchConfig {
    pub fn default_() -> Self {
        MatchConfig { match_duration_seconds: 5400.0, demo_mode: false, model_version: MODEL_VERSION }
    }
}

/// 球场真实尺寸（米）：归一化距离换算真实距离用。
pub const PITCH_LENGTH_M: f64 = 105.0;
pub const PITCH_WIDTH_M: f64 = 68.0;

// ---- 抢断参数（Phase B 常量；将来接战术票据04 / 属性票据05，替换为计算值）----
/// 就近阈值（米）：距持球者最近的防守者超过此距离则不产 tackle（避免跨半场逼抢）。
/// v2 标定：高亮 ~200/场 × tackle 掷出 32% × 贴防率 ≈ 目标 8-15 次/场 → 阈值 12m。
pub const TACKLE_DISTANCE_THRESHOLD_METERS: f64 = 12.0;
/// 抢断积极性（pilot 语义更新）：P7 起是「贴防时真的去抢」的概率（掷骰子）；
/// **P30 起改为打分基线**——同一几何下积极性越高，`score_tackle` 越高（不再消耗 RNG，
/// 「是否上抢」由几何 + 冷却的打分竞争决定，见 `select_defensive_action`）。
pub const TACKLE_EAGERNESS: f64 = 0.5;
/// 抢断成功率（success/fail 各半，用户确认 50/50）。
/// **p143r-v4 起仅作退路**：开放局的抢断成败改为几何 sigmoid（见 `TACKLE_GEOM_*`），
/// 本常量只在几何通道关闭（`TACKLE_GEOM_ENABLED = false`）时生效——保留它是为了让
/// 「平抛 50/50」这条旧语义仍可逐字复现（用于对照与守卫）。
pub const TACKLE_SUCCESS_RATE: f64 = 0.5;

// ---- p143r-v4 事件层（evt）：传球目标价值函数 + 对抗几何 ----
/// 传球目标选择：用**价值函数**在多候选队友里打分取最高，替代「传最近队友」。
/// 键控（`true`）→ 价值函数；`false` → 「传最近」（旧语义，用于对照与守卫）。
const PASS_SELECTION_ENABLED: bool = true;
/// 价值项权重（均以「归一化到 [0,1] 的量」为输入，故可直接相加）。量纲见 `pass_score`。
/// 前向推进权重：偏好沿进攻轴推进的落点（归一化米）。
const PASS_W_FORWARD: f64 = 0.8;
/// 空间权重：偏好落点处最近对方防守者的距离（越空越好，`PASS_OPEN_CAP_M` 封顶）。
const PASS_W_OPEN: f64 = 0.5;
/// 距离惩罚：偏好短传（归一化米）——传球越长越容易被拦截。
const PASS_W_LENGTH: f64 = 1.0;
/// 空间裕度权重：落点前方到最近对方球员的纵向空当（越开阔越好）。
const PASS_W_SPACE: f64 = 1.0;
/// **横向转移（switch of play）权重**：偏好落点与持球者的横向差 |Δy|（归一化）。
/// 动机：快段（传球）球程是盲测的判别轴；长**前向**传球会把接球点推近球门、改变
/// 射门/犯规/角球构成（R5b），而长**横向**转移在不大幅推进 x 的前提下增加球程。
/// 0 = 关闭（V1 基线）。
const PASS_W_LATERAL: f64 = 1.0;
/// 「正好在前方」的窄奖励：落点比持球者前 `PASS_AHEAD_TARGET`（归一化）时给满，
/// 偏离越大奖励线性衰减到 0——这条鼓励「一脚向前的直塞」而不是「稍稍向前」。
const PASS_AHEAD_TARGET: f64 = 0.2;
/// 反乒乓（记忆）权重：上一次传球的**有向对**被反转（A→B 后立刻 B→A）时扣分——
/// 消除「两人对倒」的观感缺陷（用户尺度最刺眼的问题）。
const PASS_W_ANTI_PINGPONG: f64 = 0.8;
/// 空间封顶（米）：最近防守者距离达到此值即视作「完全开阔」（避免无限大的空间项压倒其余项）。
const PASS_OPEN_CAP_M: f64 = 25.0;
/// 传球目标是否排除门将（`true` = 不把球回做给门将）。
const PASS_NO_GK: bool = true;

/// 对抗（tackle）成败是否按**几何**决定。`true` → sigmoid（见 `TACKLE_GEOM_*`）；
/// `false` → 平抛 `TACKLE_SUCCESS_RATE`（旧语义）。几何化是「技术好的防守者抢断成功率更高」
/// 的落点：贴身度 / 迎面逼近抬高成功率，背后回追（坏角度）压低成功率。
const TACKLE_GEOM_ENABLED: bool = true;
/// 几何 sigmoid 的线性项系数（logit 尺度）：
///   `logit = BASE + CLOSE·贴身度 + APPROACH·迎面逼近 − BAD·坏角度`，`p = sigmoid(logit)`。
/// 在「贴身满 / 迎面满 / 无坏角度」（logit = −1.2 + 1.8 + 1.8 = 2.4 → p ≈ 0.917）与
/// 「不贴身 / 回追」（logit = −1.2 − 1.6 = −2.8 → p ≈ 0.057）之间拉开成败比。
const TACKLE_GEOM_BASE: f64 = -1.2;
const TACKLE_GEOM_CLOSE: f64 = 1.8;
const TACKLE_GEOM_APPROACH: f64 = 1.8;
const TACKLE_GEOM_BAD_ANGLE: f64 = 1.6;
/// 弹开距离（归一化，与 viewer config.interpretation.tackle.deflectDistance 对齐）。
pub const TACKLE_DEFLECT_DISTANCE: f64 = 0.05;
/// 抢断结算两球员最小间距（归一化）：tackle 结束后 subject(防守者) 与 carrier(被抢者) 不得同点重合，
/// 至少相隔 ~0.03（x 向 ≈3.2m / y 向 ≈2.0m，视觉可分辨两圆点）。success：被抢者沿背离防守者方向
/// 回撤 GAP；fail：防守者停在被抢者外侧 GAP 处（不贴身）。
pub const TACKLE_SETTLE_GAP_NORM: f64 = 0.03;

// ---- P13 fix：失败传球参数（拦截 / 传失）----
/// 拦截概率按"最近对方外场球员到落点距离"分档（米）：
/// ≤ TIGHT 贴防（压迫下传球）→ TIGHT 档；≤ MID 中距 → MID 档；更远 → FAR 档。
pub const INTERCEPT_D_TIGHT_M: f64 = 6.0;
pub const INTERCEPT_D_MID_M: f64 = 12.0;
pub const INTERCEPT_P_TIGHT: f64 = 7.5;
pub const INTERCEPT_P_MID: f64 = 4.5;
pub const INTERCEPT_P_FAR: f64 = 2.0;
/// 长传阈值（米）：> 此距离拦截率加成（长传在空中时间长更易被断）；> VERY_LONG 额外加成。
pub const LONG_PASS_M: f64 = 22.0;
pub const VERY_LONG_PASS_M: f64 = 35.0;
pub const LONG_PASS_INTERCEPT_BONUS: f64 = 7.0;
pub const VERY_LONG_PASS_INTERCEPT_BONUS: f64 = 8.0;
/// 拦截概率上限（%）：贴防 + 长传加成叠加后的封顶值。P32 起提到具名常量——自洽硬门要断言
/// 极端贴防场景的整数 roll 命中宽度恰为 `ceil(cap)` = 60（不是浮点漂移值）。
pub const INTERCEPT_P_CAP: f64 = 60.0;
/// 传失概率（%）：有压力传球中失准（落点变松散球，双方可争，不直接丢球权）。
pub const PASS_MISS_P: f64 = 2.5;

// ---- 犯规 / 纪律牌参数（本轮试点：fouls-cards）----
/// 犯规来源：开放比赛持球段派生（槽位模型只有 24 槽/场，真实 ~21 犯规/场不可能全由槽位承担；
/// 犯规须从 ~370 次/场的过渡传球之间的 carrier 持球段产生）。触发条件：防守方有球员
/// ≤ FOUL_PRESS_DIST_M 贴身持球者（真实犯规多发生在逼抢/缠斗），carrier 非门将、
/// 距所攻球门 > BOX_DIST_M（禁区内防守犯规 = 点球，本试点不做点球 → 禁区内不产犯规）。
/// 频率由「防守动作打分选一」标定（P30 起，见 `score_foul` / `FOUL_PRESS_DIST_M` 为本条资格门槛）。
///
/// **C1a S3b 接触标定：8.0 → 6.7。** 开放比赛 10Hz 连续积分让防守者整段保持贴身，
/// 同一批决策机会点上的 `dist_m` 分布整体左移，犯规从 S5a 的 23.6/场升到官方
/// 401–600 的 30.5/场（train 1–80 基线 31.0）。资格阈值与 `foul_closeness` 同尺度
/// 收到 6.7m 后，犯规回到带内：
/// 24.2（train 1–160）/ 23.9（val 201–320）/ 23.6（final 401–600，标定期读数；
/// 盲区修复后官方复跑 23.81），而抢断、射门、
/// 传球成功率、角球带不动。最终预算夹具 [1,2,3,6,17] 复核（2026-12-08）：6.65 也可行，
/// 6.6/6.8 在官方 401–600 门红；6.7 保留是为了更大的 boundary 样本（11 vs 7）与
/// 20-seed 余量（5.06cm vs 4.74cm），不再声称“6.7 是保门最低值”（读数与门禁见
/// `openspec/changes/p1-motion-integration/notes/s3b-contact-calibration.md` §5.1）。
pub const FOUL_PRESS_DIST_M: f64 = 6.7;
/// 黄牌率（无牌犯规中）：犯规 ~24/场 × 13% ≈ ~3.1 黄事件/场（带 [2.5,5]；真实 3.8）。
/// 同人第二黄自动升级红（真实规则）——威慑折扣把二黄升级压到 ~0.2 红/场量级。
pub const CARD_YELLOW_P: f64 = 0.13;
/// 红牌率（直红，‰档独立于黄）：犯规 ~25/场 × 0.35% ≈ ~0.09 直红/场（真实 0.12）；另有二黄累计红。
pub const CARD_RED_P: f64 = 0.0035;
/// 吃黄球员的犯规**威慑**（真实：吃黄后收敛，避免再吃一黄罚下）。P30 前的语义是「犯规概率乘
/// 折扣」；P30 起犯规并入防守打分，折扣相应变为**打分惩罚权重**（`FOUL_YELLOW_PENALTY`）——
/// 吃黄者同一几何下犯规分更低，于是更少犯规。它只影响犯规倾向，不影响黄牌/红牌自身概率
/// （已吃黄者若再犯规，二黄升级红照常判定）。
pub const FOUL_YELLOWED_DETERRENCE: f64 = 0.35;
/// 犯规类型分布（roll 百分比分档，事件 detail=foul_<type>）：tackle(抢截犯规)/hold(拉拽)/
/// push(推人)/trip(绊人)/handball(手球)。真实构成以 tackle 型为主（~60%），handball 最少。
pub const FOUL_TYPE_TACKLE_P: u64 = 55;
pub const FOUL_TYPE_HOLD_P: u64 = 15;
pub const FOUL_TYPE_PUSH_P: u64 = 12;
pub const FOUL_TYPE_TRIP_P: u64 = 13;
/// 任意球由 detail="free_kick" 的 pass 表达（复用 pass 演绎层；发球者就地从犯规点发出）。
/// 犯规主体恒为防守方、球权保留给被犯规方 → 任意球重开给当前 possession 方。

// ---- P30 防守接触竞争（#25 阶段 2C）----
//
// 抢断/犯规/封堵/跟防从「独立判定 + 补丁式成功率修正（same_pair/far）」改为
// 「每个防守机会点按 score 取最高」（D2/D4）。打分是**纯函数**（几何 + 局部冷却 → 4 个 score，
// 零 RNG），资格在打分阶段判定（D3），cooldown 只改变 score、不直接禁止事件（D1）。
//
// 打分基线刻意让 contain/jockey 成为「默认动作」（大多数机会点没有接触条件），tackle/foul
// 只有几何足够极端时才胜出。尺度依据 —— 开放比赛 tick 的最近防守者距离分布（20 seed 90min 实测，
// 见 `.p30-progress.md`）：<1m 0.8% / 1-2m 2.0% / 2-4m 9.5% / 4-6m 19.0% / 6-8m 25.4% /
// 8-12m 40.1% / >12m 3.2%。即「贴身」是常态、「脚下」是少数——故抢断的接触尺度收到 2.5m
// （窄），犯规用 8m（宽），两者错开距离窗口。

/// defender 级抢断冷却（tick，3-5s 档）：同一防守者抢断/犯规后此窗口内 `score_tackle` 被压（D1）。
const TACKLE_COOLDOWN_TICKS: u32 = 4 * TPF;
/// pair 级接触冷却（tick，5-8s 档）：同一（防守者, 被抢者）对接触后此窗口内再次接触的
/// `score_tackle` 被压（D1）。取代旧的 `last_tackle_pair`（单 pair、无 age、只用于
/// 「连续同对强制失败」的事后补丁）。
const CONTACT_PAIR_COOLDOWN_TICKS: u32 = 6 * TPF;
/// **抢断**的接触尺度（米）：`tackle_closeness = clamp01(1 - d / SCALE)`。取 2.5m——抢断是
/// 「脚下」动作，只在极近处成立。校准依据：每场 90min 约 715 次防守评估，抢断目标 ~5-7/场
/// → 命中率需 ~1%，故抢断只能在评估中占比很小的「≤2.5m」带里胜出（见 `.p30-progress.md`）。
/// 犯规用更宽尺度（`foul_closeness` 用 `FOUL_PRESS_DIST_M`=6.7m，与犯规资格阈值同尺度）。
const DEF_CONTACT_SCALE_M: f64 = 2.50;
/// 跟防的距离衰减尺度（米）：`distance_fit` 在 `DEF_JOCKEY_IDEAL_M` 之外按此尺度线性衰减。
/// 派生自 `FOUL_PRESS_DIST_M`，S3b 接触标定随其从 8m 收到 6.7m（jockey 的远距衰减略快）。
const DEF_PRESS_SCALE_M: f64 = FOUL_PRESS_DIST_M;
/// 纵深领先的归一化尺度（米）：防守者领先持球者此距离 → `approach` 满、`bad_angle` 归 0。
const DEF_APPROACH_SCALE_M: f64 = 6.0;
/// 封堵因子的归零距离（米）：此距离以内 contain 不计分（那是 contact 动作的地盘）。
const DEF_CONTAIN_ZERO_M: f64 = 4.0;
/// 封堵的峰值距离（米）：`pressure_without_contact` 在此处最高（向远处衰减到抢断阈值）。
const DEF_CONTAIN_PEAK_M: f64 = 9.0;
/// 跟防理想距离（米）：太近是接触（该去抢）、太远是脱防（够不着），此距离附近 `distance_fit` 最高。
/// 与 `DEF_CONTAIN_ZERO_M`(4m) 重合，使 jockey（~1-6m）与 contain（~6-12m）在距离上错开。
const DEF_JOCKEY_IDEAL_M: f64 = 4.0;
/// 跟防下界的「已贴身」距离（米）：≤ 此值视为「不是跟防距离」→ `distance_fit = 0`。
const DEF_JOCKEY_IDLE_MIN_M: f64 = 1.0;
// 四个 score 的基线 / 增益（严格按 D2 公式形状：`tackle = base + closeness + approach −
// cooldown − bad_angle`；`foul = base + danger + closeness − yellow − foul_cd`；
// `contain = base + pressure_without_contact`；`jockey = base + distance_fit`）。
//
// 标定（200 seed 90min 实测，见 `.p30-progress.md`「打分标定」）：抢断/犯规各只有在**各自的
// 距离窗口 + 角度条件**下才压过 contain/jockey，两窗口由 closeness 尺度/增益差 + 抢断独有的
// bad_angle 惩罚错开——抢断在「贴身（≲2.5m）且正面（approach）」胜出；犯规在「近身（≲8m）
// 但已失去抢断位置（身后 / 稍远）」胜出。这不是系数巧合，而是「被过掉的防守者只能拉人」的落点。
// 实测 90min（200 seed）：tackle ~9.3/场、foul ~23.2/场、shot/tackle ~0.84（P31 删槽位 +
// 涌现频率后重标定，见 design D6 / `.p31-progress.md`；P30 基线为 5.6 / 22.7 / 1.23）。
const BASE_DEF_CONTAIN: f64 = 0.15;
const CONTAIN_PRESS_GAIN: f64 = 0.55;
const BASE_DEF_JOCKEY: f64 = 0.05;
const JOCKEY_FIT_GAIN: f64 = 0.45;
/// 抢断打分基线（log 尺度）：与 `TACKLE_EAGERNESS` 相加构成抢断的「无几何」倾向。
///
/// **#104 重标定：−1.10 → −0.65**（抢断 9.41 → 30.38/场）。
/// 依据：干净 main 的 9.41 只有真实的 ~0.26×（StatsBomb `Duel/Tackle` 大五 n=170：
/// mean 36.90 / sd 8.87）。`Duel/Tackle` 含**成功与失败两态**，与本引擎 `tackle` 事件
/// （`TACKLE_SUCCESS_RATE`=0.5，两态）**同口径**；WhoScored 的「~30/场」是**成功抢断**口径，
/// 不是本常量的锚点。
/// ⚠️ **为什么必须与射门一起抬**：抢断份额与射门无关，但 `shot/tackle` 是 L1 门——
/// 只抬射门会让它到 1.925 ∉ [0.5,1.5]（`volume-compensation.md` §2.4）。
/// ⚠️ **悬崖**：本常量响应很陡（−0.70 → 25.6/场、−0.65 → 30.4、−0.30 → 232/场），
/// 改动前务必重跑 L1 门。
///
/// **p143r-v4 重标定：−0.65 → −0.86**（抢断 50.27 → 45.81/场，收进带 `[24,50]`）。
/// 依据：四层机制叠加后抢断**超线性**上升——事件密度（deadline 7→2）+ 开放局逼抢
/// 各自抬抢断、且二者相乘（接触机会 × 贴身），合并后 −0.65 已到 50.27/场（破上界 +0.27）。
/// 本常量是**唯一能把抢断从同一块饼里切回带内**的杠杆：几何化抢断成败（`TACKLE_GEOM`）
/// 只改**成败比**、不改**次数**，故它不能救上界。−0.86 收住了上界，但 `shot/tackle`
/// ratio 掉到 **0.4838**（<0.5，边际红）。
///
/// **p143r-v4 收尾联合重标定：−0.86 → −0.92**（配 `BASE_DEF_FOUL` −0.19 → −0.22，见下）。
/// 依据：T2 二维扫掠（`.scratch/notes/p143r-v4-sweep-2026-10-11.md`）给出可行矩形
/// **TACKLE ∈ [−0.92, −1.00] × FOUL ∈ [−0.23, −0.20]**——两轴同向改善、无对冲，证伪了
/// 「ratio ≥ 0.5 与 home > away 对冲」的一维硬前沿（那是 200 seed 的噪声假象；600 seed 下
/// home > away 沿整条 TACKLE 轴都成立，与 tackles 无系统关系）。
/// ⚠️ **取值取可行矩形的最轻端 −0.92，不是 T2 报的极值 b23(−0.98, −0.23)**：T2 的扫掠在
/// **T3 间距修之前**的树上做的；在本树（含 T3 的扫掠分离）实测 **b23 不迁移**——
/// 主 1.45 ≤ 客 1.46（`l1_home_away_goal_asymmetry` 红）。⇒ 真正钉住取值的是
/// **`shot/tackle` ratio 带**：本常量越负抢断越少、ratio 越高，`ratio ≥ 0.5` 要求
/// `TACKLE ≤ ~−0.90`，故停在**刚清 ratio 的可行矩形最轻端 −0.92**。
/// ⚠️ **与「禁区内进球占比」带无关**——早先写的「经 TACKLE 轴与 box-goal 带耦合」已被
/// 9 块配对检验证伪（见下），那条带**不在**本常量的约束链里。
/// **−0.92 实测**（200 seed 401..600）：抢断 **41.37**/场、`shot/tackle` ratio **0.535**（≥0.5 ✓）；
/// 配 FOUL −0.22 → 犯规 21.05；600 seed 主 **1.487** > 客 1.455。
/// ⚠️ **两轴必须联合调**——压 TACKLE 会把犯规份额**还回去**（−0.92 单配 −0.19 时 fouls 顶到 ~28）。
///
/// ⚠️⚠️ **2026-10-17（M5）订正本段先前的因果叙述——它是错的。**
/// 原文把「禁区进球占比掉到 0.709-0.721」归因于本常量这条轴上的**单调趋势**
/// （「越深越贴 0.72 下界」），并据此把值钉在 −0.92。**9 个互不相交的 200 场块做配对检验**
/// （`p-inside-regression-2026-10-14/REPORT.md` §4）证伪了它：本常量那次改动
/// （`f9edf67 → cd42b0a`，TACKLE −0.92 + FOUL −0.22）在 9 块上的配对效应是
/// **+0.0094（t = 1.12，n.s.，符号还为正）**，不是 −0.031。同一次改动在门禁窗 401–600 上
/// 确实是 −0.031、在块 1–200 上是 **+0.051** ⇒ **单窗读数被当成了机制**（本仓
/// `conclusion-right-mechanism-wrong` 的又一例）。真正把占比压下来的是 **`2d391c2`（p143r-v4 四层落地）**：
/// `8e6e292 → 2d391c2` 配对差 **−0.0416（8/8 块为负，t = −8.7）**，机制是**射门构成位移**
/// （射门 17.8 → 23.7/场，新增射门不成比例来自禁区外），**与任何一条概率常量无关**。
/// ⇒ 「−0.92 是刚清 ratio 且留在带内的最轻点」这个**取值**仍成立（ratio 轴的推理没错，
/// 且单点复原证明 `cd42b0a` 的全部行为改动就是那两条常量）；**错的只是「它压低了 box-goal 占比」这个因果**。
///
/// ⚠️ **当前取值是 −1.47（C1 in-box 谱系，R6 重放）**：上文 −0.92 的论证解释的是**那一代**取值。
/// `−0.92 → −1.47` 与 `BASE_DEF_FOUL −0.22 → −0.30` 配对，服务于门前优先档
/// （`OPEN_BOX_SHOT_*`）落地后的抢断/犯规体量守带；出处：`.scratch/notes/RECORD.md` R0 节
/// 「机制现状 #3」（in-box 谱系提交 `3cab5f9`）与 R2–R5c 的 L1 绿集（抢断/犯规带）。
const BASE_DEF_TACKLE: f64 = -1.47;
/// 抢断 closeness 增益：把「贴到脚下」放大到能压过 contain/jockey 的量级。必须**大于**
/// `FOUL_CLOSENESS_GAIN`——两者形状相同，增益差决定「贴身且正面 → 抢断」的分界。
const TACKLE_CLOSENESS_GAIN: f64 = 1.80;
/// 抢断「迎面逼近」增益（防守者深入持球者与球门之间 = 正面拦截/关门）。
const TACKLE_APPROACH_GAIN: f64 = 0.50;
/// 抢断坏角度惩罚权重（身后回追铲球：容易犯规/失位）。这条是**犯规的入口**——D2 里 tackle
/// 独有的 `-bad_angle` 项，正是「被过掉的防守者只能拉人」这一现实的落点（foul 无此惩罚）。
const TACKLE_BAD_ANGLE_PENALTY: f64 = 0.50;
/// defender 级冷却惩罚权重（乘「剩余冷却比例」∈ [0,1]）。
const TACKLE_CD_PENALTY: f64 = 0.60;
/// pair 级冷却惩罚权重（乘「剩余冷却比例」∈ [0,1]）。
const TACKLE_PAIR_CD_PENALTY: f64 = 0.60;
/// 犯规打分基线（log 尺度）：犯规是「危险的防守选择」——基线高于抢断，唯有近身缠斗时才胜出。
///
/// **#104 重标定：−0.10 → −0.06**（犯规 23.53 → 20.55/场）。
/// ⚠️ **语义是「补偿」，不是「把犯规当体积缺口修」**：犯规本来就对（干净 main 23.53 在 `[16,30]` 内，
/// 真实 ~20–21）。抬 `BASE_DEF_TACKLE` 会**从同一块饼里切走犯规**（tackle/foul 在
/// `select_defensive_action` 里打分选一）→ 犯规掉到 16.98（**钉在下界上**，三个留出窗口
/// 16.80–16.98，余量 ~1）。本常量把被切走的那份**还回去**，使犯规回到真实量级且有余量。
/// 响应同样很陡：+0.1 会让犯规到 ~38/场（`design.md` §D2 的 `T*_F0.1` 行）。
///
/// **p143r-v4 重标定：−0.06 → −0.19**（犯规 21.3/场，带 `[16,30]` 内）。
/// 依据：四层叠加把犯规抬到 39/场——**开放局逼抢**（`PRESS_N`）让防守者贴到
/// `FOUL_PRESS_DIST_M`（当时 8m；S3b 接触标定后 6.7m）缠斗距离内，而事件密度↑又让每个 tick 都多一次机会点；
/// 与 `BASE_DEF_TACKLE` 同属「同一块饼」：压抢断会把犯规份额**还回去**，故二者必须
/// **联合**调（单独压犯规 → 抢断反弹破上界）。
///
/// **p143r-v4 收尾联合重标定：−0.19 → −0.22**（犯规 **21.05**/场，带 `[16,30]` 内、≈真实 ~20.5）。
/// 依据：配 `BASE_DEF_TACKLE` −0.86 → **−0.92**（见上）——压 TACKLE 从同一块饼里把犯规份额
/// 还回来，故须同步压 FOUL 把这部分切回带中。−0.22/−0.92 是 T2 可行矩形
/// （TACKLE∈[−0.92,−1.00] × FOUL∈[−0.23,−0.20]）里**最轻、且在本树过全部官方带**的一点
/// （极值 b23 不迁移到 T3 修后树，见 `BASE_DEF_TACKLE` 注释）。
///
/// ⚠️ **当前取值是 −0.30（C1 in-box 谱系，R6 重放）**：与 `BASE_DEF_TACKLE −1.47` 配对；
/// −0.22/−0.92 是**上一代**配对。出处：`.scratch/notes/RECORD.md` R0「机制现状 #3」
/// （in-box 提交 `3cab5f9`）与 R5c 的犯规 L1 绿集（17–28/场 ∈ [16,30]）。
const BASE_DEF_FOUL: f64 = -0.30;
const FOUL_DANGER_GAIN: f64 = 0.40;
/// 犯规的 closeness 增益：**小于** `TACKLE_CLOSENESS_GAIN`（见上）。
const FOUL_CLOSENESS_GAIN: f64 = 0.55;
/// 「被过掉的防守者伸手拉人」增益（乘 `bad_angle` ∈ [0,1]：防守者在持球者身后越远越高）。
/// 这是犯规与**移动层**的耦合项：持球者带球跑动越多，防守者越常处于身后（坏角度），
/// 拉人/绊人倾向随之上升——与 `score_tackle` 的 `-bad_angle`（背后铲球容易失位）同源。
/// 0 = 关闭（现行基线行为）。
const FOUL_BEATEN_GAIN: f64 = 0.15;
/// 吃黄威慑的打分惩罚（由 `FOUL_YELLOWED_DETERRENCE` 换算，保持同一「威慑」常量族）。
const FOUL_YELLOW_PENALTY: f64 = FOUL_YELLOWED_DETERRENCE;
/// 全局犯规冷却惩罚权重（乘「剩余冷却比例」∈ [0,1]，分母 `FOUL_MIN_GAP_TICKS`）。
const FOUL_CD_PENALTY: f64 = 0.80;
/// 持球者压迫状态的保持时长（tick，D5）：contain/jockey 结算时置满，每 tick 衰减 1。
/// 取 8 秒（= 8×TPF tick；2 Hz 下 16 tick）≈ 机会点平均间距（~7 秒），
/// 使「无事件防守」在两次机会之间保持生效但会衰减。
const PRESSURE_STATE_HOLD_TICKS: u32 = 8 * TPF;
/// 压迫状态对射门 hazard `defensive_pressure` 因子的权重（D5 的唯一落点）。
/// 取小值：它是几何压迫的**补充**（无事件防守的持续逼抢），不是替代。
const PRESSURE_STATE_GAIN: f64 = 0.12;

// ---- 事件驱动时间推进参数（grill Q11b 确认）----
/// 有球动作之间的"控球/决策间隔"（秒）：持球者控球观察、队友跑位的时间。
/// "卡住"由 fill 里的 carrier dribble 解决（持球者盘带不静止），hold 保持 8-15s 维持 tackle 频率目标。
pub const POSSESSION_HOLD_MIN: f64 = 8.0;
pub const POSSESSION_HOLD_MAX: f64 = 15.0;
/// 无球跑位：事件间最大节奏停顿（秒），实际 clamp 到 0.1-0.4s——跑位背靠背产出，画面持续有动作。
pub const OFF_BALL_RUN_INTERVAL: f64 = 1.2;
/// 无球跑位距离范围（归一化，每事件 1-2m 对应约 0.01-0.02）。
pub const OFF_BALL_RUN_DIST: f64 = 0.02;

/// 球员初始站位（固定默认站位，Q8b：无阵型系统，开球时 22 人站合理位置）。
struct LineupPlayer {
    id: i32,
    x: f64,
    y: f64,
}

/// 生成 22 个球员的固定默认站位（home 攻左→右，away 攻右→左；坐标中立）。
/// home: 门将(0)在左门线，后卫/中场/前锋从后到前。
/// away: 门将(21)在右门线，后卫/中场/前锋从右到左。
fn default_lineup() -> Vec<LineupPlayer> {
    let mut v = Vec::with_capacity(22);
    // 主队 home id 0-10，从左往右进攻（4-4-2 阵型，11 人）
    let home_rows = [
        // (y 位置, x 位置) 门将、后卫线、中场线、前锋线
        (0.5, 0.02), // 门将
        (0.3, 0.18), (0.5, 0.20), (0.7, 0.18), (0.5, 0.14), // 后卫 4
        (0.2, 0.40), (0.4, 0.42), (0.6, 0.42), (0.8, 0.40), // 中场 4
        (0.35, 0.62), (0.65, 0.62), // 前锋 2
    ];
    for (i, (y, x)) in home_rows.iter().enumerate() {
        v.push(LineupPlayer { id: i as i32, x: *x, y: *y });
    }
    // 客队 away id 11-21，从右往左进攻（镜像 4-4-2）
    // 门将 id = 21（对齐 viewer/mock 约定：home 门将 0，away 门将 21）
    let away_rows = [
        (0.5, 0.98), // 门将
        (0.3, 0.82), (0.5, 0.80), (0.7, 0.82), (0.5, 0.86), // 后卫 4
        (0.2, 0.60), (0.4, 0.58), (0.6, 0.58), (0.8, 0.60), // 中场 4
        (0.35, 0.38), (0.65, 0.38), // 前锋 2
    ];
    for (i, (y, x)) in away_rows.iter().enumerate() {
        v.push(LineupPlayer { id: 21 - i as i32, x: *x, y: *y });
    }
    v
}

/// 生成初始站位事件（lineup，B1 修复）。
/// 携带 22 个 {id, x, y} 初始站位，viewer 纯从事件流获知所有球员初始位置。
fn lineup_event(t: f64, lineup: &[LineupPlayer]) -> Event {
    Event {
        t,
        type_: EventType::Lineup,
        subject: 0,
        x: 0.5,
        y: 0.5,
        from: None,
        to: None,
        interceptor: None,
        carrier: None,
        x2: None,
        y2: None,
        result: None,
        speed: None,
        touch_freq: None,
        lead: None,
        receiver_x: None,
        receiver_y: None,
        loose_x: None,
        loose_y: None,
        carrier_from_x: None,
        carrier_from_y: None,
        subject_end_x: None, subject_end_y: None,
        carrier_end_x: None, carrier_end_y: None,
        keeper_x: None, keeper_y: None,
        score: None,
        detail: None,
        card: None,
        h: None,
        out_pos: None, out_side: None,
        players: Some(lineup.iter().map(|p| (p.id, p.x, p.y)).collect()),
        movers: None, main: None, ball: None, dt: None,
    }
}

/// 引擎主入口：模拟一场最小比赛，返回事件流 JSON 字符串。
// ==== v2 并行节拍（P4 parallel-beats）====

/// 每 1 秒的决策拍数（== `1/DECISION_DT`）。所有「秒语义」的 tick 常量写作 `秒数 × TPF`。
///
/// C1a S1 起由 `motion.rs::DECISION_DT`（唯一来源，2 Hz = 0.5s）推导，不再手工同步。
const TPF: u32 = (1.0 / DECISION_DT) as u32;
// 决策网格必须整除 1 秒，否则 `TPF` 的截断会让「秒语义」常量漂移。
const _: () = assert!((TPF as f64) * DECISION_DT == 1.0);
/// movers 位移阈值 = 静区（dead-zone），2.0m（移动 ⇔ 发 movers；P7 由 0.5m 放大）
/// 松散球拾取半径（米）
pub const PICKUP_RADIUS_METERS: f64 = 0.5;
/// 松散球最长持续 tick 数；超时球 hold 等待（不瞬移）
pub const LOOSE_MAX_TICKS: u32 = 2 * TPF;
/// carrier 带球速度上限（m/s）：main 每拍位移 ≤ speed×DECISION_DT（2 Hz 下 = 2.5 m/拍）
pub const CARRIER_SPEED_MS: f64 = 5.0;
/// C1a S3b：beat 的 movers 位移阈值（米/段，design D5.1 `ε_move = 1e-3 m`）。
/// 位移不超过它的球员不进 movers（稳定静止段省略；下一次出现时 `from` = 段首状态）。
const MOVER_EPS_MOVE_M: f64 = 1e-3;
/// 无球跑位速度（m/s）——**远端** movers 的队形追踪速度。
pub const RUN_SPEED_MS: f64 = 4.0;
/// C1a S3c：重开走位 / 开球者快走速度（m/s）。沿用 legacy 步进里已有的 8.0 口径，
/// 由 `MotionMode::Restart` 作为速度上限参与连续积分（不是新增标定值）。
pub const RESTART_RUN_SPEED_MS: f64 = 8.0;
/// **近球** movers（双方，距球 ≤ `BALL_LOCAL_SPRINT_RADIUS_M`）的冲刺速度（m/s）。
///
/// 机制（C1 movement-coupling）：carrier 带球 5 m/s，而旧的无球跑位上限只有 4 m/s
/// ⇒ 持球者一动就把所有无球队员甩开（评估点最近防守者 <2m 的占比 8.2%→5.1%），
/// 抢断/犯规随球程上升而下降。真实比赛里靠近球的球员是冲刺的、远端才是慢跑：
/// 本常量把「近球」这一段单独提到 7 m/s，让防线在持球者跑动时仍能保持接触。
/// **只提高度/距离受限的局部队列，不动全队队形速度**——全队同提会同时抬位移量
/// （lf.disp 出带），只提防守方则会让两队重心间距漂移（分边 6.9→8.6）。
pub const BALL_LOCAL_SPRINT_MS: f64 = 6.8;
/// 近球冲刺的**局部半径**（米）：只有距球 ≤ 此值的 movers 用 `BALL_LOCAL_SPRINT_MS`，
/// 其余保持 `RUN_SPEED_MS`。
pub const BALL_LOCAL_SPRINT_RADIUS_M: f64 = 30.0;
/// 普通带球拍里「原地控球」的掷定阈值（百分点，再减去 liveness 前插加成）：
/// `roll < 此值` → 原地小幅控球；否则向对方球门推进一拍。
/// 70 = C1 基线（每拍推进概率 30%）；本轮取 45（每拍推进概率 55%）——
/// 移动层提球程的杠杆（§9.2.4 的 hold 70→45 探针即为本值）。
pub const CARRIER_HOLD_PP: u64 = 45;
/// 门将回位速度（m/s）
pub const GK_SPEED_MS: f64 = 3.0;

// ---- M1b 门将随球出/退（p-looks-like-football）----
//
// 判别测试（零上下文裁判 3/3 全判对）的**头号判据**是「引擎两名门将 12 s 内一毫米不动」。
// 原实现把门将目标钉成常数 `(0.02 | 0.98, 0.5)` ⇒ 门将距门线恒 2.10 m、12 s 位移恒 0.0 m。
// 本机制只换**门将的目标表达式**：纵向按真实实测的「球距本方门线 → 门将距本方门线」
// 关系出/退，横向按固定系数跟球 y。**速度、dead_zone、其它任何常量都不动。**
//
// 纵向用**单斜率直线**（M1 那一版用过 8 节点查表，被独立判据镜判为过度设计：在同一批
// 观测分箱中位数上做最小二乘，直线在 P4 头条项上比节点表**更贴真实**、四项判据里三项无差别
// ⇒ 少 6 个常量、少一段查表代码。见 `.scratch/notes/p-looks-like-football-2026-10-16/M1b-REPORT.md` §2）。

/// 门将出/退直线**斜率**（无量纲）：门将距本方门线 = 截距 + 斜率 × 球距本方门线。
///
/// **真实锚**：22 场真实语料（`viewer/data/real-game-{1,2}.json` 的 Metrica 两场 +
/// `skillcorner-*.json` 的 20 场；门将槽位 = id 0/21、逐场球场尺寸、原始球帧）上把
/// 「球距本方门线」按 `[0,10) [10,20) [20,30) [30,40) [40,55) [55,70) [70,85) [85,106)`
/// 分箱、取门将距本方门线的**中位数**，两数据集各取一份再平均，然后对这 8 个节点做**最小二乘**。
/// ⚠️ **节点横坐标的口径**：前 7 档取分箱中点（5 / 15 / 25 / 35 / 47.5 / 62.5 / 77.5），
/// 末档 `[85,106)` 取 **95**（沿用上游 `M1-REAL-ANCHORS.md` §B1 节点表的取值；其**算术中点是 95.5**，
/// 用 95.5 复算会得 `−0.4355 / 0.2430`，与下面的常量不符）⇒ 严格说这 8 个点是
/// 「分箱中点，末档取整到 95」。两数据集在整条曲线上相差 ≤2.5 m ⇒ 是结构不是噪声。
/// **上述复算可自证**：`keeper_line_dist_m` 的注释**已逐点列出这 8 个观测分箱中位**
/// （`5→2.18 / 15→2.93 / 25→4.38 / 35→7.12 / 47.5→10.95 / 62.5→15.48 / 77.5→19.84 / 95→21.86`），
/// 把末档节点由 `95` 换成 `95.5` 再做最小二乘即得 `0.243041 / −0.435487`。
const GK_COME_OUT_SLOPE: f64 = 0.2440;

/// 门将出/退直线**截距**（米）。为负 ⇒ 球贴门线时直线低于地板，由 `GK_COME_OUT_FLOOR_M` 托住。
const GK_COME_OUT_INTERCEPT_M: f64 = -0.4632;

/// 门将距本方门线的**地板**（米）：真实没有「球距门线 → 0」的观测，q10 是 2.22（Metrica）/
/// 2.92（SkillCorner），取 2.0（略低于两者，保守）。同时保证门将不贴到门线上。
const GK_COME_OUT_FLOOR_M: f64 = 2.0;

/// 门将横向跟随系数：门将 y 偏移 = 球 y 偏移 × 此值（归一化坐标，x/y 各自尺度内同比）。
///
/// **真实锚**：Metrica 两场逐帧 OLS **0.09**（2 场，门将点 100% 实测，可信侧）；
/// SkillCorner 20 场 allPoints 0.14（86% 的门将点是外推值、疑被平滑放大）。
/// ⇒ 取 **0.10**（靠可信侧上沿，不采信 SkillCorner 高值）。
const GK_TRACK_Y: f64 = 0.10;

/// 门将距本方门线的目标距离（米）：**单斜率直线 + 地板**，`d=0` 处钳在 `GK_COME_OUT_FLOOR_M`。
///
/// 逐点对照（观测分箱中位 → 本式）：d=5 → 2.00（观测 2.18）/ d=15 → 3.20（2.93）/
/// d=25 → 5.64（4.38）/ d=35 → 8.08（7.12）/ d=47.5 → 11.13（10.95）/ d=62.5 → 14.79（15.48）/
/// d=77.5 → 18.45（19.84）/ d=95 → 22.72（21.86）。最大残差 ~1.4 m（d=77.5 处）——
/// 但**残差不转化为 P4 落地差**（判据镜实测：头条项上直线还更贴真实），故不为此加回曲线。
///
/// ⚠️ **隐含上界（本函数没有 clamp）**：输入由几何保证 ∈ `[0, 105]`（`|ball_x − own_goal_x| × PITCH_LENGTH_M`），
/// 故输出**恒 ∈ `[GK_COME_OUT_FLOOR_M, 25.16]` m**（`0.2440 × 105 − 0.4632 = 25.1568`）
/// ⇒ 门将目标不会越中线、不会出场。这份安全性**由常量取值隐含、不由代码拦**：
/// 将来抬斜率/截距、改 `PITCH_LENGTH_M`、或让球位可能越界时，须一并复核此上界
/// （L2 门只在**射门瞬间**看 `keeper_x`，不是全程）。
fn keeper_line_dist_m(ball_line_dist_m: f64) -> f64 {
    (GK_COME_OUT_INTERCEPT_M + GK_COME_OUT_SLOPE * ball_line_dist_m.max(0.0))
        .max(GK_COME_OUT_FLOOR_M)
}

/// 持球 hold 门控下限/上限（tick）
pub const HOLD_MIN_TICKS: u32 = 8 * TPF;
pub const HOLD_MAX_TICKS: u32 = 15 * TPF;

// ---- P9 射门质量（按起脚位置分桶 + 推进后射门）----
/// 带球推进上限（tick）：carrier 向球门推进的步数上限。**8 秒语义**（8×TPF tick；
/// 2 Hz 下 16 tick × 2.5 m/拍 = 40 m 覆盖）——保证能推进到禁区（R0 机制现状 #3 的 8）。
pub const SHOT_DRIVE_MAX_TICKS: u32 = 8 * TPF;
/// 传球推进阈值（m）：dist > 此值先向前传球推进（复用 pass 高亮），再带球/射门
pub const SHOT_PASS_ADVANCE_M: f64 = 40.0;
/// 禁区线距离（m）——分桶边界
pub const BOX_DIST_M: f64 = 16.5;
/// 禁区弧边界（m）——分桶边界（禁区内 ≤16.5 / 禁区弧 16.5-25 / 远射 >25）
pub const ARC_DIST_M: f64 = 25.0;

// ---- P29 射门 hazard（#25 阶段 2B）----
//
// 射门从「槽位/推进到射程即射」改由 hazard 五因子打分**涌现**（D1/D2）。
// 公式形状（grill 定稿）：`score = base + distance_quality + angle_quality + space_available
// - defensive_pressure - cooldown_penalty`；`hazard = exp(score)`；`p = 1 - exp(-hazard * window)`。
//
// `SHOT_FACTOR_GAIN` 说明：五因子各自量纲 ∈ [0,1]，因子和全幅仅 ~5 nats——不足以同时满足
// 「好机会每 tick 概率可用」与「差机会显著更低」（需 ~4 nats 区分度 + 居中）。增益把因子和
// 映射到 hazard 的 log 尺度（`hazard = e^BASE · e^(GAIN·Σ)`，同一函数族内的标定常数）。
/// hazard 基线倾向（log 尺度）
const BASE_SHOT_TENDENCY: f64 = -4.45;
/// 五因子增益（log 尺度缩放，见上方说明）
const SHOT_FACTOR_GAIN: f64 = 2.5;
/// 起脚窗口长度（tick，D1）：推进到射程后在此窗口内由 hazard 决定射/转/被抢断
const SHOT_WINDOW_TICKS: u32 = 2 * TPF;
/// 最近防守者压迫尺度（米）：≤ 此距离按满压迫计，≥ 则无压迫
const SHOT_PRESSURE_NEAR_M: f64 = 6.0;
/// 第二防守者压迫尺度（米）
const SHOT_PRESSURE_SECOND_M: f64 = 12.0;
/// 射门冷却（tick）：最近一次射门后的局部衰减窗口。
/// **只读局部计时器**（最近一射后的 tick 数），不读「本场已射多少次」——C 路原则（D2）。
const SHOT_COOLDOWN_TICKS: u32 = 8 * TPF;
/// 射门空间可用性：防守者距离 ≤ 此值视为完全无空间
const SHOT_SPACE_MIN_M: f64 = 2.0;
/// 射门空间可用性：防守者距离 ≥ 此值视为完全自由
const SHOT_SPACE_MAX_M: f64 = 8.0;
/// hazard 掷定粒度（与 `maybe_open_foul` 同口径：千分位）
const SHOT_ROLL_SCALE: f64 = 1000.0;
/// 起脚窗口压迫分桶（方向性观测）：最近防守者 ≤ 此值 → 「贴身」桶
const SHOT_WINDOW_TIGHT_M: f64 = 4.0;
/// 起脚窗口压迫分桶：最近防守者 ≥ 此值 → 「无压」桶
const SHOT_WINDOW_FREE_M: f64 = 8.0;

// ---- P31 开放比赛持球决策（#25 阶段 3，D1）----
/// 循环传球概率（p143r-v4 vol）：开放局带球档里，每 tick 以此概率主动转向一次传球——
/// 打破「持球者长期带球 → 场上静止」的观感。0.15 与 vol 层的 `CIRC_P` 一致。
const CIRCULATION_PASS_P: f64 = 0.15;

/// 出球档阈值（米）：最近防守者 ≤ 此距离即视为「被贴身逼抢」→ 出球（球权流动由状态涌现，
/// 不由时钟配额）。取当时 `FOUL_PRESS_DIST_M`(8m) 同尺度——与防守侧「贴身缠斗」同口径。
///
/// **p143r-v4 重标定：8 → 4**（def 层的关键出路）。依据：开放局逼抢（`PRESS_N`）让防守者
/// 常态贴到 ~4m，若阈值仍 8m，则持球者**每 tick 都判定为「被逼抢」→ 恒出球**，
/// **射门推进档（②）永久不可达** → 射门被逼抢锁死。收到 4m 后，逼抢者停在 4m 之外时
/// 持球者获准进入射门推进档；只有真贴身（≤4m）才强制出球。这是四层能共存的前提。
const OPEN_PLAY_PASS_PRESSURE_M: f64 = 4.0;
/// In-box clear radius (m): no goal-side defender within this distance => shoot first.
const OPEN_BOX_SHOT_CLEAR_M: f64 = 8.0;
/// 箱内「立即起脚」优先档的**每秒 hazard 率**。旧语义是「每机会固定 0.30」——在 1 Hz
/// 基线（机会间隔实测 ≈ 2.0 s，四 seed due_mean_s = 2.00–2.01）下等价于 0.16334/s，
/// 但机会变密（deadline 压缩 / 决策节拍提高）时每机会掷定次数上升、射门随球程同步上涨。
/// 现改为每秒率：单次机会概率 = `per_second_hazard(rate, Δt)`，Δt = 本次机会的 deadline
/// 秒数 ⇒ 射门/90min ≈ 率 × 可起脚时长，而不是率 × 机会次数（读数与斜率见
/// `.scratch/notes/c1-subtick-prototype-2026-10-28.md` 的 shot-rate-anchor 节）。
///
/// **重锚**：旧「0.30/机会」是低球程基线留下的校准债——1 Hz 基线**射门** 39–47/场
/// （`fast-ballprobe` 的总射门口径，含头球），已高于真实带 `[14,29]`。⚠️ 带定义在
/// **regular**（扣头球，`engine/tests/realism.rs` 的 `l1_shot_result_distributions`；
/// StatsBomb 大五 n=170 mean 21.64 / sd 5.03；Metrica 参照 16.51 见
/// `.scratch/notes/team-shape-2026-10-25/current-engine-anatomy.md`）。0.015/s 把 1 Hz 基线
/// 重锚到 **regular 15–25/场（四 seed 均值 18.25，带内）**；同口径总射门 16–30。
/// 读数与口径：`.scratch/notes/c1-subtick-prototype-2026-10-28/step1-post-anchor-wasm.log`
/// 与 `probe-opportunity-rates.log`。
const OPEN_BOX_SHOT_RATE_PER_S: f64 = 0.015;
const OPEN_BOX_SHOT_MAX_DIST_M: f64 = 12.0;
const OPEN_BOX_SHOT_MAX_LATERAL_M: f64 = 9.0;
/// 射门推进档的 hazard 平移（log 尺度）：把 2B 的射门五因子从「起脚窗口内该不该射」平移到
/// 「开放机会点上该不该启动一次推进」。**离线校准参数**（design D1）。
///
/// **#104 重标定：−4.3 → −3.4**（普通射门 7.755 → 17.095/场）。
/// 依据：干净 main 的 7.755 只有真实的 ~0.36×（StatsBomb 大五联赛 n=170：mean 21.64 / sd 5.03）。
/// 该带的**来历**（「引擎无二次进攻链，射门设计上低于真实」）已被证伪——它只是一个可调常量。
/// **留出窗口**（200 场/窗，`design.md` §D7）：401..600 = 17.095、601..800 = 16.595、
/// 801..1000 = 17.035，极差 0.500 ≪ 带 `[14,29]` 宽 15（位移/带宽 = 0.033；对比 #102 是 3–5）。
/// **wasm 溯源**：读数实测于 `13b0263a` = **`6f5827f` 源码 + 三条常量**
/// （⚠️ 它**不只是**「交付源码去掉注释块」——它还带 `MODEL_VERSION=6` 与改动前的两条测试；
/// 写入 `data` 段的只有 `lib.rs` 的 panic 位置，那两条在**测试模块内**、不进产物，
/// `MODEL_VERSION` 不参与模拟，故**行为与交付构建逐位相同**——见下流哈希）。
/// ⚠️ **wasm 文件的 sha 会随「注释行数」变化**——不是行为变。机制**不是**调试段
/// （交付 wasm 无任何 `.debug_*`），而是两处静态数据：① `data` 段里 `panic!` 的
/// `Location{file,line,col}` 常量，注释平移 → 每处 `line` 恰好 +1；② `name` 段里
/// Rust 内部符号的 LLVM 内容哈希。`-C strip=symbols` / `-C panic=abort` 都消不掉。
/// （实测：加 1 行注释 → 文件哈希变、而 60 seed 的**流哈希不变**。详见 `design.md` §D0。）
/// 故本文件**不引用自己的构建哈希**（那是一个不动点问题，永远对不上）；
/// **交付产物的指纹以 `viewer/data/benchmark-baseline.json` 的
/// `engineFingerprint` 为准**（它是重生成出来的、与产物天然一致）。
/// 行为等价的见证是**流哈希**：`13b0263a` 与交付构建的 60 seed 流哈希同为 `44599dcead734d86`。
///
/// **p143r-v4 重标定：−3.4 → −4.15**（射门 25.1/场，带 `[14,29]` 内）。
/// 依据：四层叠加后射门**超线性**上升——事件密度↑（deadline 7→2、liveness 档位 8/12/16→2/4/7）
/// 让每个机会点都被更频繁地评估，攻击方的「推进档」命中率随之抬高。压得比 vol 单层（−3.95）
/// 和 vol-j1 档（−4.05）都更深，是因为 def 层的 `OPEN_PLAY_PASS_PRESSURE_M` 4m 又把一部分
/// 「恒出球」还给了「可推进」——两股力方向相反，净效果是必须比任一单层压得更狠。
///
/// **C1 2 Hz 重标定：−4.15 → −4.50**。2 Hz + fill-to-tick 下，箱内优先档已被
/// `OPEN_BOX_SHOT_RATE_PER_S` 重锚（只占少量射门），射门体量**由本 hazard 主导**；
/// −4.15 时 regular 24–29/场（四 seed 28/29/29/24，均值 27.5，带上沿），−4.50 时
/// regular 15–26/场（均值 21.0，≈ StatsBomb 大五 n=170 的 21.64）；抢断 25–27 在带内，
/// 传球成功率 .818–.837 **聚合口径**在带内（seed 23 的 .8179 擦下沿）。读数与
/// 「移动层杠杆会破抢断/犯规带」的实测见 note §9.2。
///
/// **R5c 重锚：−4.50 → −4.20（当前取值）**。横向转移（`PASS_W_LATERAL`）把接球点推远、
/// 射门体量下滑，按 C1 的水平重锚拉回。regular 射门：**V1 19.6/场（贴下沿）→ R5c 23.1/场**
/// （L1 200 场 23.1 ∈ [14,29]）——**两个数属于两个树，不是一个区间**。
/// 出处：`.scratch/notes/RECORD.md` R5 节（19.6；同节的 19.40 是 ratchet `p38.shotsReg`，不是射门）与 R5c 节（23.1）+
/// `.scratch/notes/c1-movement-coupling-2026-10-28.md` §7。
const OPEN_PLAY_SHOT_ENGAGE_SHIFT: f64 = -4.2;
/// 射门推进 hazard 的**每秒率参考窗口**（秒）：λ = e^(score+shift) / 本值。
/// 旧实现是「每机会一次、window=1.0 s」；1 Hz 基线实测机会间隔 ≈ 2.0 s（四 seed
/// due_mean_s = 2.00–2.01，见同一 note 节），故取 2.0 s 使 1 Hz 基线行为不变；机会间隔
/// 变化时单次机会概率按 `1 − e^(−λΔt)` 归一（机会变密 → 单次概率变小，每秒率不变）。
const OPEN_PLAY_SHOT_ENGAGE_WINDOW_S: f64 = 2.0;

/// 起脚窗口压迫桶下标（0=贴身 / 1=无压 / 2=中间），零 RNG。
fn shot_pressure_bucket(nearest_defender_m: f64) -> usize {
    if nearest_defender_m <= SHOT_WINDOW_TIGHT_M {
        0
    } else if nearest_defender_m >= SHOT_WINDOW_FREE_M {
        1
    } else {
        2
    }
}

// ---- 主场优势参数（pilot 3:home-advantage）----
/// 主客不对称 = 两个"home 正向 / away 不压"的**微差**通道，合并统计（双方合计）基本不变，
/// 因此不挤压前两轮已标定带（射门桶比例 / 犯规 / 传球成功率）的合并口径。全部判定仍走 SeededRng、
/// 不增/减 roll 消费（只改比较阈值）——引擎仍确定性（同 seed 同流），且主客判定本身不消耗额外
/// RNG（注：个别球翻越 goal/saved/off 边界会级联改后续流，属正常确定性分叉，非本机制增加随机性）。
/// 机制取舍见 pilot 报告：真实主场优势多因子，但引擎槽位集锦模型下「客队保守/少压上」这类
/// 持续段差异（如 carrier 前插率）会大幅改写持球段 RNG 流 → 射门归属统计噪声大，**不采用**。
/// 采用两个落在"单点判定"上的通道（画面可感知且副作用干净）：
/// 通道① 机会把握：射门/头球判定 goal 阈值。原设计「主队单向更强」（home +2pp / away 不压）——
/// 真实主场优势主要体现为主队把握更多机会，客队进球不被机械压低（任务约束：避免只靠宏观系数压客队）。
/// saved 窗口宽不变 → 门将扑救表现不随主客变化。画面：主队同位置攻门更常进。
///
/// ⚠️ **当前两通道均关闭（= 0）**：C1 in-box 谱系「去荒谬化」候选 B 把通道①的 `+2pp` 归零
/// （`ca889fc`；出处 `.scratch/notes/RECORD.md` R0 节「机制现状 #3」）。常量保留为接口；
/// 实测 L1 主场门 0.807 为已知无分辨力红（RECORD R6）。重新开启前须先证明该门有分辨力。
pub const CLINICAL_GOAL_PP_HOME: i64 = 0;
pub const CLINICAL_GOAL_PP_AWAY: i64 = 0;
/// 通道② 二点争顶：角球 battle 攻方胜率（攻/防基线 55/45）。攻方 home 58（助威争顶更拼）、
/// 攻方 away 52（主队防守更稳——home 防守胜率 = 100−52 = 48 > 基线 45）——主队无论攻防在
/// 定位球二点各 +3pp。画面：主队更常在禁区争到落点。
pub const BATTLE_ATTACK_WIN_HOME: u64 = 58;
pub const BATTLE_ATTACK_WIN_AWAY: u64 = 52;

/// P7 观感：角球准备期最短持续（tick）——发球者到角旗后继续等攻方球员跑进禁区包抄，再发球
pub const CORNER_SETUP_MIN_TICKS: u32 = 8 * TPF;

// ---- P5 队形/攻防转换参数 ----
/// 球侧平移幅度（归一化）：球到边线时全队横向偏移量（≈6m）
pub const SIDE_SHIFT_FACTOR: f64 = 0.06;
/// 防线前压幅度（归一化）：球到前场时防线推进量（≈12m）
pub const DEFENSE_PUSH_FACTOR: f64 = 0.12;
/// 控球阶段压上偏移（归一化）：己方持球前压 / 对方持球回收（≈2m）
pub const PRESS_UP_OFFSET: f64 = 0.02;
/// transition 窗口长度（tick）
pub const TRANSITION_TICKS: u32 = 4 * TPF;
/// 同队球员最小间距（**米制**，#53）。2.0m（detector `player_overlap` 的 strict `<` 阈值）
/// + 0.08 安全余量：发射坐标经 `json` 的 `round3`（4 位归一化小数）序列化后，2.05m 级
/// 间距会被舍入到 2.03–2.04m，0.5s 采样再叠一层舍入——余量不足会让 detector 在 2.00m
/// 边缘误报（实测 2.05 余量下仍留 1.996–1.999m 的 finding，2.08 归零）。
/// 判定与推开都在真实米制几何（x×105 / y×68）算——归一化欧氏口径在 105×68 球场上
/// x 方向 2.1m、y 方向仅 1.36m，正是 #53 要根治的口径分裂。
pub const SAME_TEAM_MIN_DIST_M: f64 = 2.2;
/// 分离判定容差：`separate_pair_m` 把间距推到**恰为** `SAME_TEAM_MIN_DIST_M`，浮点计算
/// 会让实际值落在 `阈值 − 1e-16` 量级——若用严格 `<` 判定「已合规」，这类对会被反复
/// 误判为「起点违规」而放弃扫掠修复（实测不收敛的来源之一）。内部「是否已达标」比较
/// 一律用本容差。
const SAME_TEAM_EPS: f64 = 1e-9;

/// 同队间距是否已达标（含浮点容差）。
fn same_team_ok_m(a: (f64, f64), b: (f64, f64)) -> bool {
    same_team_dist_m(a, b) >= SAME_TEAM_MIN_DIST_M - SAME_TEAM_EPS
}

/// 点到线段（米制）最近距离。供 #149 的**窄触发**判定用：只在「某点真落在某移动线段 2.0m 内」
/// 时才把该点纳入约束。
fn point_seg_dist_m(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (px, py) = (p.0 * PITCH_LENGTH_M, p.1 * PITCH_WIDTH_M);
    let (ax, ay) = (a.0 * PITCH_LENGTH_M, a.1 * PITCH_WIDTH_M);
    let (bx, by) = (b.0 * PITCH_LENGTH_M, b.1 * PITCH_WIDTH_M);
    let (dx, dy) = (bx - ax, by - ay);
    let vv = dx * dx + dy * dy;
    let s = if vv < 1e-12 { 0.0 } else { (((px - ax) * dx + (py - ay) * dy) / vv).clamp(0.0, 1.0) };
    let (cx, cy) = (ax + s * dx, ay + s * dy);
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

/// 拍内扫掠阈值 = `SAME_TEAM_MIN_DIST_M` − 6cm（= 2.14m）：只修正**真正会逼近 detector
/// 阈值**（strict `<2.0m`）的轨迹内凹；更小的内凹对 detector 无害、不介入（最小扰动原则
/// ——多轮扫掠的推移是累积的，介入越少、对比赛动态扰动越小）。
///
/// **三个阈值/余量总账**（防将来只改一处）：
/// - `SAME_TEAM_MIN_DIST_M = 2.2m`：端点分离目标，含 **0.2m 余量**（吸收 JSON `round3`
///   4 位小数序列化 + 0.5s 采样插值的双重舍入）。
/// - `SAME_TEAM_SWEPT_MIN_M = 2.14m`：拍内轨迹约束目标 = 端点阈值 − 0.06m（拍内中点由
///   viewer 插值产生、不经序列化，余量需求小于端点）。
/// - detector 真实门 `strict < 2.0m`：两者共同对它有 ≥0.14m 裕度。
/// 三者**不是叠加**关系：端点门守「发射坐标」、扫掠门守「拍内中点」，各自独立留余量。
const SAME_TEAM_SWEPT_MIN_M: f64 = SAME_TEAM_MIN_DIST_M - 0.06;

/// `player_overlap` detector 的**真实阈值**（`tools/detectors.mjs` 的 `player_overlap.min_distance`
/// = 2.0m，严格 `<`）——与 `SAME_TEAM_SWEPT_MIN_M`(2.14) 是**两个不同的量**：后者是引擎内部的
/// 「带余量目标」，前者是 detector 的**判定门**。
///
/// #149 的窄触发口径（S4 起由参与者 mover 线段直接承担）：只有真会破 detector 阈
/// （同队距离 ≤ **2.0m**）才需要额外约束，避免对无缝隙比赛做无谓扰动
/// （见 `openspec/changes/p143r-v4-spacing-gap/design.md` §D2）。
const SAME_TEAM_OVERLAP_MIN_M: f64 = 2.0;

/// carrier（或其它需保护几何的球员）在拍内侧推中的**分摊比例**：只承担这一小份，队友
/// 吸收其余，以尽量少改 carrier 的推进/起脚几何。
///
/// 定值口径（澄清自审阅 R2/R3）：0.12 是**保守取向**，不是被任何门钉死的承重常量——实测
/// 0.0 / 0.12 / 0.5 三者的最恶劣拍内中点（2.130–2.136m）、真实滑窗、L3 禁区占比
/// （0.770/0.775/0.773，带 [0.72,0.92]）都在噪声带内、无一能区分。取向 0.12 而非 0.5 是
/// 偏「carrier 少动」侧；本 change 的主目标（两者都过）在实测里三者都满足。
/// ⚠️ **口径迁移注记（M5，2026-10-17）**：上列的三个占比读数与带 `[0.72,0.92]` 都是**旧板条
/// 口径**，与现在的尺子**不可比**——`l3_shot_ratios` 的 `inside_r` 已改按**罚球区矩形**判定
/// （`|y−0.5|·68 ≤ 20.16`）、带改为 `[0.80,0.91]`（见 `engine/tests/realism.rs` 的 `l3_shot_ratios`）。
/// 这条「三者无差别」的读数**未换口径重测**，按旧口径引用时须带此注记；0.12 的取向理由
/// （保守 / carrier 少动）不依赖它。
const SWEPT_LIGHT_SHARE: f64 = 0.12;

/// 拍内扫掠侧向推移的**几何上限**（米），不是移动预算。
///
/// `sweep_pair_lateral` 是纯几何原语（近对穿需要数倍阈值的侧推才收敛）；S5a 起调用方
/// 一律经 `SeparationPushBudget` 把实际位移裁到 `A_MAX·dt²`，超预算记
/// `constraint_infeasible`。本上限只防极端几何数值，**不放行**任何超预算位移。
const SAME_TEAM_SWEPT_PUSH_CAP_M: f64 = SAME_TEAM_MIN_DIST_M * 3.0;

/// 同队间距分离的迭代上限（D2）。一轮 pair sweep 不保证全局无冲突：被后续 pair
/// 推开的球员可能重新靠近先前的球员。solver 扫到无改动即停（常见 2–3 轮），此上限
/// 是防御性有界终止（边界 clamp01 可能让少数 pair 无解，不得死循环）。零 RNG、可复现。
const SAME_TEAM_SEPARATION_MAX_ROUNDS: usize = 12;
/// close_down 停点距目标距离（**旧归一化**，≈2m 压迫距离；S2c 起 planner 用米制
/// [`CLOSE_DOWN_STOP_M`]。保留此常量供历史 note/测试引用，决策层不得再用它做物理判定）。
pub const CLOSE_DOWN_STOP_DIST: f64 = 0.02;
/// close_down 停距（米，S2c 米制）：向目标逼近但停在 2m 外施压。
pub const CLOSE_DOWN_STOP_M: f64 = 2.0;

// ---- p143r-v4 开放局逼抢（def 层）----
/// 开放局逼抢的停距（米，S2c 米制；旧归一化 0.05 仅沿 x ≈ 5.25m）。**独立于**
/// `CLOSE_DOWN_STOP_M`——transition 的 close_down 要「贴到 2m 施压、不生抢断」，
/// 而开放局逼抢是**常态压迫**：停在 5m（略大于 `OPEN_PLAY_PASS_PRESSURE_M`=4m 的出球
/// 阈值）既让防守者进入画面上的「上前贴身」姿态（轨迹不再是各守车道的水平细线），
/// 又不让持球者被判定为「恒被逼抢」而锁死射门推进档。
const OPEN_PRESS_STOP_M: f64 = 5.0;
/// 开放局逼抢的人数（离球最近的 N 名防守外场）。
const OPEN_PRESS_N: usize = 1;
/// 开放局逼抢的半场门控：0=总是 / 1=仅球在防守方本方半场 / 2=仅防守三区。
/// 取 1——全队半场防守时才逼抢。这是 v3 的球导向队形与 def 逼抢的**折中**：若「总是逼抢」，
/// 攻方压上时守方前沿也会跟出来，与 v3 的球相对块叠加会把防线拉成一条线（home 反转同源）。
const OPEN_PRESS_GATE: i32 = 1;

/// 米 → 归一化步进（沿 x 的近似换算；y 方向由 dist_norm 欧氏距离近似）
fn norm_step(meters: f64) -> f64 {
    meters / PITCH_LENGTH_M
}

/// 归一化欧氏距离
fn dist_norm(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// 从 from 向 to 移动 step（归一化）距离
fn move_toward(from: (f64, f64), to: (f64, f64), step: f64) -> (f64, f64) {
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-9 {
        return from;
    }
    (from.0 + dx / len * step, from.1 + dy / len * step)
}

// ==== P31 liveness guard（#25 阶段 3，D3）====
//
// 删槽位后比赛完全由自然 deadline 驱动，需要一条**非事件型**护栏防止「持球段长期无
// meaningful action」的停滞（例：carrier 原地反复小幅带球）。护栏读 `MatchState` 的
// `ticks_since_meaningful_action`，产出**三档递进**的行为参数；**只改行为状态、不直接造事件**
// ——三个落点全部经既有决策路径生效：
//   ① `deadline_pressure_ticks` → `action_deadline_for` 缩短 deadline（更快再评估）；
//   ② `forward_intent_bonus`    → `carrier_move` 提高前插（向球门推进）概率；
//   ③ `pass_risk_bonus`         → `open_play_pass_risk` 提高传球落点风险（长传/受压时更易失准）。
//
// 「meaningful action」= 射门 / 传球（含发球重开） / 拦截 / 抢断 / 犯规 / 球权变化 /
// 出界重开 / 松散球拾取。普通带球 beat、contain/jockey、单纯跑位**不重置**（见
// `note_meaningful_action` 的调用点清单）。
//
// 停滞到三档时 carrier 仍不产事件（如门将持球、后场被围）由决策层处理（门将恒出球 +
// 三档下前插概率已压到「几乎必推进」），不在此处造事件。

/// 停滞档位阈值（tick = 秒）：一档开始介入 / 二档 / 三档。
///
/// **p143r-v4 重标定：8/12/16 → 2/4/7**（与 deadline 基线 7→2 同步）。依据：三档递进
/// 是「球权停滞多久后迫使流动」的时钟，dealine 压到 2 tick 后，若档位阈值仍以 8/12/16 秒计，
/// 则停滞段永远到不了二档（`stalled_unpressed` 恒假）→ 密度层一半的杠杆失效。
/// 压到 2/4/7 **秒**（2 Hz 下 = 4/8/14 tick）后，档位与决策节奏同尺度：停滞 2 秒即开始介入、
/// 4 秒改选出球、7 秒强制前插。
/// 注意：三档阈值（7 秒）现在**大于** deadline 基线（2 秒）——这是有意的，档位衡量的是
/// `ticks_since_meaningful_action`（真实行动间隔），不是 deadline。
pub const LIVENESS_STAGE_1_TICKS: u32 = 2 * TPF;
pub const LIVENESS_STAGE_2_TICKS: u32 = 4 * TPF;
pub const LIVENESS_STAGE_3_TICKS: u32 = 7 * TPF;
/// 各档的前插倾向加成（`carrier_move` 的前插掷定阈值，百分点；基线「原地控球」70 减去它）。
const LIVENESS_STAGE_FORWARD_PP: [f64; 3] = [12.0, 28.0, 55.0];
/// 各档的传球风险加成（并入 `open_play_pass_risk`，无量纲）
const LIVENESS_STAGE_PASS_RISK: [f64; 3] = [0.10, 0.25, 0.45];
/// 各档的 deadline 压缩（tick）
const LIVENESS_STAGE_DEADLINE: [u32; 3] = [1 * TPF, 2 * TPF, 3 * TPF];

/// liveness guard 的三档递进行为参数（纯数据；零 RNG、零状态）。
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct LivenessProfile {
    /// 前插倾向加成（百分点）
    forward_intent_bonus: f64,
    /// 传球风险加成（并入 `open_play_pass_risk`）
    pass_risk_bonus: f64,
    /// deadline 压缩（tick）
    deadline_pressure_ticks: u32,
}

/// 停滞 tick 数 → 三档递进的行为参数。纯函数、零 RNG、零状态、逐档阶跃、全域单调不减。
fn liveness_profile(ticks: u32) -> LivenessProfile {
    let stage = if ticks >= LIVENESS_STAGE_3_TICKS {
        3
    } else if ticks >= LIVENESS_STAGE_2_TICKS {
        2
    } else if ticks >= LIVENESS_STAGE_1_TICKS {
        1
    } else {
        0
    };
    if stage == 0 {
        return LivenessProfile::default();
    }
    LivenessProfile {
        forward_intent_bonus: LIVENESS_STAGE_FORWARD_PP[stage - 1],
        pass_risk_bonus: LIVENESS_STAGE_PASS_RISK[stage - 1],
        deadline_pressure_ticks: LIVENESS_STAGE_DEADLINE[stage - 1],
    }
}

/// 前插倾向加成 → 百分点整数（`carrier_move` 的掷定口径，便于纯函数断言）。
fn forward_intent_pp(profile: &LivenessProfile) -> u64 {
    profile.forward_intent_bonus.round() as u64
}

// ==== P31 出界涌现 = 传球落点误差（#25 阶段 3，D2）====
//
// 槽位时代「出界」由独立的槽位出界函数硬造（角球槽 12% / 界外球槽 18%）。删槽位后
// 出界必须由**落点误差**涌现：开放比赛普通传球的落点加确定性误差，raw 越界 → 按 `out_side`
// + 最后触球方判重开（`out_restart_for`）。发球重开（角球 / 界外球 / 任意球 / 门球 / 头球
// battle）**不经过**误差采样——它们的落点是固定的战术目标，不是失准的结果。

/// 落点误差基线（米，按 30m 参考传球折算）
const LANDING_ERROR_BASE_M: f64 = 1.5;
/// 风险增益（米 / 单位 `pass_risk` ∈ [0,1]）
const LANDING_ERROR_RISK_GAIN_M: f64 = 6.0;
/// 误差长度缩放参考（米）：`error_sigma ∝ 传球距离 / 此值`
const LANDING_ERROR_REF_LEN_M: f64 = 30.0;
/// 误差掷定粒度（两轴各两次 roll）
const LANDING_ERROR_SCALE: u64 = 10_000;

/// 传球风险（落点误差的输入）：距离越远 / 受压越近 / 停滞越久（liveness）→ 越高。
const PASS_RISK_BASE: f64 = 0.05;
const PASS_RISK_LENGTH_GAIN: f64 = 0.45;
const PASS_RISK_PRESSURE_GAIN: f64 = 0.35;
/// 风险长度归一的短传 / 长传尺度（米）
const PASS_RISK_SHORT_M: f64 = 10.0;
const PASS_RISK_LONG_M: f64 = 45.0;
/// 风险压迫归一尺度（米）：最近的防守者在此距离内开始显著抬高传球风险
const PASS_RISK_PRESSURE_M: f64 = 12.0;

/// 传球风险的纯函数（零 RNG、零状态）：`clamp01(base + 长度项 + 压迫项 + liveness 加成)`。
fn open_play_pass_risk(pass_m: f64, nearest_defender_m: f64, liveness_bonus: f64) -> f64 {
    let length_risk = clamp01((pass_m - PASS_RISK_SHORT_M) / (PASS_RISK_LONG_M - PASS_RISK_SHORT_M));
    let pressure_risk = clamp01(1.0 - nearest_defender_m / PASS_RISK_PRESSURE_M);
    clamp01(
        PASS_RISK_BASE
            + PASS_RISK_LENGTH_GAIN * length_risk
            + PASS_RISK_PRESSURE_GAIN * pressure_risk
            + liveness_bonus,
    )
}

/// 出界触发概率（D2 修订：由 `pass_risk` 调制的**出界通道**，而非纯落点误差）。
/// **离线校准参数**：`base` 对齐真实比赛的传球出界率（真实联赛界外球 **~33-43/场**
/// ——Opta PL 2024/25 32.9、2025/26 38；Stone et al. EPL 43；Statof 全球均值 ~39.6；
/// 见 `realism.rs` 界外球带注释的完整出处；门球 ~5-8/场，换算到本引擎的有向传球量纲），
/// `gain` 让高风险传球（长传 / 受压 / 停滞加成）显著更易出界。
/// ⚠️ **旧注释曾写「界外球 ~20-25/场」，那无出处且偏低（约为真实的一半）**——据此标定的
/// 旧带 [3,20] 已过时（P143r-v4 重标为 [15,60]，见 `realism.rs`）。
///
/// `gain` 标定史（每次改动都记，防「悄悄调数」）：
/// - `0.11`：首版（接入点③**未生效**时的标定——当时 `pass_risk` 的 liveness 分量恒 0）。
/// - `0.062`（当前）：修复接入点③时序 bug 后，`pass_risk` 才真正带上 liveness 加成
///   （阶段 3 高达 +0.45）→ 同一 `gain` 下出界偏多（界外球 9.5 → 13.6/场，超 [3,20] 上界余量）。
///   下调 `gain` 使 200 场实测回到带内（界外球 8.74/场、角球 1.98/场、门球 11.37/场）。
///   这是**通道生效后的重标定**，不是为迁就其他参数。
///
/// ⚠️ **#104 观测：角球单场长尾的主要来源是「射门抬升」，不是「抢断抬升」。**
/// `l1_tackle_dilution_and_slot_mix` 有 `max_single <= 15` 的数量级护栏（原 12，见该测试注释）。
/// 单变量隔离实测（每档 2000–3000 场，`design.md` §D6）：
///   干净 main → 角球 max **12**（200 场只有 9）；`BASE_DEF_FOUL`/`BASE_DEF_TACKLE` 单独 → 10；
///   **只抬射门（`engageShift −3.4`）→ max 14**；加抢断反而回落到 12–13。
/// 机制：射门变多 → 扑出越线 / 解围出底线的通道变密 → 角球长尾上行。
/// **别把长尾归因到抢断上**（初版设计就是这么写错的）。另注：极值统计量对样本量敏感——
/// 用 200 场给上界定值会系统性低估（干净 main 200 场 max=9 但 3000 场 max=12）。
const OUT_CHANNEL_BASE: f64 = 0.012;
const OUT_CHANNEL_RISK_GAIN: f64 = 0.062;

/// D2 纯函数：`p_out = clamp01(base + gain * pass_risk)`——出界通道的命中概率。
/// 零 RNG、零状态；`pass_risk` 由 `open_play_pass_risk` 提供（含距离 / 压迫 / liveness 加成）。
fn open_play_out_probability(pass_risk: f64) -> f64 {
    clamp01(OUT_CHANNEL_BASE + OUT_CHANNEL_RISK_GAIN * clamp01(pass_risk))
}

/// D2 纯函数：出界方向 + **越过的是哪一条底线**。
///
/// 语义：`home` 攻 x=1。落点越靠近**任一条**底线（纵向极端）× 越靠中路 → 越可能是出底线；
/// 越靠边路（|y-0.5| 大）→ 越可能是出边线。出底线时用落点所在的半场判「己方 / 对方底线」
/// ——**这决定重开类型**：己方底线出界 = 角球（对方发），对方底线出界 = 门球（对方开）。
/// 纯函数 + 一次 RNG，零状态。
fn out_side_for_intended(home: bool, intended: (f64, f64), rng: &mut SeededRng) -> (OutSide, bool) {
    // 纵向推进度 ∈ [0,1]：落点在进攻方向上的前场程度（0 = 己方门线，1 = 对方门线）
    let forward = if home { intended.0 } else { 1.0 - intended.0 };
    // 纵向极端度 ∈ [0,1]：离中线的距离（两条底线都算「极端」）
    let deep = clamp01((forward - 0.5).abs() * 2.0);
    // 边路度 ∈ [0,1]：离中路的距离
    let wide = clamp01((intended.1 - 0.5).abs() / 0.5);
    // 底线倾向：贴任一条底线 + 偏中路（下底/回传/直塞出底线）；边路倾向：贴边（边线出界）
    let goal_line_pull = deep * (1.0 - wide);
    let sideline_pull = wide;
    let roll = (rng.next_u64() % 1000) as f64 / 1000.0;
    let total = goal_line_pull + sideline_pull;
    let goal_line_share = if total < 1e-9 { 0.35 } else { goal_line_pull / total };
    if roll < goal_line_share {
        // 己方底线出界（forward < 0.5）→ 角球；对方底线出界 → 门球
        (OutSide::GoalLine, forward < 0.5)
    } else {
        (OutSide::Sideline, false)
    }
}

/// 出界方向（P27 协议 `out_side` 的引擎内形态）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum OutSide {
    /// 越过底线（x 越界）
    GoalLine,
    /// 越过边线（y 越界）
    Sideline,
}

/// 一次传球的落点采样结果：`raw` = 带误差的真实落点（可越界，不钳制）；
/// `projected` = 钳回 [0,1]² 的落点（viewer 渲染 / 模拟回灌用）；`out_side` = 越界方向。
#[derive(Clone, Copy, PartialEq, Debug)]
struct PassLanding {
    raw: (f64, f64),
    projected: (f64, f64),
    out_side: Option<OutSide>,
}

/// P31 D2 纯函数：`raw = intended + deterministic_seeded_error`，
/// `error_sigma = (base_error + risk_gain * pass_risk) * 传球距离 / 参考距离`。
/// 误差两轴独立、各为三角分布（两个均匀数之差）——峰值在 0（多数传球大致准）、有界（截断）、
/// 全确定性（只消费 `SeededRng`）。`projected = clamp01(raw)`，raw 越 x 边界 → goal_line、
/// 越 y 边界 → sideline（同时越界时按「谁越得更远」定，保持确定性与单一方向语义）。
fn sample_pass_landing(
    from: (f64, f64),
    intended: (f64, f64),
    pass_risk: f64,
    rng: &mut SeededRng,
) -> PassLanding {
    let length_m = distance_meters(from, intended);
    let sigma_m = (LANDING_ERROR_BASE_M + LANDING_ERROR_RISK_GAIN_M * clamp01(pass_risk))
        * (length_m / LANDING_ERROR_REF_LEN_M);
    // 两轴各承担总 σ 的 1/√2；三角分布（两个 U(0,1) 之差）的标准差 = 1/√6，取值域 ±1。
    // `k` 以**米**表示；落点用归一化坐标，故按轴各自的真实场地尺度换算（x / 长度、y / 宽度）
    // ——这是「米 → 归一化」的唯一换算点，漏了会让误差大一两个数量级（出界率爆表）。
    let k_m = sigma_m * 3.0f64.sqrt();
    let u = |rng: &mut SeededRng| (rng.next_u64() % LANDING_ERROR_SCALE) as f64 / LANDING_ERROR_SCALE as f64;
    let ex = (u(rng) - u(rng)) * k_m / PITCH_LENGTH_M;
    let ey = (u(rng) - u(rng)) * k_m / PITCH_WIDTH_M;
    let raw = (intended.0 + ex, intended.1 + ey);
    let projected = (clamp01(raw.0), clamp01(raw.1));
    // 越界判定：raw 超出 [0,1] 的轴。同时越界 → 取越界量更大的那一轴（确定性、单一方向）。
    let out_x = raw.0 < 0.0 || raw.0 > 1.0;
    let out_y = raw.1 < 0.0 || raw.1 > 1.0;
    let out_side = match (out_x, out_y) {
        (true, false) => Some(OutSide::GoalLine),
        (false, true) => Some(OutSide::Sideline),
        (true, true) => {
            // 两轴同时越界：按**真实米**的越界量取大者（归一化轴上 0.01 在 x/y 上并不等价）。
            let ox = if raw.0 < 0.0 { -raw.0 } else { raw.0 - 1.0 };
            let oy = if raw.1 < 0.0 { -raw.1 } else { raw.1 - 1.0 };
            Some(if ox * PITCH_LENGTH_M >= oy * PITCH_WIDTH_M { OutSide::GoalLine } else { OutSide::Sideline })
        }
        (false, false) => None,
    };
    PassLanding { raw, projected, out_side }
}

/// P31 D2：出界重开映射（按 `out_side` + 最后触球方）。纯函数、零 RNG。
/// - 普通传球（攻方最后触球）越过对方底线 → **门球**（守方开）
/// - 普通传球越过边线 → **界外球**（对方掷）
/// - 防方解围越过自家底线 → **角球**（攻方发）
/// - 防方解围越过边线 → **界外球**（攻方掷）
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum OutRestart {
    GoalKick,
    ThrowIn,
    Corner,
}

fn out_restart_for(source: PassOutSource, side: OutSide, own_goal_line: bool) -> OutRestart {
    match (source, side) {
        // 己方底线出界 = 角球（对方发）；对方底线出界 = 门球（对方开）
        (PassOutSource::NormalPass, OutSide::GoalLine) => {
            if own_goal_line { OutRestart::Corner } else { OutRestart::GoalKick }
        }
        (PassOutSource::NormalPass, OutSide::Sideline) => OutRestart::ThrowIn,
        // 防方头球解围只可能越过**自家**底线 → 角球
        (PassOutSource::Clearance, OutSide::GoalLine) => OutRestart::Corner,
        (PassOutSource::Clearance, OutSide::Sideline) => OutRestart::ThrowIn,
    }
}

/// 找指定队中离 target 最近的外场球员（松散球追逐者；tackle 弹开限定抢断方）。
/// 罚下球员（红牌/二黄）不参与追逐/发球（P 试点：罚下后从比赛进程中淡出）。
fn nearest_in_team(st: &MatchState, target: (f64, f64), team: u32) -> i32 {
    // S2c：位置读 A1 桥后的 `st.pos_m`，距离米制；归一化入参在入口唯一换算。
    let target_m = motion::metric::norm_to_m(target.0, target.1);
    let mut best = -1;
    let mut best_d = f64::MAX;
    for id in 0..22usize {
        let is_team = if team == 0 { id <= 10 } else { id >= 11 };
        if !is_team { continue; }
        if id == 0 || id == 21 { continue; } // 门将不追松散球（退化态全队罚下时回退门将，见函数尾）
        if st.sent_off[id] { continue; }
        let d = motion::metric::distance_m(st.pos_m[id], target_m);
        if d < best_d { best_d = d; best = id as i32; }
    }
    if best >= 0 {
        best
    } else {
        // 退化态：该队外场全部罚下（规则可达——每队最多 10 红，门将不产犯规）。门将恒不被
        // 罚下 → 由其顶上，保持函数 total（不返回 -1，避免调用点 st.pos[-1] 越界 panic）。
        // 与 nearest_defender/nearest_teammate/kickoff_pick 的 total 化一致（P23/P24）。
        if team == 0 { 0 } else { 21 }
    }
}

/// 找离 target 最近的球员（save-rebound 双方可争）。罚下球员不参与。
fn nearest_any(st: &MatchState, target: (f64, f64)) -> i32 {
    // S2c：位置读 `st.pos_m` + 米制距离；归一化入参在入口唯一换算。
    let target_m = motion::metric::norm_to_m(target.0, target.1);
    let mut best = -1;
    let mut best_d = f64::MAX;
    for id in 0..22usize {
        if id == 0 || id == 21 { continue; }
        if st.sent_off[id] { continue; }
        let d = motion::metric::distance_m(st.pos_m[id], target_m);
        if d < best_d { best_d = d; best = id as i32; }
    }
    if best >= 0 {
        best
    } else {
        // 退化态：两队外场全部罚下（20 红，规则可达但极罕见）。nearest_any 无队别语义
        // （对全部 22 人扫描），退化时任取一名恒未被罚下的门将（取 home 0 最简），保持
        // total（不返回 -1，避免调用点 st.pos[-1] 越界）。
        0
    }
}

// ==== P28 持球行动机会（#25 阶段 2A）====
//
// 开放比赛的行动评估从「槽位配额先定事件类型、再反推场上动作」改为
// 「持球行动机会 → carrier 候选行动 → defender 竞争 → 结算 → 执行」。
//
// 2A 只建模块 + 接线，**不改变可观测行为**（事件流逐字节等价，design D5/D6）：
// - fallback（槽位到期）路径：新模块**真承重**——由它抽情境、定候选行动、结算，再经 2A 执行绑定
//   落回既有 emit；删掉执行绑定 → 该 tick 无事件可产（防空转守卫）。
// - 自然 deadline 路径：2A 内**决策中性**（结算恒为「继续带球」，零 RNG、零事件），可见证据是
//   tally 与 deadline 几何；2B 起射门 hazard 接管该路径。
// - 槽位抽签在 2A 仍是旧配额（等价性要求），但抽到的是「情境」而非「事件类型」；2B/2C 起由
//   真实 hazard / 接触竞争取代，阶段 3 删槽位。

/// 行动机会 deadline 基线（tick，D2）。
///
/// **p143r-v4 重标定：7 → 2**（事件密度 ~2.1×，传球 394 → 830/场）。依据：真实比赛的
/// 有球权流动远快于「每 7 秒一次决策」。下限同样 3 → 2（见 `MIN_ACTION_DEADLINE_TICKS`），
/// 使压满档位也能到 2 秒/决策。DANGER/PRESSURE/ESCAPE 三个调制系数按同一秒语义 ×TPF——
/// deadline 现落在 **2–7 秒**（= `[2×TPF, 7×TPF]` tick；基线 2 秒 + 最多 `ESCAPE_BONUS`(5 秒) 的放宽）。
const BASE_ACTION_DEADLINE_TICKS: u32 = 2 * TPF;
/// 危险度压缩系数（越接近球门，决策越急）。**C1 原型**：三个调制系数与 deadline 同量纲（tick），
/// 须随拍频 ×TPF 才能保持「秒语义」（漏scale会让安全局面的 deadline 变短 → 决策次数虚增）。
const DANGER_URGENCY: f64 = 4.0 * TPF as f64;
/// 压迫压缩系数（防守越近，决策越急）
const PRESSURE_URGENCY: f64 = 3.0 * TPF as f64;
/// 出球空间放宽系数（越好出球，越从容）
const ESCAPE_BONUS: f64 = 5.0 * TPF as f64;
/// deadline 下界 / 上界（tick）。**p143r-v4：下界 3 → 2**（与基线 7 → 2 同步，
/// 否则 `compute_action_deadline` 的钳制会把基线又抬回 3，密度上不去）。
const MIN_ACTION_DEADLINE_TICKS: u32 = 2 * TPF;
const MAX_ACTION_DEADLINE_TICKS: u32 = 12 * TPF;
/// 门将持球放宽（D2「门将/本方后场持球允许更长」）：门将持球时对手不能合法上抢，决策时间更长
const GK_DEADLINE_BONUS_TICKS: u32 = 3 * TPF;
/// 压迫归一化尺度（米）：最近 / 第二防守者
const PRESSURE_NEAR_M: f64 = 25.0;
const PRESSURE_SECOND_M: f64 = 35.0;
/// 向前空间归一化尺度（米）：身前（进攻方向）无防守者的推进纵深
const FORWARD_SPACE_M: f64 = 30.0;

/// 行动机会触发来源（P31：槽位触发源已删，开放比赛只剩自然 deadline 一条腿）
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum OpportunityTrigger {
    /// 自然 deadline 到期（D1/D2：几何量算出的持球决策周期）——**开放比赛唯一触发源**
    NaturalDeadline,
    /// P29 起脚窗口（D1）：`shot_setup` 推进到射程后，每 tick 由 hazard 打分决定射/转/被抢断。
    /// 只走统一评估（`build_action_plan`），**不开启 `ActionOpportunity`**——窗口是独立于
    /// 机会 deadline 的状态机（推进期间机会恒已失效）。
    ShotWindow,
}

impl OpportunityTrigger {
    /// 开启机会时记录的原因（D1）
    fn reason(self) -> OpportunityReason {
        match self {
            OpportunityTrigger::NaturalDeadline => OpportunityReason::DeadlineElapsed,
            // 起脚窗口不开启 ActionOpportunity（见枚举注释）；该 reason 只用于保持 total，
            // 不会出现在任何存活机会上（`advance_action_opportunity` 的 assert 守着这点）。
            OpportunityTrigger::ShotWindow => OpportunityReason::ShotWindow,
        }
    }
}

/// 机会开启 / 失效原因（D1 生命周期：球权改变 / 死球 / 犯规 / 重开时失效）
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum OpportunityReason {
    DeadlineElapsed,
    /// P29：起脚窗口触发（不开启 ActionOpportunity，见 `OpportunityTrigger::ShotWindow`）
    ShotWindow,
    PossessionChanged,
    DeadBall,
    Restart,
    Foul,
    PlayBroken,
}

/// 一次持球行动机会（D1：deadline 到期可重复——结算为「继续带球」时重置 deadline 再等下一次）
#[derive(Clone, Copy, Debug)]
struct ActionOpportunity {
    carrier: i32,
    age_ticks: u32,
    deadline_ticks: u32,
    reason: OpportunityReason,
}

/// 持球者候选动作（D3 第 3/4 级）。
/// `target = None` = 无指定接球人的球（出界重开 / 向前推进的长球）；`Some(id)` = 有明确接球人。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CarrierAction {
    Pass { target: Option<i32> },
    Shoot,
}

/// 防守者候选动作（D3 第 2/5 级）。
///
/// P30（#25 阶段 2C）：四类动作由 `select_defensive_action` 在**每个防守机会点**按 score 取最高
/// （D2）。`Tackle` 的 `same_pair`/`far` 补丁已删（D3）——资格在打分阶段判定（距离/冷却/角度），
/// 结果只有成败两态（`TACKLE_SUCCESS_RATE`）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DefensiveAction {
    /// 抢断（接触动作；成败由执行层按 `TACKLE_SUCCESS_RATE` 掷定）
    Tackle,
    /// 犯规（与抢断同窗口竞争胜出者；D3 第 2 级「防守中断」，D4）
    Foul,
    /// 封堵（无事件防守，D3 第 5 级；只调压力状态，D5）
    Contain,
    /// 跟防（无事件防守，D3 第 5 级；只调压力状态，D5）
    Jockey,
    /// 无防守动作（无防守者进入争夺范围）
    None,
}

/// 结算结果（D3 优先级：防守中断 > 持球终结 > 持球普通 > 无事件防守 > beat）。
/// P31：槽位时代的「持球侧直接产死球」（`DeadBall`）已删——出界由 pass_risk 调制通道涌现（D2），
/// 重开在 `finalize_highlight` 的出界分支里按 `out_restart_for` 落地。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ActionResolution {
    /// 持球侧行动生效
    CarrierAction(CarrierAction),
    /// 防守中断：抢断（成功与否由执行层掷定）
    InterruptedByTackle,
    /// 防守中断：犯规
    InterruptedByFoul,
    /// 无事件防守：封堵（持球继续；防守方不产事件）
    DefensiveContainment,
    /// 无事件防守：跟防
    DefensiveJockey,
    /// 无显著行动（普通带球 beat）
    NoAction,
}

/// 2A 执行绑定（持球侧）：把候选行动落回既有 emit。
#[derive(Clone, Copy, PartialEq, Debug)]
enum CarrierExecution {
    /// 继续带球（普通 beat，无高亮事件）
    ContinueDribble,
    /// 射门（`emit_shot_highlight`）
    Shoot,
    /// 传球（`emit_pass_highlight_inner`；allow_out 控制落点是否经 D2 误差采样）
    Pass { allow_out: bool },
    /// 远段向前推进传球（`emit_forward_pass_highlight`）
    ForwardPass,
    /// 带球推进到射程（`shot_setup` + `advance_shot_setup`）
    DriveThenShoot { target_dist: f64 },
    /// P29 起脚窗口：已到射程，直接进入起脚窗口（等待 hazard 判定射/转/被抢断）
    EnterShotWindow { target_dist: f64 },
}

/// 2A 执行绑定（防守侧）。
/// P30：`Tackle` 只带防守者 id（被打断的是哪名防守者）——`same_pair`/`far` 已删（D3）；
/// `Foul` 的哨停/重开由执行层调 `emit_foul_and_free_kick`（犯规并入竞争后，事件产出点也在此）。
#[derive(Clone, Copy, PartialEq, Debug)]
enum DefensiveExecution {
    None,
    Tackle { defender: i32 },
    Foul { defender: i32 },
}

/// 持球侧行动计划（D3 第 1 步：carrier 先产计划）
#[derive(Clone, Copy, Debug)]
struct CarrierPlan {
    /// 候选动作；`None` = 本 tick 不承诺任何行动（起脚窗口未提交时的「等待」语义）
    action: Option<CarrierAction>,
    exec: CarrierExecution,
}

/// 一次行动机会的完整评估结果（D3：carrier 计划 → defender 竞争 → 结算 → 执行）
#[derive(Clone, Copy, Debug)]
struct ActionPlan {
    carrier: CarrierPlan,
    defensive: DefensiveAction,
    defensive_exec: DefensiveExecution,
    resolution: ActionResolution,
}

impl ActionPlan {
    /// D3 契约自检：结算优先级必须忠实地由「持球候选 + 防守候选」推出（执行绑定与结算同构）。
    /// 违约说明结算函数与两侧候选脱节——正是 D3 要防的「类型配额反推动作」复发。
    ///
    /// 用 `assert!` 而非 `debug_assert!`：发布产物是 release WASM/Tauri，debug_assert 在发布态
    /// 会静默消失，这条契约就没人守。成本是每次机会评估一次纯比较（全场 ~10³ 量级，可忽略）。
    fn assert_resolution_consistent(&self) {
        assert!(
            match self.resolution {
                ActionResolution::InterruptedByTackle =>
                    matches!(self.defensive, DefensiveAction::Tackle),
                ActionResolution::InterruptedByFoul =>
                    matches!(self.defensive, DefensiveAction::Foul),
                ActionResolution::DefensiveContainment =>
                    matches!(self.defensive, DefensiveAction::Contain),
                ActionResolution::DefensiveJockey =>
                    matches!(self.defensive, DefensiveAction::Jockey),
                ActionResolution::NoAction => {
                    self.carrier.action.is_none()
                        && matches!(self.defensive, DefensiveAction::None)
                }
                ActionResolution::CarrierAction(_) => self.carrier.action.is_some(),
            },
            "结算与两侧候选不一致：{:?}",
            self
        );
    }

}

/// 2A 观测计数器：只写、不进事件流、不耗 RNG（防空转守卫用）。
/// 「执行绑定」计数与事件流中对应事件数绑死——若绕过本模块直接走旧路径，计数为 0 而事件仍在 → 守卫红。
#[derive(Debug, Clone, Copy)]
struct OpportunityTally {
    // 触发（按开启次数计）。P31：只剩自然 deadline 一条腿（槽位 / 持球超时触发源已删）。
    natural_deadline: u64,
    // deadline 实测范围（校验 [MIN, MAX] 不变量）
    deadline_min: u32,
    deadline_max: u32,
    /// 自然 deadline 真正**到期并被评估**的次数（开启次数见 `natural_deadline`；可重复生命周期
    /// 使开启数 = 到期数 + 失效后重开数，故须分开计）。
    natural_deadline_due: u64,
    // 失效（D1）。只有高亮打断 / 犯规是可实际触达的失效源——球权改变 / 死球 / 重开在接线里
    // 必先经高亮，高亮起点已即时失效；这三条退化为「不漏」防御网，由 `opportunity_leaks` 守护。
    invalidated: u64,
    invalidated_foul: u64,
    invalidated_play_broken: u64,
    /// 死球 / 重开 / 球权改变时仍有存活机会的次数——正常恒 0。
    /// 非 0 说明机会跨越了持球段边界（D1 被违反），或有人移除了高亮起点的失效。
    opportunity_leaks: u64,
    /// P31 liveness guard 观测：全场 `ticks_since_meaningful_action` 的实测最大值
    /// （护栏可达性 / 有界性的证据；只写、不耗 RNG、不进事件流）。
    liveness_max_ticks: u32,
    /// P31 liveness 三档各自被命中的**机会开启**次数（下标 0 = 一档，2 = 三档）。
    /// 只统计机会开启时刻的档位——护栏真正生效的时机。
    liveness_stage_hits: [u64; 3],
    /// P31 接入点③的**执行层绑定**（审阅教训：纯函数测试全绿但接线处恒读 0 = 死代码）。
    /// 记录 `emit_pass_highlight_inner` **实际读到**的 `pass_risk_bonus` 的千分位最大值——
    /// 若读取顺序回退（归零早于 emit），此值恒 0 → 守卫红。
    liveness_pass_risk_bonus_permille_max: u64,
    /// P31 接入点①的**执行层绑定**：`action_deadline_for` 实际应用的 `deadline_pressure_ticks`
    /// 最大值（0 = 从未生效）。
    liveness_deadline_pressure_max: u32,
    /// P31 接入点②的**执行层绑定**：`carrier_move` 实际应用的前插加成（百分点）最大值
    /// （0 = 从未生效）。spec 点名的三个参数里，前插倾向是最后补上接线层守卫的一个。
    liveness_forward_intent_pp_max: u64,
    /// P31 D2 **执行层绑定**：出界通道的**最终命中概率** `open_play_out_probability(risk)`
    /// 的千分位 min / max。这是 `OUT_CHANNEL_RISK_GAIN` 的**唯一**观测口——`GAIN = 0` 时
    /// 概率恒为 `base`、跨度塌缩 → 守卫红（审阅指出：只绑 `risk` 抓不到 GAIN 失效，
    /// 因为 GAIN 作用在 `open_play_out_probability` 内部）。
    out_channel_prob_permille_min: u64,
    out_channel_prob_permille_max: u64,
    /// 出界通道实际命中次数（被 `p31_all_four_liveness_hooks_are_live` 读作通道存活证据；
    /// 与 `exec_pass_out_*` 之和**经验上**一致——落点误差自然越界分支实测 200 场 0 次——
    /// 但该等式**没有**断言，不要当作保证）。
    out_channel_hits: u64,
    // 持球候选动作
    carrier_pass: u64,
    carrier_shoot: u64,
    // 防守候选动作
    defensive_tackle: u64,
    defensive_foul: u64,
    defensive_contain: u64,
    defensive_jockey: u64,
    defensive_none: u64,
    /// P30：`execute_action_resolution` 真正执行（非 None 计划）的次数。全部 `res_*` 桶之和
    /// 必须等于它——每个被执行的机会恰记一个结算桶（D2 全分区的机器守卫）。
    plans_executed: u64,
    // 结算
    res_carrier_shoot: u64,
    res_carrier_pass: u64,
    res_interrupted_tackle: u64,
    res_interrupted_foul: u64,
    res_containment: u64,
    res_jockey: u64,
    res_no_action: u64,
    // 执行绑定（与事件流中对应事件数绑死）
    exec_tackle: u64,
    /// P30：执行层真正落地的犯规数（与事件流 foul 事件数绑死）——犯规并入竞争后，
    /// 犯规事件由执行层产（见 `execute_action_resolution` 的 `InterruptedByFoul`）。
    exec_foul: u64,
    /// P30（D5）：contain/jockey 结算真正把 `pressure_state_ticks` 置满的次数——证明
    /// 「只调状态不产事件」这条路径被真实命中（非空转）。
    pressure_state_sets: u64,
    exec_shoot: u64,
    exec_pass: u64,
    exec_forward_pass: u64,
    exec_drive_then_shoot: u64,
    /// P29 起脚窗口：推进到射程、进入窗口的执行次数
    exec_enter_shot_window: u64,
    /// P31：开放比赛传球的**落点误差致出界**计数（按 `out_side` 分角球侧 / 边线侧）。
    /// 唯一生产者 = `emit_pass_highlight_inner` 的落点误差分支（与事件流中 `result=out` 且
    /// 带 `lead` 的 pass 一一对应）。
    exec_pass_out_corner: u64,
    exec_pass_out_throw_in: u64,
    exec_continue: u64,
    /// 未被模块归因的射门（正常应为 0）。P29 起普通射门**只在起脚窗口 hazard 提交的同一 tick**
    /// 落地（`CarrierExecution::Shoot` 执行点在 `emit_shot_highlight` 前即时置 `module_shot_pending`，
    /// 后者随即消费），故标记不再跨 tick；本桶非 0 = 有射门绕过模块被直接发出。
    shots_unattributed: u64,
    // ---- P29 起脚窗口（#25 阶段 2B，D1）----
    /// 推进到射程、进入起脚窗口的次数
    shot_window_entries: u64,
    /// 窗口内 hazard 判定命中（`committed = true` → 产 Shot）的次数
    shot_window_commits: u64,
    /// 窗口内被抢断打断（canceled → tackle，不产 Shot）的次数
    shot_window_tackles: u64,
    /// P30：窗口内犯规打断（canceled → foul，不产 Shot）的次数——「被过掉拉人」的落点
    shot_window_fouls: u64,
    /// 窗口内 hazard 未命中、且无人抢断 → 本 tick 持球等待（窗口继续计时）的次数
    shot_window_holds: u64,
    /// 窗口耗尽仍未提交、转为继续带球（「转」）的次数
    shot_window_expiries: u64,
    /// 进入窗口按起脚距离分桶（0=禁区内 1=禁区弧 2=远射）——覆盖门用：确认三档位置都会
    /// 到射程（「射门由几何涌现、不是桶配额」的前提）。
    shot_window_entries_by_bucket: [u64; 3],
    /// 喂进 hazard 打分的冷却值的历史最小 / 最大（**执行层** C 路绑定）：局部倒计时恒
    /// ∈ [0, SHOT_COOLDOWN_TICKS] 且会衰减到 0；若输入源被换成全场累计量（越界/单调不减），
    /// 这两个界立刻被打破。`shot_cooldown_resets` 记录射门后的重置次数（证明字段真被写）。
    shot_cooldown_feature_min: u64,
    shot_cooldown_feature_max: u64,
    shot_cooldown_resets: u64,
    /// 进入窗口 / 提交 按**进入时压迫**分桶：0 = 贴身（最近防守者 ≤ `SHOT_WINDOW_TIGHT_M`）、
    /// 1 = 无压（≥ `SHOT_WINDOW_FREE_M`）、2 = 中间。
    /// 方向性门用：无压窗口的提交率应高于贴身窗口——这是 D2 的 `defensive_pressure` 因子在
    /// 真实数据上的直接度量（距离方向会被「远射窗口只在突围时出现」的联合分布混淆，见
    /// `.p29-progress.md`；压迫方向不受此混淆）。
    shot_window_entries_by_pressure: [u64; 3],
    shot_window_commits_by_pressure: [u64; 3],
    // ---- P32（#36）：开放比赛拦截概率自洽硬门 ----
    //
    // 记账点 = `emit_pass_highlight_inner` 的拦截判定处（出界通道未命中之后、拦截/传失/成功
    // 三选一之前）——即**精确的「进入拦截 roll 的分母」**。向前推进传球（`emit_forward_pass_highlight`）
    // 与重开传球都不走该函数，天然被排除（见 `p32_interception_self_consistency` 的分母守卫）。
    //
    // 单位口径（关键）：引擎判定是 `fail_roll = rng.next_u64() % 100; fail_roll < interception_p`
    // ——roll 是 [0,99] 的**整数**，故 `interception_p = 7.5` 命中 `fail_roll ∈ {0..7}` = **8 个
    // roll 值**，不是 7.5 个。`intercept_*_expected` 因此以「roll 命中值宽度」为单位累加
    // `ceil(interception_p)`（7.5→8、4.5→5、2.0→2、cap 60.0→60）；**期望拦截数 = expected/100**。
    // 拿浮点常量直接 ÷100 会把每个样本的期望压低 (p.ceil()−p)/100 → 系统性下偏 → 假红。
    /// 进入开放比赛拦截 roll 的 pass 总数。
    intercept_roll_samples: u64,
    /// Σ `ceil(interception_p)`（roll 命中值宽度单位；除以 100 得期望拦截数）。
    intercept_roll_expected: u64,
    /// 实际进入拦截分支的次数（`fail_roll as f64 < interception_p`）。
    intercept_roll_actual: u64,
    /// 落点距离桶（0 = 贴防 ≤ `INTERCEPT_D_TIGHT_M`，1 = 中距 ≤ `INTERCEPT_D_MID_M`，2 = 更远）
    /// 的样本 / 预期 / 实际——与引擎自身的分档边界同源，防「桶边界与判定边界漂移」。
    intercept_bucket_samples: [u64; 3],
    intercept_bucket_expected: [u64; 3],
    intercept_bucket_actual: [u64; 3],
    /// 长传加成的交叉分层：`meters > LONG_PASS_M`（22m）/ `> VERY_LONG_PASS_M`（35m）。
    /// 用于守护 `LONG_PASS_INTERCEPT_BONUS` / `VERY_LONG_PASS_INTERCEPT_BONUS` 的接线不被误删
    /// （加成归零 → 长传桶 expected 相对基线不再抬升 → 守卫红）。samples 与 expected 同记，
    /// 使测试能用**平均宽度**比较，不受样本量差异混淆。actual 供子层自洽核对。
    intercept_long_samples: u64,
    intercept_long_expected: u64,
    intercept_long_actual: u64,
    intercept_very_long_samples: u64,
    intercept_very_long_expected: u64,
    intercept_very_long_actual: u64,
    /// 「落点距离桶 × 长传档」组合桶（只记长传侧，非长传侧用同桶减法导出）：
    ///   - `_long_`      = `meters > LONG_PASS_M`（22m）
    ///   - `_very_long_` = `meters > VERY_LONG_PASS_M`（35m），是 `_long_` 的**子集**
    ///   - 「长传但非超长」= `_long_ − _very_long_`（同桶相减，不另记字段）
    ///
    /// 分三层而不是只分「长传/非长传」：两个加成常量要**各自**可被守卫杀死。同桶（base 档相同）
    /// 内，每层的 `interception_p` 是**确定值**（如贴防桶：非长传 7.5、长传非超长 14.5、超长
    /// 22.5），故 `Σ ceil(p)/n` 是确定整数——删任一加成常量都会让对应层的均值塌回下层值 → 红。
    /// （只分长传/非长传时，删 `LONG_PASS` 加成会被 `VERY_LONG` 加成遮住而不红——变异实测暴露。）
    intercept_bucket_long_samples: [u64; 3],
    intercept_bucket_long_expected: [u64; 3],
    intercept_bucket_very_long_samples: [u64; 3],
    intercept_bucket_very_long_expected: [u64; 3],
}

impl Default for OpportunityTally {
    fn default() -> Self {
        OpportunityTally {
            natural_deadline: 0,
            deadline_min: u32::MAX,
            deadline_max: 0,
            natural_deadline_due: 0,
            invalidated: 0,
            invalidated_foul: 0,
            invalidated_play_broken: 0,
            opportunity_leaks: 0,
            liveness_max_ticks: 0,
            liveness_stage_hits: [0; 3],
            liveness_pass_risk_bonus_permille_max: 0,
            liveness_deadline_pressure_max: 0,
            liveness_forward_intent_pp_max: 0,
            out_channel_prob_permille_min: u64::MAX,
            out_channel_prob_permille_max: 0,
            out_channel_hits: 0,
            carrier_pass: 0,
            carrier_shoot: 0,
            defensive_tackle: 0,
            defensive_foul: 0,
            defensive_contain: 0,
            defensive_jockey: 0,
            defensive_none: 0,
            plans_executed: 0,
            res_carrier_shoot: 0,
            res_carrier_pass: 0,
            res_interrupted_tackle: 0,
            res_interrupted_foul: 0,
            res_containment: 0,
            res_jockey: 0,
            res_no_action: 0,
            exec_tackle: 0,
            exec_foul: 0,
            pressure_state_sets: 0,
            exec_shoot: 0,
            exec_pass: 0,
            exec_forward_pass: 0,
            exec_drive_then_shoot: 0,
            exec_enter_shot_window: 0,
            exec_pass_out_corner: 0,
            exec_pass_out_throw_in: 0,
            exec_continue: 0,
            shots_unattributed: 0,
            shot_window_entries: 0,
            shot_window_commits: 0,
            shot_window_tackles: 0,
            shot_window_fouls: 0,
            shot_window_holds: 0,
            shot_window_expiries: 0,
            shot_window_entries_by_bucket: [0; 3],
            shot_cooldown_feature_min: u64::MAX,
            shot_cooldown_feature_max: 0,
            shot_cooldown_resets: 0,
            shot_window_entries_by_pressure: [0; 3],
            shot_window_commits_by_pressure: [0; 3],
            intercept_roll_samples: 0,
            intercept_roll_expected: 0,
            intercept_roll_actual: 0,
            intercept_bucket_samples: [0; 3],
            intercept_bucket_expected: [0; 3],
            intercept_bucket_actual: [0; 3],
            intercept_long_samples: 0,
            intercept_long_expected: 0,
            intercept_long_actual: 0,
            intercept_very_long_samples: 0,
            intercept_very_long_expected: 0,
            intercept_very_long_actual: 0,
            intercept_bucket_long_samples: [0; 3],
            intercept_bucket_long_expected: [0; 3],
            intercept_bucket_very_long_samples: [0; 3],
            intercept_bucket_very_long_expected: [0; 3],
        }
    }
}

impl OpportunityTally {
    fn note_deadline(&mut self, ticks: u32) {
        self.deadline_min = self.deadline_min.min(ticks);
        self.deadline_max = self.deadline_max.max(ticks);
    }

    fn note_invalidation(&mut self, reason: OpportunityReason) {
        self.invalidated += 1;
        match reason {
            OpportunityReason::Foul => self.invalidated_foul += 1,
            OpportunityReason::PlayBroken => self.invalidated_play_broken += 1,
            // 开启类原因不走失效路径
            OpportunityReason::DeadlineElapsed | OpportunityReason::ShotWindow => {}
            // 球权改变 / 死球 / 重开走防御网路径，见 invalidate_action_opportunity 调用点
            OpportunityReason::PossessionChanged
            | OpportunityReason::DeadBall
            | OpportunityReason::Restart => {}
        }
    }

    /// P32（#36）：记一次**进入开放比赛拦截 roll** 的传球样本。**只写、零 RNG、零事件流**。
    ///
    /// 期望拦截数按 `ceil(interception_p)`（roll 命中值个数）累加，不是浮点概率——见
    /// `interception_roll_width` 的口径说明。`fail_roll` 由调用方传入（判定用的同一个整数
    /// roll），命中判定与引擎分支**逐字一致**：`fail_roll as f64 < interception_p`。
    fn note_interception_roll(
        &mut self,
        def_dist_m: f64,
        meters: f64,
        interception_p: f64,
        fail_roll: u64,
    ) {
        let width = interception_roll_width(interception_p);
        let bucket = interception_distance_bucket(def_dist_m);
        let long = hits_long_pass(meters);
        let hit = (fail_roll as f64) < interception_p;
        self.intercept_roll_samples += 1;
        self.intercept_roll_expected += width;
        self.intercept_bucket_samples[bucket] += 1;
        self.intercept_bucket_expected[bucket] += width;
        if long {
            self.intercept_long_samples += 1;
            self.intercept_long_expected += width;
            self.intercept_bucket_long_samples[bucket] += 1;
            self.intercept_bucket_long_expected[bucket] += width;
        }
        if hits_very_long_pass(meters) {
            self.intercept_very_long_samples += 1;
            self.intercept_very_long_expected += width;
            self.intercept_bucket_very_long_samples[bucket] += 1;
            self.intercept_bucket_very_long_expected[bucket] += width;
        }
        if hit {
            self.intercept_roll_actual += 1;
            self.intercept_bucket_actual[bucket] += 1;
            if long {
                self.intercept_long_actual += 1;
            }
            if hits_very_long_pass(meters) {
                self.intercept_very_long_actual += 1;
            }
        }
    }
}

/// 长传分层判据（与 `open_play_interception_p` 的加成判据同源，避免两处边界漂移）。
fn hits_long_pass(meters: f64) -> bool {
    meters > LONG_PASS_M
}

/// 超长传分层判据（同源）。
fn hits_very_long_pass(meters: f64) -> bool {
    meters > VERY_LONG_PASS_M
}

/// D2 纯函数：`deadline = clamp(BASE - DANGER_URGENCY*danger - PRESSURE_URGENCY*pressure
/// + ESCAPE_BONUS*escape_space, MIN, MAX)`。
/// 三个几何量均为 [0,1]（超出部分先钳制），零 RNG、零状态。
fn compute_action_deadline(danger: f64, pressure: f64, escape_space: f64) -> u32 {
    let raw = BASE_ACTION_DEADLINE_TICKS as f64
        - DANGER_URGENCY * clamp01(danger)
        - PRESSURE_URGENCY * clamp01(pressure)
        + ESCAPE_BONUS * clamp01(escape_space);
    (raw.round() as i64).clamp(
        MIN_ACTION_DEADLINE_TICKS as i64,
        MAX_ACTION_DEADLINE_TICKS as i64,
    ) as u32
}

/// 位置到所攻球门的纵深比（0 = 对方门线，1 = 己方门线）。S2c：入参为米制位置。
fn goal_depth_ratio(st: &MatchState, pos_m: (f64, f64)) -> f64 {
    let home = st.possession == 0;
    let d_m = if home {
        PITCH_LENGTH_M - pos_m.0
    } else {
        pos_m.0
    };
    clamp01(d_m / PITCH_LENGTH_M)
}

/// 向前空间（米）：持球者身前（进攻方向）最近防守者的纵深距离；无 → 全场长。
/// 门将不计入（门将不参与逼抢，见 `nearest_defender`），罚下球员不计。
/// S2c：位置读 A1 桥后的 `st.pos_m`，纵深差直接是米。
fn forward_space_m(st: &MatchState, carrier: i32) -> f64 {
    let home = st.possession == 0;
    let c_m = st.pos_m[carrier as usize];
    let mut best = PITCH_LENGTH_M;
    for id in 0..22usize {
        if st.sent_off[id] || id == 0 || id == 21 {
            continue;
        }
        let is_def = if home { id >= 11 } else { id <= 10 };
        if !is_def {
            continue;
        }
        let p_m = st.pos_m[id];
        let ahead = if home { p_m.0 - c_m.0 } else { c_m.0 - p_m.0 };
        if ahead <= 0.0 {
            continue;
        }
        best = best.min(ahead);
    }
    best
}

/// 第二近防守者距离（米）；不足两人 → 全场长。与 `nearest_defender` 同口径（排除门将 / 罚下球员）。
fn second_nearest_defender_m(st: &MatchState, target: (f64, f64), def_home: bool) -> f64 {
    // S2c：位置读 `st.pos_m` + 米制距离；归一化入参在入口唯一换算。
    let target_m = motion::metric::norm_to_m(target.0, target.1);
    let mut best = f64::MAX;
    let mut second = f64::MAX;
    for id in 0..22usize {
        if st.sent_off[id] || id == 0 || id == 21 {
            continue;
        }
        let is_def = if def_home { id <= 10 } else { id >= 11 };
        if !is_def {
            continue;
        }
        let d = motion::metric::distance_m(st.pos_m[id], target_m);
        if d < best {
            second = best;
            best = d;
        } else if d < second {
            second = d;
        }
    }
    if second == f64::MAX { PITCH_LENGTH_M } else { second }
}

/// 最佳队友出球空间（米）：所有在场队友中「其到最近防守者距离」的最大值。
fn best_teammate_space_m(st: &MatchState, carrier: i32) -> f64 {
    let home = st.possession == 0;
    let def_home = st.possession != 0;
    let mut best = 0.0f64;
    for id in 1..=20usize {
        let is_team = if home { id <= 10 } else { id >= 11 };
        if !is_team || st.sent_off[id] || id as i32 == carrier {
            continue;
        }
        let (_, _, d) = nearest_defender(
            st,
            motion::metric::m_to_norm(st.pos_m[id]),
            def_home,
        );
        best = best.max(d);
    }
    best
}

/// 从 MatchState 提取 D2 几何量 `(danger, pressure, escape_space)`，全部 [0,1]，零 RNG。
/// - danger = 距对方球门反向 × 中路因子 × 向前空间
/// - pressure = 最近防守者（0.7）+ 第二防守者（0.3）
/// - escape_space = 最佳队友出球空间（0.6）+ 向前空当（0.4）
fn opportunity_geometry(st: &MatchState, carrier: i32) -> (f64, f64, f64) {
    // S2c：决策几何读 A1 桥后的米制位置；`nearest_*` 的归一化入参在入口唯一换算。
    let c_m = st.pos_m[carrier as usize];
    let c_norm = motion::metric::m_to_norm(c_m);
    let def_home = st.possession != 0;

    let proximity = clamp01(1.0 - goal_depth_ratio(st, c_m));
    let central = clamp01(1.0 - (c_m.1 - PITCH_WIDTH_M * 0.5).abs() / (PITCH_WIDTH_M * 0.5));
    let forward = clamp01(forward_space_m(st, carrier) / FORWARD_SPACE_M);
    let danger = proximity * central * forward;

    let (_, _, near_m) = nearest_defender(st, c_norm, def_home);
    let second_m = second_nearest_defender_m(st, c_norm, def_home);
    let pressure = 0.7 * clamp01(1.0 - near_m / PRESSURE_NEAR_M)
        + 0.3 * clamp01(1.0 - second_m / PRESSURE_SECOND_M);

    let mate_space = clamp01(best_teammate_space_m(st, carrier) / PRESSURE_NEAR_M);
    let escape_space = 0.6 * mate_space + 0.4 * forward;

    (clamp01(danger), clamp01(pressure), clamp01(escape_space))
}

/// 本次机会的 deadline（tick）：D2 公式 + 门将放宽 − liveness 压缩，钳制到 [MIN, MAX]。零 RNG。
///
/// P31 D3：`deadline_pressure_ticks` 来自 `liveness_profile`（停滞越久压缩越多），是本护栏的
/// 接入点①。门将放宽先加、liveness 压缩后减，再统一钳到上下界——保证 [MIN, MAX] 不变量恒成立。
fn action_deadline_for(st: &MatchState, carrier: i32) -> u32 {
    let (danger, pressure, escape_space) = opportunity_geometry(st, carrier);
    let base = compute_action_deadline(danger, pressure, escape_space);
    let with_gk = if carrier == 0 || carrier == 21 {
        base + GK_DEADLINE_BONUS_TICKS
    } else {
        base
    };
    let pressure_ticks = liveness_profile(st.ticks_since_meaningful_action).deadline_pressure_ticks;
    with_gk.saturating_sub(pressure_ticks).clamp(
        MIN_ACTION_DEADLINE_TICKS,
        MAX_ACTION_DEADLINE_TICKS,
    )
}

/// 本次自然 deadline 评估距上次评估的秒数（机会持续时长 Δt）。到期评估时
/// `action_opportunity` 仍是刚过期的那一个 → 取它的 `deadline_ticks`；无机会（防御性兜底）
/// → 用基线 deadline。零 RNG、零状态。
fn natural_deadline_dt_s(st: &MatchState) -> f64 {
    let ticks = st
        .action_opportunity
        .as_ref()
        .map(|o| o.deadline_ticks.max(1))
        .unwrap_or(BASE_ACTION_DEADLINE_TICKS);
    ticks as f64 * DECISION_DT
}

/// 开启 / 重置一次行动机会（D1/D2，零 RNG）：deadline 由几何量公式算出。
/// 同时采样 liveness 档位（护栏可达性的观测口径，只写、不耗 RNG）。
fn open_action_opportunity(st: &mut MatchState, trigger: OpportunityTrigger) {
    let carrier = st.carrier;
    if carrier < 0 || carrier > 21 {
        st.action_opportunity = None;
        return;
    }
    let deadline_ticks = action_deadline_for(st, carrier);
    st.opportunity_tally.note_deadline(deadline_ticks);
    {
        let ticks = st.ticks_since_meaningful_action;
        // 接入点①的执行层绑定：本机会**实际应用**的 deadline 压缩量。
        let applied_pressure =
            liveness_profile(ticks).deadline_pressure_ticks.min(deadline_ticks);
        let t = &mut st.opportunity_tally;
        t.liveness_deadline_pressure_max = t.liveness_deadline_pressure_max.max(applied_pressure);
        t.liveness_max_ticks = t.liveness_max_ticks.max(ticks);
        if ticks >= LIVENESS_STAGE_3_TICKS {
            t.liveness_stage_hits[2] += 1;
        } else if ticks >= LIVENESS_STAGE_2_TICKS {
            t.liveness_stage_hits[1] += 1;
        } else if ticks >= LIVENESS_STAGE_1_TICKS {
            t.liveness_stage_hits[0] += 1;
        }
    }
    match trigger {
        OpportunityTrigger::NaturalDeadline => st.opportunity_tally.natural_deadline += 1,
        // 起脚窗口不开启 `ActionOpportunity`（D1）：它由 `shot_setup` 状态机驱动，
        // 独立于机会 deadline；窗口 tally 见 `advance_shot_setup` 的窗口相。
        OpportunityTrigger::ShotWindow => {}
    }
    st.action_opportunity = Some(ActionOpportunity {
        carrier,
        age_ticks: 0,
        deadline_ticks,
        reason: trigger.reason(),
    });
}

/// P31 D3：标记一次 meaningful action——停滞计时归零。
/// 调用点（唯一来源，见各处注释）：射门 / 传球（含发球重开、拦截、传失） / 抢断 / 犯规 /
/// 球权变化 / 出界重开 / 松散球拾取。普通带球 beat、contain/jockey **不调用**。
fn note_meaningful_action(st: &mut MatchState) {
    st.ticks_since_meaningful_action = 0;
}

/// P31 D3：一次行动结算是否构成 meaningful action（护栏计时的唯一判据）。
/// 射门 / 传球 / 抢断 / 犯规 = 是；继续带球 / 无事件防守（contain / jockey）/ 无行动 = 否。
/// **纯函数、零 RNG、零状态**——护栏的「什么算有意义」定义只有这一处。
fn resolution_is_meaningful(resolution: &ActionResolution, exec: &CarrierExecution) -> bool {
    match resolution {
        // 防守中断（抢断 / 犯规）本 tick 产事件
        ActionResolution::InterruptedByTackle | ActionResolution::InterruptedByFoul => true,
        // 传球（普通 / 向前推进）本 tick 产 pass 事件
        ActionResolution::CarrierAction(CarrierAction::Pass { .. }) => true,
        // 射门：**只有真起脚**（`CarrierExecution::Shoot`，本 tick 产 Shot 事件）才算；
        // 「进起脚窗口 / 带球推进」本 tick 只产一拍带球 beat（射门若真发生，会在窗口提交的
        // 那一 tick 归零）。与 D3 的定义一致：meaningful = 本 tick 产出了事件。
        ActionResolution::CarrierAction(CarrierAction::Shoot) => {
            matches!(exec, CarrierExecution::Shoot)
        }
        // 继续带球（未承诺行动）/ 无事件防守 / 无行动：比赛在跑但没发生什么——正是护栏要
        // 识别的停滞
        ActionResolution::DefensiveContainment
        | ActionResolution::DefensiveJockey
        | ActionResolution::NoAction => false,
    }
}

/// 机会失效（D1：球权改变 / 死球 / 犯规 / 重开 / 持球段被打断）
fn invalidate_action_opportunity(st: &mut MatchState, reason: OpportunityReason) {
    if st.action_opportunity.take().is_some() {
        st.opportunity_tally.note_invalidation(reason);
    }
}

/// D1 防御网：死球 / 重开 / 球权改变时不变量——此处不应存在存活机会。
/// 当前接线里这些状态都先经高亮（高亮起点已即时失效），所以本函数是纯守卫：
/// 一旦有人在别处放宽/移除了高亮起点的失效，或未来接线让机会跨越持球段，这里立刻计数 → 守卫红。
fn assert_opportunity_not_leaked(st: &mut MatchState, at: OpportunityReason) {
    if st.action_opportunity.is_some() {
        st.opportunity_tally.opportunity_leaks += 1;
        invalidate_action_opportunity(st, at);
    }
}

/// [p143r-v4 / evt] 候选落点前方的纵向空当（归一化 x，∈[0,1]）：落点与其前方最近对方球员
/// 之间的空档。越大越开阔（适合直塞）。零 RNG，纯几何。
///
/// S2c：位置读 `st.pos_m`（米制），空档在米制推进坐标算完后再除以 `PITCH_LENGTH_M`——
/// 返回值仍是 `pass_score` 的**归一化标定特征**（权重不变），不是物理距离。
fn pass_space_ahead(st: &MatchState, cand: i32) -> f64 {
    let home = st.possession == 0;
    // 统一到「进攻推进坐标」的米制 x：越靠近对方球门越大。
    let pc_m = if home {
        st.pos_m[cand as usize].0
    } else {
        PITCH_LENGTH_M - st.pos_m[cand as usize].0
    };
    let mut best = PITCH_LENGTH_M - pc_m; // 到对方门线还有多远（无对方球员时的上界）
    for oid in 0..22i32 {
        let is_opp = if home { oid >= 11 } else { oid <= 10 };
        if !is_opp || st.sent_off[oid as usize] { continue; }
        let po_m = if home {
            st.pos_m[oid as usize].0
        } else {
            PITCH_LENGTH_M - st.pos_m[oid as usize].0
        };
        if po_m > pc_m {
            best = best.min(po_m - pc_m);
        }
    }
    best / PITCH_LENGTH_M
}

/// [p143r-v4 / evt] 传球目标的价值函数（纯几何、零 RNG）：分数越高越值得传。
/// 各输入均已归一化到 [0,1]，故权重可直接相加（量纲一致）。项与权重见 `PASS_W_*`。
///
/// S2c：几何源读 `st.pos_m`；本函数是**标定在归一化特征空间**的打分器（`PASS_W_*` 权重
/// 按归一化量纲拟合），故只在内部用 `m_to_norm` 还原特征标量，不改权重/标定。
fn pass_score(st: &MatchState, carrier: i32, cand: i32) -> f64 {
    let home = st.possession == 0;
    let dir = if home { 1.0 } else { -1.0 };
    let c_m = st.pos_m[carrier as usize];
    let p_m = st.pos_m[cand as usize];
    let c = motion::metric::m_to_norm(c_m);
    let p = motion::metric::m_to_norm(p_m);
    // 前向推进量（米 → 归一化）
    let fwd_norm = (p.0 - c.0) * dir;
    let len_norm = motion::metric::distance_m(c_m, p_m) / PITCH_LENGTH_M;
    // 落点开阔度：最近对方防守者距离 / 封顶
    let (_, _, opp_m) = nearest_defender(st, p, !home);
    let open = (opp_m / PASS_OPEN_CAP_M).min(1.0);
    // 「正好在前方」的窄奖励：落点推进量落在 PASS_AHEAD_TARGET 附近给满，偏离衰减到 0
    let pc = if home { c.0 } else { 1.0 - c.0 };
    let pt = if home { p.0 } else { 1.0 - p.0 };
    let ahead = (1.0 - ((pt - (pc + PASS_AHEAD_TARGET)).abs() / PASS_AHEAD_TARGET)).max(0.0);
    // 反乒乓：上一次传球的**有向对**反转为本次候选 → 扣分
    let anti = if st.last_pass_pair == Some((cand, carrier)) { 1.0 } else { 0.0 };
    // 横向转移：|Δy| 归一化（0..1）
    let lat_norm = (p.1 - c.1).abs();
    PASS_W_FORWARD * fwd_norm
        + PASS_W_OPEN * open
        - PASS_W_LENGTH * len_norm
        + PASS_W_SPACE * pass_space_ahead(st, cand)
        + PASS_W_LATERAL * lat_norm
        + PASS_AHEAD_TARGET * ahead
        - PASS_W_ANTI_PINGPONG * anti
}

/// [p143r-v4 / evt] 在多候选队友里按价值函数选传球目标（替代「传最近」）。
/// 门将按 `PASS_NO_GK` 排除（若无外场候选则回退含门将）。零 RNG、确定性。
fn choose_pass_target(st: &MatchState) -> Option<i32> {
    let carrier = st.carrier;
    if carrier < 0 || carrier > 21 {
        return None;
    }
    let home = st.possession == 0;
    let mut best: Option<(f64, i32)> = None;
    let mut best_any: Option<(f64, i32)> = None;
    for id in 0..22i32 {
        let is_team = if home { id <= 10 } else { id >= 11 };
        if !is_team || id == carrier || st.sent_off[id as usize] { continue; }
        let sc = pass_score(st, carrier, id);
        if best_any.map_or(true, |(bs, _)| sc > bs) {
            best_any = Some((sc, id));
        }
        let is_gk = id == 0 || id == 21;
        if PASS_NO_GK && is_gk { continue; }
        if best.map_or(true, |(bs, _)| sc > bs) {
            best = Some((sc, id));
        }
    }
    best.or(best_any).map(|(_, id)| id)
}

/// 持球者的传球目标 id。`PASS_SELECTION_ENABLED` 时走价值函数，否则逐字退化为
/// 「最近队友」（与 `emit_pass_highlight_inner` 同规则，零 RNG）。
fn carrier_pass_target(st: &MatchState) -> Option<i32> {
    if PASS_SELECTION_ENABLED {
        if let Some(t) = choose_pass_target(st) {
            return Some(t);
        }
    }
    let carrier = st.carrier;
    if carrier < 0 || carrier > 21 {
        return None;
    }
    // S2c：位置源读 `pos_m`；`nearest_teammate` 的归一化入参在入口唯一换算。
    Some(nearest_teammate(
        st,
        motion::metric::m_to_norm(st.pos_m[carrier as usize]),
        st.possession == 0,
        carrier,
    )
    .0)
}

/// D3 第 1 步：carrier 产行动计划。
/// - `NaturalDeadline`（P31：开放比赛唯一触发源）：**真实几何决策**——按「被逼抢 → 出球 /
///   有射门机会 → 启动推进 / 否则带球」三档产候选（见 `evaluate_open_play_carrier_action`）。
/// - `ShotWindow`：起脚窗口的持球候选由 hazard 五因子掷定——**唯一到达 Shoot 的路径**。
fn evaluate_carrier_action(
    st: &mut MatchState,
    rng: &mut SeededRng,
    trigger: OpportunityTrigger,
) -> CarrierPlan {
    match trigger {
        OpportunityTrigger::NaturalDeadline => evaluate_open_play_carrier_action(st, rng),
        OpportunityTrigger::ShotWindow => {
            let facing = shot_opportunity_features(st, st.carrier).facing_goal();
            if !facing {
                // 结构性不可达（推进只沿进攻 x 正向、窗口进门前守卫面向球门），保留为
                // D2「背向禁止 Shoot」在候选层的落点：禁 Shoot → 转普通传球（不出界误差的
                // 出口语义：把球交给队友，而非硬造死球）。
                CarrierPlan {
                    action: Some(CarrierAction::Pass { target: carrier_pass_target(st) }),
                    // 注：本分支（起脚窗口背向球门）自述结构性不可达——推进只沿进攻 x 正向，
                    // 窗口内 `angle_cos` 恒 > 0。实测 200 场 `allow_out=false` 执行 0 次，
                    // 故 `emit_pass_highlight_inner` 的 no-out 出口目前是保守兜底（非死代码
                    // 风险：一旦窗口几何放宽，它就是「不走出界通道」的正确落点）。
                    exec: CarrierExecution::Pass { allow_out: false },
                }
            } else if shot_hazard_hits(st, rng) {
                // 提交点（D1）：置 `committed` → 防守侧不再产 Tackle（不可回溯）。
                // 提交按「进入时压迫桶」归桶（与进入同口径，供提交率方向门）。
                let pressure_bucket = {
                    let s = st.shot_setup.as_ref().expect("窗口内应有 shot_setup");
                    s.entry_pressure_bucket
                };
                if let Some(s) = st.shot_setup.as_mut() {
                    s.committed = true;
                }
                st.opportunity_tally.shot_window_commits += 1;
                st.opportunity_tally.shot_window_commits_by_pressure[pressure_bucket] += 1;
                CarrierPlan {
                    action: Some(CarrierAction::Shoot),
                    exec: CarrierExecution::Shoot,
                }
            } else {
                CarrierPlan {
                    action: None,
                    exec: CarrierExecution::ContinueDribble,
                }
            }
        }
    }
}

/// P29 D2：起脚窗口的一次 hazard 掷定（1 次 RNG）。`p_shot = 1 - exp(-e^score * 1)`——
/// 单 tick 概率（窗口长度体现在「最多掷 `SHOT_WINDOW_TICKS` 次」上）。
/// 掷定时把实际喂进打分的冷却值记进 tally（`shot_cooldown_feature_*`）——这是「C 路原则」
/// 在**执行层**的绑定：若输入源被换成全场累计量，其值会越界/单调不减，守卫立刻红。
fn shot_hazard_hits(st: &mut MatchState, rng: &mut SeededRng) -> bool {
    let f = shot_opportunity_features(st, st.carrier);
    {
        let t = &mut st.opportunity_tally;
        let v = f.cooldown_ticks as u64;
        t.shot_cooldown_feature_max = t.shot_cooldown_feature_max.max(v);
        t.shot_cooldown_feature_min = t.shot_cooldown_feature_min.min(v);
    }
    let p = shot_hazard_probability(compute_shot_score(&f), DECISION_DT);
    let roll = rng.next_u64() % SHOT_ROLL_SCALE as u64;
    (roll as f64) < p * SHOT_ROLL_SCALE
}

/// P31 D1/D2：开放比赛的行动机会评估（自然 deadline 唯一触发源）——**无任何事件类型配额**，
/// 三档全部由**当前几何状态**决定：
///
/// 1. **出球档**：最近防守者贴身（≤ `OPEN_PLAY_PASS_PRESSURE_M`）或门将持球 → 普通传球
///    （`allow_out=true`：落点经 D2 误差采样，可能涌现出界）。「球权流动」由**被逼抢**这一
///    状态涌现，不由固定时钟配额。
/// 2. **射门推进档**：未受压且「射门推进 hazard」命中 → 采样起脚距离并分流（远段长传推进 /
///    已在射程 → 进起脚窗口 / 否则带球推进）。**推进 hazard 不是射门 hazard**：后者仍在
///    `shot_window_plan` 里决定射不射（射门的唯一生产者不变）。
/// 3. **带球档**：其余 → 继续带球（前插倾向受 liveness guard 调制，见 `carrier_move`）。
/// Goal-side defender distance (m): nearest outfield opponent inside the +/-45deg cone
/// from the carrier toward the attacking goal. Used to make the forced-pass branch
/// direction-aware; a trailing defender behind the carrier no longer forces a pass.
/// S2c：位置读 A1 桥后的 `st.pos_m`，锥形/距离全米制。
fn nearest_goal_side_defender_m(st: &MatchState, carrier: i32) -> f64 {
    let home = st.possession == 0;
    let p = st.pos_m[carrier as usize];
    let goal = if home {
        (PITCH_LENGTH_M, PITCH_WIDTH_M * 0.5)
    } else {
        (0.0, PITCH_WIDTH_M * 0.5)
    };
    let gx = goal.0 - p.0;
    let gy = goal.1 - p.1;
    let gl = (gx * gx + gy * gy).sqrt().max(1e-9);
    let mut best = f64::MAX;
    for id in 0..22i32 {
        if id == 0 || id == 21 || st.sent_off[id as usize] { continue; }
        let is_def = if home { id >= 11 } else { id <= 10 };
        if !is_def { continue; }
        let q = st.pos_m[id as usize];
        let dx = q.0 - p.0;
        let dy = q.1 - p.1;
        let d = (dx * dx + dy * dy).sqrt();
        if d < 1e-9 { return 0.0; }
        let cos = (dx * gx + dy * gy) / (d * gl);
        if cos >= 0.70710678 { best = best.min(d); }
    }
    best
}
fn evaluate_open_play_carrier_action(st: &mut MatchState, rng: &mut SeededRng) -> CarrierPlan {
    let carrier = st.carrier;
    if carrier < 0 || carrier > 21 {
        return CarrierPlan { action: None, exec: CarrierExecution::ContinueDribble };
    }
    // S2c：决策几何读 `pos_m`；`nearest_defender` 的归一化入参在入口唯一换算。
    let c_m = st.pos_m[carrier as usize];
    let c_norm = motion::metric::m_to_norm(c_m);
    let (_, _, nearest_defender_m) = nearest_defender(st, c_norm, st.possession != 0);
    let gk_holding = carrier == 0 || carrier == 21;
    let goal_side_m = nearest_goal_side_defender_m(st, carrier);
    // ① 出球档：被贴身逼抢（或门将持球——门将不推进、不射，直接出球），
    //    或 **liveness 二档起且无压**（D3 接入点④，用户二次拍板）：停滞达
    //    `LIVENESS_STAGE_2_TICKS` 仍未发生 meaningful action 且无人逼抢 → 持球决策改选出球，
    //    让停滞段自行通过**既有传球生产者**恢复流动。guard 本身不 emit——它只改
    //    `ticks_since_meaningful_action` 这一状态，本函数因该状态变化而选出球候选。
    let stalled_unpressed = st.ticks_since_meaningful_action >= LIVENESS_STAGE_2_TICKS;
    // Forced-pass branch uses goal-side pressure only (trailing defender behind does not force a pass).
    let pressured = goal_side_m <= OPEN_PLAY_PASS_PRESSURE_M;
    // Inside the box with no goal-side defender within the clear radius: shoot now,
    // before the stall-forced pass and the low-probability engage roll.
    let box_shot_gate = !gk_holding
        && goal_side_m >= OPEN_BOX_SHOT_CLEAR_M
        && dist_to_goal_m(st, carrier) <= OPEN_BOX_SHOT_MAX_DIST_M
        && (c_m.1 - PITCH_WIDTH_M * 0.5).abs() <= OPEN_BOX_SHOT_MAX_LATERAL_M;
    // 每机会概率 = 1 − (1 − 每秒率)^Δt（Δt = 本次机会的 deadline 秒数）——
    // 机会变密时单次概率按 Δt 缩小，每秒率恒定（射门/90 ≈ 率 × 可起脚时长）。
    let box_shot_p = per_second_hazard(OPEN_BOX_SHOT_RATE_PER_S, natural_deadline_dt_s(st));
    if box_shot_gate
        && ((rng.next_u64() % 1000) as f64) < box_shot_p * 1000.0 {
        let target = sample_shot_target(rng);
        let dist = dist_to_goal_m(st, carrier);
        let (action, exec) = if dist <= target {
            (CarrierAction::Shoot, CarrierExecution::EnterShotWindow { target_dist: target })
        } else {
            (CarrierAction::Shoot, CarrierExecution::DriveThenShoot { target_dist: target })
        };
        let _ = nearest_defender_m;
        return CarrierPlan { action: Some(action), exec };
    }
    // ① 出球档：门将持球 / 被贴身逼抢 → 出球。
    //    **p143r-v4（SHOT_FIRST）**：`stalled_unpressed` 已**移出**本门（见 ②.5）——
    //    停滞不再直接判「出球」，而是先给射门推进档（②）一次机会，避免「停滞 → 恒出球」
    //    把推进/射门路径永久锁死。门将持球与贴身逼抢仍是直接出球（门将不推进）。
    if gk_holding || pressured {
        return CarrierPlan {
            action: Some(CarrierAction::Pass { target: carrier_pass_target(st) }),
            exec: CarrierExecution::Pass { allow_out: true },
        };
    }
    // ② 射门推进档：射门推进 hazard 命中 → 复用 2B 的目标距离采样与三态分流
    if open_play_shot_engage_hits(st, rng, natural_deadline_dt_s(st)) {
        let target = sample_shot_target(rng);
        let dist = dist_to_goal_m(st, carrier);
        let (action, exec) = if dist <= target {
            (
                CarrierAction::Shoot,
                CarrierExecution::EnterShotWindow { target_dist: target },
            )
        } else if dist > SHOT_PASS_ADVANCE_M {
            (CarrierAction::Pass { target: None }, CarrierExecution::ForwardPass)
        } else {
            (
                CarrierAction::Shoot,
                CarrierExecution::DriveThenShoot { target_dist: target },
            )
        };
        return CarrierPlan { action: Some(action), exec };
    }
    // ②.5 停滞（liveness 二档）且无压 → 出球（p143r-v4 SHOT_FIRST 的落点：从 ① 挪到这里，
    //      让停滞段先经过一次射门推进评估再强制流动）。
    if stalled_unpressed {
        return CarrierPlan {
            action: Some(CarrierAction::Pass { target: carrier_pass_target(st) }),
            exec: CarrierExecution::Pass { allow_out: true },
        };
    }
    // ②.6 循环传球（p143r-v4 vol）：小概率主动出球，打破「持球者带球停滞」的观感。
    //      1 次 RNG（`1000000` 分之一分辨率，与 `1000000` 分母对应）。
    if (rng.next_u64() % 1000000) as f64 / 1000000.0 < CIRCULATION_PASS_P {
        return CarrierPlan {
            action: Some(CarrierAction::Pass { target: carrier_pass_target(st) }),
            exec: CarrierExecution::Pass { allow_out: true },
        };
    }
    // ③ 带球档：继续带球——**不承诺任何行动**（D1「带球档无事件」）。刻意返回 `None` 而非
    // `Some(Dribble)`：承诺持球动作会按 D3 优先级压过「无事件防守」，使 contain/jockey 的
    // **结算**永久不可达 → P30（D5）「contain/jockey 只调压力状态」这条路径死掉（压力状态是
    // 射门 hazard `defensive_pressure` 因子的输入，死掉即该因子残废）。继续带球本身由
    // `carrier_move` 每 tick 表达，无需作为「候选动作」承诺。
    CarrierPlan {
        action: None,
        exec: CarrierExecution::ContinueDribble,
    }
}

/// P31 D1：开放比赛的「射门推进」掷定（1 次 RNG）。复用 2B 的 `compute_shot_score` 五因子，
/// 整体平移 `OPEN_PLAY_SHOT_ENGAGE_SHIFT` 到「机会点上要不要启动一次推进」的尺度。
/// **这不是射门 hazard**：命中只表示「值得推进到射程」，射门与否仍由起脚窗口的 hazard 决定。
fn open_play_shot_engage_hits(st: &MatchState, rng: &mut SeededRng, dt_s: f64) -> bool {
    let f = shot_opportunity_features(st, st.carrier);
    let score = compute_shot_score(&f) + OPEN_PLAY_SHOT_ENGAGE_SHIFT;
    // 每秒率 λ = e^score / WINDOW；机会时长 Δt 归一 → 与机会密度无关的每秒推进率。
    let p = shot_hazard_probability(score, dt_s / OPEN_PLAY_SHOT_ENGAGE_WINDOW_S);
    let roll = rng.next_u64() % SHOT_ROLL_SCALE as u64;
    (roll as f64) < p * SHOT_ROLL_SCALE
}

/// D3 第 2 步：防守者产防守行动计划（P30 = 统一打分选一，D2/D4）。
///
/// 每个机会点对候选防守者（`nearest_defender`）算 tackle/foul/contain/jockey 的 score，取最高 →
/// **一个** `DefensiveAction`。资格（抢断距离 / 犯规禁区外+贴身+冷却过）在打分阶段判定（D3）；
/// `same_pair`/`far` 补丁已删（D3），结果只有成败两态（执行层掷 `TACKLE_SUCCESS_RATE`）。
///
/// 三处机会点（自然 deadline / 起脚窗口 / fallback-逼抢情境）共用同一打分；**唯一的区别**是
/// 起脚窗口受 `committed` 不可回溯守卫（D1：已提交射门不可被改写为 tackle）。
///
/// 零 RNG（打分是几何 + 冷却的纯函数）→ 不再消耗抢断积极性掷骰。
fn evaluate_defensive_action(
    st: &MatchState,
    rng: &mut SeededRng,
    trigger: OpportunityTrigger,
) -> (DefensiveAction, DefensiveExecution) {
    let _ = rng; // 打分选一零 RNG（保留参数以维持调用契约与将来扩展）
    // 起脚窗口：hazard 已提交射门 → 防守侧不可回溯（D1），零 RNG 直接 None。
    if trigger == OpportunityTrigger::ShotWindow
        && st.shot_setup.as_ref().map_or(false, |s| s.committed)
    {
        return (DefensiveAction::None, DefensiveExecution::None);
    }
    // 开放比赛的两个机会点（自然 deadline / 起脚窗口）都评估防守。P31：槽位与持球超时
    // 触发源已删，此处不再有「只触发不竞争」的第三类。
    let evaluates = matches!(
        trigger,
        OpportunityTrigger::NaturalDeadline | OpportunityTrigger::ShotWindow
    );
    if !evaluates {
        return (DefensiveAction::None, DefensiveExecution::None);
    }
    let victim = st.carrier;
    // 门将持球不被抢断/犯规（同旧守卫：门将多在后场短传，真实极少被逼抢）。
    if victim < 0 || victim > 21 || victim == 0 || victim == 21 {
        return (DefensiveAction::None, DefensiveExecution::None);
    }
    let victim_pos = st.pos[victim as usize];
    let (def_id, _, _) = nearest_defender(st, victim_pos, st.possession != 0);
    let f = defensive_features(st, def_id, victim_pos);
    match select_defensive_action(&f) {
        (DefensiveAction::Tackle, _) => (
            DefensiveAction::Tackle,
            DefensiveExecution::Tackle { defender: def_id },
        ),
        (DefensiveAction::Foul, _) => (
            DefensiveAction::Foul,
            DefensiveExecution::Foul { defender: def_id },
        ),
        (action, _) => (action, DefensiveExecution::None),
    }
}

/// D3 第 3 步：结算优先级（高 → 低）
/// 死球/重开 > 防守中断(tackle/foul) > 持球终结(shoot) > 持球普通(pass/dribble)
/// > 无事件防守(contain/jockey) > beat(NoAction)。
/// 第 5 级只在持球侧**不承诺行动**时可达（carrier 承诺的传球/带球压过无事件防守）。
///
/// P31：槽位时代遗留的「持球侧直接产死球」（`dead_ball` / `AwardDeadBall`）已删——出界改由
/// pass_risk 调制通道涌现（D2），`resolve` 不再有死球入口。
fn resolve_action_opportunity(carrier: &CarrierPlan, defensive: DefensiveAction) -> ActionResolution {
    match defensive {
        DefensiveAction::Tackle => return ActionResolution::InterruptedByTackle,
        DefensiveAction::Foul => return ActionResolution::InterruptedByFoul,
        _ => {}
    }
    match carrier.action {
        Some(CarrierAction::Shoot) => ActionResolution::CarrierAction(CarrierAction::Shoot),
        Some(a @ CarrierAction::Pass { .. }) => ActionResolution::CarrierAction(a),
        None => match defensive {
            DefensiveAction::Contain => ActionResolution::DefensiveContainment,
            DefensiveAction::Jockey => ActionResolution::DefensiveJockey,
            _ => ActionResolution::NoAction,
        },
    }
}

/// 评估一次行动机会（D3 全流程）并记 tally。
fn build_action_plan(
    st: &mut MatchState,
    rng: &mut SeededRng,
    trigger: OpportunityTrigger,
) -> ActionPlan {
    let carrier = evaluate_carrier_action(st, rng, trigger);
    let (defensive, defensive_exec) = evaluate_defensive_action(st, rng, trigger);
    let resolution = resolve_action_opportunity(&carrier, defensive);

    {
        let t = &mut st.opportunity_tally;
        match carrier.action {
            Some(CarrierAction::Pass { .. }) => t.carrier_pass += 1,
            Some(CarrierAction::Shoot) => t.carrier_shoot += 1,
            // 背向球门转死球：不算持球候选动作（无事件对手），只记死球结算
            None => {}
        }
        match defensive {
            DefensiveAction::Tackle => t.defensive_tackle += 1,
            DefensiveAction::Foul => t.defensive_foul += 1,
            DefensiveAction::Contain => t.defensive_contain += 1,
            DefensiveAction::Jockey => t.defensive_jockey += 1,
            DefensiveAction::None => t.defensive_none += 1,
        }
        // 结算计数在**执行层**统一记账（每个评估过的计划恰好执行一次）——见 execute_action_resolution
    }

    ActionPlan {
        carrier,
        defensive,
        defensive_exec,
        resolution,
    }
}

/// 自然 deadline 生命周期（D1，零 RNG）：无机会则开一个；有则推进 age，到期评估并重置。
/// 返回 `Some(plan)` 表示本 tick 自然 deadline 到期（2A 结算恒为「继续带球」类）。
fn advance_action_opportunity(st: &mut MatchState, rng: &mut SeededRng) -> Option<ActionPlan> {
    // 球权改变 → 旧机会失效（D1）。
    // 防御网：当前接线里球权改变都经由高亮 / 死球 / 松散球（各自已即时失效），故本分支
    // 正常不触发；保留是为了不让「持球者换人而机会仍活着」这种未来接线变化悄悄成立。
    if let Some(opp) = st.action_opportunity {
        if st.carrier < 0 || opp.carrier != st.carrier {
            invalidate_action_opportunity(st, OpportunityReason::PossessionChanged);
        }
    }
    if st.action_opportunity.is_none() {
        open_action_opportunity(st, OpportunityTrigger::NaturalDeadline);
        return None;
    }
    let due = {
        let opp = st.action_opportunity.as_mut().unwrap();
        // 存活的机会必然由「开启类」触发源开启（失效路径会 take 掉机会并记失效原因）；
        // 该不变量把 `reason` 与 D1 生命周期绑死，防止「原因字段只写不读」的空转。
        // 同样用 `assert!` 保住发布态守护（见 `assert_resolution_consistent` 注释）。
        assert!(
            matches!(
                opp.reason,
                OpportunityReason::DeadlineElapsed
            ),
            "存活机会的 reason 应为开启类：{:?}",
            opp.reason
        );
        opp.age_ticks += 1;
        opp.age_ticks >= opp.deadline_ticks
    };
    if !due {
        return None;
    }
    st.opportunity_tally.natural_deadline_due += 1;
    let plan = build_action_plan(st, rng, OpportunityTrigger::NaturalDeadline);
    // 结算为「继续带球」→ 重置 deadline 再等下一次（D1 可重复）。
    // 犯规结算的失效在**执行层**统一处理（见 `execute_action_resolution`）——因为犯规可由
    // 三个触发源中的任意一个选出（自然 deadline / fallback / 起脚窗口），集中一处才不漏。
    open_action_opportunity(st, OpportunityTrigger::NaturalDeadline);
    Some(plan)
}

/// 统一执行层：把结算落回既有 emit（2A 执行绑定）。`plan=None` = 本 tick 无行动机会（普通带球）。
fn execute_action_resolution(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    plan: Option<ActionPlan>,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    let plan = match plan {
        Some(p) => p,
        None => {
            emit_beat_with_main_or_plan(st, rng, events, t);
            return;
        }
    };
    plan.assert_resolution_consistent();
    // P124（#124）防守意图：**稀疏**——每个被评估并执行的机会一条（这就是分母）。
    // 归因靠 `t`（落进某个 episode 的 `[start_t, end_t]`），不靠下标。
    //
    // `defender` 只在引擎绑定了接触动作的主体时给出（`Tackle` / `Foul`）——
    // `Contain` / `Jockey` / `None` 在决策层的 `DefensiveExecution` 里本就不带防守者 id
    // （封堵/跟防是「无事件防守」，不产生接触）。此处**如实记 `None`**，不猜是哪名防守者。
    obs.observe_defensive_intent(
        observation::ObservedTime::state_commit(t),
        defensive_kind_of(plan.defensive),
        match plan.defensive_exec {
            DefensiveExecution::Tackle { defender } | DefensiveExecution::Foul { defender } => {
                Some(defender)
            }
            _ => None,
        },
    );
    st.opportunity_tally.plans_executed += 1;
    // P31 D3：本 tick 的结算是否构成 meaningful action（射门 / 传球 / 抢断 / 犯规）。持球侧的
    // 「继续带球」与无事件防守（contain/jockey）**不**构成——它们是「比赛在跑但没发生什么」，
    // 正是护栏要识别并拉回的停滞。`resolution_is_meaningful` 是这一区分的唯一判据。
    //
    // **必须在 emit 之后才重置**（审阅发现的时序 bug）：`emit_pass_highlight_inner` 要读
    // `ticks_since_meaningful_action` 算 liveness 的 `pass_risk_bonus`（接入点③）。若在此处
    // 先归零，emit 读到的恒为 0 → 该接入点永远不生效（实测确认）。故先记「本 tick 是否
    // meaningful」，执行完 emit 后再归零——emit 内部读到的仍是**决策时刻**的停滞值。
    let meaningful = resolution_is_meaningful(&plan.resolution, &plan.carrier.exec);
    // P30（D1/D4）：犯规结算（哨停 + 任意球重开）打断持球段 → 存活的行动机会必须失效。
    // 犯规可由开放比赛的机会点或起脚窗口选出，故在**执行层**统一失效，而不是散在各调用点
    // （漏一处就跨越持球段边界 → D1 违约 + leak 计数）。
    if matches!(plan.resolution, ActionResolution::InterruptedByFoul) {
        invalidate_action_opportunity(st, OpportunityReason::Foul);
    }
    {
        let t = &mut st.opportunity_tally;
        match plan.resolution {
            ActionResolution::CarrierAction(CarrierAction::Shoot) => t.res_carrier_shoot += 1,
            ActionResolution::CarrierAction(CarrierAction::Pass { .. }) => t.res_carrier_pass += 1,
            ActionResolution::InterruptedByTackle => t.res_interrupted_tackle += 1,
            ActionResolution::InterruptedByFoul => t.res_interrupted_foul += 1,
            ActionResolution::DefensiveContainment => t.res_containment += 1,
            ActionResolution::DefensiveJockey => t.res_jockey += 1,
            ActionResolution::NoAction => t.res_no_action += 1,
        }
    }
    match plan.resolution {
        ActionResolution::InterruptedByTackle => match plan.defensive_exec {
            DefensiveExecution::Tackle { defender } => {
                st.opportunity_tally.exec_tackle += 1;
                emit_tackle_highlight_impl(st, rng, events, t, DECISION_DT, defender, obs);
            }
            // 抢断结算必须有执行绑定（否则「结算说是抢断、执行却什么都没做」= 空转）。
            // 与 `assert_resolution_consistent` 同层的发布态硬守卫。
            _ => unreachable!("InterruptedByTackle 的执行绑定应为 Tackle：{:?}", plan.defensive_exec),
        },
        // P30（D4）：犯规并入防守打分 → 犯规事件的产出点也移到执行层（与抢断同构）。
        // 资格（禁区外 + 贴身 + 冷却过）已在 `select_defensive_action` 判定；此处只负责
        // 把哨停 / 任意球重开落地。
        ActionResolution::InterruptedByFoul => match plan.defensive_exec {
            DefensiveExecution::Foul { defender } => {
                st.opportunity_tally.exec_foul += 1;
                let carrier = st.carrier;
                let spot = st.pos[carrier as usize];
                emit_foul_and_free_kick(st, rng, events, t, carrier, spot, defender, obs);
            }
            _ => unreachable!(
                "InterruptedByFoul 的执行绑定应为 Foul：{:?}",
                plan.defensive_exec
            ),
        },
        ActionResolution::CarrierAction(_) => match plan.carrier.exec {
            CarrierExecution::Shoot => {
                st.module_shot_pending = true;
                emit_shot_highlight(st, rng, events, t, obs);
            }
            CarrierExecution::Pass { allow_out } => {
                st.opportunity_tally.exec_pass += 1;
                let target = match plan.carrier.action {
                    Some(CarrierAction::Pass { target }) => target,
                    _ => None,
                };
                emit_pass_highlight_inner(st, rng, events, t, allow_out, target, obs);
            }
            CarrierExecution::ForwardPass => {
                st.opportunity_tally.exec_forward_pass += 1;
                // P29（D1）：向前传球只是**推进**到射程的手段，不再预置射门归因——落点
                // 接起脚窗口，射门由 hazard 决定（窗口可能转/被抢断，序列未必产 Shot）。
                emit_forward_pass_highlight(st, rng, events, t, obs);
            }
            CarrierExecution::DriveThenShoot { target_dist } => {
                st.opportunity_tally.exec_drive_then_shoot += 1;
                // P29（D1）：不再「到射程即射」——带球推进只是**推进**到射程的手段，
                // 落点接起脚窗口（`module_shot_pending` 只在窗口 hazard 提交时置位）。
                st.shot_setup = Some(ShotSetup::new(target_dist, false));
                advance_shot_setup(st, rng, events, t, obs);
            }
            // P29 起脚窗口：已到射程 → 进入窗口（本 tick 只带球一拍，不射）。hazard 掷定
            // 推迟到下一 tick 的窗口相（`shot_window_plan`）——掷两次会重复消费 RNG，也违反
            // 「进窗口」与「窗口内决策」的相位区分（D1）。
            CarrierExecution::EnterShotWindow { target_dist } => {
                st.opportunity_tally.exec_enter_shot_window += 1;
                st.shot_setup = Some(ShotSetup::new(target_dist, false));
                advance_shot_setup(st, rng, events, t, obs);
            }
            CarrierExecution::ContinueDribble => {
                st.opportunity_tally.exec_continue += 1;
                emit_beat_with_main_or_plan(st, rng, events, t);
            }
        },
        ActionResolution::DefensiveContainment | ActionResolution::DefensiveJockey => {
            // P30（D5）：contain/jockey **不产事件**，只调持球者压迫状态——供射门 hazard 的
            // `defensive_pressure` 因子读。置满保持时长，随后每 tick 衰减（`tick()` 顶部）。
            st.pressure_state_ticks = PRESSURE_STATE_HOLD_TICKS;
            st.opportunity_tally.pressure_state_sets += 1;
            st.opportunity_tally.exec_continue += 1;
            emit_beat_with_main_or_plan(st, rng, events, t);
        }
        ActionResolution::NoAction => {
            st.opportunity_tally.exec_continue += 1;
            emit_beat_with_main_or_plan(st, rng, events, t);
        }
    }
    // P31 D3：emit 完成后再归零停滞计时（见函数头注释：emit 需读到决策时刻的停滞值）。
    if meaningful {
        note_meaningful_action(st);
    }
}

/// C1a S2b：同队分离 solver 的**只读插桩汇总**。
///
/// 只由 [`separate_same_team_m_tallied`] 累加；生产路径不读回，不参与任何几何/事件/RNG
/// 决策（S2b 行为零变化）。S5a 才消费它作定位输入；20-seed 门以 S5a 的
/// `apply_separation_correction` 判定。本切片只报告。
///
/// 计数口径（均在**一次 solver 调用**内）：
/// - `projection_count` / `sweep_count` / `rescue_count`：端点 / 拍内扫掠 / 兜底 rescue
///   实际推动一名球员的次数（pair 双方都被推则记 2）。
/// - `correction_max_m`：单名球员在该次调用内的**净位移**（entry→exit，米），全场取最大。
/// - `over_budget_substep_count` / `over_budget_substep_m`：**D4.4 硬口径**。分离分量
///   `Δv = Δpos/dt` 受 `|Δv| ≤ A_MAX·SIM_DT` 约束 ⇒ 每子步位置预算
///   `A_MAX·SIM_DT² = 8×0.1² = 0.08m`。该净位移 `> 0.08m` 的球员·调用次数，与最大
///   超出量 `|Δpos| − 0.08m`（米）。**硬口径定位/输入，20-seed 门以 S5a 的
///   `apply_separation_correction` 判定**；本切片只报告、不阻断。硬门实现即
///   `motion::apply_separation_correction` 的
///   `|vel_final − vel_before| ≤ A_MAX·dt`（总向量口径）。
/// - `over_amax_count` / `over_amax_m`：**决策拍观测口径，非 D4.4 硬预算**。该净位移
///   满足 `|Δpos|/dt > A_MAX`（等价 `|Δpos| > A_MAX·dt`）的球员·调用次数，与最大
///   超出量 `|Δpos| − A_MAX·dt`（米）。当前 2 Hz 拍 `dt=0.5s` ⇒ 4m；它按 S2b brief
///   记录，**不得**当作 S5a 硬门（2Hz 下会系统性漏报子步超预算）。S3b 起逐子步调用时
///   `dt=0.1s`，这组才退化为与硬口径同尺度（0.8m vs 0.08m 仍不同——硬门仍以
///   `motion::apply_separation_correction` 判定，本组只作定位输入）。
/// - `push_candidates`：plan 的 `separation_push` 候选（B 应急口径）。B 的速度预算是
///   `SAME_TEAM_MIN_DIST_M / SIM_DT` = 22 m/s，故按当前 `dt` 换算
///   `|Δpos|/dt > 22`（2 Hz 0.5s 拍 ⇒ 11m；S3b 0.1s 子步 ⇒ 2.2m）。只记录候选，
///   不启用 B、不放宽 2.2m。
///
/// 两套超预算口径的用途：`over_budget_substep_*` 是 S5a/S3b 硬预算的定位输入（与
/// D4.4#7 / D4.5 层 3 的 `A_MAX·dt` 速度预算同量纲）；`over_amax_*` 只是 S2b 的
/// 决策拍观测（跨整个 0.5s 拍累计的分离位移），用于观察旧路径每拍推了多少，不参与硬门。
///
/// 覆盖范围：`separate_same_team_m` 的端点/sweep/rescue 三路径。目标层 repulsion
/// （`compute_mover_candidates` 内的 `separate_pair_m`）与 tackle 的直接推点不在本切片
/// 计入——S5a 的 all-paths 预算需显式纳入或注明排除。
#[derive(Debug, Clone, Default)]
#[allow(dead_code)] // 只写不读：S2b 只落计数，S5a 才消费。
struct SeparationTally {
    projection_count: u64,
    sweep_count: u64,
    rescue_count: u64,
    correction_max_m: f64,
    /// D4.4 硬口径（`A_MAX·SIM_DT²` = 0.08m）；只作定位/输入，20-seed 门以 S5a 的
    /// `apply_separation_correction` 判定。
    over_budget_substep_count: u64,
    over_budget_substep_m: f64,
    /// 决策拍观测口径（`A_MAX·dt`，2Hz=4m），**非 D4.4 硬预算**；
    /// 硬门走 `motion::apply_separation_correction`。
    over_amax_count: u64,
    over_amax_m: f64,
    push_candidates: u64,
    /// S5a：solver 调用序号（作为 `constraint_infeasible` 的 step 标签）。
    solver_calls: u64,
    /// S5a：本次 solver 内被 `apply_separation_correction` 按 `A_MAX·dt` 缩减的推送次数
    /// （端点/sweep/rescue 合计；「超预算缩减 ≤3 次/对」由投影循环上限保证）。
    shrink_count: u64,
    /// S5a：全部轮次结束后仍 < `SAME_TEAM_MIN_DIST_M` 的 pair·调用次数（`constraint_infeasible`）。
    constraint_infeasible_count: u64,
    /// S5a：不可行时最大间距缺口 `阈值 − d`（米）。
    constraint_infeasible_m: f64,
    /// S5a：最近一次不可行的 pair（小 id, 大 id），用于定位。
    constraint_infeasible_pair: Option<(i32, i32)>,
}

/// B 应急分支的分离速度预算（m/s）：每 `SIM_DT`（0.1s）投影 ≤ `SAME_TEAM_MIN_DIST_M`。
const SEPARATION_PUSH_BUDGET_MPS: f64 = SAME_TEAM_MIN_DIST_M / SIM_DT;

/// D4.4#7 / D4.5 层 3 的**硬口径**分离位置预算：`Δv = Δpos/SIM_DT` 受
/// `|Δv| ≤ A_MAX·SIM_DT` 约束 ⇒ `|Δpos| ≤ A_MAX·SIM_DT²`（0.1s ⇒ 0.08m）。
const SEPARATION_SUBSTEP_BUDGET_M: f64 = A_MAX * SIM_DT * SIM_DT;

/// S5a：单次 solver 调用的**分离位置预算**（D4.4 第 7 步 / D4.5 层 3）。
///
/// 每名球员累计分离位移 `Δpos_sep` 满足 `|Δpos_sep| ≤ A_MAX·dt²`
/// （等价分离速度修正 `|Δv_sep| ≤ A_MAX·dt`）；每次推送经
/// `motion::apply_separation_correction` 判定与缩减，删除旧的
/// `SAME_TEAM_MIN_DIST_M*3`（6.6m/拍）无预算许可。
///
/// 这里传 `vel_before=vel_after=(0,0)`：2Hz 旧路径的位置提交不携带运动速度向量
/// （motion 权威在 S3b）；预算只作用于**分离修正本身**。S3b 的积分路径在
/// `motion::integrate_substeps_masked` 中用真实 `vel_before/vel_after` 判同一总预算
/// （运动+分离共用 `A_MAX·dt`），两段口径不混用。
#[derive(Debug, Clone)]
struct SeparationPushBudget {
    dt: f64,
    /// 每名球员累计分离位置修正（米，向量）。
    used: [(f64, f64); 22],
    /// 被 `apply_separation_correction` 缩减的推送次数。
    clipped: u64,
}

impl SeparationPushBudget {
    fn new(dt: f64) -> Self {
        SeparationPushBudget {
            dt: dt.max(0.0),
            used: [(0.0, 0.0); 22],
            clipped: 0,
        }
    }

    /// 单名球员的总分离位置预算（米）：`A_MAX·dt²`。
    fn position_budget_m(&self) -> f64 {
        A_MAX * self.dt * self.dt
    }

    /// 剩余预算（米）；用尽后不得再推。
    fn remaining_m(&self, id: usize) -> f64 {
        let (ux, uy) = self.used[id];
        (self.position_budget_m() - (ux * ux + uy * uy).sqrt()).max(0.0)
    }

    /// 请求把 `id` 从 `from` 推到 `to`，返回预算内可达的新位置。
    ///
    /// `from`/`to` 是**归一化**协议坐标（与 solver 输入一致），内部转米制做预算；
    /// 返回的仍是归一化位置。零 RNG、确定性。
    fn push(&mut self, id: usize, from: (f64, f64), to: (f64, f64)) -> (f64, f64) {
        if self.dt <= 0.0 || from == to {
            return from;
        }
        let desired_m = (
            (to.0 - from.0) * PITCH_LENGTH_M,
            (to.1 - from.1) * PITCH_WIDTH_M,
        );
        let (ux, uy) = self.used[id];
        let total_m = (ux + desired_m.0, uy + desired_m.1);
        let dt = self.dt;
        let outcome = motion::apply_separation_correction(
            (0.0, 0.0),
            (0.0, 0.0),
            (total_m.0 / dt, total_m.1 / dt),
            dt,
        );
        if outcome.clipped {
            self.clipped += 1;
        }
        let applied_total = (
            outcome.applied_delta_v.0 * dt,
            outcome.applied_delta_v.1 * dt,
        );
        let additional = (applied_total.0 - ux, applied_total.1 - uy);
        self.used[id] = applied_total;
        (
            from.0 + additional.0 / PITCH_LENGTH_M,
            from.1 + additional.1 / PITCH_WIDTH_M,
        )
    }
}

impl SeparationTally {
    /// 记录一次 solver 调用的 before/after（**纯读**，不写回位置）。
    fn observe_call(
        &mut self,
        entry: &[(f64, f64); 22],
        exit: &[(f64, f64); 22],
        sent_off: &[bool; 22],
        dt: f64,
    ) {
        if dt <= 0.0 {
            return;
        }
        let budget_m = A_MAX * dt;
        for id in 0..22usize {
            if sent_off[id] {
                continue;
            }
            let d = same_team_dist_m(entry[id], exit[id]);
            if d <= 0.0 {
                continue;
            }
            self.correction_max_m = self.correction_max_m.max(d);
            // D4.4 硬口径（与传入 dt 无关，按 SIM_DT 子步预算 0.08m）。
            if d > SEPARATION_SUBSTEP_BUDGET_M {
                self.over_budget_substep_count += 1;
                self.over_budget_substep_m = self
                    .over_budget_substep_m
                    .max(d - SEPARATION_SUBSTEP_BUDGET_M);
            }
            // S2b 决策拍观测口径（非硬预算；硬门见 motion::apply_separation_correction）。
            if d > budget_m {
                self.over_amax_count += 1;
                self.over_amax_m = self.over_amax_m.max(d - budget_m);
            }
            if d / dt > SEPARATION_PUSH_BUDGET_MPS {
                self.push_candidates += 1;
            }
        }
    }
}

/// C1a S3b：开放比赛 10Hz 段推进的**可观测读数**（只写不参与决策；测试读取）。
///
/// 这是「实际 scheduler 逐子步 ≤ A_MAX·SIM_DT」与「motion 权威投影一致」的证据来源，
/// 不是门本身——门在测试里断言这些读数。生产路径只做常数级累加。
#[derive(Debug, Clone, Default)]
struct MotionProbe {
    /// 开放比赛实际积分的 0.1s 子步数（含终场短段的部分步）。
    substeps: u64,
    /// 单子步 `|Δv_total| = |v_after − v_before|` 的最大值（m/s）。
    max_substep_dv: f64,
    max_substep_dv_id: i32,
    /// 单子步总位置变化模 `|Δpos|` 的最大值（米，含运动 + 分离；只作报告）。
    max_substep_dpos_m: f64,
    /// 分离投影层单次位置修正的最大值（米；硬预算 `A_MAX·SIM_DT² = 0.08m`）。
    max_projection_correction_m: f64,
    /// 投影层触发次数（20-seed 目标 0；本切片只报告）。
    projection_triggers: u64,
    /// 开放比赛**交接点**一次性 `project_entry_separation` 的投影次数（只记交接调用，
    /// 不记交接后的首段积分；首段积分已计入 `projection_triggers`）。
    entry_projection_triggers: u64,
    /// 交接点一次性入场的分离 `constraint_infeasible` 次数（同上，只记交接调用）。
    entry_infeasible_count: u64,
    /// 审计：交接后**首段**（`anchor_motion_for_open_play` 后第一段）的投影次数。
    /// 这些次数**同时计入** `projection_triggers` 硬门；本字段只用于 entry 审计。
    entry_first_segment_projection_triggers: u64,
    /// 审计：交接后首段的分离不可行次数（同样已计入硬门）。
    entry_first_segment_infeasible_count: u64,
    /// A 观测：额外收敛轮中实际处理过 pair 的轮数。
    prediction_extra_rounds: u64,
    /// A 观测：贴边 0.60m 提前量触发的 pair 次数（iter0）。
    prediction_wall_margin_triggers: u64,
    /// A 观测：贴边位置连线方向修正的 pair·轮次数。
    prediction_line_directions: u64,
    /// A 观测：额外轮内 pair-scan 次数。
    prediction_extra_pair_scans: u64,
    /// 子步实际（投影后）最小同队间距余量（米，`d − 2.2m`，窗口 capping 见 motion 常量）。
    min_separation_margin_m: f64,
    /// 最小余量对应的同队 pair（只报告）。
    min_separation_margin_pair: Option<(i32, i32)>,
    /// 最小余量 pair 是否贴边（只报告）。
    min_separation_margin_wall_near: bool,
    /// 最小余量出现的子步时刻（只报告；段内近似到子步起点）。
    min_separation_margin_t: Option<f64>,
    /// 贴边 pair 的最小间距余量（米，只报告）。
    min_wall_separation_margin_m: f64,
    /// 最小余量出现时的交接上下文：是否交接后**首段**（`open_play_entry_segment`）。
    min_separation_margin_entry_first: bool,
    /// 最小余量所属段的交接时刻（最近一次 `anchor_motion_for_open_play` 的 decision 边界）。
    min_separation_margin_handoff_t: Option<f64>,
    /// 最小余量所属段交接前的非开放状态类别（0=other, 1=highlight, 2=loose,
    /// 3=dead_ball, 4=restart_prep, 5=shot_setup；只报告）。
    min_separation_margin_handoff_phase: u8,
    /// 内部追踪：最近一个非开放边界的状态类别 / 最近一次开放比赛交接时刻（只读）。
    last_non_open_phase: u8,
    last_open_play_anchor_t: Option<f64>,
    /// 首次投影触发/分离不可行的定位（t/pair/量）。
    first_projection_t: Option<f64>,
    first_projection_pair: Option<(i32, i32)>,
    first_projection_amount_m: f64,
    /// 首次投影触发所在状态类别（`segment_state_kind` 的 u8 编码；只报告）。
    first_projection_state: u8,
    first_infeasible_t: Option<f64>,
    first_infeasible_pair: Option<(i32, i32)>,
    first_infeasible_amount_m: f64,
    /// `integrate_substeps` 的 `constraint_infeasible` 次数（带 step/pair 明细由 report 提供）。
    constraint_infeasible_count: u64,
    /// 其中由 D4.4#8 边界清零/重预算触发的次数（此类子步不可能同时满足预算与出界约束）。
    boundary_infeasible_count: u64,
    /// **无边界不可行**子步的最大 `|Δv_total|`（硬预算 `A_MAX·SIM_DT` 的实际断言口径）。
    max_substep_dv_clean: f64,
    constraint_infeasible_max_m: f64,
    /// 开放比赛段数 / 带 dt 的 beat 数。
    open_play_segments: u64,
    open_play_beats: u64,
    /// `st.pos == m_to_norm(motion.pos_m)` 的检查次数/不匹配次数/最大偏差。
    projection_checks: u64,
    projection_mismatches: u64,
    max_projection_mismatch: f64,
    /// 每 decision 边界后的 RNG 状态（仅 cfg(test) 填充；见 `rng_state_of`）。
    decision_rng_after: Vec<(f64, u64)>,
    /// 相邻 decision 之间（子步/beat 发射期）RNG 状态发生变化的次数（必须为 0）。
    inter_decision_rng_changes: u64,
    /// 上一 decision 后的 RNG 状态（用于检查子步期零消费）。
    last_rng_after_decision: Option<u64>,
    /// C1a S4：finalize 的 H3 锚点/末速对账失败次数（`highlight_infeasible` 占位计数）。
    /// 本切片只计数、不改变事件流；S5b 用修复顺序消费它。
    highlight_infeasible_count: u64,
    /// 首次失败的对账明细（t / participant / 锚点—网格差，米；只报告）。
    first_highlight_infeasible_t: Option<f64>,
    first_highlight_infeasible_id: Option<i32>,
    first_highlight_infeasible_amount_m: f64,
    #[allow(dead_code)] // S5b.1 使用
    /// C1a S5b：高亮候选数（分母），索引 = `HighlightKind`（0=pass,1=tackle,2=shot,3=restart）。
    highlight_candidates: [u64; 4],
    /// S5b：**尝试过**可达性修复的候选数（分子；一个候选只计一次）。
    #[allow(dead_code)] // S5b.1 使用
    highlight_repair_attempts: [u64; 4],
    /// S5b：修复档 ① 延长时限生效的候选数（与 moved 可同时计入同一候选）。
    #[allow(dead_code)] // S5b.1 使用
    highlight_repair_extended_t: [u64; 4],
    /// S5b：修复档 ② 移动落点/扑救点/接触点生效的候选数。
    #[allow(dead_code)] // S5b.1 使用
    highlight_repair_moved_end: [u64; 4],
    /// S5b（只报告，不计入可达性修复率）：impact 末速上限触发的 **finalize 网格对齐**
    /// （t_end 延到下一个 0.1s 网格，`dt_rem=0`；位置可达性未变）。
    #[allow(dead_code)] // S5b.1 使用
    highlight_grid_extends: [u64; 4],
    /// S5b（只报告，不计入可达性修复率）：tackle 结算端点间距修复（D5.4「接触点=双方
    /// 可达集交点」的必然结果——连续运动下 0.5s 计划几乎总要外移/延长才能达到 ≥0.03
    /// 归一化间距；该判断见
    /// `openspec/changes/p1-motion-integration/notes/s5b-a-probe.md` §3 的
    /// S5b.1 计划/待验证条目）。与「可达性修复」区分：它不是某个候选的不可达，而是
    /// 每一条 tackle 的端点几何修正。
    ///
    /// 拒绝仍计入 `highlight_rejections`；比率门与分母口径见
    /// `notes/c1a-implementation-plan.md` §6.12（S5b.1 计划）。
    #[allow(dead_code)] // S5b.1 使用
    highlight_settle_repairs: [u64; 4],
    /// S5b：修复失败被拒绝（未发射）的候选数。逐原因码明细属 S5b.1 计划（本切片未实现），
    /// 见 `notes/c1a-implementation-plan.md` §6.12。
    #[allow(dead_code)] // S5b.1 使用
    highlight_rejections: [u64; 4],
    /// 首次拒绝明细（t / kind / 原因码）。
    #[allow(dead_code)] // S5b.1 使用
    first_highlight_reject: Option<(f64, u8, u8)>,
    /// S4.1：RestartPrep decision 边界 1.0s 真实积分预演（只报告，不参与门）。
    predictive_previews: u64,
    /// 预演出现投影触发/`constraint_infeasible` 的 decision 次数（= 调整门槛打开）。
    predictive_triggers: u64,
    /// 找到并写回干净目标调整的次数。
    predictive_adjust_accepted: u64,
    /// 门槛打开但所有候选均不干净的次数（保留基础目标；生产照常记录投影/不可行）。
    predictive_adjust_failed: u64,
    /// 触发分类（只报告）：Corner 重开（目标跨 decision 静态，1.0s 预演精确）vs 其他。
    predictive_triggers_corner: u64,
    /// 触发分类（只报告）：**本 decision 窗口自身**已出现投影/不可行（预演精确）。
    predictive_triggers_phase1_risk: u64,
    /// 接受分类（只报告）：Corner 触发下接受的次数。
    predictive_adjust_accepted_corner: u64,
    /// 仅「下一窗口」有风险、且非 Corner（目标会在下一 decision 重算）→ 本 decision
    /// 不动作，留给下一 decision 的当前窗口检查（精确）。只报告。
    predictive_deferred_next_window: u64,
    /// S4.1G：预测触发/接受按状态类别分类（`segment_state_code` 索引：
    /// 0=OpenPlay，1=Highlight，2=Loose，3=DeadBall，4=RestartPrep，5=ShotSetup；
    /// 只报告，不参与行为）。
    predictive_triggers_by_state: [u64; 6],
    predictive_accepted_by_state: [u64; 6],
    /// 首次门槛打开的 decision t / pair / 预演最小余量 / 状态（只报告）。
    first_predictive_trigger_t: Option<f64>,
    first_predictive_trigger_pair: Option<(i32, i32)>,
    first_predictive_trigger_margin_m: f64,
    first_predictive_trigger_state: Option<u8>,
    /// 首次接受调整的 decision t 与候选序号（0=hold 单人等；只报告）。
    first_predictive_accepted_t: Option<f64>,
    first_predictive_strategy: u8,
    /// S4.1 可行性探针（仅测试构建）：restart_prep decision 边界的真实积分预演读数。
    #[cfg(all(test))]
    s41_preview_calls: u64,
    #[cfg(all(test))]
    s41_preview_log: Vec<(f64, f64, (i32, i32), u64, u64)>,
    #[cfg(all(test))]
    s41_preview_min_margin_m: f64,
    #[cfg(all(test))]
    s41_preview_min_t: Option<f64>,
    #[cfg(all(test))]
    s41_preview_min_pair: Option<(i32, i32)>,
    #[cfg(all(test))]
    s41_first_risk_t: Option<f64>,
    #[cfg(all(test))]
    s41_first_risk_pair: Option<(i32, i32)>,
    #[cfg(all(test))]
    s41_first_risk_margin_m: f64,
    #[cfg(all(test))]
    s41_first_risk_projection_triggers: u64,
    #[cfg(all(test))]
    s41_first_risk_infeasible: u64,
    #[cfg(all(test))]
    s41_first_risk_motion_saturated: bool,
    /// S4.1R 模型保真（仅测试构建）：最近一次 predictive 触发 decision 对**下一 decision**
    /// 重算目标的预测 `(next_t, targets)`；下一 decision 边界与生产 `plan_segment_targets`
    /// 逐位比对（≤1e-9）。
    #[cfg(all(test))]
    s41_model_pred: Option<(f64, [Option<Target>; 22])>,
    #[cfg(all(test))]
    s41_model_compare_checks: u64,
    #[cfg(all(test))]
    s41_model_compare_mismatches: u64,
    #[cfg(all(test))]
    s41_model_compare_max_diff: f64,
}

/// v2 比赛状态（固定 tick 推进 + 全员 pos）
struct MatchState {
    lineup: [(f64, f64); 22],
    pos: [(f64, f64); 22],
    ball_pos: (f64, f64), // 当前球位置（每 tick 按状态维护，供队形目标）
    possession: u32, // 0=home, 1=away
    carrier: i32,
    carrier_from: (f64, f64),
    last_emitted: [(f64, f64); 22],
    highlight: Option<Highlight>,
    loose: Option<LooseBall>,
    dead_ball: Option<DeadBall>,
    restart_prep: Option<RestartPrep>,
    home_score: u32,
    away_score: u32,
    /// P30 三层 cooldown（D1）——抢断/接触的冷却状态，**只改变下一次防守动作打分**，不直接
    /// 禁止事件。取代旧的 `last_tackle_pair`（单 pair、无 age、只用于「连续同对强制失败」补丁）。
    /// - `tackle_cooldown[id]`：defender 级剩余冷却 tick（0 = 无冷却），每 tick 衰减。
    /// - `last_contact_pair` + `contact_age_ticks`：pair 级——最近一次接触的（防守者, 被抢者）
    ///   及其**接触后经过的 tick 数**（0 = 本 tick 刚接触）。只有这一对受 pair 冷却约束。
    tackle_cooldown: [u32; 22],
    last_contact_pair: Option<(i32, i32)>,
    contact_age_ticks: u32,
    // P5：静态防线身份（每队离己方门线最近的 4 名外场，default_lineup 基准）
    home_defenders: [i32; 4],
    away_defenders: [i32; 4],
    // P5：transition 叠加窗口（球权易主后的反击窗口；非第三状态，基础 phase 由 possession 推导）
    transition: Option<Transition>,
    // P9：射门推进状态（carrier 距门过远时推进到射程再射；pass 推进后也可能进入带球）
    shot_setup: Option<ShotSetup>,
    // P9：射门槽产向前传球后，该传球完成即接射门（pass → shoot/drive 桥接）
    shot_pending_after_pass: bool,
    // 犯规/纪律牌（本轮试点）：球员级黄牌（同人二黄→红罚下）、红牌/罚下；短冷却防连发
    //（真实裁判不连续吹；冷却复用 RNG 序列防 golden 漂移）。
    has_yellow: [bool; 22],    // 球员是否已吃黄（二黄同人 → 升级红牌罚下）
    sent_off: [bool; 22],      // 罚下球员（红牌 / 二黄）；此后其所在队按"少一人"处理（本试点仅屏蔽其成为 carrier/chaser）
    foul_cooldown_ticks: u32,  // 距上次犯规 tick（≤ FOUL_MIN_GAP_TICKS 内不产犯规）
    /// P29 射门冷却（#25 阶段 2B）：**剩余**冷却 tick 数（倒计时，0 = 无冷却）。
    /// 每场射门后置为 `SHOT_COOLDOWN_TICKS`，每 tick 衰减 1，供 hazard 的 `cooldown_penalty`
    /// （`剩余 / SHOT_COOLDOWN_TICKS` ∈ [0,1]，刚射完最接近 1、冷却结束归 0）。
    /// **不读「本场已射多少次」**——C 路原则（D2）。全局单计时器（简化：一次射门后双方窗口
    /// 都短暂受抑；射门稀疏时影响小，见 `.p29-progress.md`）。
    shot_cooldown_ticks: u32,
    /// P30 持球者压迫状态（#25 阶段 2C，D5）：**剩余**保持 tick 数（倒计时，0 = 无压迫状态）。
    /// 防守动作结算为 contain/jockey（无事件防守）时置为 `PRESSURE_STATE_HOLD_TICKS`，
    /// 每 tick 衰减 1。**只被射门 hazard 的 `defensive_pressure` 因子读**（`PRESSURE_STATE_GAIN`
    /// 权重）——这是 contain/jockey「只调状态不产事件」的唯一可观测后果。
    pressure_state_ticks: u32,
    // P28 持球行动机会（#25 阶段 2A）：当前机会 + 观测计数器（tally 只写、不进事件流、不耗 RNG）
    action_opportunity: Option<ActionOpportunity>,
    opportunity_tally: OpportunityTally,
    /// 起脚窗口 hazard 已提交射门、即将由 `emit_shot_highlight` 落地（同 tick 置位并消费），
    /// 用于把该射门归因到 `exec_shoot`。未被消费 = 有射门绕过模块。
    module_shot_pending: bool,
    /// P31 D3 liveness guard：距上一次 **meaningful action** 的 tick 数（秒）。
    /// meaningful action 见 `note_meaningful_action`；普通带球 beat / contain / jockey 不重置。
    /// 只被 `liveness_profile` 读（三档递进的唯一输入），**不直接产事件**。
    ticks_since_meaningful_action: u32,
    /// [p143r-v4 / evt] 最近一次传球的有向对 `(from, to)`——供传球价值函数的**反乒乓**项读
    /// （A→B 后立刻 B→A 时扣分，消除「两人对倒」）。`None` = 尚无传球。
    last_pass_pair: Option<(i32, i32)>,
    /// C1a S3b：**motion 权威**的每球员运动状态（位置/速度/朝向/模式）。
    ///
    /// 开放比赛段由 `integrate_substeps` 连续积分（10Hz）；非开放状态仍走 legacy
    /// 逐拍步进，但所有归一化位置写入都经 [`set_player_pos_norm`] 同步回本数组
    /// （速度归零、每拍位置由事件/走位提交）。⇒ `st.pos_m`/`st.pos` 永远可由本数组
    /// 投影得到，A1 单向桥（每 decision 从 `st.pos` 镜像）已删除。
    motion: [MotionState; 22],
    /// C1a S3b：球的 motion 权威（开放比赛期随 carrier；非开放状态由
    /// [`set_ball_pos_norm`] 同步）。`st.ball_pos/st.ball_m` 只由它投影。
    ball_motion: MotionState,
    /// motion 权威的米制投影缓存（planner/决策几何直接读它；与 `motion.pos_m` 恒等）。
    pos_m: [(f64, f64); 22],
    /// motion 权威的米制球位投影缓存（与 `ball_motion.pos_m` 恒等）。
    ball_m: (f64, f64),
    /// `motion.pos_m` 是否处于「连续积分有效」区间。进入开放比赛时置位；离开
    /// （highlight/loose/dead/restart/shot_setup）置否，下一次进入时从事件终点重锚。
    motion_valid: bool,
    /// C1a S3b：decision 内的开放比赛目标规划模式（只规划 targets，不移动/不发射）。
    /// 由 `decision_at` 在开放比赛 decision 期间置位、返回时恢复；`execute_action_resolution`
    /// 的「继续带球/无事件防守」分支据此改走 `plan_open_play_targets`。
    open_play_target_only: bool,
    /// 进入 controlled 后的首段即使零位移也发 main（D5.1 首锚点规则）。
    open_play_main_anchor_pending: bool,
    /// 审计用：当前段是否为交接后的首段（**不豁免**硬门，只额外计数）。
    open_play_entry_segment: bool,
    /// C1a S3b：段推进读数（只写；测试读取）。
    motion_probe: MotionProbe,
    /// C1a S3c：scheduler 全状态连续积分模式。生产路径（`match_events` / `tick`）置位；
    /// 直接构造 `MatchState` 并调用 `advance_*`/`emit_*` 的单测保持 legacy 语义。
    segment_mode: bool,
    /// C1a S3c：当前状态首段锚点待发（loose 首段静止 ball / restart 首准备段静止 ball /
    /// controlled 首段 main）。状态切换时置位，由该状态第一个**已发射**的 beat 消费。
    state_anchor_pending: bool,
    /// Stage-1：射门窗口在 decision 到期后由 legacy `emit_shot_window_beat` 提交的
    /// 0.5s beat 必须**原样 flush**，不得被随后的 OpenPlay 段 beat 覆盖；该标志令
    /// scheduler 在本边界只 flush 旧 beat，开放段从下一个 decision 边界开始。
    shot_expiry_flush: bool,
    /// C1a S3c：段 beat flush 后补做的观察绑定（0=不绑，1=最后一条事件，
    /// 2=只绑对象）。这些提交在 legacy 路径里依赖 `advance_*` 内部先 flush beat 再
    /// `obs_bind_last`；连续调度下 beat 由 scheduler 在段末统一发，故用标志延后。
    obs_bind_after_beat: u8,
    /// C1a S3c：事实时刻落在两个段边界之间时（`deterministic_flight_end`，如
    /// `kickoff_end`），绑定必须选「≥ 事实时刻的第一条事件」，而不是段末才 flush 的
    /// 那条 beat——两者之间可能夹着若干飞行/死球 beat（见
    /// [`obs_bind_first_at_or_after`]）。`NaN` = 未登记。
    obs_bind_first_at_or_after: f64,
    /// 测试开关：抑制开放比赛 beat 发射（仍做同样的子步积分），用于
    /// `rng_unchanged_by_extra_beats` 的「多发的 beat 不消费 RNG」对照。
    #[cfg(all(test))]
    suppress_open_play_beats: bool,
    /// C1a：决策窗口内保持的规划目标（S2c 起为米制 `Target.pos_m`）。
    targets: [Option<Target>; 22],
    /// C1a S2a：每个 id 的目标动作分类（旧 mover `action` 串的强类型镜像）。
    target_action: [ActionKind; 22],
    /// C1a S2a：每个 id 的运动模式（只作规划结果记录；S2a 不参与步进）。
    target_mode: [MotionMode; 22],
    /// C1a S3a：本边界待发射的 beat（`movers`/`main`/`ball`）。
    ///
    /// **生产段唯一 beat 发射点 `emit_segment` 的输入**：pass/shot/tackle/out/goal-kick/
    /// corner/throw-in/free-kick/dead-ball/restart 等 emit/finalize/advance 内部只能写这里，
    /// 不得直接 push beat。`emit_segment` 在边界所有非 beat 事件之后 take 并 push 一次。
    pending_beat: Option<BeatPayload>,
    /// C1a S2b：分离插桩汇总（只累加；不参与几何/事件/RNG；S5a 才消费）。
    separation_tally: SeparationTally,
}

/// 两犯规之间的最短间隔（tick）。犯规后哨停/任意球重开在槽位模型中表现为后续事件重排，
/// 过度连发观感差且挤压槽位——>11 秒（11×TPF tick；2 Hz 下 22 tick）才允许下一次犯规。
pub const FOUL_MIN_GAP_TICKS: u32 = 11 * TPF;

/// P9 射门推进（带球向球门推进）+ P29 起脚窗口。
///
/// 两相状态（D1）：
/// - **推进相**（`window_ticks == 0`）：carrier 向球门带球，到 `target_dist` 或步数耗尽 → 进窗口。
/// - **起脚窗口**（`window_ticks > 0`）：每 tick 由 hazard 打分决定射/转/被抢断；`committed = true`
///   才产 Shot 事件，此后不可回溯（被抢断不再改写为 tackle）。
struct ShotSetup {
    drive_ticks_left: u32,
    target_dist: f64, // 推进到目标射门距离（采样自起脚分布）后起脚
    /// 是否已进入起脚窗口（推进到射程 / 步数耗尽时置位）
    in_window: bool,
    /// 窗口内已消耗的决策 tick 数；达到 `SHOT_WINDOW_TICKS` 仍未提交 → 「转」（放弃射门）
    window_ticks: u32,
    /// 已提交射门（hazard 判定命中，D1）。**被 `evaluate_defensive_action` 读取**：提交后
    /// 防守侧不再产 Tackle（不可回溯），也不再消耗 RNG。
    committed: bool,
    /// 进入窗口时的压迫桶（`shot_pressure_bucket`）——提交/未提交按**进入时**的压迫归桶，
    /// 供「无压窗口提交率 > 贴身窗口提交率」的方向性门使用。
    entry_pressure_bucket: usize,
}

impl ShotSetup {
    /// 新建一个射门序列（推进相起点）。`in_window` 由调用方按「当前是否已在射程内」决定
    /// （`finalize_highlight` 的传球落点可能已在射程内 → 直接进窗口）。
    fn new(target_dist: f64, in_window: bool) -> Self {
        ShotSetup {
            drive_ticks_left: SHOT_DRIVE_MAX_TICKS,
            target_dist,
            in_window,
            window_ticks: 0,
            committed: false,
            entry_pressure_bucket: 0,
        }
    }
}

/// P9 采样目标射门距离。禁区内 **70%** / 禁区弧 **20%** / 远射 **10%**（M5 重标定）。
///
/// **M5（2026-10-17）重标定：58/27/15 → 70/20/10。**
///
/// **真实侧的目标值不是单一数——两个真实锚互斥，取中点：**
/// - 锚 A（StatsBomb 直接读射门位置）：`~42-45% 的射门来自禁区外` ⇒ 禁区内 **0.565**
///   （`research/2026-08-23-match-realism-testability/l3-gap-analysis.md` 来源表）。
/// - 锚 B（由**另外三个直接锚**联立）：禁区内进球占比 88.3%（PL 官方 2024-25）+
///   禁区内转化 14.7% + 禁区外转化 4.2%（PL 官方）⇒ 禁区内射门占比 **0.683**。
///   （联立式：`s·0.147 / (s·0.147 + (1−s)·0.042) = 0.883` → `s = 0.683`。）
/// - **两者不能同时成立**（A 与「14.7% / 4.2% / 88.3% / 2.75 球」联立给出 82.0% 的禁区内进球占比，
///   不是 88.3%）——**本仓没有能裁决它们的真实逐场射门位置数据**，故取**中点 0.624**。
///
/// **为什么改「声明」而不是改「兑现」**：声明 58% 本来就在锚 A 的区间（55-58%）上沿，
/// 但**兑现 ≠ 声明**——推进相被抢断/步数耗尽打断（`DriveThenShoot` 到不了目标）。
/// 200 场实测三点：声明 58 → 兑现 0.5317、63 → 0.5734、70 → 0.6226。
/// ⚠️ **这三点是仿射关系，不是过原点的常数比率**：`兑现 ≈ 0.092 + 0.759 × 声明`（**有截距**）。
/// 等价地，「兑现/声明」这个比值随声明上升**单调下降**（0.917 → 0.910 → 0.889）——
/// **不得**拿单点比值（~0.89）当常数做乘法（那是本仓点名的 `conclusion-right-mechanism-wrong`：
/// 数值对、机制错）。⇒ 本行按「**兑现值**对齐真实目标」定标：声明 70 ⇒ 兑现 **0.6226** ≈ 锚中点 0.624。
/// ⚠️ **备选（未采用）**：把漏损本身修掉（动 `DriveThenShoot` 的步数预算/被打断路径）——
/// 风险面远大于一个整数，且会把射门体量整体上移。
/// ⚠️ **上界（不是本行的，是既有 `l1_shot_result_distributions` 的）**：禁区内射门占比断言带
/// `[0.45,0.65]`。锚 B 的 0.683 **超出该带上沿** ⇒ 该带本身就是「锚 A 与锚 B 冲突」的另一个落点。
/// 本行取 70 而非更高，一部分原因就是**不越这条既有带**（兑现 0.6226，余量 0.027）。
///
/// 推进用精确落点，起脚分布严格跟随此采样。
fn sample_shot_target(rng: &mut SeededRng) -> f64 {
    // EXP1 标定：目标占比改为 禁区内 35% / 禁区弧 47% / 远射 18%（射门构成对齐 L1 带，
    // 见 EXP1-CALIBRATION.md；远射档保证 L1 各桶样本量）。
    let roll = rng.next_u64() % 100;
    if roll < 35 {
        // 禁区内目标：6-16.5m（范围 10.5m → % 1050 / 100）
        6.0 + (rng.next_u64() % 1050) as f64 / 100.0
    } else if roll < 82 {
        // 禁区弧目标：16.6-25m（范围 8.4m → % 840 / 100）
        16.6 + (rng.next_u64() % 840) as f64 / 100.0
    } else {
        // 远射目标：26-34m（范围 8.0m → % 800 / 100）
        26.0 + (rng.next_u64() % 800) as f64 / 100.0
    }
}

/// transition 叠加窗口（P5）
#[derive(Clone, Copy)]
struct Transition {
    ticks_left: u32,
    attacking: u32, // 得球方（0=home, 1=away）
    source: TransitionSource,
}

/// transition 触发来源（决定 close_down 目标）
#[derive(Clone, Copy, PartialEq)]
enum TransitionSource {
    Tackle,     // close_down 目标 = 球位（松散球/持球者）
    SaveCaught, // close_down 目标 = 新进攻方就近前插球员（门前/禁区前沿）
}

impl MatchState {
    fn new(lineup: &[LineupPlayer]) -> Self {
        let mut pos = [(0.0, 0.0); 22];
        let mut lp = [(0.0, 0.0); 22];
        for p in lineup {
            pos[p.id as usize] = (p.x, p.y);
            lp[p.id as usize] = (p.x, p.y);
        }
        // 静态防线身份：home 取 x 最小 4 名外场（id 1-10），away 取 x 最大 4 名外场（id 11-20）
        let mut home_outs = vec![(lp[1].0, 1i32), (lp[2].0, 2), (lp[3].0, 3), (lp[4].0, 4), (lp[5].0, 5), (lp[6].0, 6), (lp[7].0, 7), (lp[8].0, 8), (lp[9].0, 9), (lp[10].0, 10)];
        home_outs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let mut away_outs = vec![(lp[11].0, 11i32), (lp[12].0, 12), (lp[13].0, 13), (lp[14].0, 14), (lp[15].0, 15), (lp[16].0, 16), (lp[17].0, 17), (lp[18].0, 18), (lp[19].0, 19), (lp[20].0, 20)];
        away_outs.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        let home_defenders = [home_outs[0].1, home_outs[1].1, home_outs[2].1, home_outs[3].1];
        let away_defenders = [away_outs[0].1, away_outs[1].1, away_outs[2].1, away_outs[3].1];
        MatchState {
            lineup: lp,
            pos,
            ball_pos: (0.55, 0.5),
            possession: 0,
            carrier: 10,
            carrier_from: (0.55, 0.5),
            last_emitted: pos,
            highlight: None,
            loose: None,
            dead_ball: None,
            restart_prep: None,
            home_score: 0,
            away_score: 0,
            tackle_cooldown: [0; 22],
            last_contact_pair: None,
            contact_age_ticks: 0,
            home_defenders,
            away_defenders,
            transition: None,
            shot_setup: None,
            shot_pending_after_pass: false,
            has_yellow: [false; 22],
            sent_off: [false; 22],
            foul_cooldown_ticks: 0,
            shot_cooldown_ticks: 0, // 开球时无冷却（penalty = 0）
            pressure_state_ticks: 0, // 开球时无压迫状态
            action_opportunity: None,
            opportunity_tally: OpportunityTally::default(),
            module_shot_pending: false,
            ticks_since_meaningful_action: 0,
            last_pass_pair: None,
            // S3b：motion 权威初始化 = 初始站位的米制投影（planner 首拍即可读）。
            pos_m: std::array::from_fn(|i| motion::metric::norm_to_m(pos[i].0, pos[i].1)),
            ball_m: motion::metric::norm_to_m(0.55, 0.5),
            motion: std::array::from_fn(|i| MotionState {
                pos_m: motion::metric::norm_to_m(pos[i].0, pos[i].1),
                vel_mps: (0.0, 0.0),
                heading: 0.0,
                mode: MotionMode::Run,
            }),
            ball_motion: MotionState {
                pos_m: motion::metric::norm_to_m(0.55, 0.5),
                vel_mps: (0.0, 0.0),
                heading: 0.0,
                mode: MotionMode::Run,
            },
            motion_valid: false,
            open_play_target_only: false,
            open_play_main_anchor_pending: true,
            open_play_entry_segment: false,
            motion_probe: MotionProbe {
                min_separation_margin_m: f64::INFINITY,
                min_wall_separation_margin_m: f64::INFINITY,
                #[cfg(all(test))]
                s41_preview_min_margin_m: f64::INFINITY,
                ..Default::default()
            },
            segment_mode: false,
            state_anchor_pending: false,
            shot_expiry_flush: false,
            obs_bind_after_beat: 0,
            obs_bind_first_at_or_after: f64::NAN,
            #[cfg(all(test))]
            suppress_open_play_beats: false,
            targets: [None; 22],
            target_action: [ActionKind::Run; 22],
            target_mode: [MotionMode::Run; 22],
            pending_beat: None,
            separation_tally: SeparationTally::default(),
        }
    }

    /// C1a S3a：写入本边界待发射的 beat（**唯一 beat 生产入口**）。
    ///
    /// 同一界面可能有两个 producer（finalize 先、decision/emit 后）；合并规则按字段、
    /// 按 produce 顺序：
    /// 1. `main`/`ball` 以**后写者**为准（decision 后的状态权威；后写 `None` 也覆盖）；
    /// 2. `movers` 按 id 合并——后写覆盖同 id、其他 id 保留，**不重复 id、不拼接两条 beat**；
    /// 3. `emit_segment` 每边界只 flush 一条，且在所有非 beat 事件之后。
    fn set_pending_beat(
        &mut self,
        main: Option<MainAction>,
        ball: Option<BallState>,
        movers: Vec<Mover>,
    ) {
        match self.pending_beat.as_mut() {
            None => {
                self.pending_beat = Some(BeatPayload { main, ball, movers, dt: None });
            }
            Some(p) => {
                // 后写者为准（main/ball 整体替换；decision 后的状态即使缺省也权威）。
                p.main = main;
                p.ball = ball;
                // legacy 合并路径不携带开放比赛段长。
                p.dt = None;
                for m in movers {
                    if let Some(existing) = p.movers.iter_mut().find(|x| x.id == m.id) {
                        // 同 id 后写覆盖（保持首次出现的位置，不新增第二条）。
                        *existing = m;
                    } else {
                        p.movers.push(m);
                    }
                }
            }
        }
    }
}

// ===== P15 观察接线辅助 =====
//
// 全部为**只读观察**：只接收已提交的引擎状态，不返回任何影响决策的值、不消费 RNG、
// 不修改 `MatchState`。唯一例外是 `Highlight::obs_event`（观察层自己新增的字段），
// 它只存「产生这次高亮的动作事件下标」，任何比赛决策都不读。
//
// 「不读 recorder 状态」这条约束由 `p15_recorder_stays_out_of_the_decision_path` 机器守卫：
// 除了 `obs_*` 这一族辅助函数，其它函数一律不得调用 `.is_enabled()` / `.state()` / `.facts()`
// / `.episodes()` / `.restarts()` 等读方法。见 `observation` 模块头的接入对照表。

/// 事件下标 → 观察时间（`event_emit` basis，design §8：动作 / 高亮开始）。
///
/// `events` 为空或下标越界时返回 `None`——调用方据此不绑定，**不猜**时间。
fn obs_time_of(events: &[Event], event_index: usize) -> Option<observation::ObservedTime> {
    events
        .get(event_index)
        .map(|e| observation::ObservedTime::event_emit(e.t))
}

/// P15：`events.len() - 1` 的**饱和**版本（空流返回 `None`）。
///
/// 不能直接写 `events.len() - 1`：真实路径的第一个提交点（首开球）发生在任何 beat 之前，
/// 而 `disabled` 路径下事件流照常推进——但**空流**在手工构造的 fixture 上可达，
/// `usize` 减法会 panic（debug 下 overflow abort）。观察层**不允许 panic**（模块头硬约束）。
fn obs_last_event(events: &[Event]) -> Option<usize> {
    events.len().checked_sub(1)
}

/// P15：把**尚未归属的事实**（自上次扫描以来新增的）与所有开放对象绑到同一条事件。
///
/// 一律经 [`observation::BehaviorObservationRecorder::bind_event_index`]：它按
/// [`observation::EventIndexTarget::UnattributedFacts`] 的水位取「本提交点新产出的事实」，
/// 并拒绝落在尾部压缩区间内的下标（记 `observation_gap`）。**不得**在别处直接 push 下标。
///
/// `OpenEpisode` / `OpenRestart` 在「当前没有该开放对象」时是合法空操作，因此死球期的事件
/// 自然只落进 restart、开放比赛的事件自然只落进 episode，调用方无需判断有没有归属对象。
///
/// `event_index` = 这次事实的**动作事件**下标，必须是**显式给出**的真实来源；`None` = 不给事实
/// 编造来源（只绑对象）。**不存在「缺省退回最后一条事件」**：控制建立 / 死球确认等提交点常
/// 发生在 emit **之前**（`advance_loose` 的拾取、`advance_restart_prep` 的交付都先改状态），
/// 此时最后一条事件还是**上一拍**的，绑上去会造出一条来源不符的假事实（实测：门球交付路径
/// 曾把随后的 movers beat 绑进重开序列，产出 `[goal_event, beat, delivery]` 这种非单调序列）。
fn obs_bind(
    events: &[Event],
    obs: &mut observation::BehaviorObservationRecorder,
    event_index: Option<usize>,
) {
    let Some(event_index) = event_index else {
        obs_bind_objects(events, obs, None);
        return;
    };
    let Some(t) = obs_time_of(events, event_index) else {
        return;
    };
    obs.bind_event_index(
        t,
        observation::EventIndexTarget::UnattributedFacts,
        event_index,
    );
    obs_bind_objects(events, obs, Some(event_index));
}

/// P15：把一条事件的**最终**下标绑到所有当前开放的分析对象（episode / restart）。
///
/// `event_index` 同样是**显式**的（`None` = 不绑），理由见 [`obs_bind`]。
fn obs_bind_objects(
    events: &[Event],
    obs: &mut observation::BehaviorObservationRecorder,
    event_index: Option<usize>,
) {
    let Some(event_index) = event_index else {
        return;
    };
    let Some(t) = obs_time_of(events, event_index) else {
        return;
    };
    obs.bind_event_index(t, observation::EventIndexTarget::OpenEpisode, event_index);
    obs.bind_event_index(t, observation::EventIndexTarget::OpenRestart, event_index);
}

/// P15：`obs_bind` 的「本拍事件」版本——事件 = 刚刚产出的最后一条事件。
///
/// 只用于提交点**确实**与最后一条事件同源的场合：`advance_dead_ball` 的 `kickoff_end`
/// （本拍那记 `main` beat 就是比赛恢复）、`advance_loose` 的普通拾取（本拍 beat 就是拾取）。
/// 这两种情形里最后一条事件就是正确来源，而不是「找不到来源时的兜底」。
fn obs_bind_last(events: &[Event], obs: &mut observation::BehaviorObservationRecorder) {
    obs_bind(events, obs, obs_last_event(events));
}

/// P15：只把最后一条事件绑进开放对象（不给事实绑来源——这条路径没有产出事实）。
fn obs_bind_last_objects(events: &[Event], obs: &mut observation::BehaviorObservationRecorder) {
    obs_bind_objects(events, obs, obs_last_event(events));
}

/// C1a S3c：把事实/开放对象绑到**事实时刻之后的第一条事件**（含同刻）。
///
/// 只用于「事实时刻由引擎自己算出、落在两个段边界之间」的提交（`deterministic_flight_end`
/// 的 `kickoff_end`）：状态转场只能在 decision 边界发生（RNG 约束），而事实时刻与
/// decision 边界之间可能夹着若干 0.1/0.2s 的飞行/死球 beat。按「段末最后一条 beat」
/// 绑定会跳过这些**事实之后最先出现**的事件，违反 `every_bound_fact_event_index_...`
/// 的「不得跳过中间 beat」判据（判据不放宽，改的是这里的候选范围）。
fn obs_bind_first_at_or_after(
    events: &[Event],
    obs: &mut observation::BehaviorObservationRecorder,
    t: f64,
) {
    // 事件流按时间推进；从尾部回溯到最后一个 < t 的事件，其后继即「≥ t 的第一条」。
    let Some(last) = events.iter().rposition(|e| e.t >= t - 1e-9) else {
        return; // 事实时刻之后还没有事件：无可绑来源
    };
    let mut first = last;
    while first > 0 && events[first - 1].t >= t - 1e-9 {
        first -= 1;
    }
    obs_bind(events, obs, Some(first));
}

/// P15：出球（pass / clearance / shot）提交 —— 记 `control_released_into_flight` **并**把该事实
/// 绑到刚刚产出的出球事件。
///
/// 必须在 `emit_*` 推完事件、`obs_mark_action_event` 记下下标**之后**调用：出球事实的来源
/// 就是那条 pass/shot 事件本身（在它之前调用会拿不到下标，事实只能留空 `source_event_index`）。
/// 只适用于「从开放控球出球」的 emit；定位球交付（`restart_taken` 之后）状态已是
/// `BallInFlight`，绝不能走这里（会被判非法并记 gap）。
fn obs_release_into_flight(
    events: &[Event],
    obs: &mut observation::BehaviorObservationRecorder,
    t: f64,
    action: observation::FlightAction,
    event_index: usize,
) {
    obs.control_released_into_flight(
        observation::ObservedTime::state_commit(t),
        action,
        observation::ControlFactBasis::EngineState,
    );
    obs_bind(events, obs, Some(event_index));
}

/// P15：当前高亮的动作事件来源（见 `Highlight::obs_event`）。
///
/// 高亮在**动作事件入流的同一刻**创建，因此它的 `obs_event` 就是这次结算所产出事实的来源；
/// 落点类高亮的 `obs_event` 是它自己那记**交付**（同样正确：落点争抢与交付同源）。
fn obs_highlight_event(st: &MatchState) -> Option<usize> {
    st.highlight.as_ref().and_then(|h| h.obs_event)
}

/// P15：球员 id → 队伍归属（非法 id 返回 `Unknown`，不猜）。
fn obs_team_of(player: i32) -> observation::TeamRef {
    observation::TeamRef::from(observation::TeamId::from_player(player))
}

/// P15：球员 id → 引擎的 side 编码（`0 = home` / `1 = away`）。
///
/// 这是**引擎自己的 id 方案**（`battle_*_wins`、`advance_loose` 等处都写同一规则），
/// 用于「权威的 `st.possession` 此刻还没提交，但胜方 id 已确定」的极少数场合。
/// 注意它**不是**猜测：没有默认分支，也不需要 `unwrap_or`。
fn obs_side_of_player(id: i32) -> u32 {
    if id <= 10 {
        0
    } else {
        1
    }
}

/// P15：`0 = home / 1 = away` 的引擎编码 → 观察层**确定**队伍。
///
/// **不要**用 `TeamId::from_player(id).unwrap_or(Home)` 来推球队：那是在「**猜**」——
/// 球员 id 非法时静默按主队记账，正是 design 明令禁止的「回填 team」。
/// 引擎自己的 `st.possession` 在所有这些提交点上都是权威的（它刚刚被提交），用它。
fn obs_team_id(side: u32) -> observation::TeamId {
    if side == 0 {
        observation::TeamId::Home
    } else {
        observation::TeamId::Away
    }
}

/// P15：`0 = home / 1 = away` 的引擎编码 → 观察层队伍（可 unknown）。
fn obs_team(side: u32) -> observation::TeamRef {
    if side == 0 {
        observation::TeamRef::Home
    } else {
        observation::TeamRef::Away
    }
}

/// P15：门球交付后的观察提交（§15 A9-3）。
///
/// 门球没有准备期，走专用入口 `goal_kick_started`（一次提交记 `dead_ball_started` +
/// `restart_taken`，**不**补 prep 事实）。必须在 `start_goal_kick` **之后**调用：这样绑到
/// 重开序列的就是 `start_goal_kick` 推的那条门球 pass 事件（重开交付的正式事件来源），
/// 而不是产生这次死球的射门/出界事件。
///
/// `goal_event` 是产生这次死球的那条事件（射门或出界）的下标，绑给这次提交产出的**死球类**
/// 事实；`restart_taken` 则另绑到门球交付事件本身（两者是不同的事件，见函数体注释）。
/// `t` 用调用点传入的提交时刻——死球确认与门球交付在同一次 `finalize_highlight` 内完成。
fn obs_goal_kick_delivered(
    st: &mut MatchState,
    events: &[Event],
    obs: &mut observation::BehaviorObservationRecorder,
    goal_event: Option<usize>,
    t: f64,
) {
    // **必须在本函数里读 `st.possession`**：`start_goal_kick`（调用方刚跑完）才提交门球的
    // 开球方（它把 possession 切成门将所属队）。调用方在 `start_goal_kick` **之前**取
    // `1 - st.possession` 只是「碰巧等价」——没有测试区分，改错也全绿（审阅实测突变存活）。
    // 这里取提交后的权威值，`1 - possession` 这层反推就不必存在了。
    let taking = obs_team(st.possession);
    // 门球交付事件 = `start_goal_kick` 刚建的那个 `GoalKick` 高亮自身的 `obs_event`。
    let delivery_event = obs_highlight_event(st);
    obs.goal_kick_started(
        observation::ObservedTime::state_commit(t),
        observation::DeadBallReason::OutGoalLine,
        (taking, observation::RestartKind::GoalKick),
        observation::EpisodeEndReason::Out,
        observation::ControlFactBasis::FinalizedOutcome,
    );
    // **顺序要紧**：先用批量归属把这次提交产出的全部事实（可能含 `control_released` /
    // `contest_ended` / `dead_ball_started`）绑到**产生这次死球的**射门/出界事件，并推进水位；
    // 再针对性地把 `restart_taken` 改绑到**门球交付事件**（两者是不同的事件）。
    //
    // 反过来（先按 Fact 下标精确绑定、再批量归属）会静默出错：`Fact(i)` 写不推进水位，
    // 随后的批量扫描会把这两个事实**覆盖**成它的那个事件——实测产出
    // 「`dead_ball_started` t=213 绑到 events[237] t=217」这种来源在未来的绑定。
    obs_bind(events, obs, goal_event);
    if let Some(de) = delivery_event {
        if let Some(t_de) = obs_time_of(events, de) {
            // 由 recorder 自己按 kind 查最近一条 `restart_taken`——**不**在比赛逻辑里读 `facts()`。
            obs.bind_event_index(
                t_de,
                observation::EventIndexTarget::LastFactOfKind(
                    observation::ControlFactKind::RestartTaken,
                ),
                de,
            );
        }
    }
    obs_bind_objects(events, obs, delivery_event);
}

/// P15：角球/落点 battle 决出胜方时的观察提交。
///
/// battle 的胜方**立即**成为 carrier（`battle_attack_wins` / `battle_defend_wins` 开头就写
/// `st.carrier`），所以这是明确的控制建立提交点——先收束争抢（`Contested` → `Controlled`），
/// 再由控制建立开启/延续 episode。
fn obs_contest_pickup(
    st: &mut MatchState,
    obs: &mut observation::BehaviorObservationRecorder,
    t: f64,
    winner: i32,
    location: (f64, f64),
) {
    // **不能**在这里读 `st.possession`：本函数必须在 `battle_*_wins` **之前**调用（那两支会
    // 立刻 emit 射门/摆渡/解围，而 emit 里的 `control_released_into_flight` 要求观察状态已是
    // `Controlled`），所以此刻 `st.possession` 还是**争抢前**的旧值——实测 120 seed 里有
    // 100 条事实的 `team` 与 `player` 所属队互相矛盾（seed 2 t=550：player 2 属 Home，
    // 却记成 Away），并沿 `PossessionEpisode.team` 污染整条 episode。
    //
    // 胜方的队伍用**引擎自己的 id→side 规则**（`battle_*_wins` 里写的就是
    // `if id <= 10 { 0 } else { 1 }`）——与 `st.possession` 在构造上恒等，不是「猜」：
    // 这里没有 `unwrap_or(默认值)` 这种静默回填，id 落在 0..=21 由引擎的 id 方案保证。
    let team = obs_team_id(obs_side_of_player(winner));
    obs.control_established(
        observation::ObservedTime::state_commit(t),
        team,
        Some(winner),
        Some(location),
        observation::EpisodeStartReason::Pickup,
        Some(observation::EpisodeEndReason::ControlLost),
        observation::ControlFactBasis::EngineState,
    );
    let _ = st;
}

/// 飞行中高亮注册表（任意时刻至多一条）
struct Highlight {
    /// 高亮**开始**时刻（= 动作事件的 tick）。
    t_start: f64,
    t_end: f64,
    /// C1a S4：事件锚点 = 参与者**连续积分到真实 `t_end`** 的位置（归一化）。
    /// finalize 用它与网格端点 `st.pos` 做 H3 对账；viewer 由 movers 端点渲染参与者。
    participants: Vec<(i32, (f64, f64))>, // (id, t_end 锚点)
    /// C1a S4：每个 decision 边界重新钉住的**规划目标**（归一化；与 `participants` 并行）。
    /// 前视与实跑都读它做零 RNG 刷新；事件字段 `x2/y2` 是积分结果（锚点），不是这个目标。
    plan_targets: Vec<(i32, (f64, f64))>,
    /// C1a S4：参与者规划模式/到达语义（与 `plan_targets` 并行）。
    plan_modes: Vec<(MotionMode, ArriveMode)>,
    /// C1a S4：前视在 `t_end` 的末速度（与 `participants` 并行；H3 impact 末速上限用）。
    plan_v_end: Vec<f64>,
    /// C1a S4：高亮期队形目标用的球位（规划落点；归一化，不随锚点改写）。
    ball_end: (f64, f64),
    outcome: HighlightOutcome,
    /// **P15 观察专用（零决策影响）**：产生这次高亮的**动作事件**下标
    /// （pass / shot / tackle / 定位球交付 / 门球交付）。
    ///
    /// 存这里而不是 `MatchState` 上，因为**生命周期天然吻合**：高亮在动作事件入流的同一刻
    /// 创建、在若干 tick 后的 `finalize_highlight` 里被 `take`。放在 `MatchState` 上需要自己
    /// 安排清空时机，实测两版都在这上面出 bug——标记跨 tick 存活（或被 `tick()` 顶部提前清掉），
    /// 事实就被绑到**更晚**的事件上（`control_established` t=10 绑到 t=18 的传球）。
    ///
    /// 落点类高亮（`CornerKick` / `GoalKick` / `Clearance`）的这个值就是**它自己那记交付事件**
    /// ——所以「交付落点争抢」与「交付」同源这件事也由本字段自然表达，无需第二个标记。
    obs_event: Option<usize>,
}

#[derive(Clone)]
enum HighlightOutcome {
    PassCaught {
        receiver: i32,
        catch_pos: (f64, f64),
    },
    // P13 fix（失败传球）：拦截者断下传球（球停拦截者处，进入松散球/直接持球）
    PassIntercepted { interceptor: i32, at: (f64, f64) },
    // P13 fix：传失（失准）——球到落点变松散球（双方可争）
    PassLost { land: (f64, f64), dir: (f64, f64) },
    ShotGoal { kickoff_id: i32, ball_end: (f64, f64) },
    ShotSavedCaught { gk: i32, save_pos: (f64, f64) },
    ShotSavedRebound { gk: i32, rebound_from: (f64, f64), dir: (f64, f64) },
    ShotOffTarget { goal_kick: GoalKickPlan },
    GoalKick { land: (f64, f64), dir: (f64, f64) },
    TackleSuccess { def: i32, loose: (f64, f64), contact: (f64, f64) },
    TackleFail { victim: i32, contact: (f64, f64) },
    // P6 批次1：出界重开
    PassOutOfPlay {
        detail: String,
        out_pos: (f64, f64),
        source: PassOutSource,
        /// 出的是**己方**底线（→ 角球）还是对方底线（→ 门球）；边线出界恒 false
        own_goal_line: bool,
        /// C1a S3c：NormalPass 出对方底线 → 门球。门球事件构造 RNG 在**发射 decision**
        /// 预掷（finalize 在任意 0.1s 网格，不得消费 RNG）；其余重开为 None。
        goal_kick: Option<GoalKickPlan>,
    },
    CornerAward { rebound_from: (f64, f64) },   // 射门扑出越线 → 角球（仅引擎内部确定角旗侧）
    CornerKick { land: (f64, f64), dir: (f64, f64) }, // 角球发球飞行（落点禁区松散球 battle）
    Clearance { land: (f64, f64), dir: (f64, f64) },  // 防方头球解围（落点禁区外普通松散球）
}

/// 出界 pass 的来源（决定重开类型，见 `out_restart_for`）：开放比赛普通传球（落点误差涌现）/
/// 防方头球解围（角球 battle 派生）。P31：槽位时代的「直造角球」来源已删。
#[derive(Clone, Copy, PartialEq)]
enum PassOutSource {
    NormalPass,
    Clearance,
}

/// 松散球（D11）；battle 标记角球争抢（攻方 chaser、防方 chaser，loose 启动时固定）
#[derive(Clone)]
struct LooseBall {
    pos: (f64, f64),
    dir: (f64, f64),   // 滚动方向（归一化）
    speed: f64,        // 当前滚动速度（m/s，每 tick 阻尼递减）
    chaser: i32,
    ticks: u32,
    battle: Option<(i32, i32)>, // (攻方 chaser, 防方 chaser)；None=普通松散球
}

/// 重开准备期类型（角球发球 / 界外球掷球 / 任意球）
#[derive(Clone, Copy, PartialEq)]
enum RestartKind {
    Corner,
    ThrowIn,
    FreeKick,
}

/// 重开准备期（独立轻量状态，非 DeadBall）：发球者/掷球者走向固定点，球停固定点等待发球
#[derive(Clone)]
struct RestartPrep {
    player: i32,
    /// 球/发球事件的固定点（角旗区 / 出界点 / 犯规点）；球停在这里，事件 x/y 也用它。
    target: (f64, f64),
    /// C1a S3c：走位者的**站立点**。通常 = `target`；若同队队友占住固定点，则沿远离
    /// 该队友的方向偏移到 `2.2 + 0.05m` 外（零 RNG，每个 decision 刷新）。球仍在
    /// `target`；S4 用走位者积分位置做事件锚点时会重新对账。
    stand: (f64, f64),
    kind: RestartKind,
    ticks: u32, // 已等待 tick（角球：发球者到角旗后继续等攻方包抄到位）
}

/// 死球阶段（进球庆祝 / off_target，随后 kickoff 重开）
#[derive(Clone)]
struct DeadBall {
    goal: bool,
    remaining: u32,
    preparing: bool,
    kickoff_id: i32,
    kicked: bool,
    receiver: i32,
    kickoff_end: f64, // kickoff 球飞行结束时刻（kicked 后有效；main 在其后首个 tick 边界恢复）
}

/// 引擎主入口：模拟一场比赛，返回事件流 JSON。
/// v2 非 demo：固定 tick + beat 节拍；demo_mode：v1 精简序列。
pub fn simulate(seed: u64, config: MatchConfig) -> String {
    // 正式路径不建 recorder：传 `disabled()`，所有观察命令都是空操作。**行为与正式事件流
    // 不变**（观察关闭路径的开销近零），但不作绝对性能承诺——见 design §15 A9-9。
    let mut obs = observation::BehaviorObservationRecorder::disabled();
    events_to_json(&match_events(seed, config, &mut obs))
}

/// #15A（P15）opt-in 入口：跑同一场比赛，并在**不改动 `simulate()` 任何行为**的前提下返回
/// 独立的行为观察 sidecar。
///
/// **Slice 1 范围**：只提交比赛生命周期端点——`match_started` + 开球自身的
/// `restart_preparation_started`，以及终场 `match_ended`，用于钉死 sidecar 的数据形状与开闭语义。
/// 引擎各状态提交点（kickoff 交付 / 传球 / 抢断 / 射门 finalize / 犯规 / 出界 / 半场哨）的接入
/// 是 **Slice 2**，本函数现在**不**产出那些事实。对照表见 `observation` 模块头。
///
/// `events` 与 `simulate(seed, config)` 同源同序——由 [`observation::DiagnosticMatch::events_json`]
/// 直接比对（测试 `observation_api_leaves_formal_events_byte_identical`）。
///
/// **终场时间来自正式事件流本身**：本函数**只**把 `events` 交给
/// [`observation::commit_stream_end_boundary`]，后者不接收任何时长参数——`config` 结构上
/// 无法成为终场时间的第二来源（不另读 `config.match_duration_seconds`；后者只是引擎推哨时
/// 恰好用的同一个值，一旦漂移（将来改为补时后推哨）sidecar 的终场时间就会与它自己输出的事件流
/// 对不上，见 observation 模块头坑 6）。流里找不到 whistle 时**不硬编码**时间，改记
/// `observation_gap`。
pub fn simulate_with_behavior_observations(
    seed: u64,
    config: MatchConfig,
) -> observation::DiagnosticMatch {
    let mut recorder = observation::BehaviorObservationRecorder::enabled();
    // demo 是固定动作展示序列，不是可观察的比赛过程：不为其伪造观察事实（见 observation.rs）。
    let observable = !config.demo_mode;
    if observable {
        recorder.match_started(observation::ObservedTime::event_emit(0.0), observation::TeamRef::Home);
    }
    let events = match_events(seed, config, &mut recorder);
    if observable {
        observation::commit_stream_end_boundary(&mut recorder, &events);
    }
    recorder.into_diagnostic_match(events)
}

/// 事件流 → JSON（`simulate` 的唯一序列化点，与观察路径共用同一份 `Event`）。
fn events_to_json(events: &[Event]) -> String {
    let json: Vec<String> = events.iter().map(|e| e.to_json()).collect();
    format!("[{}]", json.join(","))
}

/// 跑一场比赛并返回事件向量（不序列化）。`simulate()` 与 opt-in 观察路径共用，
/// 保证两条路径产出的事件流逐字节同源。
///
/// **P15 观察参数**：`obs` 为行为观察 recorder。正式路径传
/// [`observation::BehaviorObservationRecorder::disabled`] —— 所有命令都是空操作，因此
/// `simulate()` 的事件流、RNG 消耗与决策路径**逐字节不变**（守卫：
/// `p15_recorder_stays_out_of_the_decision_path`）。opt-in 路径传 `enabled()`。
fn match_events(
    seed: u64,
    config: MatchConfig,
    obs: &mut observation::BehaviorObservationRecorder,
) -> Vec<Event> {
    match_events_with_probe(seed, config, obs, false).0
}

/// [`match_events`] 的读数形态（C1a S3b）：额外返回开放比赛 10Hz 段推进的
/// [`MotionProbe`]（实际 scheduler 逐子步预算、投影一致性、RNG 零消费等证据）。
/// `suppress_open_play_beats` 只在测试构建生效（`rng_unchanged_by_extra_beats` 对照）。
fn match_events_with_probe(
    seed: u64,
    config: MatchConfig,
    obs: &mut observation::BehaviorObservationRecorder,
    suppress_open_play_beats: bool,
) -> (Vec<Event>, MotionProbe) {
    if config.demo_mode {
        return (
            match_events_demo(seed, config),
            MotionProbe {
                min_separation_margin_m: f64::INFINITY,
                min_wall_separation_margin_m: f64::INFINITY,
                #[cfg(all(test))]
                s41_preview_min_margin_m: f64::INFINITY,
                ..Default::default()
            },
        );
    }
    let mut rng = SeededRng::new(seed);
    let mut events = Vec::new();
    let lineup = default_lineup();
    let dur = config.match_duration_seconds;

    // 初始站位
    events.push(lineup_event(0.0, &lineup));
    // 开球：home 9 拨给 10
    events.push(Event {
        t: 0.0, type_: EventType::Kickoff, subject: 9,
        from: Some(9), to: Some(10),
        x: 0.5, y: 0.5, x2: Some(0.55), y2: Some(0.5),
        result: Some("success".to_string()), speed: Some(14.0), lead: Some(0.1),
        receiver_x: Some(0.62), receiver_y: Some(0.65),
        ..Event::default()
    });

    let mut st = MatchState::new(&lineup);
    st.segment_mode = true;
    #[cfg(all(test))]
    {
        st.suppress_open_play_beats = suppress_open_play_beats;
    }
    #[cfg(not(test))]
    let _ = suppress_open_play_beats;
    set_player_pos_norm(&mut st, 9, (0.5, 0.5));
    set_player_pos_norm(&mut st, 10, (0.55, 0.5));
    set_ball_pos_norm(&mut st, (0.55, 0.5));
    st.carrier_from = (0.55, 0.5);
    // P15（开球专线 1）：**首开球在引擎里没有飞行**。`MatchState::new` 已经把
    // `carrier = 10` / `possession = 0` / `ball_pos = (0.55,0.5)` 提交好了，上面的 `pos[10]`
    // 又把球与接收者放同位——首个 tick 的 beat 直接给 10 号 `main`（1 Hz 下 `t=1.0`、2 Hz 下 `t=0.5`）。
    // kickoff 事件的 `speed = 14.0` 只是装饰：拨球距离 5.25m / 14.0 = 0.375s < `DECISION_DT`，
    // 引擎从未进入飞行态。故 `restart_taken` 与 `control_established` **同在 t=0**，
    // basis 用 `EngineState`（没有高亮 finalize）。**不要**为它等 `kickoff_end`、也不要记
    // `BallInFlight`——那会记录一个引擎里不存在的飞行段。
    {
        let kickoff_t = observation::ObservedTime::event_emit(0.0);
        obs.restart_taken(kickoff_t, observation::ControlFactBasis::EngineState);
        // **绑定必须跨这一步分成两次**：`control_established` 会**收束**这条开球 restart
        // （`open_play_resumed`），此后 `OpenRestart` 目标就成了合法空操作——只在那之后绑一次
        // 会让排第一的开球 sequence **永远空 `event_indexes`**（实测 120/120 seed 全空）。
        // 故先在 `restart_taken` 之后绑一次（此刻 restart 仍开放 → 拿到正式 `Kickoff` 事件），
        // 再在 `control_established` 之后绑一次（此刻 episode 已开 → 拿到同一个事件）。
        // 两次都指向同一条事件：它同时是「重开发出」与「比赛恢复」的事实来源，本就该双归属。
        obs_bind(&events, obs, obs_last_event(&events));
        obs.control_established(
            kickoff_t,
            observation::TeamId::Home,
            Some(10),
            Some((0.55, 0.5)),
            observation::EpisodeStartReason::Kickoff,
            None,
            observation::ControlFactBasis::EngineState,
        );
        // 第二次扫描：把 `control_established` 顺带产出的 `open_play_resumed` 也绑到同一条
        // `Kickoff` 事件（不能用只绑对象的版本——那会让这两条事实留到下一拍被绑错事件）。
        obs_bind(&events, obs, obs_last_event(&events));
    }

    // ===== C1a S3b scheduler：开放比赛段边界 S = B ∪ D（10Hz 子步） =====
    //
    // 开放比赛（controlled：carrier>=0 且 highlight/loose/dead_ball/restart_prep 均 None）
    // 每个 0.1/0.2s 段：decision（仅 D 边界）只更新 targets → `integrate_substeps` 拆
    // 1–2 个 0.1s 子步 → 段末投影 `st.pos = m_to_norm(motion.pos_m)` → 发一条带 `dt` 的 beat。
    // 非开放状态（highlight/loose/restart_prep/dead_ball，以及 S3c 前的 shot_setup）
    // 仍走 legacy 2Hz 整拍：段 = 下一个 decision；状态切换只在 decision 边界发生。
    // `t >= dur` 不进入循环；终场排空循环保留到 S7。
    let mut s = DECISION_DT;
    let mut last_rng_after_decision: Option<u64> = None;
    while s < dur - 1e-12 {
        s = scheduler_advance(
            &mut st,
            &mut rng,
            &mut events,
            s,
            dur,
            obs,
            &mut last_rng_after_decision,
        );
    }
    // 终场前若高亮未 finalize（射门/传球飞行跨过 dur）：在 dur 时刻强制交接，比分按结局确认。
    // 循环到无悬空高亮：P9 forward-pass → 射门 的链式高亮（PassCaught 接 shot）可能续产新高亮，
    // 若不继续 finalize 会吞比分（shot result=goal 未计入 whistle）。
    //
    // **P30 修复（既有 bug，非 2C 引入）**：本循环可能**链式** finalize（如射门 off_target →
    // 门球 → 门球高亮的松散球），每次 finalize 都在同一 `t = dur` 产一拍 beat → 相邻 beat 同
    // 时间戳（dt=0），违反 L2「相邻 beat 间隙 ∈ {1,2}s」不变量。该缺陷在 P29 引擎同样存在
    // （实测 seed 544 于 t=5400 触发），只是各版本的 RNG 流把触发 seed 落在不同位置；2C 的 RNG
    // 重排把触发 seed 移进了 L2 窗口（1..=300）才暴露。比赛已结束（紧接 whistle），排空期的
    // **重复时间戳** beat 不表达任何进程 → 每个时间戳只保留第一拍。
    let drain_start = events.len();
    // P15：`[0, drain_start)` 的最终下标不变（drain/filter/extend 只重排 `[drain_start, ..)`）。
    //
    // 这里**先登记边界**再进排空循环：`drain_start` 此刻已确定，登记之后任何落在
    // `[drain_start, ..)` 的绑定都会被 `bind_event_index` 拒绝并记
    // `EventIndexOutOfStableRange` gap（静默错位比报错更糟）。若把登记推迟到循环之后
    // （Slice 2 的第一版就是那样），整段排空期从未受边界保护——审阅实测那版实现里
    // 「边界登记」在生产路径上一次也没被查到，属装饰性接线。
    //
    // 再叠加**暂停**：排空期的 beat 会被去重丢弃，此时也不该报 gap（那些事实本来就无法
    // 归属事件，靠 `t` + `detail` 定位），所以暂停期一律静默不绑。两道防线分工是
    // 「暂停管正确性、边界管将来改动」——详见 `observation` 模块头「事件下标绑定规则」。
    obs.note_event_stream_compaction(drain_start);
    obs.suspend_event_index_binding(true);
    while st.highlight.is_some() {
        finalize_highlight(&mut st, &mut rng, &mut events, dur, obs);
        // C1a S3a：finalize 只写 `pending_beat`；终场排空仍要在 `dur` 逐条 flush
        // （旧实现在 finalize 内部 push，后续按时间戳去重的行为不变）。
        emit_segment(&mut st, &mut events, dur, None);
    }
    obs.suspend_event_index_binding(false);
    {
        let mut seen_t: Vec<f64> = Vec::new();
        let tail: Vec<Event> = events
            .drain(drain_start..)
            .filter(|e| {
                if e.type_ != EventType::Beat {
                    return true;
                }
                if seen_t.iter().any(|x| (x - e.t).abs() < 1e-9) {
                    return false;
                }
                seen_t.push(e.t);
                true
            })
            .collect();
        events.extend(tail);
    }

    events.push(whistle_event(
        dur,
        st.home_score,
        st.away_score,
        "half_time",
    ));
    (events, st.motion_probe.clone())
}

/// 构造 beat 事件（段节拍）。`dt` 仅开放比赛段携带（design D2.3）。
fn beat_event(
    t: f64,
    dt: Option<f64>,
    main: Option<MainAction>,
    ball: Option<BallState>,
    movers: Vec<Mover>,
) -> Event {
    Event {
        t, type_: EventType::Beat, subject: 0, x: 0.0, y: 0.0,
        movers: Some(movers), main, ball, dt,
        ..Event::default()
    }
}

/// 构造 whistle 事件
fn whistle_event(t: f64, home: u32, away: u32, detail: &str) -> Event {
    Event {
        t, type_: EventType::Whistle, subject: 0, x: 0.5, y: 0.5,
        score: Some(format!("{}-{}", home, away)), detail: Some(detail.to_string()),
        ..Event::default()
    }
}

/// P124（#124）：把引擎的**意图状态**映射成 sidecar 的值对象（`IntentState`）。
///
/// 两个来源都是 `MatchState` 的**显式状态**，不是从位置反推：
/// - `shot_setup`（起脚序列，单场单例）：推进相 / 起脚窗口两相状态机；
/// - `pressure_state_ticks`（持球者压迫，**剩余**保持 tick 数倒计时）。
///
/// ⚠️ **本函数只读 `MatchState`，不读 recorder**——lib.rs 里任何函数都不得据观察层状态
/// 做判断（见 `p15_recorder_stays_out_of_the_decision_path` 的守卫）。
/// 无起脚序列时走 [`observation::IntentState::no_shot_setup`]——「无序列」的编码只有那一处定义。
fn intent_state_of(st: &MatchState) -> observation::IntentState {
    let pressure = st.pressure_state_ticks;
    match st.shot_setup.as_ref() {
        None => observation::IntentState::no_shot_setup(pressure),
        Some(s) => observation::IntentState {
            has_shot_setup: true,
            in_window: s.in_window,
            window_ticks: s.window_ticks,
            drive_ticks_left: s.drive_ticks_left,
            committed: s.committed,
            entry_pressure_bucket: s.entry_pressure_bucket as u8,
            pressure_state_ticks: pressure,
        },
    }
}

/// P124（#124）：决策层的 `DefensiveAction` → sidecar 的公开闭集。
///
/// **穷尽 `match`**（不用 `_ =>`）：决策层将来新增成员时，此处**编译失败**——
/// 新防守动作不会静默退化成某个旧档（本仓「结论对但机制错」的防线之一）。
fn defensive_kind_of(a: DefensiveAction) -> observation::DefensiveIntentKind {
    match a {
        DefensiveAction::Tackle => observation::DefensiveIntentKind::Tackle,
        DefensiveAction::Foul => observation::DefensiveIntentKind::Foul,
        DefensiveAction::Contain => observation::DefensiveIntentKind::Contain,
        DefensiveAction::Jockey => observation::DefensiveIntentKind::Jockey,
        DefensiveAction::None => observation::DefensiveIntentKind::None,
    }
}

/// C1a S3b：motion 权威下写入**单个球员归一化位置**的唯一入口。
///
/// 非开放状态仍由 legacy 事件/走位计算归一化终点；本函数把这些写入同步进
/// `motion[id].pos_m`（并清速度——legacy 一拍不携带连续速度），从而 `st.pos`/`st.pos_m`
/// 永远可由 motion 权威投影得到。开放比赛段不调用本函数（由积分器写 motion 后投影）。
fn set_player_pos_norm(st: &mut MatchState, id: usize, p: (f64, f64)) {
    st.pos[id] = p;
    let p_m = motion::metric::norm_to_m(p.0, p.1);
    st.pos_m[id] = p_m;
    st.motion[id].pos_m = p_m;
    st.motion[id].vel_mps = (0.0, 0.0);
}

/// C1a S3b：motion 权威下写入**球**归一化位置的唯一入口（legacy 路径）。
///
/// 只更新运动权威的球位置，不改速度语义（legacy 球滚动/飞行由事件锚点表达）。
fn set_ball_pos_norm(st: &mut MatchState, p: (f64, f64)) {
    st.ball_pos = p;
    let p_m = motion::metric::norm_to_m(p.0, p.1);
    st.ball_m = p_m;
    st.ball_motion.pos_m = p_m;
    st.ball_motion.vel_mps = (0.0, 0.0);
}

/// C1a S3b：把积分后的 motion 权威投影回归一化协议缓存。
///
/// **开放比赛的唯一位置提交点**（每段末）：`st.pos = m_to_norm(motion.pos_m)`、
/// `st.ball_pos = m_to_norm(ball_motion.pos_m)`。球在开放比赛里跟随 carrier。
fn project_open_play_motion(st: &mut MatchState) {
    for id in 0..22usize {
        let p_m = st.motion[id].pos_m;
        st.pos_m[id] = p_m;
        st.pos[id] = motion::metric::m_to_norm(p_m);
    }
    if st.carrier >= 0 && (st.carrier as usize) < 22 {
        let c = st.motion[st.carrier as usize];
        st.ball_motion.pos_m = c.pos_m;
        st.ball_motion.vel_mps = c.vel_mps;
        st.ball_motion.heading = c.heading;
    }
    st.ball_m = st.ball_motion.pos_m;
    st.ball_pos = motion::metric::m_to_norm(st.ball_m);
}

/// C1a S3b：进入开放比赛段时的**一次**交接锚点（不是 A1 每 decision 镜像桥）。
///
/// 非开放状态（highlight/loose/dead/restart/shot_setup）的事件终点由 legacy 写进
/// `st.pos`；重新进入开放比赛时以这些终点为零速起点，之后本状态内只有 motion 权威。
/// `S5a` harness 的 shadow 重置语义与此一致（design D2.2 的 live path、S3b brief）。
fn anchor_motion_for_open_play(st: &mut MatchState) {
    for id in 0..22usize {
        let p_m = motion::metric::norm_to_m(st.pos[id].0, st.pos[id].1);
        st.pos_m[id] = p_m;
        st.motion[id].pos_m = p_m;
        st.motion[id].vel_mps = (0.0, 0.0);
        st.motion[id].mode = st.target_mode[id];
    }
    let b_m = motion::metric::norm_to_m(st.ball_pos.0, st.ball_pos.1);
    st.ball_m = b_m;
    st.ball_motion.pos_m = b_m;
    st.ball_motion.vel_mps = (0.0, 0.0);
    // S3b 边界盲区修复：入场缓冲（与 S5a harness 同语义）——2Hz 交接点可能恰好落在
    // 2.2m 硬门上；用同一层 3 硬预算把同队 pair 推开到 2.2 + 0.05m，给 10Hz 段的
    // 起步/转向留出预测余量。只改位置/速度，不改 2.2m / A_MAX / 0.4m 门。
    let active: [bool; 22] = std::array::from_fn(|i| !st.sent_off[i]);
    let targets: [Option<Target>; 22] = std::array::from_fn(|i| {
        if active[i] {
            Some(Target { pos_m: st.motion[i].pos_m })
        } else {
            None
        }
    });
    let entry_rep = motion::project_entry_separation(
        &mut st.motion,
        &targets,
        &active,
        motion::SIM_DT,
    );
    st.motion_probe.entry_projection_triggers += entry_rep.projection_triggers;
    st.motion_probe.entry_infeasible_count += entry_rep.constraint_infeasible_count;
    project_open_play_motion(st);
    st.motion_valid = true;
    st.open_play_main_anchor_pending = true;
    st.open_play_entry_segment = true;
}

/// C1a S3b：`motion_authoritative_pos_projection` 的读数采集（每段边界调用）。
///
/// 只读断言输入；不修位置。EPS 吸收 legacy 归一化→米制换算的浮点往返。
fn probe_motion_projection(st: &mut MatchState) {
    for id in 0..22usize {
        let want = motion::metric::m_to_norm(st.motion[id].pos_m);
        let got = st.pos[id];
        let d = ((got.0 - want.0).powi(2) + (got.1 - want.1).powi(2)).sqrt();
        st.motion_probe.projection_checks += 1;
        if d > 1e-9 {
            st.motion_probe.projection_mismatches += 1;
            st.motion_probe.max_projection_mismatch = st.motion_probe.max_projection_mismatch.max(d);
        }
    }
    let want_ball = motion::metric::m_to_norm(st.ball_motion.pos_m);
    let d = ((st.ball_pos.0 - want_ball.0).powi(2) + (st.ball_pos.1 - want_ball.1).powi(2)).sqrt();
    st.motion_probe.projection_checks += 1;
    if d > 1e-9 {
        st.motion_probe.projection_mismatches += 1;
        st.motion_probe.max_projection_mismatch = st.motion_probe.max_projection_mismatch.max(d);
    }
}

/// 读取 RNG 内部状态：测试构建用于「子步/beat 不消费 RNG」断言；生产构建不读取。
#[cfg(all(test))]
fn rng_state_of(rng: &SeededRng) -> u64 {
    rng.state()
}
#[cfg(not(test))]
fn rng_state_of(_rng: &SeededRng) -> u64 {
    0
}

/// C1a S2a：清空本拍决策的目标槽位（decision 起点调用）。
///
/// planner 只写「本拍有目标」的 id；若不先清空，被排除者 / 旧 carrier / 罚下球员会保留
/// 上一拍的目标，S3 积分就会移动这些本应冻结的球员。三个数组同一拍整体重置。
fn reset_targets(st: &mut MatchState) {
    st.targets = [None; 22];
    st.target_action = [ActionKind::Run; 22];
    st.target_mode = [MotionMode::Run; 22];
}

/// 单个 tick 的 decision 部分：清空本拍目标槽位 → 跑整拍逻辑（S2a 旧 `tick_inner`）。
///
/// **不发射 beat**：生产段由 `emit_*`/`finalize_*`/`advance_*` 写 `pending_beat`，由
/// [`emit_segment`] 在边界统一 flush。直接调用本函数的测试需自行调用 `emit_segment`
/// （或使用保留旧语义的 [`tick`] 包装器）。
fn decision_at(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
    open_play_target_only: bool,
) {
    // decision 起点：目标数组属于「本拍决策」——先整体清空，保证本拍没有目标的 id
    // （被排除/旧 carrier/罚下）不会残留上一拍目标（S3 积分不得移动冻结球员）。
    reset_targets(st);
    let prev = st.open_play_target_only;
    st.open_play_target_only = open_play_target_only;
    tick_inner(st, rng, events, t, obs);
    st.open_play_target_only = prev;
}

/// 单个 tick 包装器：一个 decision 窗口（`[t, t+DECISION_DT)`）。
///
/// C1a S3c 起内部走与生产 `match_events` 相同的 scheduler 段推进（`scheduler_advance`），
/// 因此单测/工具路径与生产路径语义一致。保留函数名是因为：
/// 1. 既有单测/工具直接按 tick 驱动比赛（`cargo test --lib` 内多处）；
/// 2. `lib.rs` 的源扫描（`p31_slot_layer_is_gone`）以 `fn tick(` 作为生产段定位锚。
///
/// `obs` 只被**透传**给下游 emit/finalize 提交点，本函数自身不读它做任何判断
/// （P15：recorder 不得参与决策）。
fn tick(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    // C1a S3c：tick 包装器 = 一个 decision 窗口（`[t, t+DECISION_DT)`），内部按同一
    // scheduler 段推进（B∪D∪E 的 0.1/0.2s 段，状态各自连续积分）。调用方仍每 0.5s 调一次。
    st.segment_mode = true;
    let end = t + DECISION_DT;
    let mut s = t;
    let mut last_rng_after_decision: Option<u64> = None;
    while s < end - 1e-12 {
        s = scheduler_advance(
            st,
            rng,
            events,
            s,
            end,
            obs,
            &mut last_rng_after_decision,
        );
    }
}

/// C1a S3c：一个 scheduler 段（边界事件 → decision（仅 D）→ 快照 → 目标规划 → 段推进 →
/// 统一 beat flush）。
///
/// 生产 `match_events` 与测试/工具 `tick` 包装器共用此函数；它是**唯一**的段推进入口
/// （不再有「开放比赛 10Hz / 其它状态 legacy 2Hz」分支）。`dur` 对 `match_events` 是全场
/// 时长，对 `tick` 是窗口终点（允许终场短段逻辑在两者上同构）。
fn scheduler_advance(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    s: f64,
    dur: f64,
    obs: &mut observation::BehaviorObservationRecorder,
    last_rng_after_decision: &mut Option<u64>,
) -> f64 {
    // 段时钟保持在 0.1s 网格上：反复加 0.1/0.2 会累积浮点误差
    // （实测 2340s 后 `s=2334.6999999999002` 令 `next_boundary` 的网格前置条件失败）。
    let mut s = s;
    let s_aligned = deciseconds(s) as f64 / 10.0;
    if (s - s_aligned).abs() <= 1e-6 {
        s = s_aligned;
    }
    let kind_before = segment_state_kind(st);
    let hl_before = st.highlight.as_ref().map(|h| (h.t_start, h.t_end));
    // P31 D3 liveness：停滞计时按 **decision 窗口** 推进。D2.2 的阶段顺序是
    // A finalize → B decision → C 快照 → D 下一段；「本窗口尚未发生 meaningful action」
    // 的 +1 必须发生在 A 之前——否则同一边界上 finalize 触发的 `note_meaningful_action`
    // 会被 decision 阶段顶部的 +1 覆盖，产出 meaningful 事件的窗口结束于 1 而非 0。
    if decision_due(s) {
        st.ticks_since_meaningful_action = st.ticks_since_meaningful_action.saturating_add(1);
    }
    // A. 边界事件：高亮 finalize 在第一个 ≥ t_end 的 0.1s 网格边界（S3c）。
    process_boundary_events(st, rng, events, s, obs);
    let hl_after = st.highlight.as_ref().map(|h| (h.t_start, h.t_end));
    let highlight_replaced = hl_before != hl_after;

    let open_before = open_play_schedule_state(st);
    // S3c 前置读数：记录最近一个非开放边界的类别，供薄余量 seed 的交接归因。
    // 只写 probe 字段，不参与调度/决策。
    if !open_before {
        st.motion_probe.last_non_open_phase = non_open_phase_kind(st);
    }

    let mut decided = false;
    if decision_due(s) {
        // 子步/beat 期零 RNG：相邻 decision 之间 RNG 状态必须逐位不变。
        let now = rng_state_of(rng);
        if let Some(prev) = *last_rng_after_decision {
            if now != prev {
                st.motion_probe.inter_decision_rng_changes += 1;
            }
        }
        // 开放比赛进入时的一次性重锚（不是每 decision 的 A1 镜像桥）。
        if open_before && !st.motion_valid {
            anchor_motion_for_open_play(st);
            st.motion_probe.last_open_play_anchor_t = Some(s);
        }
        // motion 权威投影一致性读数（所有状态都要求可投影）。
        probe_motion_projection(st);
        decision_at(st, rng, events, s, obs, open_before);
        *last_rng_after_decision = Some(rng_state_of(rng));
        if cfg!(test) {
            st.motion_probe
                .decision_rng_after
                .push((s, rng_state_of(rng)));
        }
        // C. P16（#116）位置快照：**decision 之后**（状态提交点）。
        let frozen: Vec<i32> = st
            .highlight
            .as_ref()
            .map(|h| h.participants.iter().map(|(id, _)| *id).collect())
            .unwrap_or_default();
        obs.observe_state(
            observation::ObservedTime::state_commit(s),
            &st.pos,
            st.ball_pos,
            &frozen,
        );
        obs.observe_intent(observation::ObservedTime::state_commit(s), intent_state_of(st));
        decided = true;
    } else if open_before {
        // 非 decision 的开放比赛边界：位置应已是上一段末的 motion 投影。
        probe_motion_projection(st);
    }

    // D. 段推进 + 统一 beat flush（终场段允许短 dt；s >= dur 由外层循环停止）。
    let kind_after = segment_state_kind(st);
    let state_changed = kind_after != kind_before || highlight_replaced;
    if state_changed {
        st.state_anchor_pending = true;
    }
    let next_s = match kind_after {
        SegmentState::OpenPlay => {
            if st.shot_expiry_flush {
                // Stage-1：射门窗口到期已在 decision 内由 legacy `emit_shot_window_beat`
                // 提交了一个 0.5s 的 beat（位置已 commit）。本边界只 flush 它，**不**再
                // 积分/发射 OpenPlay beat（否则 pending 被覆盖、beat 丢失、from≠to）。
                // 开放段从下一个 decision 边界开始（与 legacy 2Hz 的拍长一致），届时
                // `anchor_motion_for_open_play` 从 commit 后的位置重锚。
                st.shot_expiry_flush = false;
                st.open_play_main_anchor_pending = true;
                st.open_play_entry_segment = false;
                st.state_anchor_pending = false;
                emit_segment(st, events, s, None);
                st.motion_valid = false;
                advance_segment_clock(s + DECISION_DT, dur)
            } else {
            if state_changed {
                st.open_play_main_anchor_pending = true;
                st.state_anchor_pending = false;
                // 交接点一次性入场清理：**只在交接点一次**，且预算为硬口径
                // `A_MAX·SIM_DT²`（0.08m/人，design.md:331），不是 2Hz 的 2m/人。
                let active: [bool; 22] = std::array::from_fn(|i| !st.sent_off[i]);
                // 交接后从零速起步（D2.3 合法断点语义）：入口清理后段内积分从静止开始，
                // 预测层可用完整 `A_MAX·SIM_DT` 阻止第一子步的相互接近。
                for id in 0..22usize {
                    if active[id] {
                        st.motion[id].vel_mps = (0.0, 0.0);
                    }
                }
                let rep = motion::project_entry_separation(
                    &mut st.motion,
                    &st.targets,
                    &active,
                    motion::SIM_DT,
                );
                st.motion_probe.entry_projection_triggers += rep.projection_triggers;
                st.motion_probe.entry_infeasible_count += rep.constraint_infeasible_count;
                for id in 0..22usize {
                    if active[id] {
                        st.motion[id].vel_mps = (0.0, 0.0);
                        st.pos_m[id] = st.motion[id].pos_m;
                        st.pos[id] = motion::metric::m_to_norm(st.motion[id].pos_m);
                    }
                }
            }
            let dt = open_play_segment_dt(s, dur);
            // S4.1G：开放比赛 decision 边界也做本窗口真实积分预演（目标已在本
            // decision 规划；只调整本窗口 targets）。
            if decided {
                predictive_adjust_at_decision(st, s, dur, SegmentState::OpenPlay);
            }
            integrate_open_play_segment(st, events, s, dt);
            st.motion_valid = true;
            st.state_anchor_pending = false;
            st.open_play_entry_segment = false;
            advance_segment_clock(s + dt, dur)
            }
        }
        SegmentState::ShotSetup => {
            // S3c 范围外：射门推进/起脚窗口仍 legacy 2Hz（S7 迁）。
            st.state_anchor_pending = false;
            // shot_setup 可能从**非 decision 边界**的 finalize 进入（PassCaught 接射门槽）；
            // legacy 推进只在 decision 边界发生，故本段必须止于下一个 decision 边界，
            // 不能简单 `s + DECISION_DT`（否则相位漂移后整段永远不再决策）。
            let next_d = next_decision_boundary_after(s);
            let end = if next_d < dur { next_d } else { dur };
            let dt = end - s;
            integrate_or_legacy(st, s, dt);
            emit_segment(st, events, s, None);
            st.motion_valid = false;
            advance_segment_clock(s + dt, dur)
        }
        _ => {
            if decided || state_changed {
                plan_segment_targets(st, rng, s);
            }
            #[cfg(all(test))]
            s41_compare_model_prediction(
                st,
                s,
                kind_after == SegmentState::RestartPrep && decided,
            );
            // 入口清理只在**状态交接点**（下面的 `state_changed`）做一次；RestartPrep
            // 走位期不再每个 decision 重放 2Hz 端点分离（Stage-1 审阅：那是 `A_MAX·
            // DECISION_DT²=2m/人` 的逐拍投影，不是交接点例外）。
            if state_changed {
                // 交接点一次性入场清理：**只在交接点一次**，预算为硬口径
                // `A_MAX·SIM_DT²`（0.08m/人，design.md:331）。这不是每段投影，也不
                // 放宽 2.2m / A_MAX·dt / 0.4m；段内仍严格 `A_MAX·SIM_DT`。
                let active: [bool; 22] = std::array::from_fn(|i| !st.sent_off[i]);
                for id in 0..22usize {
                    if active[id] {
                        st.motion[id].vel_mps = (0.0, 0.0);
                    }
                }
                let rep = motion::project_entry_separation(
                    &mut st.motion,
                    &st.targets,
                    &active,
                    motion::SIM_DT,
                );
                st.motion_probe.entry_projection_triggers += rep.projection_triggers;
                st.motion_probe.entry_infeasible_count += rep.constraint_infeasible_count;
                for id in 0..22usize {
                    if active[id] {
                        st.motion[id].vel_mps = (0.0, 0.0);
                        st.pos_m[id] = st.motion[id].pos_m;
                        st.pos[id] = motion::metric::m_to_norm(st.motion[id].pos_m);
                    }
                }
            }
            let dt = continuous_segment_dt(st, s, dur);
            if decided {
                // 测试探针先记录「未调整前」的短窗预演（可行性证据），再走生产调整。
                #[cfg(all(test))]
                if kind_after == SegmentState::RestartPrep {
                    let short = next_decision_boundary_after(s).min(dur) - s;
                    probe_preview_restart_prep(st, s, short);
                }
                #[cfg(all(test))]
                let trig_before = st.motion_probe.predictive_triggers;
                predictive_adjust_at_decision(st, s, dur, kind_after);
                #[cfg(all(test))]
                if kind_after == SegmentState::RestartPrep
                    && st.motion_probe.predictive_triggers > trig_before
                {
                    s41_record_model_prediction(st, s, dur);
                }
            }
            // 重开准备判定段（从 finalize 进入 prep 的边界）不产 beat；段仍积分，首段
            // 锚点保留到下一个准备段。
            let suppress_beat = kind_after == SegmentState::RestartPrep && state_changed;
            integrate_continuous_segment(st, events, s, dt, kind_after, suppress_beat);
            st.motion_valid = true;
            advance_segment_clock(s + dt, dur)
        }
    };
    if st.obs_bind_first_at_or_after.is_finite() {
        // 事实时刻落在段边界之间（kickoff 的 `deterministic_flight_end`）：绑「≥ 事实
        // 时刻的第一条事件」，不绑段末 beat（中间可能夹着飞行/死球 beat）。
        let t_fact = st.obs_bind_first_at_or_after;
        st.obs_bind_first_at_or_after = f64::NAN;
        obs_bind_first_at_or_after(events, obs, t_fact);
    }
    if st.obs_bind_after_beat != 0 {
        // 仅当本边界确实 flush 了 beat 才绑（重开判定段无 beat）。
        let bound_beat = events
            .last()
            .map(|e| e.type_ == EventType::Beat && (e.t - s).abs() <= 1e-9)
            .unwrap_or(false);
        if bound_beat {
            match st.obs_bind_after_beat {
                1 => obs_bind_last(events, obs),
                2 => obs_bind_last_objects(events, obs),
                _ => {}
            }
        }
        st.obs_bind_after_beat = 0;
    }
    // S4.1R 模型保真：预测的下一 decision 边界已到，但没有走 RestartPrep `_ =>` 分支
    // （例如生产在该边界交付/切换状态）——模型仍预测 RestartPrep，记 mismatch。
    #[cfg(all(test))]
    if let Some((expected_t, _)) = st.motion_probe.s41_model_pred {
        if (expected_t - s).abs() <= 1e-9 {
            st.motion_probe.s41_model_compare_mismatches += 1;
            st.motion_probe.s41_model_pred = None;
        }
    }
    next_s
}

/// C1a S3c：边界事件统一入口。
///
/// 高亮在**第一个 ≥ `t_end` 的 0.1s 网格** finalize（design D2.3/D5.4）；本函数在
/// `decision_at` 之前执行，使同一边界上的 finalize 状态能被随后的 decision 看到
/// （D2.2 四阶段 A→B→C→D）。legacy 直调路径（`segment_mode=false`）仍由
/// `tick_inner` 内部 finalize，保持旧单测语义。
fn process_boundary_events(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    if !st.segment_mode {
        return;
    }
    // C1a S3c：高亮在**第一个 ≥ t_end 的 0.1s 网格边界** finalize（不是下一个 decision）。
    // 段长由 `continuous_segment_dt` 保证 `E`（finalize 网格）进入段边界集合，故此处
    // `t` 恰为 finalize 网格；仍有 `>=` 防御（终场 `dur` 截断也可达）。
    if let Some(h) = st.highlight.as_ref() {
        if t + 1e-9 >= highlight_finalize_grid(h) {
            finalize_highlight(st, rng, events, t, obs);
        }
    }
}

/// C1a S3b：是否走「开放比赛段边界 S=B∪D + 10Hz 子步」调度。
///
/// 条件 = carrier 存在（controlled）且 highlight / loose / dead_ball / restart_prep 均无。
/// **另排除 `shot_setup`**：射门推进/起脚窗口的 legacy 步进（`advance_shot_setup` /
/// `emit_shot_window_beat`）在本切片仍自己移动并发射 beat；若把它们也纳入新调度会
/// 双重积分。S3c 迁完全状态连续积分后删除该例外。
fn open_play_schedule_state(st: &MatchState) -> bool {
    st.carrier >= 0
        && (st.carrier as usize) < 22
        && !st.sent_off[st.carrier as usize]
        && st.highlight.is_none()
        && st.loose.is_none()
        && st.dead_ball.is_none()
        && st.restart_prep.is_none()
        && st.shot_setup.is_none()
}

/// 非开放状态的类别标签（只用于 S3b/S3c 余量读数，不参与行为）。
/// 0=other（carrier 缺失/罚下等），1=highlight，2=loose，3=dead_ball，
/// 4=restart_prep，5=shot_setup。
fn non_open_phase_kind(st: &MatchState) -> u8 {
    if st.highlight.is_some() {
        1
    } else if st.loose.is_some() {
        2
    } else if st.dead_ball.is_some() {
        3
    } else if st.restart_prep.is_some() {
        4
    } else if st.shot_setup.is_some() {
        5
    } else {
        0
    }
}

/// C1a S3c：调度状态类别（决定段长/目标规划/beat 携带规则）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SegmentState {
    /// controlled（开放比赛；carrier 存在且无其它状态）
    OpenPlay,
    /// 高亮飞行（球由事件锚点驱动；禁 main/ball）
    Highlight,
    /// 松散球（球连续滚动；拾取判定在 decision 网格）
    Loose,
    /// 重开准备（走位连续积分；判定段不产 beat）
    RestartPrep,
    /// 死球（庆祝/走位/开球飞行连续）
    DeadBall,
    /// 射门推进/起脚窗口（S3c 仍 legacy 2Hz，S7 迁）
    ShotSetup,
}

/// 诊断编码：与 `non_open_phase_kind` 的 0..=5 语义对齐，供 `MotionProbe` 报告。
fn segment_state_code(kind: SegmentState) -> u8 {
    match kind {
        SegmentState::OpenPlay => 0,
        SegmentState::Highlight => 1,
        SegmentState::Loose => 2,
        SegmentState::DeadBall => 3,
        SegmentState::RestartPrep => 4,
        SegmentState::ShotSetup => 5,
    }
}

fn segment_state_kind(st: &MatchState) -> SegmentState {
    if st.highlight.is_some() {
        SegmentState::Highlight
    } else if st.loose.is_some() {
        SegmentState::Loose
    } else if st.dead_ball.is_some() {
        SegmentState::DeadBall
    } else if st.restart_prep.is_some() {
        SegmentState::RestartPrep
    } else if st.shot_setup.is_some() {
        SegmentState::ShotSetup
    } else {
        SegmentState::OpenPlay
    }
}

/// 0.1s 网格的整数 decisecond 表示（调用方保证 s 在网格上）。
fn deciseconds(t: f64) -> i64 {
    (t / SIM_DT).round() as i64
}

/// 段推进后的下一个 `s`：网格边界吸附到十进制精确值；终场截段保留 `dur` 真值。
fn advance_segment_clock(next: f64, dur: f64) -> f64 {
    if (next - dur).abs() <= 1e-9 {
        dur
    } else {
        deciseconds(next) as f64 / 10.0
    }
}

/// 严格大于 `s` 的下一个名义 beat 边界 `B = {0.5 + 0.2k}`（秒）。
fn next_beat_boundary_after(s: f64) -> f64 {
    let ds = deciseconds(s);
    let k = (ds - 5).div_euclid(2) + 1;
    (5 + 2 * k) as f64 / 10.0
}

/// 严格大于 `s` 的下一个 decision 边界 `D = {0.5 + 0.5m}`（秒）。
fn next_decision_boundary_after(s: f64) -> f64 {
    let ds = deciseconds(s);
    let k = (ds - 5).div_euclid(5) + 1;
    (5 + 5 * k) as f64 / 10.0
}

/// 开放比赛段长：`min(下一个 B, 下一个 D, dur) - s`，非终场段 ∈ {0.1, 0.2}。
fn open_play_segment_dt(s: f64, dur: f64) -> f64 {
    let next_beat = next_beat_boundary_after(s);
    let next_decision = next_decision_boundary_after(s);
    let end = motion::next_boundary(s, dur, next_beat, next_decision, f64::INFINITY);
    let dt = end - s;
    // 网格段用十进制精确值（0.2 而非 0.19999999999999996），与 design D2.3 的
    // `dt ∈ {0.1,0.2}` 及 beat JSON `{:.3}` 一致；终场非网格短段保留真实差值。
    let ds = dt / SIM_DT;
    if (ds - ds.round()).abs() <= 1e-9 {
        ds.round() * SIM_DT
    } else {
        dt
    }
}

/// C1a S3c：高亮 finalize 落点 = 第一个 ≥ `t_end` 的 0.1s 网格（design D2.3/D5.4）。
fn highlight_finalize_grid(h: &Highlight) -> f64 {
    motion::grid_ceil(h.t_end)
}

/// C1a S3c：非开放连续状态的段长：`min(下一个 B, 下一个 D, 下一个 E, dur) - s`。
///
/// `E` 当前只有高亮 finalize 网格（第一个 ≥ `t_end` 的 0.1s 步）。重开交付/松散球拾取
/// 仍只在 decision 网格发生（RNG 只在那时消耗），因此不进入 `E`。
fn continuous_segment_dt(st: &MatchState, s: f64, dur: f64) -> f64 {
    let mut next_event = f64::INFINITY;
    if let Some(h) = &st.highlight {
        let grid = highlight_finalize_grid(h);
        if grid > s + 1e-9 {
            next_event = grid;
        }
    }
    let next_beat = next_beat_boundary_after(s);
    let next_decision = next_decision_boundary_after(s);
    let end = motion::next_boundary(s, dur, next_beat, next_decision, next_event);
    let dt = end - s;
    let ds = dt / SIM_DT;
    if (ds - ds.round()).abs() <= 1e-9 {
        ds.round() * SIM_DT
    } else {
        dt
    }
}

/// 测试开关：抑制开放比赛 beat 发射（仍做同样子步积分）——`rng_unchanged_by_extra_beats` 用。
#[cfg(all(test))]
fn open_play_beats_suppressed(st: &MatchState) -> bool {
    st.suppress_open_play_beats
}
#[cfg(not(test))]
fn open_play_beats_suppressed(_st: &MatchState) -> bool {
    false
}

/// 开放比赛 decision 的**目标规划相**：与 legacy `emit_beat_with_main` 的 RNG 消费顺序
/// 逐位一致（先 carrier 规划，再球位，再 mover 目标），但**不移动位置、不发 beat**。
///
/// - `plan_carrier_target` 消费与旧 `carrier_move` 相同的 RNG（roll + 至多两次抖动）；
/// - `plan_mover_targets` 零 RNG，读 planner 入口的球位（legacy 用 carrier 本拍终点）；
/// - 临时球位在返回前恢复：P16 快照必须记录**段边界**球位，而不是规划终点。
fn plan_open_play_targets(st: &mut MatchState, rng: &mut SeededRng, t: f64) {
    let ct = plan_carrier_target(st, rng);
    let max_step_m = CARRIER_SPEED_MS * DECISION_DT;
    let d = motion::metric::distance_m(ct.from, ct.target);
    let end_m = if d > max_step_m {
        motion::metric::move_toward_m(ct.from, ct.target, max_step_m)
    } else {
        ct.target
    };
    let saved_ball = (st.ball_pos, st.ball_m, st.ball_motion);
    set_ball_pos_norm(st, motion::metric::m_to_norm(end_m));
    let _ = plan_mover_targets(st, rng, t, &[ct.subject]);
    st.ball_pos = saved_ball.0;
    st.ball_m = saved_ball.1;
    st.ball_motion = saved_ball.2;
}

// ==== C1a S4：高亮参与者 live lookahead（纯输入闭包 + 零 RNG 刷新） ====

/// H3 settle 锚点—网格差上限（D5.4 的 0.05m 界只对 settle 成立）。
const HIGHLIGHT_SETTLE_TOL_M: f64 = 0.05;

/// C1a S5b：高亮事件类别（修复/拒绝计数的逐事件分母索引）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)] // S5b.1 行为切片使用
enum HighlightKind {
    Pass = 0,
    Tackle = 1,
    Shot = 2,
    /// S5b-a：restart 计划排除（不在本切片；发球不做 S5b 可达性修复/拒绝），该索引仅保留
    /// 供 probe 数组布局/报告占位；restart 不纳入 S5b-a 的 repair/reject 比率分母
    /// （report-only waiver；比率守卫属 S5b.1 计划，本切片未实现，见
    /// `notes/c1a-implementation-plan.md` §6.12）。
    Restart = 3,
}

#[allow(dead_code)] // S5b.1 行为切片使用
impl HighlightKind {
    fn code(self) -> usize {
        self as usize
    }
}

/// S5b：修复档位（确定性顺序：延长 T → 移动落点 → 失败）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)] // S5b.1 行为切片使用
enum HighlightRepair {
    /// 原计划已可达，无需修复。
    None,
    /// 档 ①：延长时限后可达（落点未动）。
    ExtendT,
    /// 档 ②：延长仍不可行后，沿原方向把落点/扑救点/接触点移入可达集。
    MoveEnd,
    /// 两档都失败：`highlight_infeasible`，不得发射。
    Infeasible,
}

/// S5b：记一次高亮候选（分母）。每个 emit 入口恰调一次。
#[allow(dead_code)] // S5b.1 行为切片使用
fn note_highlight_candidate(st: &mut MatchState, kind: HighlightKind) {
    st.motion_probe.highlight_candidates[kind.code()] += 1;
}

/// S5b：`first_highlight_reject` 的原因码：0 = infeasible（S5b.1 再扩展逐原因码）。
const HIGHLIGHT_REJECT_REASON_INFEASIBLE: u8 = 0;

/// S5b：记修复结果（分子/明细）。
///
/// **调用方契约**：每个候选只调用本函数一次（attempt 只计一次）；本函数不做去重。
#[allow(dead_code)] // S5b.1 行为切片使用
fn note_highlight_repair(
    st: &mut MatchState,
    kind: HighlightKind,
    repair: HighlightRepair,
    t: f64,
    extended: bool,
    moved: bool,
) {
    let k = kind.code();
    match repair {
        HighlightRepair::None => {}
        HighlightRepair::ExtendT | HighlightRepair::MoveEnd => {
            st.motion_probe.highlight_repair_attempts[k] += 1;
            if extended {
                st.motion_probe.highlight_repair_extended_t[k] += 1;
            }
            if moved {
                st.motion_probe.highlight_repair_moved_end[k] += 1;
            }
        }
        HighlightRepair::Infeasible => {
            st.motion_probe.highlight_repair_attempts[k] += 1;
            if extended {
                st.motion_probe.highlight_repair_extended_t[k] += 1;
            }
            if moved {
                st.motion_probe.highlight_repair_moved_end[k] += 1;
            }
            st.motion_probe.highlight_rejections[k] += 1;
            if st.motion_probe.first_highlight_reject.is_none() {
                st.motion_probe.first_highlight_reject =
                    Some((t, kind.code() as u8, HIGHLIGHT_REJECT_REASON_INFEASIBLE));
            }
        }
    }
}

/// S5b：`reachable()` 的参与者入口（D5.4：真实 T、精确到达半径、settle/impact 两分）。
///
/// 高亮入口是 D2.3 的合法状态交接：scheduler 在 `state_changed` 时把全体速度清零再做一次
/// 入场分离（≤`A_MAX·SIM_DT²`）。故可达性检查从 `st.pos_m` 零速起步，与实跑同起点。
///
/// **heading 是 best-case relaxation**：`motion::reachable` 在零速时把朝向设为面向终点
/// （没有历史 heading 的输入）。对照 `predict_participant_end`：后者保留
/// `st.motion[id].heading`（实际朝向），故同一目标在两者下可能得到不同预测。
#[allow(dead_code)] // S5b.1 行为切片使用
fn participant_end_reachable(
    st: &MatchState,
    id: i32,
    end_norm: (f64, f64),
    dur: f64,
    mode: MotionMode,
    arrive: ArriveMode,
) -> bool {
    if id < 0 || id as usize >= 22 || st.sent_off[id as usize] {
        return true;
    }
    let start = st.pos_m[id as usize];
    let end = motion::metric::norm_to_m(end_norm.0, end_norm.1);
    let dur = dur.max(0.0);
    let out = motion::reachable(start, (0.0, 0.0), end, dur, mode, arrive);
    if out.reachable {
        return true;
    }
    // Impact 的写出端点是**穿过的落点/锚点**，不是「刹停点」：`reachable(end)` 的到达
    // 制动律（v_des = sqrt(2·a·(d−R))）会在远点 + 短 T 时低估可达性。S5b-a probe 的
    // 到达律/追远点对照读数见
    // `openspec/changes/p1-motion-integration/notes/s5b-a-probe.md` §3
    // （本仓内不可自证，probe 未落盘）。故 impact 另接受「同一积分器朝该方向追远目标、
    // T 内可推进到 ≥ 端点距离 − REACH_TOL_M」的穿行判据。
    if arrive == ArriveMode::Settle {
        return false;
    }
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    let dist = dx.hypot(dy);
    if dist <= motion::REACH_TOL_M {
        return true;
    }
    let dir = (dx / dist, dy / dist);
    let far = (start.0 + dir.0 * (dist + 10.0), start.1 + dir.1 * (dist + 10.0));
    let far_out = motion::reachable(start, (0.0, 0.0), far, dur, mode, ArriveMode::Impact);
    let progressed = (far_out.end_state.pos_m.0 - start.0) * dir.0
        + (far_out.end_state.pos_m.1 - start.1) * dir.1;
    progressed + motion::REACH_TOL_M >= dist
        && far_out.end_speed <= mode.speed_cap() + 1e-9
}

/// S5b：impact 末速上限 `v_end ≤ REACH_TOL_M / dt_rem`（`dt_rem=P_end−t_end>0`；
/// `dt_rem=0` 无额外限制）。`P_end` 用与 finalize 相同的 decisecond 网格。
#[allow(dead_code)] // S5b.1 行为切片使用
fn impact_end_speed_cap_ok(t_end: f64, v_end: f64) -> bool {
    let dt_rem = (motion::grid_ceil(t_end) - t_end).max(0.0);
    if dt_rem <= 1e-9 {
        return true;
    }
    v_end <= motion::REACH_TOL_M / dt_rem + 1e-9
}

/// S5b：写出端点的**失败分类**（发射前对账）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)] // S5b.1 行为切片使用
enum EndpointFail {
    /// 写出端点全部合规。
    None,
    /// 只有 impact 末速超过 `REACH_TOL_M/dt_rem`（位置可达、settle 合规）。这是
    /// **finalize 网格对齐**问题（延长到 0.1s 网格即消失），不改变参与者可达性。
    ImpactCapOnly,
    /// 位置不可达 / settle 末速超限：真正的可达性修复。
    Reachability,
}

/// S5b：发射前的「写出的端点」对账（真实 T + 到达语义）。
///
/// 端点 = 前视锚点（事件字段写的就是它；D5.4「最终计划点」）。任一参与者按真实 `T`
/// 不可达 / settle 末速超限 / impact 末速超 `REACH_TOL_M/dt_rem` ⇒ 需要修复。
#[allow(dead_code)] // S5b.1 行为切片使用
fn written_endpoints_fail(
    st: &MatchState,
    intent: &HighlightIntent,
    ends: &ParticipantEnds,
    t_end: f64,
) -> EndpointFail {
    let dur = (t_end - intent.t_start).max(0.0);
    let mut cap_only = true;
    let mut failed = false;
    for (idx, plan) in intent.plans.iter().enumerate() {
        let anchor = ends.anchor(plan.id).unwrap_or(plan.target);
        // 位置可达（真实 T，不用 ceil；参与者 PRECISION 半径）。
        if !participant_end_reachable(st, plan.id, anchor, dur, plan.mode, plan.arrive) {
            failed = true;
            cap_only = false;
            continue;
        }
        let v_end = ends.v_end.get(idx).copied().unwrap_or(0.0);
        match plan.arrive {
            ArriveMode::Settle => {
                if v_end > motion::REACH_SPEED_TOL + 1e-9 {
                    failed = true;
                    cap_only = false;
                }
            }
            ArriveMode::Impact => {
                // `mode_cap` 只约束期望速度 `v_des`；分离修正可在 `A_MAX·dt` 预算内把
                // 提交速度推过 cap（S5b-a probe 读数见
                // `openspec/changes/p1-motion-integration/notes/s5b-a-probe.md` §3；
                // 本仓内不可自证，probe 未落盘）。S4 finalize 也只对
                // `REACH_TOL_M/dt_rem` 设界，不设 mode_cap 硬界——这里与 finalize 同口径。
                if !impact_end_speed_cap_ok(t_end, v_end) {
                    failed = true;
                }
            }
        }
    }
    if !failed {
        EndpointFail::None
    } else if cap_only {
        EndpointFail::ImpactCapOnly
    } else {
        EndpointFail::Reachability
    }
}

#[allow(dead_code)] // S5b.1 行为切片使用
fn written_endpoints_ok(
    st: &MatchState,
    intent: &HighlightIntent,
    ends: &ParticipantEnds,
    t_end: f64,
) -> bool {
    written_endpoints_fail(st, intent, ends, t_end) == EndpointFail::None
}

/// S5b：从米制点沿方向外推并钳到场地 `[0,105]×[0,68]`；主方向越界时退回指向场心。
///
/// **best-effort**：先朝场心 offset，场地钳制可能缩短实际外移距离。调用方必须用最终
/// gap（`tackle_anchor_gap`）验证，不能把 `dist` 当成间距保证。
#[allow(dead_code)] // S5b.1 行为切片使用
fn offset_in_pitch_m(from_m: (f64, f64), dir: (f64, f64), dist: f64) -> (f64, f64) {
    let in_pitch = |p: (f64, f64)| {
        p.0 >= 0.0 && p.0 <= PITCH_LENGTH_M && p.1 >= 0.0 && p.1 <= PITCH_WIDTH_M
    };
    let cand = (from_m.0 + dir.0 * dist, from_m.1 + dir.1 * dist);
    if in_pitch(cand) {
        return cand;
    }
    let center = (PITCH_LENGTH_M * 0.5, PITCH_WIDTH_M * 0.5);
    let (dx, dy) = (center.0 - from_m.0, center.1 - from_m.1);
    let len = dx.hypot(dy);
    let (cdx, cdy) = if len < 1e-9 { (0.0, 1.0) } else { (dx / len, dy / len) };
    let cand2 = (from_m.0 + cdx * dist, from_m.1 + cdy * dist);
    let out = (
        cand2.0.clamp(0.0, PITCH_LENGTH_M),
        cand2.1.clamp(0.0, PITCH_WIDTH_M),
    );
    // 仅 debug 校验：钳制后的落点必须仍在场内（release 行为不变）。
    debug_assert!(
        in_pitch(out),
        "offset_in_pitch_m 返回点必须落在场内（best-effort 钳制失败）"
    );
    out
}

/// S5b：tackle 修复的双方计划目标（归一化）。
///
/// 修复档 ② 沿**双方各自的原运动方向**外移（它们迎面而来 ⇒ 天然反向）：防守者沿
/// 「起点→接触点」方向继续，被抢者沿相反方向继续。这样不需要 U 形掉头（高亮入口零速
/// 且保留 heading；掉头/回撤的 probe 读数见
/// `openspec/changes/p1-motion-integration/notes/s5b-a-probe.md` §3——本仓内不可自证，
/// probe 未落盘）。返回 `(subject_target=防守者, carrier_target=被抢者)`；
/// 米制外移距离 `dist_m` 是每侧从接触点外移的候选距离（见
/// `TACKLE_SETTLE_REPAIR_OFFSET_M`），最终端点间距由 `tackle_anchor_gap` 验证。
#[allow(dead_code)] // S5b.1 行为切片使用
fn tackle_repair_targets(
    contact_norm: (f64, f64),
    def_start_norm: (f64, f64),
    dist_m: f64,
) -> ((f64, f64), (f64, f64)) {
    let contact_m = motion::metric::norm_to_m(contact_norm.0, contact_norm.1);
    let def_start_m = motion::metric::norm_to_m(def_start_norm.0, def_start_norm.1);
    let (dx, dy) = (contact_m.0 - def_start_m.0, contact_m.1 - def_start_m.1);
    let len = dx.hypot(dy);
    let dir = if len < 1e-9 {
        // 退化（同点）：沿 x 轴（确定性）。
        (1.0, 0.0)
    } else {
        (dx / len, dy / len)
    };
    let subject_m = offset_in_pitch_m(contact_m, dir, dist_m);
    let carrier_m = offset_in_pitch_m(contact_m, (-dir.0, -dir.1), dist_m);
    (
        motion::metric::m_to_norm(subject_m),
        motion::metric::m_to_norm(carrier_m),
    )
}

/// S5b：tackle 修复候选方案（按顺序尝试；确定性、零 RNG）。
///
/// - 0 = 沿接触轴反向（双方各自朝对方原方向继续 → 对穿后分开）；
/// - 1 = 沿**各自当前朝向**前推（零速入场后无需掉头，覆盖最大）；
/// - 2 = 仅防守者沿自身朝向前推、被抢者目标=接触点（追身抢断的常见几何）；
/// - 3 = 仅被抢者沿自身朝向前推、防守者目标=起点。
///
/// 高亮入口会清速度但保留 heading；方案 1–3 正是利用这一点避免 180° 掉头（掉头/净位移
/// 的 probe 读数见 `openspec/changes/p1-motion-integration/notes/s5b-a-probe.md` §3；
/// 本仓内不可自证，probe 未落盘）。
#[allow(dead_code)] // S5b.1 行为切片使用
fn tackle_scheme_targets(
    st: &MatchState,
    subject_id: i32,
    carrier_id: i32,
    contact_norm: (f64, f64),
    def_start_norm: (f64, f64),
    dist_m: f64,
    scheme: u8,
) -> ((f64, f64), (f64, f64)) {
    let heading_target = |id: i32, dist: f64| -> (f64, f64) {
        if id < 0 || id as usize >= 22 {
            return contact_norm;
        }
        let p = st.motion[id as usize].pos_m;
        let h = st.motion[id as usize].heading;
        let t = offset_in_pitch_m(p, (h.cos(), h.sin()), dist);
        motion::metric::m_to_norm(t)
    };
    match scheme {
        0 => tackle_repair_targets(contact_norm, def_start_norm, dist_m),
        1 => (
            heading_target(subject_id, dist_m),
            heading_target(carrier_id, dist_m),
        ),
        2 => (heading_target(subject_id, dist_m), contact_norm),
        3 => (def_start_norm, heading_target(carrier_id, dist_m)),
        _ => unreachable!("tackle_scheme_targets 只定义 scheme 0–3"),
    }
}

/// S5b：单参与者端点预测（零速入场、同一 `step_motion`、无分离/刷新；用于廉价筛选
/// 修复候选方案，最终仍由完整 `live_lookahead` 验证）。
///
/// **heading 保留实际值**：从 `st.motion[id].heading` 起步。对照
/// `participant_end_reachable`：`motion::reachable` 在零速时把朝向设为面向终点
/// （best-case relaxation）。两者都零 RNG、确定性。
#[allow(dead_code)] // S5b.1 行为切片使用
fn predict_participant_end(
    st: &MatchState,
    id: i32,
    target_norm: (f64, f64),
    dur: f64,
    mode: MotionMode,
) -> (f64, f64) {
    if id < 0 || id as usize >= 22 {
        return target_norm;
    }
    let mut state = st.motion[id as usize];
    state.vel_mps = (0.0, 0.0);
    state.mode = mode;
    let target = motion::metric::norm_to_m(target_norm.0, target_norm.1);
    let full = (dur / motion::SIM_DT).floor() as usize;
    let rem = dur - full as f64 * motion::SIM_DT;
    for _ in 0..full {
        state = motion::step_motion(&state, target, motion::SIM_DT, true).state;
    }
    if rem > 1e-9 {
        state = motion::step_motion(&state, target, rem, true).state;
    }
    motion::metric::m_to_norm(state.pos_m)
}

/// S5b：tackle 端点间距（归一化，与守护测试同源）。
#[allow(dead_code)] // S5b.1 行为切片使用
fn tackle_anchor_gap(plans: &[ParticipantPlan], ends: &ParticipantEnds) -> Option<f64> {
    if plans.len() < 2 {
        return None;
    }
    let a = ends.anchor(plans[0].id)?;
    let b = ends.anchor(plans[1].id)?;
    Some(dist_norm(a, b))
}


/// S5b-a：事件已 push 的 pass 直调分支（出界 pass）的对账：**不改事件/比赛状态，
/// 只写 `motion_probe`**（只计数，不回滚事件）。
#[allow(dead_code)] // S5b.1 行为切片使用
fn check_only_highlight(
    st: &mut MatchState,
    intent: &HighlightIntent,
    ends: &ParticipantEnds,
    t_end: f64,
    kind: HighlightKind,
) {
    note_highlight_candidate(st, kind);
    if !written_endpoints_ok(st, intent, ends, t_end) {
        note_highlight_repair(
            st,
            kind,
            HighlightRepair::Infeasible,
            intent.t_start,
            false,
            false,
        );
    }
}


/// S5b：shot 门将计划目标 = 球路径上与门将**按时间**可达集的最早交点（D5.4 表）。
///
/// 固定 64 段扫描 + 20 次二分（零 RNG、确定性；S6 写 `save_t` 时用 1ms 网格 + 20 次二分，
/// 见 `notes/c1a-implementation-plan.md` §6.13；本切片的计划目标不需要微秒级精度，
/// 只用于高亮/movers）。返回 `(point_at(u), u)`：交点（归一化）在前，球路径参数在后。
#[allow(dead_code)] // S5b.1 行为切片使用
fn shot_keeper_reachable_point(
    st: &MatchState,
    gk_id: i32,
    shooter_norm: (f64, f64),
    aim_norm: (f64, f64),
    flight: f64,
) -> Option<((f64, f64), f64)> {
    if flight <= 1e-9 || gk_id < 0 || gk_id as usize >= 22 {
        return None;
    }
    let point_at = |u: f64| {
        (
            shooter_norm.0 + (aim_norm.0 - shooter_norm.0) * u,
            shooter_norm.1 + (aim_norm.1 - shooter_norm.1) * u,
        )
    };
    let ok_at = |u: f64| {
        let d = flight * u;
        if d <= 1e-6 {
            return false;
        }
        participant_end_reachable(
            st,
            gk_id,
            point_at(u),
            d,
            MotionMode::Keeper,
            ArriveMode::Impact,
        )
    };
    const SCAN: usize = 64;
    let mut prev_u = 0.0;
    let mut found: Option<f64> = None;
    for i in 1..=SCAN {
        let u = i as f64 / SCAN as f64;
        if ok_at(u) {
            // 二分 [prev_u, u]：找最早可达点。
            let mut lo = prev_u;
            let mut hi = u;
            for _ in 0..20 {
                let mid = 0.5 * (lo + hi);
                if ok_at(mid) {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            found = Some(hi);
            break;
        }
        prev_u = u;
    }
    found.map(|u| (point_at(u), u))
}



/// S4：高亮参与者的**规划目标**（归一化协议点）+ 模式 + 到达语义。
///
/// 目标在 `[t_start, t_end]` 内按 decision 边界重新钉住（`refresh_highlight_targets_at_decision`）；
/// 事件字段/锚点是**积分结果**，不是这个目标。
#[derive(Clone, Copy)]
struct ParticipantPlan {
    id: i32,
    target: (f64, f64),
    mode: MotionMode,
    arrive: ArriveMode,
}

/// S4：一次高亮前视的声明输入。只含纯输入闭包（见 `lookahead_shadow`），
/// 不含 `action_opportunity` / RNG / 事件队列。
struct HighlightIntent {
    t_start: f64,
    plans: Vec<ParticipantPlan>,
    /// 高亮期队形目标用的球位（规划落点；与 `Highlight::ball_end` 同值）。
    ball_end: (f64, f64),
    /// 前视内部构造 shadow highlight 用（`plan_mover_targets` 读 GoalKick 预判）。
    outcome: HighlightOutcome,
}

/// S4：前视结果（真实 `t_end` 的连续值）。
struct ParticipantEnds {
    t_end: f64,
    /// 与 `HighlightIntent::plans` 同序的锚点（归一化）。
    anchors: Vec<(i32, (f64, f64))>,
    /// 与 `anchors` 同序的末速度（m/s）。
    v_end: Vec<f64>,
    /// 全部 22 人在 `t_end` 的归一化位置（测试/对账用）。
    pos: [(f64, f64); 22],
    /// 队形目标用的球位（规划落点）。
    ball_end: (f64, f64),
    /// 前视期间出现 `constraint_infeasible` 或速度带无法收敛（占位，S5b 修复）。
    infeasible: bool,
}

impl ParticipantEnds {
    fn anchor(&self, id: i32) -> Option<(f64, f64)> {
        self.anchors.iter().find(|(pid, _)| *pid == id).map(|(_, p)| *p)
    }
}

impl Highlight {
    /// S4：用前视结果构造真实高亮（锚点=积分结果；规划目标=钉住值）。
    fn from_ends(
        intent: &HighlightIntent,
        ends: &ParticipantEnds,
        outcome: HighlightOutcome,
        obs_event: Option<usize>,
    ) -> Self {
        Highlight {
            t_start: intent.t_start,
            t_end: ends.t_end,
            participants: ends.anchors.clone(),
            plan_targets: intent.plans.iter().map(|p| (p.id, p.target)).collect(),
            plan_modes: intent.plans.iter().map(|p| (p.mode, p.arrive)).collect(),
            plan_v_end: ends.v_end.clone(),
            ball_end: intent.ball_end,
            outcome,
            obs_event,
        }
    }
}

/// S4：声明纯输入闭包的 shadow 拷贝。**不复制** `action_opportunity` / 观察计数 /
/// `last_pass_pair` / 比分等非闭包字段；RNG 与事件队列不在 `MatchState` 内，前视函数也
/// 不接收它们。
fn lookahead_shadow(st: &MatchState, hl: Highlight) -> MatchState {
    let lineup: Vec<LineupPlayer> = (0..22)
        .map(|i| LineupPlayer {
            id: i as i32,
            x: st.lineup[i].0,
            y: st.lineup[i].1,
        })
        .collect();
    let mut shadow = MatchState::new(&lineup);
    shadow.pos = st.pos;
    shadow.pos_m = st.pos_m;
    shadow.motion = st.motion;
    shadow.ball_pos = st.ball_pos;
    shadow.ball_m = st.ball_m;
    shadow.ball_motion = st.ball_motion;
    shadow.possession = st.possession;
    shadow.carrier = st.carrier;
    shadow.carrier_from = st.carrier_from;
    shadow.transition = st.transition;
    shadow.loose = st.loose.clone();
    shadow.dead_ball = st.dead_ball.clone();
    shadow.restart_prep = st.restart_prep.clone();
    shadow.tackle_cooldown = st.tackle_cooldown;
    shadow.last_contact_pair = st.last_contact_pair;
    shadow.contact_age_ticks = st.contact_age_ticks;
    shadow.foul_cooldown_ticks = st.foul_cooldown_ticks;
    shadow.shot_cooldown_ticks = st.shot_cooldown_ticks;
    shadow.pressure_state_ticks = st.pressure_state_ticks;
    shadow.targets = st.targets;
    shadow.target_action = st.target_action;
    shadow.target_mode = st.target_mode;
    shadow.sent_off = st.sent_off;
    shadow.ticks_since_meaningful_action = st.ticks_since_meaningful_action;
    shadow.highlight = Some(hl);
    shadow.segment_mode = true;
    shadow
}

/// S4：高亮期 decision 边界的**零 RNG 目标/模式刷新**（design D2.2 G2-Q6）。
///
/// 只改 `targets/target_action/target_mode` 与队形目标用的球位；**不读**
/// `action_opportunity`、不掷骰、不发事件。参与者钉在 `plan_targets`；其余球员按
/// `plan_mover_targets` 的当前状态重算队形/角色目标（不冻结全体目标）。
fn refresh_highlight_targets_at_decision(st: &mut MatchState) {
    let (plan_targets, plan_modes, ball_end) = match st.highlight.as_ref() {
        Some(h) => (h.plan_targets.clone(), h.plan_modes.clone(), h.ball_end),
        None => return,
    };
    reset_targets(st);
    set_ball_pos_norm(st, ball_end);
    let participant_ids: Vec<i32> = plan_targets.iter().map(|(id, _)| *id).collect();
    // 零 RNG：`plan_mover_targets` 不消费 RNG（传 scratch 只是签名需要）。
    let mut scratch = SeededRng::new(0);
    let _ = plan_mover_targets(st, &mut scratch, 0.0, &participant_ids);
    for (idx, (id, target)) in plan_targets.iter().enumerate() {
        if *id < 0 || (*id as usize) >= 22 || st.sent_off[*id as usize] {
            continue;
        }
        let mode = plan_modes
            .get(idx)
            .map(|(m, _)| *m)
            .unwrap_or(MotionMode::Run);
        st.targets[*id as usize] = Some(Target {
            pos_m: motion::metric::norm_to_m(target.0, target.1),
        });
        st.target_action[*id as usize] = match mode {
            MotionMode::Chase => ActionKind::Chase,
            MotionMode::Keeper => ActionKind::KeeperReturn,
            _ => ActionKind::Run,
        };
        st.target_mode[*id as usize] = mode;
    }
    for id in 0..22usize {
        if st.sent_off[id] || st.targets[id].is_some() {
            continue;
        }
        st.targets[id] = Some(Target {
            pos_m: st.motion[id].pos_m,
        });
        st.target_action[id] = ActionKind::Run;
        st.target_mode[id] = MotionMode::Run;
    }
}

/// S4：复刻 `tick_inner` 在 decision 边界的**零 RNG 状态衰减**（高亮分支不掷骰、不发事件）。
///
/// `ticks_since_meaningful_action` 的 +1 在 `scheduler_advance` 顶部；冷却/transition 的
/// 衰减在 `tick_inner` 顶部。前视必须在每个内部 D 复刻它们，否则长高亮会看到与实跑不同的
/// 队形目标（尤其 `transition` 过期会改 close_down 指派）。
fn lookahead_decision_tick(st: &mut MatchState) {
    st.ticks_since_meaningful_action = st.ticks_since_meaningful_action.saturating_add(1);
    st.shot_cooldown_ticks = st.shot_cooldown_ticks.saturating_sub(1);
    for c in st.tackle_cooldown.iter_mut() {
        *c = c.saturating_sub(1);
    }
    if st.last_contact_pair.is_some() {
        st.contact_age_ticks = st.contact_age_ticks.saturating_add(1);
    }
    st.foul_cooldown_ticks = st.foul_cooldown_ticks.saturating_sub(1);
    st.pressure_state_ticks = st.pressure_state_ticks.saturating_sub(1);
    if let Some(tr) = &mut st.transition {
        if tr.ticks_left <= 1 {
            st.transition = None;
        } else {
            tr.ticks_left -= 1;
        }
    }
}

/// S4：前视实现。`refresh_at_decisions=false` 仅测试构建用（H2 变异：冻结目标）。
fn live_lookahead_impl(
    st: &MatchState,
    intent: &HighlightIntent,
    t_end: f64,
    refresh_at_decisions: bool,
) -> ParticipantEnds {
    let plan_targets: Vec<(i32, (f64, f64))> =
        intent.plans.iter().map(|p| (p.id, p.target)).collect();
    let plan_modes: Vec<(MotionMode, ArriveMode)> =
        intent.plans.iter().map(|p| (p.mode, p.arrive)).collect();
    let hl = Highlight {
        t_start: intent.t_start,
        t_end,
        participants: plan_targets.clone(),
        plan_targets,
        plan_modes,
        plan_v_end: vec![0.0; intent.plans.len()],
        ball_end: intent.ball_end,
        outcome: intent.outcome.clone(),
        obs_event: None,
    };
    let mut shadow = lookahead_shadow(st, hl);
    let active: [bool; 22] = std::array::from_fn(|i| !shadow.sent_off[i]);
    let mut precision = [false; 22];
    for p in &intent.plans {
        if p.id >= 0 && (p.id as usize) < 22 {
            precision[p.id as usize] = true;
        }
    }
    let mut infeasible = false;

    // 高亮入口：与 scheduler 的 `state_changed` 交接完全一致——先按刷新后的目标做一次
    // `A_MAX·SIM_DT` 入场清理，再从零速起步（design D2.3 合法断点）。
    refresh_highlight_targets_at_decision(&mut shadow);
    for id in 0..22usize {
        if active[id] {
            shadow.motion[id].vel_mps = (0.0, 0.0);
        }
    }
    let entry = motion::project_entry_separation(
        &mut shadow.motion,
        &shadow.targets,
        &active,
        motion::SIM_DT,
    );
    if entry.constraint_infeasible_count > 0 {
        infeasible = true;
    }
    for id in 0..22usize {
        if active[id] {
            shadow.motion[id].vel_mps = (0.0, 0.0);
            shadow.pos_m[id] = shadow.motion[id].pos_m;
            shadow.pos[id] = motion::metric::m_to_norm(shadow.motion[id].pos_m);
        }
    }

    let mut t = intent.t_start;
    let mut guard = 0usize;
    while t < t_end - 1e-12 && guard < 4096 {
        guard += 1;
        let next_d = next_decision_boundary_after(t);
        let seg_end = if next_d < t_end - 1e-12 { next_d } else { t_end };
        let dt = seg_end - t;
        if dt <= 1e-12 {
            break;
        }
        for id in 0..22usize {
            shadow.motion[id].mode = shadow.target_mode[id];
        }
        let rep = motion::integrate_substeps_masked_ex(
            &mut shadow.motion,
            dt,
            &shadow.targets,
            &active,
            &precision,
            6,
            true,
        );
        if rep.constraint_infeasible_count > 0 {
            infeasible = true;
        }
        for id in 0..22usize {
            shadow.pos_m[id] = shadow.motion[id].pos_m;
            shadow.pos[id] = motion::metric::m_to_norm(shadow.motion[id].pos_m);
        }
        t = seg_end;
        if t >= t_end - 1e-12 {
            break;
        }
        lookahead_decision_tick(&mut shadow);
        if refresh_at_decisions {
            refresh_highlight_targets_at_decision(&mut shadow);
        }
    }

    let anchors: Vec<(i32, (f64, f64))> = intent
        .plans
        .iter()
        .map(|p| {
            let p_norm = if p.id >= 0 && (p.id as usize) < 22 {
                shadow.pos[p.id as usize]
            } else {
                p.target
            };
            (p.id, p_norm)
        })
        .collect();
    let v_end: Vec<f64> = intent
        .plans
        .iter()
        .map(|p| {
            if p.id >= 0 && (p.id as usize) < 22 {
                shadow.motion[p.id as usize].speed()
            } else {
                0.0
            }
        })
        .collect();
    ParticipantEnds {
        t_end,
        anchors,
        v_end,
        pos: shadow.pos,
        ball_end: intent.ball_end,
        infeasible,
    }
}

/// S4：`live_lookahead(st, intent, t_end) -> ParticipantEnds`（零 RNG）。
///
/// 复制声明的纯输入闭包（见 `lookahead_shadow`），在每个 decision 边界调用同一个
/// `refresh_highlight_targets_at_decision`，用同一 `step_motion` + 三层分离积分到**真实
/// `t_end`**（可非 0.1 网格）。返回参与者/球路端点。
fn live_lookahead(st: &MatchState, intent: &HighlightIntent, t_end: f64) -> ParticipantEnds {
    live_lookahead_impl(st, intent, t_end, true)
}

/// S4 测试用：与 `live_lookahead` 相同，但**省略** decision 边界刷新（H2 变异）。
#[cfg(all(test))]
fn live_lookahead_frozen_targets(
    st: &MatchState,
    intent: &HighlightIntent,
    t_end: f64,
) -> ParticipantEnds {
    live_lookahead_impl(st, intent, t_end, false)
}

/// S4：pass 终点—速度带守卫。`dist(origin, anchor)/tau` 必须落在
/// `[PASS_SPEED_MIN, PASS_SPEED_MAX)`；飞行时长 `tau` 按真实锚点距离确定性调整
/// （延长/缩短都保持 `tau ≥` 原填拍值或由 d 决定，守 L2 填拍不变量）。
///
/// 最多 12 次定点迭代；仍不收敛时走稳定兜底：接球者规划目标 = 其 t_start 位置
/// （球飞向原地等待的接球者），再按 `d/24.5` 定 `tau`。仍不收敛置 `infeasible`
/// （S4 占位；S5b 走完整修复顺序）。
fn plan_pass_with_speed_band(
    st: &MatchState,
    intent: &mut HighlightIntent,
    t_end: f64,
    origin: (f64, f64),
    receiver: i32,
) -> ParticipantEnds {
    let t_start = intent.t_start;
    let Some(idx) = intent.plans.iter().position(|p| p.id == receiver) else {
        return live_lookahead(st, intent, t_end);
    };
    let mut tau = (t_end - t_start).max(1e-4);
    let v_lo = PASS_SPEED_MIN + 0.1;
    // 序列化 `{:.1}`：≥24.95 会打印成 25.0 → L2 判越界。留 0.5 余量。
    let v_hi = PASS_SPEED_MAX - 0.5;
    let mut ends = live_lookahead(st, intent, t_start + tau);
    let mut ok = false;
    for _ in 0..12 {
        let p = ends
            .anchor(receiver)
            .unwrap_or(intent.plans[idx].target);
        let d = distance_meters(origin, p);
        let v = d / tau.max(1e-9);
        if v >= PASS_SPEED_MIN + 1e-9 && v < PASS_SPEED_MAX - 0.05 {
            ok = true;
            break;
        }
        let new_tau = if v >= PASS_SPEED_MAX - 0.05 {
            (d / v_hi).max(tau)
        } else {
            (d / v_lo).max(1e-4)
        };
        if (new_tau - tau).abs() <= 1e-9 {
            break;
        }
        tau = new_tau;
        ends = live_lookahead(st, intent, t_start + tau);
    }
    if !ok {
        // 稳定兜底：接球者停在 t_start 位置（d 近似常数），按 d/v_hi 定 tau。
        let rx_start = st.pos[receiver as usize];
        intent.plans[idx].target = rx_start;
        intent.ball_end = rx_start;
        for _ in 0..6 {
            let p = live_lookahead(st, intent, t_start + tau)
                .anchor(receiver)
                .unwrap_or(rx_start);
            let d = distance_meters(origin, p);
            let v = d / tau.max(1e-9);
            if v >= PASS_SPEED_MIN + 1e-9 && v < PASS_SPEED_MAX - 0.05 {
                ok = true;
                break;
            }
            let new_tau = if v >= PASS_SPEED_MAX - 0.05 {
                (d / v_hi).max(tau)
            } else {
                (d / v_lo).max(1e-4)
            };
            if (new_tau - tau).abs() <= 1e-9 {
                break;
            }
            tau = new_tau;
        }
        ends = live_lookahead(st, intent, t_start + tau);
        let p = ends.anchor(receiver).unwrap_or(rx_start);
        let d = distance_meters(origin, p);
        let v = d / tau.max(1e-9);
        ok = v >= PASS_SPEED_MIN + 1e-9 && v < PASS_SPEED_MAX - 0.05;
    }
    if !ok {
        ends.infeasible = true;
    }
    ends
}

/// S4：记一次 `highlight_infeasible` 占位计数（只写 probe，不改事件流）。
fn note_highlight_infeasible(st: &mut MatchState, ends: &ParticipantEnds) {
    if ends.infeasible {
        st.motion_probe.highlight_infeasible_count += 1;
    }
}

/// C1a S3c：非开放连续状态的**目标规划**（零 RNG，decision 边界/状态入口调用）。
///
/// 目标在 decision 窗口内固定（D4.3/D4.4）；子步不重算。参与者/追逐者/走位者用显式
/// 米制目标覆盖 `plan_mover_targets` 的排除项：
/// - highlight：参与者 → 事件锚点终点（本切片不进 movers，S4 再进）；
/// - loose：追逐者 → 球位（battle 双追逐者都指球）；
/// - restart_prep：发球者 → 固定点（`MotionMode::Restart` = 8 m/s 上限）；
/// - dead_ball：准备期开球者 → 中圈；庆祝/飞行期开球者无目标（站立）。
fn plan_segment_targets(st: &mut MatchState, rng: &mut SeededRng, t: f64) {
    match segment_state_kind(st) {
        SegmentState::Highlight => {
            // C1a S4：高亮期每个 decision 边界只有**零 RNG 的目标/模式刷新**
            // （design D2.2 G2-Q6）：参与者钉在 `plan_targets`，其余球员按当前状态重算；
            // 前视 `live_lookahead` 在相同 D 边界调用同一个函数。
            let _ = (rng, t);
            refresh_highlight_targets_at_decision(st);
        }
        SegmentState::Loose => {
            reset_targets(st);
            let (chaser, battle) = st
                .loose
                .as_ref()
                .map(|l| (l.chaser, l.battle))
                .unwrap_or((-1, None));
            let mut excluded: Vec<i32> = vec![chaser];
            if let Some((atk, def)) = battle {
                excluded.push(atk);
                excluded.push(def);
            }
            let ball_m = st
                .loose
                .as_ref()
                .map(|l| motion::metric::norm_to_m(l.pos.0, l.pos.1))
                .unwrap_or((PITCH_LENGTH_M * 0.5, PITCH_WIDTH_M * 0.5));
            let _ = plan_mover_targets(st, rng, t, &excluded);
            for id in excluded {
                if id < 0 || id as usize >= 22 || st.sent_off[id as usize] {
                    continue;
                }
                st.targets[id as usize] = Some(Target { pos_m: ball_m });
                st.target_action[id as usize] = ActionKind::Chase;
                st.target_mode[id as usize] = MotionMode::Chase;
            }
        }
        SegmentState::RestartPrep => {
            reset_targets(st);
            let (player, target) = st
                .restart_prep
                .as_ref()
                .map(|r| (r.player, r.stand))
                .unwrap_or((-1, (0.5, 0.5)));
            let _ = plan_mover_targets(st, rng, t, &[player]);
            if player >= 0 && (player as usize) < 22 && !st.sent_off[player as usize] {
                st.targets[player as usize] = Some(Target {
                    pos_m: motion::metric::norm_to_m(target.0, target.1),
                });
                st.target_action[player as usize] = ActionKind::Run;
                st.target_mode[player as usize] = MotionMode::Restart;
            }
        }
        SegmentState::DeadBall => {
            reset_targets(st);
            let (preparing, kicked, kickoff_id) = st
                .dead_ball
                .as_ref()
                .map(|d| (d.preparing, d.kicked, d.kickoff_id))
                .unwrap_or((false, false, -1));
            let _ = plan_mover_targets(st, rng, t, &[kickoff_id]);
            if preparing && !kicked && kickoff_id >= 0 && (kickoff_id as usize) < 22 {
                st.targets[kickoff_id as usize] = Some(Target {
                    pos_m: motion::metric::norm_to_m(0.5, 0.5),
                });
                st.target_action[kickoff_id as usize] = ActionKind::Run;
                st.target_mode[kickoff_id as usize] = MotionMode::Restart;
            }
        }
        SegmentState::OpenPlay | SegmentState::ShotSetup => {}
    }
    // C1a S3c：无目标的活动球员（carrier / 被排除者）不再「速度为 0 的幽灵」——给一个
    // 当前位置的 hold 目标，让同一积分器自然制动并参与同队分离（D5.4 参与者是正常球员）。
    if !matches!(segment_state_kind(st), SegmentState::OpenPlay | SegmentState::ShotSetup) {
        for id in 0..22usize {
            if st.sent_off[id] || st.targets[id].is_some() {
                continue;
            }
            st.targets[id] = Some(Target {
                pos_m: st.motion[id].pos_m,
            });
            st.target_action[id] = ActionKind::Run;
            st.target_mode[id] = MotionMode::Run;
        }
    }
}

/// 「继续带球 / 无事件防守」分支的统一分派：开放比赛 decision 只规划目标，
/// legacy 状态（highlight 内的追球、shot_setup、restart 等）仍走旧移动路径。
fn emit_beat_with_main_or_plan(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
) {
    if st.open_play_target_only {
        plan_open_play_targets(st, rng, t);
    } else {
        emit_beat_with_main(st, rng, events, t);
    }
}

/// C1a S3b：开放比赛段推进（**实际 10Hz scheduler**）。
///
/// 1. 段首：把本拍 targets/mode 交给 motion；进入 controlled 首段时朝向目标重锚。
/// 2. 按段长拆 1–2 个 0.1s 子步，逐子步调 `integrate_substeps_masked`（零 RNG，
///    S5a 的预测/投影硬预算全部生效）；记录 `|Δv_total|` 与投影修正读数。
/// 3. 段末 `project_open_play_motion`：`st.pos/st.ball_pos` 只由 motion 权威投影产生。
/// 4. 生成一条带 `dt` 的 beat（movers 端点 = 段首/段末 `pos_m` 的归一化投影；
///    位移 > `MOVER_EPS_MOVE_M` 才进 movers；controlled 首段即使零位移也发 main）。
fn integrate_open_play_segment(
    st: &mut MatchState,
    events: &mut Vec<Event>,
    s: f64,
    dt: f64,
) {
    let before_pos = st.pos;
    let start_m: [(f64, f64); 22] = std::array::from_fn(|i| st.motion[i].pos_m);

    // 目标在 decision 窗口内固定（D4.3/D4.4）；子步不重算目标。
    for id in 0..22usize {
        st.motion[id].mode = st.target_mode[id];
        if st.open_play_main_anchor_pending {
            if let Some(tg) = st.targets[id] {
                let dx = tg.pos_m.0 - st.motion[id].pos_m.0;
                let dy = tg.pos_m.1 - st.motion[id].pos_m.1;
                if dx.abs() + dy.abs() > 1e-12 {
                    st.motion[id].heading = dy.atan2(dx);
                }
            }
        }
    }

    let active: [bool; 22] = std::array::from_fn(|i| !st.sent_off[i]);
    let mut remaining = dt.max(0.0);
    while remaining > 1e-12 {
        let step = remaining.min(SIM_DT);
        let before_vel: [(f64, f64); 22] = std::array::from_fn(|i| st.motion[i].vel_mps);
        let before_m: [(f64, f64); 22] = std::array::from_fn(|i| st.motion[i].pos_m);
        let rep = motion::integrate_substeps_masked(&mut st.motion, step, &st.targets, &active);

        st.motion_probe.substeps += 1;
        let substep_t = s + (dt - remaining);
        // 交接点的一次性入场清理已在 `anchor_motion_for_open_play` 计入 `entry_*`；
        // 交接后的首段积分与后续段一样，是正常 10Hz 持续约束，必须计入硬门。
        st.motion_probe.projection_triggers += rep.projection_triggers;
        st.motion_probe.constraint_infeasible_count += rep.constraint_infeasible_count;
        st.motion_probe.prediction_extra_rounds += rep.prediction_extra_rounds;
        st.motion_probe.prediction_wall_margin_triggers +=
            rep.prediction_wall_margin_triggers;
        st.motion_probe.prediction_line_directions += rep.prediction_line_directions;
        st.motion_probe.prediction_extra_pair_scans += rep.prediction_extra_pair_scans;
        if st.open_play_entry_segment {
            st.motion_probe.entry_first_segment_projection_triggers += rep.projection_triggers;
            st.motion_probe.entry_first_segment_infeasible_count +=
                rep.constraint_infeasible_count;
        }
        st.motion_probe.boundary_infeasible_count += rep.boundary_infeasible_count;
        if rep.min_wall_separation_margin_m < st.motion_probe.min_wall_separation_margin_m {
            st.motion_probe.min_wall_separation_margin_m = rep.min_wall_separation_margin_m;
        }
        if rep.min_separation_margin_m < st.motion_probe.min_separation_margin_m {
            // 交接上下文在覆盖最小余量时一并快照（只读；用于 S3c 薄余量归因）。
            let entry_first = st.open_play_entry_segment;
            let handoff_t = st.motion_probe.last_open_play_anchor_t;
            let handoff_phase = st.motion_probe.last_non_open_phase;
            st.motion_probe.min_separation_margin_m = rep.min_separation_margin_m;
            st.motion_probe.min_separation_margin_pair = Some((
                rep.min_separation_margin_pair.0 as i32,
                rep.min_separation_margin_pair.1 as i32,
            ));
            st.motion_probe.min_separation_margin_wall_near =
                rep.min_separation_margin_wall_near;
            st.motion_probe.min_separation_margin_t = Some(substep_t);
            st.motion_probe.min_separation_margin_entry_first = entry_first;
            st.motion_probe.min_separation_margin_handoff_t = handoff_t;
            st.motion_probe.min_separation_margin_handoff_phase = handoff_phase;
        }
        if rep.projection_triggers > 0 && st.motion_probe.first_projection_t.is_none() {
            let ex = rep.projection_trigger_examples.first();
            st.motion_probe.first_projection_t = Some(substep_t);
            st.motion_probe.first_projection_pair = ex.map(|x| (x.pair.0 as i32, x.pair.1 as i32));
            st.motion_probe.first_projection_amount_m = ex.map(|x| x.amount_m).unwrap_or(0.0);
            st.motion_probe.first_projection_state = segment_state_code(SegmentState::OpenPlay);
        }
        if rep.constraint_infeasible_count > 0 && st.motion_probe.first_infeasible_t.is_none() {
            let ex = rep.infeasible.first();
            st.motion_probe.first_infeasible_t = Some(substep_t);
            st.motion_probe.first_infeasible_pair = ex.map(|x| (x.pair.0 as i32, x.pair.1 as i32));
            st.motion_probe.first_infeasible_amount_m = ex.map(|x| x.amount_m).unwrap_or(0.0);
        }
        let inf_m = rep
            .infeasible
            .iter()
            .map(|x| x.amount_m)
            .fold(0.0f64, f64::max);
        st.motion_probe.constraint_infeasible_max_m =
            st.motion_probe.constraint_infeasible_max_m.max(inf_m);
        st.motion_probe.max_projection_correction_m = st
            .motion_probe
            .max_projection_correction_m
            .max(rep.max_projection_correction_m);
        for id in 0..22usize {
            if !active[id] {
                continue;
            }
            let (ax, ay) = st.motion[id].vel_mps;
            let (bx, by) = before_vel[id];
            let dv = ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt();
            if dv > st.motion_probe.max_substep_dv {
                st.motion_probe.max_substep_dv = dv;
                st.motion_probe.max_substep_dv_id = id as i32;
            }
            if rep.boundary_infeasible_count == 0 && dv > st.motion_probe.max_substep_dv_clean {
                st.motion_probe.max_substep_dv_clean = dv;
            }
            let dpos = motion::metric::distance_m(before_m[id], st.motion[id].pos_m);
            st.motion_probe.max_substep_dpos_m =
                st.motion_probe.max_substep_dpos_m.max(dpos);
        }
        remaining -= step;
    }

    project_open_play_motion(st);

    // ---- beat：movers/main 端点取段首/段末 motion.pos_m 的归一化投影 ----
    let carrier = st.carrier;
    let mut movers: Vec<Mover> = Vec::new();
    for id in 0..22usize {
        if st.sent_off[id] || (carrier >= 0 && id as i32 == carrier) {
            continue;
        }
        if st.targets[id].is_none() {
            continue; // 无目标 = 不移动（只作分离约束）
        }
        let end_m = st.motion[id].pos_m;
        if motion::metric::distance_m(start_m[id], end_m) <= MOVER_EPS_MOVE_M {
            continue;
        }
        let to = motion::metric::m_to_norm(end_m);
        movers.push(Mover {
            id: id as i32,
            from_x: before_pos[id].0,
            from_y: before_pos[id].1,
            to_x: to.0,
            to_y: to.1,
            speed: st.target_mode[id].speed_cap(),
            action: st.target_action[id].as_str().to_string(),
        });
    }
    let main = if carrier >= 0 && (carrier as usize) < 22 && !st.sent_off[carrier as usize] {
        let cid = carrier as usize;
        let end_m = st.motion[cid].pos_m;
        let moved = motion::metric::distance_m(start_m[cid], end_m) > MOVER_EPS_MOVE_M;
        if st.open_play_main_anchor_pending || moved {
            let to = motion::metric::m_to_norm(end_m);
            Some(MainAction {
                subject: carrier,
                x: before_pos[cid].0,
                y: before_pos[cid].1,
                x2: to.0,
                y2: to.1,
                speed: CARRIER_SPEED_MS,
                touch_freq: 1.5,
            })
        } else {
            None
        }
    } else {
        None
    };
    if let Some(m) = &main {
        st.last_emitted[m.subject as usize] = (m.x2, m.y2);
        st.carrier_from = (m.x2, m.y2);
    }
    for m in &movers {
        st.last_emitted[m.id as usize] = (m.to_x, m.to_y);
    }
    st.open_play_main_anchor_pending = false;
    st.open_play_entry_segment = false;
    st.motion_probe.open_play_segments += 1;

    if !open_play_beats_suppressed(st) {
        st.pending_beat = Some(BeatPayload {
            main,
            ball: None,
            movers,
            dt: Some(dt),
        });
        st.motion_probe.open_play_beats += 1;
        emit_segment(st, events, s, Some(dt));
    } else {
        // 对照运行：不发 beat，但位置/状态提交与正常运行逐位相同。
        st.pending_beat = None;
    }
}

/// C1a S3c：把一次 `integrate_substeps_masked_ex` 的读数并入 [`MotionProbe`]。
///
/// 与 `integrate_open_play_segment` 内的累加口径逐字段一致；抽出来供四类连续状态复用，
/// 保证 A 投影门覆盖**新路径**（不是只统计开放比赛）。
fn record_continuous_report(
    st: &mut MatchState,
    substep_t: f64,
    rep: &motion::IntegrationReport,
    before_vel: &[(f64, f64); 22],
    before_m: &[(f64, f64); 22],
    active: &[bool; 22],
) {
    st.motion_probe.substeps += 1;
    st.motion_probe.projection_triggers += rep.projection_triggers;
    st.motion_probe.constraint_infeasible_count += rep.constraint_infeasible_count;
    st.motion_probe.prediction_extra_rounds += rep.prediction_extra_rounds;
    st.motion_probe.prediction_wall_margin_triggers += rep.prediction_wall_margin_triggers;
    st.motion_probe.prediction_line_directions += rep.prediction_line_directions;
    st.motion_probe.prediction_extra_pair_scans += rep.prediction_extra_pair_scans;
    st.motion_probe.boundary_infeasible_count += rep.boundary_infeasible_count;
    if rep.min_wall_separation_margin_m < st.motion_probe.min_wall_separation_margin_m {
        st.motion_probe.min_wall_separation_margin_m = rep.min_wall_separation_margin_m;
    }
    if rep.min_separation_margin_m < st.motion_probe.min_separation_margin_m {
        st.motion_probe.min_separation_margin_m = rep.min_separation_margin_m;
        st.motion_probe.min_separation_margin_pair = Some((
            rep.min_separation_margin_pair.0 as i32,
            rep.min_separation_margin_pair.1 as i32,
        ));
        st.motion_probe.min_separation_margin_wall_near = rep.min_separation_margin_wall_near;
        st.motion_probe.min_separation_margin_t = Some(substep_t);
        st.motion_probe.min_separation_margin_entry_first = false;
        st.motion_probe.min_separation_margin_handoff_t = None;
        st.motion_probe.min_separation_margin_handoff_phase = 0;
    }
    if rep.projection_triggers > 0 && st.motion_probe.first_projection_t.is_none() {
        let ex = rep.projection_trigger_examples.first();
        st.motion_probe.first_projection_t = Some(substep_t);
        st.motion_probe.first_projection_pair = ex.map(|x| (x.pair.0 as i32, x.pair.1 as i32));
        st.motion_probe.first_projection_amount_m = ex.map(|x| x.amount_m).unwrap_or(0.0);
        st.motion_probe.first_projection_state = segment_state_code(segment_state_kind(st));
    }
    if rep.constraint_infeasible_count > 0 && st.motion_probe.first_infeasible_t.is_none() {
        let ex = rep.infeasible.first();
        st.motion_probe.first_infeasible_t = Some(substep_t);
        st.motion_probe.first_infeasible_pair = ex.map(|x| (x.pair.0 as i32, x.pair.1 as i32));
        st.motion_probe.first_infeasible_amount_m = ex.map(|x| x.amount_m).unwrap_or(0.0);
    }
    let inf_m = rep
        .infeasible
        .iter()
        .map(|x| x.amount_m)
        .fold(0.0f64, f64::max);
    st.motion_probe.constraint_infeasible_max_m =
        st.motion_probe.constraint_infeasible_max_m.max(inf_m);
    st.motion_probe.max_projection_correction_m = st
        .motion_probe
        .max_projection_correction_m
        .max(rep.max_projection_correction_m);
    for id in 0..22usize {
        if !active[id] {
            continue;
        }
        let (ax, ay) = st.motion[id].vel_mps;
        let (bx, by) = before_vel[id];
        let dv = ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt();
        if dv > st.motion_probe.max_substep_dv {
            st.motion_probe.max_substep_dv = dv;
            st.motion_probe.max_substep_dv_id = id as i32;
        }
        if rep.boundary_infeasible_count == 0 && dv > st.motion_probe.max_substep_dv_clean {
            st.motion_probe.max_substep_dv_clean = dv;
        }
        let dpos = motion::metric::distance_m(before_m[id], st.motion[id].pos_m);
        st.motion_probe.max_substep_dpos_m = st.motion_probe.max_substep_dpos_m.max(dpos);
    }
}

/// C1a S3c：松散球一个 0.1s 子步的连续滚动/阻尼（零 RNG）。
fn roll_loose_ball_substep(st: &mut MatchState, dt: f64) {
    let Some(l) = st.loose.as_mut() else { return };
    if l.ticks > LOOSE_MAX_TICKS {
        return; // 超时：球在当前位置 hold 等待（不瞬移）
    }
    let dir_vec = (l.pos.0 + l.dir.0, l.pos.1 + l.dir.1);
    let raw = move_toward(l.pos, dir_vec, norm_step(l.speed * dt));
    l.pos = (clamp01(raw.0), clamp01(raw.1));
    l.speed *= 0.5f64.powf(dt);
}

/// S4.1G：decision 边界预演的**生产同口径**真实积分（shadow）。
///
/// 逐状态复刻生产段推进的积分参数（`integrate_continuous_segment` 的
/// Highlight/Loose/RestartPrep/DeadBall 分支与 `integrate_open_play_segment` 的
/// OpenPlay 分支）：
/// - `active` 掩码 = `!sent_off`；
/// - `precision`：Highlight 参与者 / Loose chaser+battle / RestartPrep walker /
///   DeadBall 开球者，其余 1.0m；
/// - `extra_iters`：RestartPrep 24，其余 6；OpenPlay 的 `wall_tangent_fix=false`
///   （生产 `integrate_substeps_masked` 默认），其余状态 `true`；
/// - 积分前套用 `target_mode`（生产在段首套用）；OpenPlay 交接首段的一次性朝向
///   重锚（`open_play_main_anchor_pending`）也一并复刻。
///
/// `shadow` 可跨多次调用续接（两段预演）。纯读、零 RNG。
fn integrate_decision_shadow(
    st: &MatchState,
    kind: SegmentState,
    shadow: &mut [MotionState; 22],
    targets: &[Option<Target>; 22],
    dt: f64,
) -> motion::IntegrationReport {
    let active: [bool; 22] = std::array::from_fn(|i| !st.sent_off[i]);
    let mut precision = [false; 22];
    match kind {
        SegmentState::Highlight => {
            if let Some(h) = st.highlight.as_ref() {
                for &(id, _) in &h.plan_targets {
                    if id >= 0 && (id as usize) < 22 {
                        precision[id as usize] = true;
                    }
                }
            }
        }
        SegmentState::Loose => {
            if let Some(l) = st.loose.as_ref() {
                if l.chaser >= 0 && (l.chaser as usize) < 22 {
                    precision[l.chaser as usize] = true;
                }
                if let Some((atk, def)) = l.battle {
                    if atk >= 0 && (atk as usize) < 22 {
                        precision[atk as usize] = true;
                    }
                    if def >= 0 && (def as usize) < 22 {
                        precision[def as usize] = true;
                    }
                }
            }
        }
        SegmentState::RestartPrep => {
            if let Some(r) = st.restart_prep.as_ref() {
                if r.player >= 0 && (r.player as usize) < 22 {
                    precision[r.player as usize] = true;
                }
            }
        }
        SegmentState::DeadBall => {
            if let Some(d) = st.dead_ball.as_ref() {
                if d.preparing && !d.kicked && d.kickoff_id >= 0 && (d.kickoff_id as usize) < 22 {
                    precision[d.kickoff_id as usize] = true;
                }
            }
        }
        SegmentState::OpenPlay | SegmentState::ShotSetup => {}
    }
    for id in 0..22usize {
        shadow[id].mode = st.target_mode[id];
    }
    // 生产 `integrate_open_play_segment` 在交接首段把朝向重锚到目标方向；
    // 预演必须复刻，否则与生产不是同一积分。
    if kind == SegmentState::OpenPlay && st.open_play_main_anchor_pending {
        for id in 0..22usize {
            if let Some(tg) = targets[id] {
                let dx = tg.pos_m.0 - shadow[id].pos_m.0;
                let dy = tg.pos_m.1 - shadow[id].pos_m.1;
                if dx.abs() + dy.abs() > 1e-12 {
                    shadow[id].heading = dy.atan2(dx);
                }
            }
        }
    }
    let (extra_iters, wall_tangent_fix) = match kind {
        SegmentState::RestartPrep => (24usize, true),
        SegmentState::OpenPlay => (motion::SEPARATION_PREDICT_EXTRA_ITERS, false),
        _ => (6usize, true),
    };
    motion::integrate_substeps_masked_ex(
        shadow,
        dt.max(0.0),
        targets,
        &active,
        &precision,
        extra_iters,
        wall_tangent_fix,
    )
}

/// S4.1G：高亮在**非 decision 边界** finalize → 开放比赛时的保守 spill 预演。
///
/// 生产在 `state_changed` 的 OpenPlay 交接段**不重算目标**（`plan_open_play_targets`
/// 只在 decision 边界跑），因此高亮 decision 调整过的 targets 会继续支配
/// `[E, 下一 decision)` 的开放比赛段。finalize 的实际去向无法零 RNG 建模，但：
/// - 去向 OpenPlay ⇒ 生产先做入口清理（零速 → `project_entry_separation` → 再零速），
///   再按 OpenPlay 参数积分（heading 重锚）；
/// - 去向 loose/dead_ball/restart_prep ⇒ 下一段 `plan_segment_targets` 会重算目标，
///   候选 targets 被丢弃。
/// ⇒ 用「候选 targets 泄漏进 OpenPlay」这一**最坏情形**做保守验证：spill 干净才接受。
fn integrate_highlight_spill_shadow(
    st: &MatchState,
    shadow: &mut [MotionState; 22],
    targets: &[Option<Target>; 22],
    dt: f64,
) -> motion::IntegrationReport {
    if dt <= 1e-12 {
        return motion::IntegrationReport::default();
    }
    let active: [bool; 22] = std::array::from_fn(|i| !st.sent_off[i]);
    // 生产 OpenPlay 交接首段的入口清理：零速 → entry separation → 再零速。
    for id in 0..22usize {
        if active[id] {
            shadow[id].vel_mps = (0.0, 0.0);
        }
    }
    let _ = motion::project_entry_separation(shadow, targets, &active, motion::SIM_DT);
    for id in 0..22usize {
        if active[id] {
            shadow[id].vel_mps = (0.0, 0.0);
            shadow[id].mode = st.target_mode[id];
        }
    }
    // `state_changed` 后 `open_play_main_anchor_pending=true`：生产首段把朝向重锚。
    for id in 0..22usize {
        if let Some(tg) = targets[id] {
            let dx = tg.pos_m.0 - shadow[id].pos_m.0;
            let dy = tg.pos_m.1 - shadow[id].pos_m.1;
            if dx.abs() + dy.abs() > 1e-12 {
                shadow[id].heading = dy.atan2(dx);
            }
        }
    }
    motion::integrate_substeps_masked_ex(
        shadow,
        dt,
        targets,
        &active,
        &[false; 22],
        motion::SEPARATION_PREDICT_EXTRA_ITERS,
        false,
    )
}

/// S4.1：RestartPrep 的一次**真实积分**（shadow；与生产段推进同一路径）。
///
/// S4.1G 起是 [`integrate_decision_shadow`] 的 RestartPrep 薄包装；参数与生产
/// `integrate_continuous_segment` 的重开分支完全同口径。`shadow` 可跨多次调用续接。
fn integrate_restart_prep_shadow(
    st: &MatchState,
    shadow: &mut [MotionState; 22],
    targets: &[Option<Target>; 22],
    dt: f64,
) -> motion::IntegrationReport {
    integrate_decision_shadow(st, SegmentState::RestartPrep, shadow, targets, dt)
}

/// S4.1：从当前状态预演 `horizon` 秒（真实积分；纯读）。
fn preview_restart_prep_with_targets(
    st: &MatchState,
    targets: &[Option<Target>; 22],
    horizon: f64,
) -> motion::IntegrationReport {
    let mut shadow = st.motion;
    integrate_restart_prep_shadow(st, &mut shadow, targets, horizon.max(motion::SIM_DT))
}

/// S4.1 辅助：预演报告是否为「干净」（窗口硬门口径）。
fn predictive_report_clean(rep: &motion::IntegrationReport) -> bool {
    rep.projection_triggers == 0
        && rep.constraint_infeasible_count == 0
        && rep.min_separation_margin_m > 0.0
}

/// S4.1G：从预演报告收集受影响 id（投影/不可行 pair 并集 + 各报告最小余量 pair），
/// 排除**必须到达事件锚点**的球员后升序去重。
///
/// 排除理由与 S4.1 的走位者一致：调整他们的目标可能推迟交付/拾取/开球。与状态相关
/// 的排除表见 [`predictive_excluded_ids`]；谓词本身不区分状态。
fn predictive_flagged_ids(
    reports: &[&motion::IntegrationReport],
    exclude: &[i32],
) -> Vec<usize> {
    let mut flagged: Vec<usize> = Vec::new();
    for rep in reports {
        for ex in rep.projection_trigger_examples.iter() {
            flagged.push(ex.pair.0);
            flagged.push(ex.pair.1);
        }
        for ex in rep.infeasible.iter() {
            flagged.push(ex.pair.0);
            flagged.push(ex.pair.1);
        }
        // 明细向量有 64 条上限：永远并入报告的最小余量 pair，避免真正的 offender
        // 不在明细里（尤其某一段的 offender 可能不是全窗最小 pair）。
        flagged.push(rep.min_separation_margin_pair.0);
        flagged.push(rep.min_separation_margin_pair.1);
    }
    flagged.retain(|&id| !exclude.contains(&(id as i32)));
    flagged.sort_unstable();
    flagged.dedup();
    flagged
}

/// S4.1G：按固定顺序生成候选目标（预注册 §4，通用谓词）。
///
/// 单人 hold（升序）→ 全员 hold → 单人 slow 0.25 → 全员 slow → 单人沿分离方向
/// 外推 1m → 全员外推 → 单人 `target=None` → 全员 `None`。
fn predictive_candidate_targets(
    st: &MatchState,
    flagged: &[usize],
    margin_pair: (usize, usize),
) -> Vec<[Option<Target>; 22]> {
    // 外推方向：最小余量 pair 的位置连线（a 远离 b，b 远离 a；其他 id 用连线中点）。
    let (pa, pb) = margin_pair;
    let (a, b) = (pa.min(pb), pa.max(pb));
    let pos_a = st.motion[a].pos_m;
    let pos_b = st.motion[b].pos_m;
    let dx = pos_b.0 - pos_a.0;
    let dy = pos_b.1 - pos_a.1;
    let n = (dx * dx + dy * dy).sqrt();
    let u = if n > 1e-9 {
        (dx / n, dy / n)
    } else {
        (1.0, 0.0)
    };
    let mid = ((pos_a.0 + pos_b.0) * 0.5, (pos_a.1 + pos_b.1) * 0.5);
    let away = |id: usize| -> (f64, f64) {
        if id == a {
            (-u.0, -u.1)
        } else if id == b {
            u
        } else {
            let p = st.motion[id].pos_m;
            let v = (p.0 - mid.0, p.1 - mid.1);
            let m = (v.0 * v.0 + v.1 * v.1).sqrt();
            if m > 1e-9 {
                (v.0 / m, v.1 / m)
            } else {
                (1.0, 0.0)
            }
        }
    };
    let hold_target = |id: usize| Target {
        pos_m: st.motion[id].pos_m,
    };
    let slow_target = |id: usize| {
        let m = st.motion[id].pos_m;
        let old = st.targets[id].map(|x| x.pos_m).unwrap_or(m);
        Target {
            pos_m: (m.0 + (old.0 - m.0) * 0.25, m.1 + (old.1 - m.1) * 0.25),
        }
    };
    let extrap_target = |id: usize| {
        let old = st.targets[id].map(|x| x.pos_m).unwrap_or(st.motion[id].pos_m);
        let w = away(id);
        Target {
            pos_m: motion::metric::clamp_to_pitch_m((old.0 + w.0, old.1 + w.1)),
        }
    };
    let mut cands: Vec<[Option<Target>; 22]> = Vec::new();
    for &id in flagged {
        let mut tg = st.targets;
        tg[id] = Some(hold_target(id));
        cands.push(tg);
    }
    {
        let mut tg = st.targets;
        for &id in flagged {
            tg[id] = Some(hold_target(id));
        }
        cands.push(tg);
    }
    for &id in flagged {
        let mut tg = st.targets;
        tg[id] = Some(slow_target(id));
        cands.push(tg);
    }
    {
        let mut tg = st.targets;
        for &id in flagged {
            tg[id] = Some(slow_target(id));
        }
        cands.push(tg);
    }
    for &id in flagged {
        let mut tg = st.targets;
        tg[id] = Some(extrap_target(id));
        cands.push(tg);
    }
    {
        let mut tg = st.targets;
        for &id in flagged {
            tg[id] = Some(extrap_target(id));
        }
        cands.push(tg);
    }
    // 最后手段：目标置 None（本 decision 窗口内不动、也不参与目标响应）。
    for &id in flagged {
        let mut tg = st.targets;
        tg[id] = None;
        cands.push(tg);
    }
    {
        let mut tg = st.targets;
        for &id in flagged {
            tg[id] = None;
        }
        cands.push(tg);
    }
    cands
}

/// S4.1G：各状态**不应被调整**的 id（必须到达事件锚点/交付点的人）。
///
/// 与 `plan_segment_targets` 的目标职责一致：走位者（RestartPrep）、高亮参与者
/// （highlight）、松散球 chaser/battle、开球者（DeadBall）。其余球员都可调整。
/// OpenPlay 无到达时限，carrier 也可调整。
fn predictive_excluded_ids(st: &MatchState, kind: SegmentState) -> Vec<i32> {
    match kind {
        SegmentState::RestartPrep => st
            .restart_prep
            .as_ref()
            .map(|r| vec![r.player])
            .unwrap_or_default(),
        SegmentState::Highlight => st
            .highlight
            .as_ref()
            .map(|h| h.plan_targets.iter().map(|(id, _)| *id).collect())
            .unwrap_or_default(),
        SegmentState::Loose => {
            let mut v = Vec::new();
            if let Some(l) = st.loose.as_ref() {
                v.push(l.chaser);
                if let Some((atk, def)) = l.battle {
                    v.push(atk);
                    v.push(def);
                }
            }
            v
        }
        SegmentState::DeadBall => st
            .dead_ball
            .as_ref()
            .filter(|d| d.preparing && !d.kicked)
            .map(|d| vec![d.kickoff_id])
            .unwrap_or_default(),
        SegmentState::OpenPlay | SegmentState::ShotSetup => Vec::new(),
    }
}

/// S4.1：模型**下一 decision** 的 RestartPrep 目标重算（非 Corner 也精确）。
///
/// 用 phase1 积分后的 `shadow` 位置构造只含目标规划输入的最小 shadow 状态，复刻
/// scheduler 在下一 decision 的 `ticks_since_meaningful_action +1` 与 walker stand
/// 刷新，然后调用生产同一 [`plan_segment_targets`]（RestartPrep 路径零 RNG）。
///
/// 若下一 decision 会**交付**（走位者已在 `ARRIVE_RADIUS_M` 内且 corner ticks 达标），
/// 下一窗口不是 RestartPrep，本预测无定义 → 返回 None（保守：不据此动作）。
fn restart_prep_next_decision_state(
    st: &MatchState,
    shadow: &[MotionState; 22],
    t1: f64,
) -> Option<MatchState> {
    let r = st.restart_prep.as_ref()?;
    if r.player < 0 || (r.player as usize) >= 22 {
        return None;
    }
    let lineup: Vec<LineupPlayer> = st
        .lineup
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| LineupPlayer {
            id: i as i32,
            x,
            y,
        })
        .collect();
    let mut nx = MatchState::new(&lineup);
    nx.possession = st.possession;
    nx.carrier = st.carrier;
    nx.ball_pos = st.ball_pos;
    nx.ball_m = st.ball_m;
    nx.ball_motion = st.ball_motion;
    nx.transition = st.transition;
    nx.sent_off = st.sent_off;
    nx.ticks_since_meaningful_action = st.ticks_since_meaningful_action.saturating_add(1);
    nx.restart_prep = st.restart_prep.clone();
    for id in 0..22usize {
        nx.motion[id] = shadow[id];
        nx.pos_m[id] = shadow[id].pos_m;
        nx.pos[id] = motion::metric::m_to_norm(shadow[id].pos_m);
    }
    nx.segment_mode = st.segment_mode;
    let stand = restart_stand_point(&nx, r.player, r.target);
    if let Some(rp) = nx.restart_prep.as_mut() {
        rp.stand = stand;
    }
    let d_m = motion::metric::distance_m(
        nx.pos_m[r.player as usize],
        motion::metric::norm_to_m(stand.0, stand.1),
    );
    let min_ticks = if r.kind == RestartKind::Corner {
        CORNER_SETUP_MIN_TICKS
    } else {
        0
    };
    if d_m <= motion::ARRIVE_RADIUS_M + 1e-9 && r.ticks >= min_ticks {
        return None;
    }
    let mut rng = SeededRng::new(0);
    plan_segment_targets(&mut nx, &mut rng, t1);
    Some(nx)
}

/// S4.1：用**下一 decision 重算后的目标**预演段 2（`dt2`）。None = 不可建模（交付）。
fn restart_prep_modeled_phase2_report(
    st: &MatchState,
    shadow_after_phase1: &[MotionState; 22],
    t1: f64,
    dt2: f64,
) -> Option<motion::IntegrationReport> {
    if dt2 <= 1e-9 {
        return Some(motion::IntegrationReport::default());
    }
    let nx = restart_prep_next_decision_state(st, shadow_after_phase1, t1)?;
    let mut sh2 = *shadow_after_phase1;
    Some(integrate_restart_prep_shadow(
        &nx,
        &mut sh2,
        &nx.targets,
        dt2,
    ))
}

/// S4.1：RestartPrep decision 边界的**预测分离前视 + 一次性目标调整**。
///
/// 1. 用当前目标预演 `H = min(2×DECISION_DT, dur−t)`（10 个 SIM_DT，覆盖本 decision
///    窗口与下一窗口）。`projection_triggers>0 || constraint_infeasible>0` 即门槛打开
///    （同一积分在 H 内需要投影防御网或仍 <2.2m = 预算饱和、子步层修不好）。
/// 2. 动作门槛 = 段 1（本 decision 窗口，任何 kind 精确）有风险，或段 2（下一
///    window）在**下一 decision 重算目标**的模型下仍有风险；都不能建模（下一
///    decision 交付）且段 1 干净时保守不动作（`predictive_deferred_next_window`）。
/// 3. 对预演失败 pair 的球员，按固定顺序枚举：单人 hold → 全员 hold → 单人 slow
///    0.25 → 全员 slow → 单人沿分离方向外推 1m → 全员外推 → 目标置 None。
/// 4. 候选接受判据优先两段真实积分都干净（段 2 用该候选段 1 终点重算的下一
///    decision 目标）；非 Corner 且段 1 自身有风险时，首轮全失败可退到「段 1
///    干净即可」（下一 decision 的精确预演再把关）。找不到则保留基础目标并计数
///    `predictive_adjust_failed`——生产照常记录 `constraint_infeasible`，不放宽硬门。
/// 5. **best-effort 的边界（S4.1R 明确）**：仅当以下四条同时成立才接受——
///    (a) **基础段 1 干净**（`!phase1_risk`；本 decision 窗口的精确积分，生产实际执行
///    的部分）；(b) 候选**段 1 干净**（`ok1`：0 投影、0 `constraint_infeasible`、
///    min margin>0）；(c) 模型段 2 **仍有风险**（干净则走第 1 轮正常接受）；
///    (d) 候选模型余量**严格变大**（> baseline + 1e-9，且大于已记录 best-effort）。
///    即：**绝不把仍不可行的状态交给生产**——交给生产的目标在精确段 1 上可行；
///    仍带风险的只是近似模型段 2，下一 decision 会用新的精确段 1 再次拦截。
///
/// 零 RNG；只写 `st.targets`（本 decision 窗口有效）与只读 probe 计数。
fn restart_prep_predictive_adjust(st: &mut MatchState, t: f64, dur: f64) {
    let horizon = (2.0 * DECISION_DT).min((dur - t).max(0.0));
    if horizon + 1e-9 < motion::SIM_DT {
        return;
    }
    let base = preview_restart_prep_with_targets(st, &st.targets, horizon);
    st.motion_probe.predictive_previews += 1;
    if base.projection_triggers == 0 && base.constraint_infeasible_count == 0 {
        return;
    }
    st.motion_probe.predictive_triggers += 1;
    st.motion_probe.predictive_triggers_by_state
        [segment_state_code(SegmentState::RestartPrep) as usize] += 1;
    if st.motion_probe.first_predictive_trigger_t.is_none() {
        st.motion_probe.first_predictive_trigger_t = Some(t);
        st.motion_probe.first_predictive_trigger_pair = Some((
            base.min_separation_margin_pair.0 as i32,
            base.min_separation_margin_pair.1 as i32,
        ));
        st.motion_probe.first_predictive_trigger_margin_m = base.min_separation_margin_m;
        st.motion_probe.first_predictive_trigger_state =
            Some(segment_state_code(SegmentState::RestartPrep));
    }
    // 触发分类（只报告）：Corner 的 `corner_setup_target` 跨 decision 静态，1.0s 预演
    // 与下一 decision 的重算逐位一致；其余 RestartPrep 的 `formation_target` 含
    // `ticks_since_meaningful_action` 相位抖动，下一窗口只是近似。phase1 风险则是
    // 本 decision 窗口自身，任何 kind 都精确。
    let is_corner = st
        .restart_prep
        .as_ref()
        .map(|r| r.kind == RestartKind::Corner)
        .unwrap_or(false);
    if is_corner {
        st.motion_probe.predictive_triggers_corner += 1;
    }
    let dt1 = (next_decision_boundary_after(t) - t).min(horizon).max(0.0);
    let dt2 = (horizon - dt1).max(0.0);
    let mut sh1 = st.motion;
    let phase1 = integrate_restart_prep_shadow(st, &mut sh1, &st.targets, dt1);
    let phase1_risk = !predictive_report_clean(&phase1);
    if phase1_risk {
        st.motion_probe.predictive_triggers_phase1_risk += 1;
    }
    // 段 2（下一 decision 窗口）用**下一 decision 重算后的目标**建模（非 Corner 也
    // 精确：只取目标规划输入 + ticks+1 + walker stand 刷新）。这样「仅下一窗口」
    // 的风险不再依赖固定目标近似；无法建模（下一 decision 交付 → Highlight）时
    // 保守不动作。
    let modeled2 = if !phase1_risk && dt2 > 1e-9 {
        restart_prep_modeled_phase2_report(st, &sh1, t + dt1, dt2)
    } else {
        None
    };
    let phase2_risk = modeled2
        .as_ref()
        .map(|r| !predictive_report_clean(r))
        .unwrap_or(false);
    // 动作门槛：本 decision 窗口自身有风险，或下一窗口在**重算目标**下仍有风险。
    if !phase1_risk && !phase2_risk {
        st.motion_probe.predictive_deferred_next_window += 1;
        return;
    }
    // 受影响 id：三个报告里触发过投影或仍不可行的 pair 的并集（升序去重）。
    let exclude = predictive_excluded_ids(st, SegmentState::RestartPrep);
    let mut reports: Vec<&motion::IntegrationReport> = vec![&base, &phase1];
    if let Some(m) = modeled2.as_ref() {
        reports.push(m);
    }
    let flagged = predictive_flagged_ids(&reports, &exclude);
    if flagged.is_empty() {
        st.motion_probe.predictive_adjust_failed += 1;
        return;
    }
    // 候选顺序（预注册 §4）：单人 hold（升序）→ 全员 hold → 单人 slow →
    // 全员 slow → 单人外推 → 全员外推 → 单人 None → 全员 None。
    let cands = predictive_candidate_targets(st, &flagged, base.min_separation_margin_pair);
    // 两轮接受：
    // 1) 段 1（本 decision 窗口，精确）+ 段 2（下一窗口，用**该候选**段 1 终点
    //    重算的下一 decision 目标建模）都干净——任何 kind 优先；
    // 2) 仅段 1 干净——只对**非 Corner 且 phase1 自身有风险**时启用（此时段 2
    //    模型失败可能是目标重算近似；下一 decision 的精确预演会再次把关）。
    //    若 phase1 本身干净（仅段 2 风险），第二轮是空转（任何候选都满足段 1），
    //    不能用于接受——必须由第 1 轮证明「该候选确实缓解了段 2 风险」。
    let base_model_margin = modeled2
        .as_ref()
        .map(|r| r.min_separation_margin_m)
        .unwrap_or(f64::NEG_INFINITY);
    let mut best_effort: Option<(usize, f64)> = None;
    let mut accepted: Option<usize> = None;
    for pass in 0..=1usize {
        if pass == 1 && (is_corner || !phase1_risk) {
            break;
        }
        for (idx, cand) in cands.iter().enumerate() {
            if accepted.is_some() {
                break;
            }
            let mut shadow = st.motion;
            let ok1 = predictive_report_clean(&integrate_restart_prep_shadow(
                st,
                &mut shadow,
                cand,
                dt1,
            ));
            if !ok1 {
                continue;
            }
            if pass == 0 && dt2 > 1e-9 {
                match restart_prep_modeled_phase2_report(st, &shadow, t + dt1, dt2) {
                    Some(r2) if predictive_report_clean(&r2) => {}
                    Some(r2) => {
                        // 仅「下一窗口」风险时（phase1 干净），第二轮是空转；记录
                        // 预测余量最大的候选，若严格优于 baseline 则作为 best-effort
                        // 接受（减速/冻结把下一 decision 的状态推向可修）。
                        // 判据见函数 doc §5：ok1 已保证**候选段 1 干净**（不把仍不可行
                        // 的状态交给生产）；此处再要求基础段 1 干净 + 模型段 2 有风险 +
                        // 候选余量严格 > baseline（> +1e-9）且为当前最大。
                        if !phase1_risk
                            && r2.min_separation_margin_m > base_model_margin + 1e-9
                            && best_effort
                                .as_ref()
                                .map(|(_, m)| r2.min_separation_margin_m > *m)
                                .unwrap_or(true)
                        {
                            best_effort = Some((idx, r2.min_separation_margin_m));
                        }
                        continue;
                    }
                    None => continue,
                }
            }
            accepted = Some(idx);
        }
    }
    if accepted.is_none() {
        accepted = best_effort.map(|(idx, _)| idx);
    }
    if let Some(idx) = accepted {
        st.targets = cands[idx];
        st.motion_probe.predictive_adjust_accepted += 1;
        st.motion_probe.predictive_accepted_by_state
            [segment_state_code(SegmentState::RestartPrep) as usize] += 1;
        if is_corner {
            st.motion_probe.predictive_adjust_accepted_corner += 1;
        }
        if st.motion_probe.first_predictive_accepted_t.is_none() {
            st.motion_probe.first_predictive_accepted_t = Some(t);
            st.motion_probe.first_predictive_strategy = idx.min(u8::MAX as usize) as u8;
        }
        return;
    }
    st.motion_probe.predictive_adjust_failed += 1;
}

/// S4.1G：**所有状态** decision 边界的预测分离前视 + 一次性目标调整。
///
/// RestartPrep 保持 S4.1R 的两段口径（`restart_prep_predictive_adjust`：1.0s 预演 +
/// 下一 decision 重算目标模型）；其余状态（OpenPlay / Highlight / Loose / DeadBall）
/// 只预演**本 decision 窗口**（到下一 decision 边界，遇高亮 finalize 网格截断）：
/// 下一窗口的目标会由下一 decision 重算——OpenPlay 的目标规划消费生产 RNG，无法
/// 零 RNG 建模；loose/dead_ball/highlight 的下一 decision 可能已经交付/换状态。
/// ⇒ 不跨窗口承诺：只调整本窗口 `targets`（下一 decision 正常重算）。
///
/// 触发谓词通用：预演出现 `projection_triggers>0 || constraint_infeasible_count>0`
/// （与生产同一 `integrate_substeps_masked_ex` + 三层分离 + 墙 clamp）。候选与接受
/// 判据走同一 [`predictive_candidate_targets`] / [`predictive_report_clean`]。
/// 零 RNG；只写 `st.targets` 与只读 probe 计数。
fn generic_predictive_adjust(
    st: &mut MatchState,
    t: f64,
    dur: f64,
    kind: SegmentState,
) {
    let next_d = next_decision_boundary_after(t);
    let mut dt1 = (next_d - t).min((dur - t).max(0.0));
    let mut spill_dt = 0.0;
    // 高亮在 E 网格 finalize：若 E 在下一 decision 之前，高亮 decision 改过的 targets
    // 会继续支配 `[E, 下一 decision)` 的交接段（OpenPlay 分支在非 decision 边界不重算
    // 目标）。高亮段自身只预演到 E，spill 用 `integrate_highlight_spill_shadow` 保守验证。
    if kind == SegmentState::Highlight {
        if let Some(h) = st.highlight.as_ref() {
            let e = highlight_finalize_grid(h);
            if e > t + 1e-9 && e < next_d - 1e-9 {
                let e_cap = e.min(dur);
                dt1 = (e_cap - t).max(0.0);
                spill_dt = (next_d.min(dur) - e_cap).max(0.0);
            }
        }
    }
    if dt1 + 1e-9 < motion::SIM_DT {
        return;
    }
    let mut shadow = st.motion;
    let base = integrate_decision_shadow(st, kind, &mut shadow, &st.targets, dt1);
    st.motion_probe.predictive_previews += 1;
    if base.projection_triggers == 0 && base.constraint_infeasible_count == 0 {
        return;
    }
    let code = segment_state_code(kind) as usize;
    st.motion_probe.predictive_triggers += 1;
    st.motion_probe.predictive_triggers_by_state[code] += 1;
    // 非 RestartPrep 的触发都来自**本 decision 窗口**自身（精确），与 S4.1 的
    // `phase1_risk` 同一分类口径。
    st.motion_probe.predictive_triggers_phase1_risk += 1;
    if st.motion_probe.first_predictive_trigger_t.is_none() {
        st.motion_probe.first_predictive_trigger_t = Some(t);
        st.motion_probe.first_predictive_trigger_pair = Some((
            base.min_separation_margin_pair.0 as i32,
            base.min_separation_margin_pair.1 as i32,
        ));
        st.motion_probe.first_predictive_trigger_margin_m = base.min_separation_margin_m;
        st.motion_probe.first_predictive_trigger_state = Some(code as u8);
    }
    let exclude = predictive_excluded_ids(st, kind);
    let flagged = predictive_flagged_ids(&[&base], &exclude);
    if flagged.is_empty() {
        st.motion_probe.predictive_adjust_failed += 1;
        return;
    }
    let cands = predictive_candidate_targets(st, &flagged, base.min_separation_margin_pair);
    for (idx, cand) in cands.iter().enumerate() {
        let mut shadow = st.motion;
        let phase_clean = predictive_report_clean(&integrate_decision_shadow(
            st,
            kind,
            &mut shadow,
            cand,
            dt1,
        ));
        // 高亮提前 finalize 时，同一 decision 窗口的交接段仍由候选 targets 支配
        // （最坏情形 = 泄漏进 OpenPlay）；保守验证后才接受。`spill_dt == 0` 时无
        // spill 段（非 Highlight 或 finalize 落在 decision 边界），不参与判定
        // （默认报告的 min margin=0 会被误判为不干净）。
        let spill_clean = !phase_clean
            || spill_dt <= 1e-12
            || predictive_report_clean(&integrate_highlight_spill_shadow(
                st, &mut shadow, cand, spill_dt,
            ));
        if phase_clean && spill_clean {
            st.targets = *cand;
            st.motion_probe.predictive_adjust_accepted += 1;
            st.motion_probe.predictive_accepted_by_state[code] += 1;
            if st.motion_probe.first_predictive_accepted_t.is_none() {
                st.motion_probe.first_predictive_accepted_t = Some(t);
                st.motion_probe.first_predictive_strategy = idx.min(u8::MAX as usize) as u8;
            }
            return;
        }
    }
    st.motion_probe.predictive_adjust_failed += 1;
}

/// S4.1G：decision 边界预测调整的统一入口（按状态分派）。
fn predictive_adjust_at_decision(
    st: &mut MatchState,
    t: f64,
    dur: f64,
    kind: SegmentState,
) {
    if kind == SegmentState::RestartPrep {
        restart_prep_predictive_adjust(st, t, dur);
    } else {
        generic_predictive_adjust(st, t, dur, kind);
    }
}

/// S4.1R 模型保真（仅测试构建）：记录「当前**最终**目标执行 phase1 后，下一 decision
/// 重算目标」的预测。仅在 predictive 触发过的 decision 调用（触发热路径稀少），
/// 纯读 + 只写 probe；不改变生产状态、不消费 RNG。
#[cfg(all(test))]
fn s41_record_model_prediction(st: &mut MatchState, t: f64, dur: f64) {
    let horizon = (2.0 * DECISION_DT).min((dur - t).max(0.0));
    if horizon + 1e-9 < motion::SIM_DT {
        return;
    }
    let dt1 = (next_decision_boundary_after(t) - t).min(horizon).max(0.0);
    if dt1 <= 1e-9 {
        return;
    }
    let mut shadow = st.motion;
    integrate_restart_prep_shadow(st, &mut shadow, &st.targets, dt1);
    if let Some(nx) = restart_prep_next_decision_state(st, &shadow, t + dt1) {
        st.motion_probe.s41_model_pred = Some((t + dt1, nx.targets));
    }
}

/// S4.1R 模型保真（仅测试构建）：在预测的下一 decision 边界，把「下一 decision 重算
/// 目标」与生产 `plan_segment_targets` 的结果逐位比对（≤1e-9）。`_ =>`（RestartPrep）
/// 分支在 plan 之后调用；预测边界若落到别的分支，由 `scheduler_advance` 末尾记 mismatch。
#[cfg(all(test))]
fn s41_compare_model_prediction(
    st: &mut MatchState,
    t: f64,
    production_is_restart_prep: bool,
) {
    let Some((expected_t, pred)) = st.motion_probe.s41_model_pred.take() else {
        return;
    };
    if (expected_t - t).abs() > 1e-9 {
        st.motion_probe.s41_model_pred = Some((expected_t, pred));
        return;
    }
    if !production_is_restart_prep {
        st.motion_probe.s41_model_compare_mismatches += 1;
        return;
    }
    let mut max_diff = 0.0f64;
    for id in 0..22usize {
        let want = pred[id].map(|x| x.pos_m);
        let got = st.targets[id].map(|x| x.pos_m);
        let diff = match (want, got) {
            (Some(w), Some(g)) => (w.0 - g.0).abs().max((w.1 - g.1).abs()),
            (None, None) => 0.0,
            _ => f64::INFINITY,
        };
        max_diff = max_diff.max(diff);
    }
    st.motion_probe.s41_model_compare_checks += 1;
    st.motion_probe.s41_model_compare_max_diff =
        st.motion_probe.s41_model_compare_max_diff.max(max_diff);
    if max_diff > 1e-9 {
        st.motion_probe.s41_model_compare_mismatches += 1;
    }
}

/// S4.1 可行性探针（仅测试构建）：RestartPrep decision 边界记录**短窗（到下一
/// decision）**真实积分预演读数——用于证明 seed684 在 t=1475.0 已能看到 1475.1
/// 子步风险（生产触发用 1.0s 长窗，见 `restart_prep_predictive_adjust`）。
/// 纯读，不改变任何状态。
#[cfg(all(test))]
fn probe_preview_restart_prep(st: &mut MatchState, t: f64, horizon: f64) {
    let rep = preview_restart_prep_with_targets(st, &st.targets, horizon);
    let pair = (
        rep.min_separation_margin_pair.0 as i32,
        rep.min_separation_margin_pair.1 as i32,
    );
    let p = &mut st.motion_probe;
    p.s41_preview_calls += 1;
    p.s41_preview_log.push((
        t,
        rep.min_separation_margin_m,
        pair,
        rep.projection_triggers,
        rep.constraint_infeasible_count,
    ));
    if rep.min_separation_margin_m < p.s41_preview_min_margin_m {
        p.s41_preview_min_margin_m = rep.min_separation_margin_m;
        p.s41_preview_min_t = Some(t);
        p.s41_preview_min_pair = Some(pair);
    }
    if rep.min_separation_margin_m < 0.0 && p.s41_first_risk_t.is_none() {
        p.s41_first_risk_t = Some(t);
        p.s41_first_risk_pair = Some(pair);
        p.s41_first_risk_margin_m = rep.min_separation_margin_m;
        p.s41_first_risk_projection_triggers = rep.projection_triggers;
        p.s41_first_risk_infeasible = rep.constraint_infeasible_count;
        // 「预算饱和」判定：预演在全窗口内已把投影层（≤3 次预算缩减）打穿，
        // 即 `constraint_infeasible > 0`——这不是目标层还能在一个子步内修好的情况。
        p.s41_first_risk_motion_saturated = rep.constraint_infeasible_count > 0;
    }
}

/// C1a S3c：高亮/松散球/重开准备/死球的段推进（10Hz 连续积分 + 每段一条 beat）。
///
/// 与 `integrate_open_play_segment` 同一套子步/分离/预算路径（`integrate_substeps_masked_ex`），
/// 区别只在目标来源、球的连续量、以及 beat 携带规则（design D5.1 驱动状态机）。
/// `suppress_beat` = 重开准备判定段（不产 beat；段仍积分、锚点待发状态保留）。
fn integrate_continuous_segment(
    st: &mut MatchState,
    events: &mut Vec<Event>,
    s: f64,
    dt: f64,
    kind: SegmentState,
    suppress_beat: bool,
) {
    let before_pos = st.pos;
    let start_m: [(f64, f64); 22] = std::array::from_fn(|i| st.motion[i].pos_m);
    let active: [bool; 22] = std::array::from_fn(|i| !st.sent_off[i]);
    // 目标模式在段内固定（与开放比赛段同一口径）：速度上限由 `target_mode` 决定，
    // 不沿用上一状态残留的 `motion.mode`。
    for id in 0..22usize {
        st.motion[id].mode = st.target_mode[id];
    }
    let mut precision = [false; 22];
    // 需要真正到达事件锚点/拾取半径的 id 用精确到达（0.25m），其余仍 1.0m。
    match kind {
        SegmentState::Highlight => {
            // S4：高亮参与者用精确到达半径（D5.4），其余球员仍 1.0m。
            if let Some(h) = st.highlight.as_ref() {
                for &(id, _) in &h.plan_targets {
                    if id >= 0 && (id as usize) < 22 {
                        precision[id as usize] = true;
                    }
                }
            }
        }
        SegmentState::Loose => {
            if let Some(l) = st.loose.as_ref() {
                if l.chaser >= 0 && (l.chaser as usize) < 22 {
                    precision[l.chaser as usize] = true;
                }
                if let Some((atk, def)) = l.battle {
                    if atk >= 0 && (atk as usize) < 22 {
                        precision[atk as usize] = true;
                    }
                    if def >= 0 && (def as usize) < 22 {
                        precision[def as usize] = true;
                    }
                }
            }
        }
        SegmentState::RestartPrep => {
            if let Some(r) = st.restart_prep.as_ref() {
                if r.player >= 0 && (r.player as usize) < 22 {
                    precision[r.player as usize] = true;
                }
            }
        }
        SegmentState::DeadBall => {
            if let Some(d) = st.dead_ball.as_ref() {
                if d.preparing && !d.kicked && d.kickoff_id >= 0 && (d.kickoff_id as usize) < 22 {
                    precision[d.kickoff_id as usize] = true;
                }
            }
        }
        SegmentState::OpenPlay | SegmentState::ShotSetup => {}
    }
    let ball_start = match kind {
        SegmentState::Loose => st.loose.as_ref().map(|l| l.pos),
        SegmentState::RestartPrep => st.restart_prep.as_ref().map(|r| r.target),
        _ => None,
    };

    let mut remaining = dt.max(0.0);
    while remaining > 1e-12 {
        let step = remaining.min(SIM_DT);
        if kind == SegmentState::Loose {
            roll_loose_ball_substep(st, step);
        }
        let before_vel: [(f64, f64); 22] = std::array::from_fn(|i| st.motion[i].vel_mps);
        let before_m: [(f64, f64); 22] = std::array::from_fn(|i| st.motion[i].pos_m);
        // 按失败 state 定向修（预注册允许的 extra 轮）：重开准备走位目标固定、无
        // 决策竞争，额外收敛轮只用于把走位者与队友的接近在预算内分配。
        let extra_iters = if kind == SegmentState::RestartPrep { 24 } else { 6 };
        let rep = motion::integrate_substeps_masked_ex(
            &mut st.motion,
            step,
            &st.targets,
            &active,
            &precision,
            extra_iters,
            true,
        );
        let substep_t = s + (dt - remaining);
        record_continuous_report(st, substep_t, &rep, &before_vel, &before_m, &active);
        remaining -= step;
    }

    // 段末投影：玩家 = motion 权威；球按状态连续量。
    for id in 0..22usize {
        let p_m = st.motion[id].pos_m;
        st.pos_m[id] = p_m;
        st.pos[id] = motion::metric::m_to_norm(p_m);
    }
    match kind {
        SegmentState::Highlight => {
            if let Some(h) = st.highlight.as_ref() {
                // S4：队形目标球位 = 规划落点（不随事件锚点改写）。
                set_ball_pos_norm(st, h.ball_end);
            }
        }
        SegmentState::Loose => {
            if let Some(l) = st.loose.as_ref() {
                let p = l.pos;
                let dir = l.dir;
                let speed = l.speed;
                st.ball_pos = p;
                st.ball_m = motion::metric::norm_to_m(p.0, p.1);
                st.ball_motion.pos_m = st.ball_m;
                st.ball_motion.vel_mps = (dir.0 * speed, dir.1 * speed);
                st.ball_motion.heading = dir.1.atan2(dir.0);
            }
        }
        SegmentState::RestartPrep => {
            if let Some(r) = st.restart_prep.as_ref() {
                set_ball_pos_norm(st, r.target);
            }
        }
        SegmentState::DeadBall => {
            set_ball_pos_norm(st, (0.5, 0.5));
        }
        SegmentState::OpenPlay | SegmentState::ShotSetup => {}
    }

    // ---- beat：movers 取段首/段末；S4 起高亮参与者**也进 movers**（action=highlight）----
    let carrier = st.carrier;
    let participants: Vec<i32> = if kind == SegmentState::Highlight {
        st.highlight
            .as_ref()
            .map(|h| h.plan_targets.iter().map(|(id, _)| *id).collect())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut movers: Vec<Mover> = Vec::new();
    for id in 0..22usize {
        // 高亮期没有 main/ball：参与者/旧 carrier 都必须由 movers 表达，不能跳过。
        if st.sent_off[id] {
            continue;
        }
        if kind != SegmentState::Highlight && carrier >= 0 && id as i32 == carrier {
            continue;
        }
        if st.targets[id].is_none() {
            continue;
        }
        let end_m = st.motion[id].pos_m;
        if motion::metric::distance_m(start_m[id], end_m) <= MOVER_EPS_MOVE_M {
            continue;
        }
        let is_participant = participants.contains(&(id as i32));
        let to = motion::metric::m_to_norm(end_m);
        movers.push(Mover {
            id: id as i32,
            from_x: before_pos[id].0,
            from_y: before_pos[id].1,
            to_x: to.0,
            to_y: to.1,
            speed: st.target_mode[id].speed_cap(),
            action: if is_participant {
                "highlight".to_string()
            } else {
                st.target_action[id].as_str().to_string()
            },
        });
    }

    let anchor = st.state_anchor_pending;
    let (main, ball) = match kind {
        SegmentState::Highlight => (None, None),
        SegmentState::Loose => {
            let (start, end, speed) = match st.loose.as_ref() {
                Some(l) => (ball_start.unwrap_or(l.pos), l.pos, l.speed),
                None => ((0.0, 0.0), (0.0, 0.0), 0.0),
            };
            let moved = distance_meters(start, end) > MOVER_EPS_MOVE_M;
            if moved || anchor {
                (
                    None,
                    Some(BallState {
                        x: start.0,
                        y: start.1,
                        x2: end.0,
                        y2: end.1,
                        speed: speed.max(0.1),
                        loose: true,
                    }),
                )
            } else {
                (None, None)
            }
        }
        SegmentState::RestartPrep => {
            // D5.1：首个准备段即使零位移也发静止 ball；其后「稳定可省」。本切片**每段都发**
            // 静止锚点（与 legacy 2Hz 的 prep beat 同语义，viewer seek 不依赖省略规则）。
            let target = st
                .restart_prep
                .as_ref()
                .map(|r| r.target)
                .unwrap_or((0.5, 0.5));
            (
                None,
                Some(BallState {
                    x: target.0,
                    y: target.1,
                    x2: target.0,
                    y2: target.1,
                    speed: 0.1,
                    loose: true,
                }),
            )
        }
        SegmentState::DeadBall => (None, None),
        SegmentState::OpenPlay | SegmentState::ShotSetup => (None, None),
    };

    if suppress_beat {
        // 重开准备判定段：不产 beat；不消费首段锚点（下一准备段发静止 ball）。
        st.pending_beat = None;
        return;
    }
    st.pending_beat = None;
    for m in &movers {
        st.last_emitted[m.id as usize] = (m.to_x, m.to_y);
    }
    st.set_pending_beat(main, ball, movers);
    if anchor {
        st.state_anchor_pending = false;
    }
    emit_segment(st, events, s, Some(dt));
}

/// C1a S3a：`s` 是否 decision 边界（`D = {0.5 + 0.5m}`）。
///
/// 本切片 scheduler 的每个段边界都落在 decision 网格上（`next_decision_or_dur` 只会
/// 返回下一个 decision 或 `dur`），此函数是骨架的显式合同；S3b 起 beat 网格 `B` 也会
/// 进边界集合，届时非 decision 的 beat 边界不调 `decision_at`、不采样快照。
fn decision_due(s: f64) -> bool {
    let k = (s - DECISION_DT) / DECISION_DT;
    (k - k.round()).abs() < 1e-9
}

/// C1a S3a scheduler 骨架：段推进。
///
/// legacy 路径下整拍推进已在 `decision_at` 的 `tick_inner` 内完成；本函数是 S3b 起
/// `motion` 积分（dt ∈ {0.1, 0.2}）的固定接线位，本切片保持空实现。
fn integrate_or_legacy(_st: &mut MatchState, _s: f64, _dt: f64) {
}

/// C1a S3a：段边界统一 beat 发射点（**生产段唯一 `beat_event` 调用点**）。
///
/// 每个边界至多 flush 一条：各 producer 在 emit/finalize/advance 内写
/// [`MatchState::pending_beat`]，本函数在该边界所有非 beat 事件之后 take 并 push。
/// 重开判定段（finalize 进入 restart_prep、corner/throw-in 等）不写 pending → 不产 beat。
fn emit_segment(st: &mut MatchState, events: &mut Vec<Event>, s: f64, dt: Option<f64>) {
    if let Some(mut p) = st.pending_beat.take() {
        // C1a S3c：连续状态段一律携带段长（design D2.3 `dt ∈ {0.1,0.2}` / 终场短段）；
        // legacy 2Hz（shot_setup）保持无 dt 的旧语义。
        p.dt = dt;
        events.push(beat_event(s, p.dt, p.main, p.ball, p.movers));
    }
}

/// 旧 `tick` 函数体（S2a 原样保留；由 [`tick`] 包装并在尾部建桥）。
///
/// `obs` 只被**透传**给下游 emit/finalize 提交点，本函数自身不读它做任何判断
/// （P15：recorder 不得参与决策）。
fn tick_inner(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    // P31 D3 liveness：「距上次 meaningful action 的 tick 数」——每 decision 窗口 +1 已上移到
    // `scheduler_advance` 的 A 阶段（finalize）**之前**（D2.2 阶段顺序），使同一边界上的
    // `finalize_highlight` 归零不会被 decision 阶段覆盖。任何 meaningful action（见
    // `note_meaningful_action` 的调用点）把计时归零：产 meaningful 事件的 tick 结束于 0，
    // 其余 tick 结束于「上一 tick + 1」。时钟按**真实时间**推进（高亮飞行 / 重开准备 /
    // 死球都计入），语义是「多久没发生事了」。
    // P29 射门冷却倒计时：每 tick 衰减 1（零 RNG、零事件；在 `emit_shot_highlight` 射门时重置
    // 为 `SHOT_COOLDOWN_TICKS`）。放在最前，任何状态下都推进，冷却语义与比赛进程绑定。
    st.shot_cooldown_ticks = st.shot_cooldown_ticks.saturating_sub(1);
    // P30 三层 cooldown（D1）衰减（零 RNG、零事件）：defender 级剩余冷却 / pair 级接触年龄 /
    // 全局犯规冷却 / 持球者压迫状态，全部每 tick 无条件推进（放在最前，任何状态下都衰减——
    // 犯规后下一 tick 通常进入任意球 `restart_prep`，若只在该分支外递减则冷却永不推进）。
    for c in st.tackle_cooldown.iter_mut() {
        *c = c.saturating_sub(1);
    }
    if st.last_contact_pair.is_some() {
        st.contact_age_ticks = st.contact_age_ticks.saturating_add(1);
    }
    st.foul_cooldown_ticks = st.foul_cooldown_ticks.saturating_sub(1);
    st.pressure_state_ticks = st.pressure_state_ticks.saturating_sub(1);
    // C1a S3c：高亮 finalize 在任意 0.1s 网格；射门槽的 `sample_shot_target` 属于
    // decision 边界 RNG，在这里（下一个 decision）消费并转入 shot_setup。
    // **必须等高亮结束**（forward pass 的 `PassCaught` finalize 才把 carrier 换成接球者）；
    // 飞行期 carrier 仍是传球者，若在此消费会把 shot_setup 建在传球者身上并在高亮中推进。
    if st.segment_mode && st.shot_pending_after_pass && st.highlight.is_none() && st.carrier >= 0 {
        st.shot_pending_after_pass = false;
        let receiver = st.carrier;
        let dist = dist_to_goal_m(st, receiver);
        let target = sample_shot_target(rng);
        let already_in_range = dist <= target;
        st.shot_setup = Some(ShotSetup::new(target, already_in_range));
        if already_in_range {
            enter_shot_window(st, dist);
        }
    }
    // 1. 死球阶段（transition 不在此阶段，进球/死球已清除）
    if st.dead_ball.is_some() {
        set_ball_pos_norm(st, (0.5, 0.5)); // 死球/准备/kickoff：球在中圈附近（队形目标用）
        assert_opportunity_not_leaked(st, OpportunityReason::DeadBall); // D1 防御网：死球
        if st.segment_mode {
            advance_dead_ball_decision(st, rng, events, t, obs);
        } else {
            advance_dead_ball(st, rng, events, t, obs);
        }
        return;
    }
    // 1b. 重开准备期（RestartPrep，非 DeadBall）：角球/界外球发球者走位 + 球停固定点
    if st.restart_prep.is_some() {
        set_ball_pos_norm(st, st.restart_prep.as_ref().unwrap().target); // 球停固定点（角旗/出界点），队形目标用
        assert_opportunity_not_leaked(st, OpportunityReason::Restart); // D1 防御网：重开
        if st.segment_mode {
            advance_restart_prep_decision(st, rng, events, t, obs);
        } else {
            advance_restart_prep(st, rng, events, t, obs);
        }
        return;
    }
    // 1c. P9 射门推进：carrier 向球门带球推进，到射程或步数上限后射门（推进期间 slot 时钟暂停）
    if st.shot_setup.is_some() {
        // D1：推进期间持球段被打断，机会失效（推进结束接射门 → 新持球段重新开机会）
        invalidate_action_opportunity(st, OpportunityReason::PlayBroken);
        advance_shot_setup(st, rng, events, t, obs);
        return;
    }
    // transition 窗口统一递减（高亮/松散球/开放比赛都走，窗口从武装 tick 起算不延长）：
    // ticks_left == 1 时本 tick 清除（不再 transition）；>1 递减保持本 tick 生效。
    if let Some(tr) = &mut st.transition {
        if tr.ticks_left <= 1 {
            st.transition = None;
        } else {
            tr.ticks_left -= 1;
        }
    }
    // 2. 高亮进行中
    let hl_end = st.highlight.as_ref().map(|h| h.t_end);
    if let Some(t_end) = hl_end {
        // D1：高亮飞行/交接都是持球段的打断 → 机会失效（须在高亮分支内，否则会每 tick 误杀）
        invalidate_action_opportunity(st, OpportunityReason::PlayBroken);
        if st.segment_mode {
            // S3c：finalize 由 `process_boundary_events` 在第一个 ≥ t_end 的 0.1s 网格
            // 边界执行；decision 这里只做零 RNG 的机会失效（目标规划在 scheduler 里）。
            let _ = t_end;
        } else if t >= t_end {
            finalize_highlight(st, rng, events, t, obs);
        } else {
            // 高亮飞行中：beat 只含 movers（参与者排除，无 main/ball）
            set_ball_pos_norm(st, highlight_ball_end(st.highlight.as_ref().unwrap()));
            let excluded: Vec<i32> = st.highlight.as_ref().unwrap().participants.iter().map(|(id, _)| *id).collect();
            let movers = beat_movers(st, rng, t, &excluded, &excluded);
            st.set_pending_beat(None, None, movers);
        }
        return;
    }
    // 3. 松散球（D1 防御网：无持球者却仍有存活机会 = 漏）
    if st.loose.is_some() {
        set_ball_pos_norm(st, st.loose.as_ref().unwrap().pos);
        assert_opportunity_not_leaked(st, OpportunityReason::PlayBroken);
        if st.segment_mode {
            advance_loose_decision(st, rng, events, t, obs);
        } else {
            advance_loose(st, rng, events, t, obs);
        }
        return;
    }
    // 4. 开放比赛：**自然 deadline 是唯一节拍源**（P31 D1：槽位时钟 / 持球超时触发源已删）。
    //    每个 tick 推进一次机会生命周期：未开则开、到期则评估（carrier 几何决策 + 防守竞争）
    //    并结算执行；未到期则产普通带球 beat。transition 期间只产 main + movers（不评估）。
    if st.transition.is_some() {
        assert_opportunity_not_leaked(st, OpportunityReason::PlayBroken); // D1 防御网：攻防转换窗口
        emit_beat_with_main_or_plan(st, rng, events, t);
    } else {
        // P30：犯规不再独立判定——它并入自然 deadline 的防守动作打分（`maybe_open_foul` 已删），
        // 与抢断同窗口竞争（D4）。自然 deadline 结算可能是抢断/犯规/封堵/跟防（D2/D5）。
        let plan = advance_action_opportunity(st, rng);
        execute_action_resolution(st, rng, events, t, plan, obs);
    }
}

/// 高亮结局对应的球终点（归一化；`highlight_ball_end` 与 S4 的 `ball_end` 共用）。
fn outcome_ball_end(outcome: &HighlightOutcome) -> (f64, f64) {
    match outcome {
        HighlightOutcome::PassCaught { catch_pos, .. } => *catch_pos,
        HighlightOutcome::PassIntercepted { at, .. } => *at,
        HighlightOutcome::PassLost { land, .. } => *land,
        HighlightOutcome::ShotGoal { ball_end, .. } => *ball_end,
        HighlightOutcome::ShotSavedCaught { save_pos, .. } => *save_pos,
        HighlightOutcome::ShotSavedRebound { rebound_from, .. } => *rebound_from,
        HighlightOutcome::ShotOffTarget { .. } => (0.02, 0.5),
        HighlightOutcome::GoalKick { land, .. } => *land,
        HighlightOutcome::TackleSuccess { loose, .. } => *loose,
        HighlightOutcome::TackleFail { contact, .. } => *contact,
        // P27：out_pos 存真实越界值（可 <0 / >1），但回灌模拟的球位必须留在场内——
        // 否则 formation_target 的 ball 项会让 22 人跑位目标越界，经 nearest_* 阈值级联改写全流
        // （探针实测：改这一处即 5/10 seed 事件数漂移）。事件字段仍用原始 out_pos 输出。
        HighlightOutcome::PassOutOfPlay { out_pos, .. } => (clamp01(out_pos.0), clamp01(out_pos.1)),
        HighlightOutcome::CornerAward { rebound_from, .. } => *rebound_from,
        HighlightOutcome::CornerKick { land, .. } => *land,
        HighlightOutcome::Clearance { land, .. } => *land,
    }
}

/// 高亮期间球位置（队形目标用）：按结局的球终点推导
fn highlight_ball_end(h: &Highlight) -> (f64, f64) {
    outcome_ball_end(&h.outcome)
}

/// 开放比赛 tick：产 main（carrier 带球）+ movers。
/// P34（#53 D2）统一分离路径：carrier 候选 + mover 候选 → 同一分离 solver → 统一写回。
/// `main.x/y` 保留起点；`main.x2/y2` 与 `st.pos[carrier]`/`ball_pos`/`carrier_from`/
/// `last_emitted[carrier]` 全部取分离后终点（五处一致，缺一即事件与状态不一致）。
fn emit_beat_with_main(st: &mut MatchState, rng: &mut SeededRng, _events: &mut Vec<Event>, t: f64) {
    let main = carrier_move(st, rng);
    // `ball_pos` 先按候选更新：`compute_mover_candidates` 的队形目标读它（与重构前
    // 「先写 st.pos[carrier] 再置 ball_pos 再算 movers」的读取顺序一致）。carrier 自身
    // 的候选终点经 `extras` 进入统一分离，**不**提前写 `st.pos`（起点须保持为分离输入）。
    set_ball_pos_norm(st, (main.x2, main.y2));
    // carrier（普通带球）也豁免扫掠侧推：它是进攻驱动者，横向推移会改变推进/射门几何。
    let movers = beat_movers_main(st, rng, t, main.subject, (main.x2, main.y2), true);
    // 分离后的 carrier 终态（分离可能把 carrier 推离队友）→ 同步 main 与状态。
    let main = sync_main_after_commit(st, main, true);
    st.set_pending_beat(Some(main), None, movers);
}

/// carrier 带球（main）**候选相**：多数 tick 零位移控球/短带，步进 ≤ speed×DECISION_DT；
/// transition 期间高速前插。
///
/// **P34 重构（#53 D2）**：本函数只消费 RNG、产候选终点，**不写 `st.pos`/`carrier_from`/
/// `last_emitted`**（重构前直接写这三处 + 返回 main）。RNG 消费顺序与位置**逐位不变**——
/// 随机数仍在本函数内抽取，故 golden 只在分离推移处漂移，不因重排而漂。
/// 提交（写入 st.pos 并回填 main.x2/y2）由调用方在统一分离后完成。
/// C3（R2）：让**传球飞行时长**填满本 tick（填充时长 = 0.95 拍；1 Hz = 0.95 s、2 Hz = 0.475 s）。
///
/// 背景：事件 `speed` 同时驱动两处——引擎 `t_end`（高亮结束 / finalize tick）与 viewer 的
/// 球飞行动画（`duration = 距离 / speed`）。实测引擎一次传球的飞行只有 0.2–0.8s，球到落点后
/// 到下一拍边界（1 Hz 下 1 s、2 Hz 下 0.5 s）之间**静止干等**（盲测选窗里占总静止时间约 15%）。
///
/// 规则：原飞行 `< 填充时长` 时改写到填充时长（`speed = 距离 / 填充时长`，RNG 抽取次数不变，
/// **不动任何决策输入**；`t_end = t + 填充时长`，高亮在**其后第一个 tick 边界** finalize
/// （2 Hz 下填充 0.475 s < 0.5 s ⇒ 仍是 t+1 拍），动力学逐位不变——由事件流哈希（掩掉 speed）
/// 守卫）；原飞行 ≥ 填充时长的长传保持原样（其跨 tick 飞行是真实语义，不能压）。
/// 返回 `(speed, flight)`：调用方必须同时用这两项的返回值（事件与 `t_end` 一致）。
///
/// **C1 2 Hz 决策（fill-to-tick，A 案）**：填充时长 = `0.95 × DECISION_DT`（2 Hz 下
/// 0.475 s），保持「每个 tick 内无死等」的原意。备选 fill-to-second（固定 0.95 s）实测：
/// 盲测包同窗球程相同（101.6 vs 101.0 m/24s），但 L2 传球速度契约违例 309/场 vs 48/场
/// （短传被拉长到 0.95 s → `dist/0.95 < 10 m/s`），故弃 B 取 A。A 的代价同样存在：
/// 2 Hz 下 < 4.75 m 的短传会被压到 < 10 m/s（seed 1 实测 48 例/场）——**L2 速度契约
/// 必须随 2 Hz 重标**（本步未改契约；读数见 note §9.2）。
/// C1a S3b：填拍的速度带 `[PASS_SPEED_MIN, PASS_SPEED_MAX)`（design D5.3，L2 契约）。
const PASS_SPEED_MIN: f64 = 10.0;
const PASS_SPEED_MAX: f64 = 25.0;
/// 速度带边界的浮点吸附容差：`1.9 / 0.19` 在 f64 下是 `9.999999999999998`，
/// 不带容差会把**设计上的** 10 m/s 边界误判出界。只吸收运算噪声，不吸收 1e-3 级偏移。
const PASS_SPEED_BAND_EPS: f64 = 1e-9;

fn tick_filling_flight(dist_m: f64, speed: f64) -> (f64, f64) {
    // C1a S3b（design D5.3）：填拍域定死为 `BEAT_DT`：0.95 × 0.2 = 0.19s。
    let beat_fill_flight_s = 0.95 * BEAT_DT;
    let flight = dist_m / speed;
    let filled_speed = dist_m / beat_fill_flight_s;
    // 速度带守卫：只有填拍后的速度落在 [10, 25) m/s 才填；否则保持原飞行时长
    // （可跨多个 beat），不得为填拍牺牲 L2 速度带。
    let filled_adj = filled_speed + PASS_SPEED_BAND_EPS;
    if flight < beat_fill_flight_s
        && dist_m >= 0.5
        && filled_adj >= PASS_SPEED_MIN
        && filled_adj < PASS_SPEED_MAX
    {
        (filled_speed, beat_fill_flight_s)
    } else {
        (speed, flight)
    }
}

/// C1a：carrier 目标规划（从旧 `carrier_move` 抽出，S2c 起为**米制**目标）。
///
/// **RNG 抽取顺序/次数逐位不变**：先 `roll` 一次；hold/GK 分支再抽 `ox`、`oy` 两次，
/// transition/普通分支再抽 `y` 一次。几何输入是 A1 桥后的 `st.pos_m`；旧归一化偏移
/// （0.03/0.05/±0.005）在 planner 入口经 `metric::norm_to_m` 一次性换算为米制。
/// 返回**未按 max_step 截断**的米制目标；步长公式在适配器 `carrier_move` 里。
fn plan_carrier_target(st: &mut MatchState, rng: &mut SeededRng) -> CarrierTarget {
    // S3b：planner 直接读 motion 权威的 `pos_m/ball_m`；所有非开放路径的位置写入
    // 已经过 `set_player_pos_norm`/`set_ball_pos_norm` 同步，无需入口镜像。
    let subject = st.carrier;
    let p = st.pos_m[subject as usize];
    let home = st.possession == 0;
    let is_gk = subject == 0 || subject == 21; // 门将持球恒零位移控球（不推进离门）
    // transition 期间新进攻方持球者前插（高速推进，经 main 表达）
    let in_transition = st.transition.as_ref().map_or(false, |tr| tr.attacking == st.possession);
    // P31 D3 接入点②：liveness 前插倾向——停滞越久，「原地小幅控球」的掷定阈值越低
    // （`forward_intent_bonus` 百分点），carrier 越倾向于向球门推进。这是护栏在**普通带球
    // 节拍**上的唯一落点：它只改 carrier 的移动目标，不产任何事件（推进仍可能被抢断/出界）。
    let forward_pp = forward_intent_pp(&liveness_profile(st.ticks_since_meaningful_action));
    // 接入点②的执行层绑定：记录**实际应用**的前插加成（恒 0 = 死代码）。
    st.opportunity_tally.liveness_forward_intent_pp_max =
        st.opportunity_tally.liveness_forward_intent_pp_max.max(forward_pp);
    let hold_pp = CARRIER_HOLD_PP.saturating_sub(forward_pp);
    let roll = rng.next_u64() % 100;
    // 抖动幅度按秒语义 ×DECISION_DT（1 Hz 时 = ±0.01 归一化）。
    let wob = DECISION_DT;
    let target_m = if is_gk || (!in_transition && roll < hold_pp) {
        let ox = ((rng.next_u64() % 21) as f64 / 1000.0 - 0.01) * wob;
        let oy = ((rng.next_u64() % 21) as f64 / 1000.0 - 0.01) * wob;
        let off = motion::metric::norm_to_m(ox, oy);
        motion::metric::clamp_to_pitch_m((p.0 + off.0, p.1 + off.1))
    } else if in_transition {
        // 反击：持球者前插（D2 的归一化偏移 0.05，在 planner 入口换算成米）。
        let dir = if home { 1.0 } else { -1.0 };
        let jitter_y = ((rng.next_u64() % 21) as f64 / 1000.0 - 0.01) * wob;
        let off = motion::metric::norm_to_m(dir * 0.05, jitter_y);
        motion::metric::clamp_to_pitch_m((p.0 + off.0, p.1 + off.1))
    } else {
        // 普通带球：归一化前插 0.03（x 向 ≈3.15 m）；y 抖动按秒语义 ×DECISION_DT。
        let dir = if home { 1.0 } else { -1.0 };
        let jitter_y = ((rng.next_u64() % 21) as f64 / 1000.0 - 0.01) * wob;
        let off = motion::metric::norm_to_m(dir * 0.03, jitter_y);
        motion::metric::clamp_to_pitch_m((p.0 + off.0, p.1 + off.1))
    };
    st.targets[subject as usize] = Some(Target { pos_m: target_m });
    st.target_action[subject as usize] = ActionKind::Dribble;
    st.target_mode[subject as usize] = MotionMode::Hold;
    CarrierTarget {
        subject,
        from: p,
        target: target_m,
        speed: CARRIER_SPEED_MS,
        touch_freq: 1.5,
    }
}

/// `carrier_move` 适配器（S2c：米制物理 + 归一化发射）。
///
/// 步长/截断在米制空间用 `distance_m` + `move_toward_m`；终点只在**发射**时
/// `m_to_norm` 回写 `MainAction`。本函数不消费 RNG（RNG 全在 `plan_carrier_target` 内）。
fn carrier_move(st: &mut MatchState, rng: &mut SeededRng) -> MainAction {
    let ct = plan_carrier_target(st, rng);
    let max_step_m = CARRIER_SPEED_MS * DECISION_DT;
    let d = motion::metric::distance_m(ct.from, ct.target);
    let end_m = if d > max_step_m {
        motion::metric::move_toward_m(ct.from, ct.target, max_step_m)
    } else {
        ct.target
    };
    let (x2f, y2f) = motion::metric::m_to_norm(end_m);
    // 起点是发射缓存 `st.pos`（与 ct.from 同源）；发射字段保持归一化协议。
    let p = st.pos[ct.subject as usize];
    MainAction {
        subject: ct.subject,
        x: p.0,
        y: p.1,
        x2: x2f,
        y2: y2f,
        speed: ct.speed,
        touch_freq: ct.touch_freq,
    }
}

// ---- p143r-v4 移动层（v3）：球导向跑位（弱化档）----
//
// 目标点从「角色基准 + 球侧平移」改为**以球为原点的相对块**：球在哪里，全队就在哪里
// 铺开。这条是「铁轨感消失」的机制来源——旧公式里球员只在水平方向随球平移 6%，
// 纵向几乎不动（轨迹是水平细线）；新公式让纵向也随球漂移。
//
// **弱化档**：以下取值是 v3-clean（WX0.6/WY1.0/SPREAD_X0.9）与事件层传球选择叠加后
// **主客进球方向反转**（home 控球 55% 却被对方约 2× 射门）的折中点——强档反转、
// 弱档（WX0.35）射门/抢断比失衡，本档是同一根轴上的中间解（见 change design.md §D2）。
/// 球相对块的**纵向混合权重**：目标 x = (旧目标)·(1−WX) + (球相对块 x)·WX。
const FORM_MIX_X: f64 = 0.5;
/// 球相对块的**横向混合权重**：目标 y 的混合，同上。
const FORM_MIX_Y: f64 = 0.7;
/// 横向**球的跟随度**：块心 y = 0.5 + (球 y − 0.5)·TRACK_Y。
const FORM_TRACK_Y: f64 = 0.3;
/// 纵向**角色铺开度**：块内球员 x 相对锚点的展开（>1 拉大纵深）。
const FORM_SPREAD_X: f64 = 0.8;
/// 横向**角色铺开度**：块内球员 y 相对中线的展开。
const FORM_SPREAD_Y: f64 = 1.3;
/// 主队块心 x（球在 x=0 时全队纵深的组织中心）；客队为 1−CTR_HOME。
const FORM_CENTER_HOME: f64 = 0.358;
const FORM_CENTER_AWAY: f64 = 0.642;
/// 块心随球的纵向牵引（沿进攻轴）：ctr = ctr0 + TRACK_X·(球 x − ctr0)。
const FORM_TRACK_X: f64 = 0.5;
/// 控球阶段的块心推进偏移（仅进攻方，沿进攻轴）——持球方整体压上。
const FORM_CENTER_OFFSET: f64 = 0.033;
/// 进攻方/防守方的块心偏移符号（+1 = 进攻方压上、防守方回收）。
const FORM_ATTACK_SIGN: f64 = 1.0;
/// 个体抖动（归一化）：每个球员一个**由 id 与停滞秒数决定**的确定性正弦偏移——
/// 打破「同队目标完全同步」（全队共用一路信号 → 必然同步的观感问题）。
const FORM_INDIV: f64 = 0.08;
/// 个体抖动的周期（秒）。停滞秒数按 2π/周期 映射到相位。
const FORM_PHASE_PERIOD_S: f64 = 90.0;
/// 个体抖动相位的 id 步长（弧度）——不同 id 相位错开。
const FORM_PHASE_ID_STEP: f64 = 37.0;

/// 是否防线球员（静态身份，default_lineup 基准）
fn is_defender(st: &MatchState, id: i32) -> bool {
    if id <= 10 { st.home_defenders.contains(&id) } else { st.away_defenders.contains(&id) }
}

/// 队形目标（P5 S1）：目标 = 角色基准 + 队形偏移(球位置, 控球阶段, 球侧)。
/// 防线随球前压/回撤（不越过球、不塌缩到 base 之后）；全队随球侧平移；控球阶段压上；transition 队形偏移放大。
/// **门将不走本函数**（调用方 `compute_mover_candidates` 跳过 id 0/21，门将目标单独算，见常量 `GK_COME_OUT_SLOPE`）。
// ---- EXP1：数据拟合的「球队块定律」实验（只在本 worktree）----
// 真实锚：Metrica 2 场逐帧、非门将 10 人、离本方门线米制（含控球代理相位）。
// 拟合产物：本地真实 tracking 数据分析（口径与 P38 判据一致，离线拟合，仅本 worktree）。
// 控球方块心 = 21.03 + 0.607·球距本方门线；失球方 = 12.21 + 0.631·球距本方门线。
// 纵深(q10-q90) / 宽度(max-min) 按球深度 7 节点线性插值；横向重心 = 34 + 0.32·(球y−34)。
const EXP1_BALL_NODES: [f64; 7] = [7.5, 22.0, 36.5, 52.5, 68.5, 83.0, 97.5];
const EXP1_SPAN_ATT: [f64; 7] = [23.3, 25.4, 25.5, 26.2, 26.9, 29.9, 32.6];
const EXP1_SPAN_DEF: [f64; 7] = [24.8, 25.2, 23.7, 24.7, 25.4, 27.9, 28.8];
const EXP1_WIDTH_ATT: [f64; 7] = [33.3, 38.9, 45.5, 47.0, 45.1, 40.8, 37.6];
const EXP1_WIDTH_DEF: [f64; 7] = [29.2, 34.7, 37.0, 41.3, 41.2, 39.5, 34.1];
const EXP1_LATERAL_TRACK: f64 = 0.70;
/// default_lineup 的 y 跨 0.2..0.8 ⇒ 40.8m；用它把「宽度(max-min)」换算成 y 铺开系数。
const EXP1_BASE_Y_SPAN_M: f64 = 40.8;
/// 10 人均匀铺满 [0,S] 时 q10-q90 = 0.889·S（n=10 线性插值）。
const EXP1_HD_TO_FULL: f64 = 0.889;

fn exp1_interp(nodes: &[f64; 7], x: f64) -> f64 {
    if x <= EXP1_BALL_NODES[0] {
        return nodes[0];
    }
    if x >= EXP1_BALL_NODES[6] {
        return nodes[6];
    }
    for i in 0..6 {
        let (x0, x1) = (EXP1_BALL_NODES[i], EXP1_BALL_NODES[i + 1]);
        if x <= x1 {
            let t = (x - x0) / (x1 - x0);
            return nodes[i] * (1.0 - t) + nodes[i + 1] * t;
        }
    }
    nodes[6]
}

/// [EXP1] 球队块定律版队形目标：块心随球、深度/宽度按球位、横向重心跟球。
/// 门将不走本函数（调用方跳过 id 0/21）。
///
/// **S2c 米制输入**：球位读 A1 桥后的 `st.ball_m`（米），内部纵深/宽度几何全米制；
/// 输出仍沿用旧**归一化**目标形状，由 `plan_mover_targets` 入口唯一 `norm_to_m` 换算。
fn formation_target(st: &MatchState, id: i32) -> (f64, f64) {
    let base = st.lineup[id as usize];
    let home = id <= 10;
    let my_attack = (home && st.possession == 0) || (!home && st.possession == 1);
    let ball_own_m = if home {
        st.ball_m.0
    } else {
        PITCH_LENGTH_M - st.ball_m.0
    };
    // 静态纵深排名（0 = 最靠后）：用 default_lineup 的基准 x 排序，保证每球员身份固定。
    let mut order: Vec<i32> = if home { (1..=10).collect() } else { (11..=20).collect() };
    order.sort_by(|&a, &b| {
        let own = |pid: i32| {
            let bx = st.lineup[pid as usize].0;
            if home { bx } else { 1.0 - bx }
        };
        own(a).partial_cmp(&own(b)).unwrap().then(a.cmp(&b))
    });
    let rank = order.iter().position(|&p| p == id).unwrap_or(0) as f64;
    let (c_int, c_slope, span_nodes, width_nodes) = if my_attack {
        (21.03, 0.607, &EXP1_SPAN_ATT, &EXP1_WIDTH_ATT)
    } else {
        (12.21, 0.631, &EXP1_SPAN_DEF, &EXP1_WIDTH_DEF)
    };
    let center_own = c_int + c_slope * ball_own_m;
    let span_q = exp1_interp(span_nodes, ball_own_m);
    let full_span = span_q / EXP1_HD_TO_FULL;
    let x_own = (center_own - full_span * 0.5 + full_span * rank / 9.0)
        .clamp(1.0, PITCH_LENGTH_M - 1.0);
    let tx = if home { x_own / PITCH_LENGTH_M } else { 1.0 - x_own / PITCH_LENGTH_M };
    // 横向：球队重心跟球（实测增益 0.32）+ 角色横向铺开（宽度按球深度）。
    let ball_y_m = st.ball_m.1;
    let width_m = exp1_interp(width_nodes, ball_own_m);
    let cy_m = PITCH_WIDTH_M * 0.5 + EXP1_LATERAL_TRACK * (ball_y_m - PITCH_WIDTH_M * 0.5);
    let y_m = cy_m + (base.1 - 0.5) * PITCH_WIDTH_M * (width_m / EXP1_BASE_Y_SPAN_M);
    // 保留个体抖动（横向），避免全队完全同步。
    let phase = (st.ticks_since_meaningful_action as f64 * DECISION_DT
        + id as f64 * FORM_PHASE_ID_STEP)
        * (6.28318 / FORM_PHASE_PERIOD_S);
    let iy = (phase + id as f64 * 1.3).cos() * FORM_INDIV;
    let ty = (y_m / PITCH_WIDTH_M + iy).clamp(0.02, 0.98);
    (tx.clamp(0.02, 0.95), ty)
}

// ---- B 层（实验）：无球目标调整层 ----
//
// 在 A 层「球队块定律」给出的基准目标之上，加一层**随赛况的个体调整**：
//   B1 分区触发：球位归一化 3×3（按攻守方向镜像）→ 每条线一个调整类别（保持/收拢/收敛）；
//   B2 参考点收敛：目标 = 基准 + 朝参考点单位向量 × max(距离 − 停距, 0) × 收敛系数；
//   B3 单人追抢：每队每拍至多 1 名追抢者（选人成本 = 到球距离 + 时段固定的换人扰动）；
//   B4 角色横向档位：5 档离散横向偏移，球位三区切换时档位变化。
//
// 依据：本地真实 tracking 分析（离线拟合，仅本 worktree）——个体横向方差约占 1/3，
// 「相对队友的横向位置」主要由参考点驱动。参数全部为**先验、待标定**；
// 本层只改 mover 目标点，不新增事件类型、不改 tick/beat、不改事件层决策。
const B_ENABLE: bool = false;
/// B1 调整类别：0 = 保持（不改目标）/ 1 = 收拢（横向向本队重心收）/ 2 = 收敛（朝参考点）。
const B_HOLD: u8 = 0;
const B_COMPACT: u8 = 1;
const B_CONVERGE: u8 = 2;
/// B1 球位 3×3 分区 → 每线调整类别（先验，待标定）。
/// 下标：[球纵深三区（0 本方 / 1 中场 / 2 对方）][球横向三区（0 左 / 1 中 / 2 右）][线（def/mid/att）]。
/// 先验：球在本方三区 → 后卫线收敛、中场收拢；球在中场 → 中场收敛；球在对方三区 → 锋线收敛（反抢）。
const B_ZONE_CATEGORY: [[[u8; 3]; 3]; 3] = [
    [[2, 1, 0], [2, 1, 0], [2, 1, 0]],
    [[1, 2, 0], [1, 2, 0], [1, 2, 0]],
    [[1, 1, 2], [1, 1, 2], [1, 1, 2]],
];
/// B1 反侧加成：球员站在球的异侧时调整类别 +1（封顶收敛）——让「谁动」依赖球的横向位置。
const B_FAR_SIDE_BONUS: u8 = 1;
/// B2 收敛停距（米，先验 4–7）：到参考点不足该距离就不动，避免全队挤上球。
const B_PRESS_MARGIN_M: [f64; 3] = [4.5, 5.0, 6.0];
/// B2 收敛比例（先验 0.4–0.7）。
const B_CONVERGE_GAIN: [f64; 3] = [0.55, 0.60, 0.65];
/// B2 纵向/横向分量权重：横向收敛是本层的主目标；纵向保持（保护 P38 纵深/间距结构）。
const B_CONVERGE_X_GAIN: f64 = 0.0;
const B_CONVERGE_Y_GAIN: f64 = 1.0;
/// B2 收拢：横向朝本队外场重心收（只动 y）；停距/增益更保守。
const B_COMPACT_MARGIN_M: f64 = 2.0;
const B_COMPACT_GAIN: f64 = 0.35;
/// B3 单人追抢：停距（米，S2c 起米制；旧归一化 0.06 ≈ 6m）与换人扰动时段（秒）。
const B_CHASER_STOP_DIST_M: f64 = 6.0;
const B_CHASER_HOLD_S: f64 = 6.0;
/// B3 换人扰动幅度（米）：时段内固定，用于抑制「每拍换人」。
const B_CHASER_SWITCH_M: f64 = 2.5;
/// B4 角色横向档位（第二增量）：5 档离散横向偏移（米），球位三区切换时档位变化。
/// 与「全队统一跟球系数」不同：每个角色有独立方向，档位是个体台阶而非全队缩放。
const B_LANE_ENABLE: bool = true;
const B_LANE_STEP_M: f64 = 5.0;
/// 每角色的档位方向（+1 随球侧 / 0 不动 / −1 反向拉扯空间），下标 [中卫, 边卫, 中前卫, 边前卫, 前锋]。
const B_LANE_DIR: [f64; 5] = [1.0, 1.0, -1.0, -1.0, 1.0];
/// 档位对球纵深（球位三区）的响应：球在本方三区 / 中场 / 对方三区的额外档位。
const B_LANE_DEPTH_DIR: [f64; 5] = [0.0, 0.0, 0.0, 0.0, 1.0];

/// B 层用：球员所属线（0 后卫 / 1 中场 / 2 前锋），按静态基准归线。
fn b_line_of(st: &MatchState, id: i32) -> usize {
    if is_defender(st, id) {
        return 0;
    }
    let base_own_x = if id <= 10 {
        st.lineup[id as usize].0
    } else {
        1.0 - st.lineup[id as usize].0
    };
    if base_own_x < 0.55 { 1 } else { 2 }
}

/// B 层用：确定性 0..1 扰动（纯整数哈希，零 RNG、不消费随机数序列）。
fn b_hash01(id: i32, epoch: i64) -> f64 {
    let mut x = (id as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (epoch as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x % 10_000) as f64 / 10_000.0
}

/// B4 用：5 个角色类（0 中卫 / 1 边卫 / 2 中前卫 / 3 边前卫 / 4 前锋）。
fn b_role_of(st: &MatchState, id: i32) -> usize {
    let base_y = st.lineup[id as usize].1;
    match b_line_of(st, id) {
        0 => if (base_y - 0.5).abs() < 0.1 { 0 } else { 1 },
        1 => if (base_y - 0.5).abs() < 0.15 { 2 } else { 3 },
        _ => 4,
    }
}

/// B 层主函数（第一增量）：只对**防守方**外场的基准目标做 B1/B2/B3 调整。
///
/// 约束：只在开放局生效（高亮/松散球/重开准备/攻防转换期一律跳过），且只改
/// `action == "run"` 的基准目标（close_down/chase/corner_prep/门将目标不被覆盖）。
fn b_layer_adjust_targets(
    st: &MatchState,
    targets: &mut [Option<(f64, f64)>],
    actions: &[String],
    excluded: &[i32],
    close_down_ids: &[i32],
    t: f64,
) {
    if !B_ENABLE {
        return;
    }
    if st.highlight.is_some() || st.loose.is_some() || st.restart_prep.is_some() || st.transition.is_some() {
        return;
    }
    // possession == 0 表示主队控球 ⇒ 防守方是客队；反之亦然。
    let def_home = st.possession != 0;
    let (lo, hi) = if def_home { (1i32, 10i32) } else { (11i32, 20i32) };
    // B1：球位 3×3（按该队攻守方向镜像），由米制球位归一化到分区。
    let ball_own_x = if def_home {
        st.ball_m.0 / PITCH_LENGTH_M
    } else {
        1.0 - st.ball_m.0 / PITCH_LENGTH_M
    };
    let col = ((ball_own_x * 3.0).floor() as i32).clamp(0, 2) as usize;
    let row = (((st.ball_m.1 / PITCH_WIDTH_M) * 3.0).floor() as i32).clamp(0, 2) as usize;
    // 本队外场横向重心（只读当前站位；用于 B2 收拢）。目标/位置均为米制。
    let mut cy_sum = 0.0;
    let mut cy_n = 0.0;
    for pid in lo..=hi {
        if st.sent_off[pid as usize] {
            continue;
        }
        cy_sum += st.pos_m[pid as usize].1;
        cy_n += 1.0;
    }
    let cy_m = if cy_n > 0.0 { cy_sum / cy_n } else { PITCH_WIDTH_M * 0.5 };
    let ball_y_m = st.ball_m.1;
    for id in lo..=hi {
        let idx = id as usize;
        if excluded.contains(&id) || id == st.carrier || st.sent_off[idx] {
            continue;
        }
        if actions[idx] != "run" {
            continue;
        }
        let base = match targets[idx] {
            Some(v) => v,
            None => continue,
        };
        let line = b_line_of(st, id);
        let mut cat = B_ZONE_CATEGORY[col][row][line];
        let base_y_m = st.lineup[idx].1 * PITCH_WIDTH_M;
        let same_side = (ball_y_m - PITCH_WIDTH_M * 0.5) * (base_y_m - PITCH_WIDTH_M * 0.5) > 0.0;
        if !same_side {
            cat = (cat + B_FAR_SIDE_BONUS).min(B_CONVERGE);
        }
        if cat == B_HOLD {
            continue;
        }
        let (mut tx, mut ty) = base;
        if cat == B_CONVERGE {
            let dx_m = st.ball_m.0 - base.0;
            let dy_m = st.ball_m.1 - base.1;
            let d = (dx_m * dx_m + dy_m * dy_m).sqrt();
            let margin = B_PRESS_MARGIN_M[line];
            if d > margin {
                let shift = (d - margin) * B_CONVERGE_GAIN[line];
                tx = base.0 + dx_m / d * shift * B_CONVERGE_X_GAIN;
                ty = base.1 + dy_m / d * shift * B_CONVERGE_Y_GAIN;
            }
        } else {
            // 收拢：只动横向，朝本队外场重心收（停距外的部分按增益收）。
            let dy_m = cy_m - base.1;
            let mag = dy_m.abs();
            if mag > B_COMPACT_MARGIN_M {
                ty = base.1 + dy_m.signum() * (mag - B_COMPACT_MARGIN_M) * B_COMPACT_GAIN;
            }
        }
        targets[idx] = Some((
            tx.clamp(0.02 * PITCH_LENGTH_M, 0.95 * PITCH_LENGTH_M),
            ty.clamp(0.02 * PITCH_WIDTH_M, 0.98 * PITCH_WIDTH_M),
        ));
    }
    // B3：单人追抢——仅当本拍还没有既有逼抢者时补 1 名；既有 OPEN_PRESS/transition 已选人则不重复。
    if close_down_ids.is_empty() && st.carrier >= 0 {
        let epoch = (t / B_CHASER_HOLD_S).floor() as i64;
        let mut best: Option<(f64, i32)> = None;
        for id in lo..=hi {
            let idx = id as usize;
            if excluded.contains(&id) || id == st.carrier || st.sent_off[idx] {
                continue;
            }
            if actions[idx] != "run" || targets[idx].is_none() {
                continue;
            }
            let d = motion::metric::distance_m(st.ball_m, st.pos_m[idx]);
            let cost = d + b_hash01(id, epoch) * B_CHASER_SWITCH_M;
            if best.map_or(true, |(bc, _)| cost < bc) {
                best = Some((cost, id));
            }
        }
        if let Some((_, cid)) = best {
            targets[cid as usize] = Some(close_down_stop_m(
                st.pos_m[cid as usize],
                st.ball_m,
                B_CHASER_STOP_DIST_M,
            ));
        }
    }
}

/// B4 角色横向档位（第二增量）：把球位三区量化为 5 档离散横向偏移，按角色方向叠加到基准 y。
///
/// 与「全队统一跟球系数」的区别：每个角色有独立方向，档位是**个体台阶**；
/// 只改 y（保护 P38 纵深/间距结构），双方、攻守两相位都生效。
fn b_lane_adjust_targets(
    st: &MatchState,
    targets: &mut [Option<(f64, f64)>],
    actions: &[String],
    excluded: &[i32],
) {
    if !B_LANE_ENABLE {
        return;
    }
    if st.highlight.is_some() || st.loose.is_some() || st.restart_prep.is_some() || st.transition.is_some() {
        return;
    }
    let col = (((st.ball_m.0 / PITCH_LENGTH_M) * 3.0).floor() as i32).clamp(0, 2) as f64;
    let row = (((st.ball_m.1 / PITCH_WIDTH_M) * 3.0).floor() as i32).clamp(0, 2) as f64;
    for id in 0..22i32 {
        if id == 0 || id == 21 {
            continue;
        }
        let idx = id as usize;
        if excluded.contains(&id) || id == st.carrier || st.sent_off[idx] {
            continue;
        }
        if actions[idx] != "run" {
            continue;
        }
        let base = match targets[idx] {
            Some(v) => v,
            None => continue,
        };
        let role = b_role_of(st, id);
        let level = 2.0
            + B_LANE_DIR[role] * (row - 1.0) * 2.0
            + B_LANE_DEPTH_DIR[role] * (col - 1.0);
        let level = level.clamp(0.0, 4.0);
        let off_m = (level - 2.0) * B_LANE_STEP_M;
        // 目标是米制：横向偏移直接加米。
        let ty = (base.1 + off_m).clamp(0.02 * PITCH_WIDTH_M, 0.98 * PITCH_WIDTH_M);
        targets[idx] = Some((base.0, ty));
    }
}

/// 角球准备期站位目标：攻方禁区包抄（贴近门线、y 分散）、防方回防（禁区前沿到门线之间）。
/// 发球者已单独走位到角旗（compute_movers 排除）。用 id 哈希在禁区纵向分散，避免全挤一起。
fn corner_setup_target(st: &MatchState, id: i32) -> (f64, f64) {
    let attacking_home = st.possession == 0;
    let home = id <= 10;
    let is_attacker = (attacking_home && home) || (!attacking_home && !home);
    // 禁区 x 范围：home 攻 [0.84, 0.98] / away 攻 [0.02, 0.16]
    let (zone_x0, zone_x1) = if attacking_home { (0.84, 0.98) } else { (0.02, 0.16) };
    // y 分散：0.2-0.8（用 id 确定性偏移，同队球员不重叠）
    let y = 0.2 + ((id as u64 * 7) % 60) as f64 / 100.0;
    if is_attacker {
        // 攻方包抄：贴近门线（zone 内侧）
        let x = if attacking_home {
            zone_x1 - ((id as u64 * 3) % 6) as f64 / 100.0
        } else {
            zone_x0 + ((id as u64 * 3) % 6) as f64 / 100.0
        };
        (clamp01(x), y)
    } else {
        // 防方回防：禁区前沿到门线之间分散
        let x = if attacking_home {
            zone_x0 + ((id as u64 * 5) % 10) as f64 / 100.0
        } else {
            zone_x1 - ((id as u64 * 5) % 10) as f64 / 100.0
        };
        (clamp01(x), y)
    }
}

/// close_down 停点（米制）：向 `target_m` 逼近，但停在 `target_m` 附近 `stop_m` 米处
/// （不贴身/不进入拾取半径）。`stop_m` 由调用方按场景给（transition 2m / 开放局逼抢 5m）。
/// 零 RNG，纯几何；输入/输出均为米制。
fn close_down_stop_m(from: (f64, f64), target: (f64, f64), stop_m: f64) -> (f64, f64) {
    let d = motion::metric::distance_m(from, target);
    if d <= stop_m || d < 1e-9 {
        return from;
    }
    let ux = (target.0 - from.0) / d;
    let uy = (target.1 - from.1) / d;
    (from.0 + ux * (d - stop_m), from.1 + uy * (d - stop_m))
}

/// transition/逼抢：距 `target_m` 最近的 n 名外场（close_down 执行者）。
///
/// **米制域内的各向异性选人度规（S2c 回带，owner 决定）**：位置仍读 A1 桥后的
/// `st.pos_m`（米制域），但排序恢复 S2b `dist_norm` 的 y 权重 `k = 105/68`：
/// `d = dx² + (k·dy)²`。旧归一化欧氏距离 `sqrt(dx_norm² + dy_norm²)` 换到米制正是
/// `sqrt(dx² + (105/68·dy)²)/105`——所以这是**同一战术选人口径**，不是退回归一化坐标。
///
/// 理由：S2c 一度把这里改成各向同性米制距离，close_down 选人随之改变，实测打破
/// `l1_tackle_dilution_and_slot_mix`（全 200 T2 跌破带）与 P31 停滞上限；该选人度规
/// 属于 S2b 既有行为契约，不在米制迁移的语义范围内。决策/步进仍全米制。
fn pick_close_down_players(st: &MatchState, defend_team: u32, target_m: (f64, f64), n: usize) -> Vec<i32> {
    // 米制域内复现 S2b 归一化欧氏的 y 轴权重（105/68）。
    let k = PITCH_LENGTH_M / PITCH_WIDTH_M;
    let mut cand: Vec<(f64, i32)> = Vec::new();
    for id in 0..22i32 {
        let is_team = if defend_team == 0 { id <= 10 } else { id >= 11 };
        if !is_team { continue; }
        if id == 0 || id == 21 { continue; } // 门将不 close_down
        if id == st.carrier { continue; }
        if st.sent_off[id as usize] { continue; } // 罚下球员不逼抢
        let dx = st.pos_m[id as usize].0 - target_m.0;
        let dy = st.pos_m[id as usize].1 - target_m.1;
        let d = dx * dx + (k * dy) * (k * dy);
        cand.push((d, id));
    }
    cand.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    cand.iter().take(n).map(|(_, id)| *id).collect()
}

/// 门球开大脚落点：中场偏对方半场，中线和对方禁区前之间随机波动。
/// 禁区前 = 对方禁区边缘外侧（home 禁区 x∈[0,0.16]，away 禁区 x∈[0.84,1]），落点钳到禁区外。
fn goal_kick_land(st: &MatchState, rng: &mut SeededRng, kicking_possession: u32) -> (f64, f64) {
    // C1a S3c：门球由**对方**门将开；方向必须按开球方 possession 判（legacy 在调用前
    // 已把 possession 切到门将队；S3c 的预掷发生在射门/出界 decision，possess 仍是
    // 最后触球方，故显式传 `1 - st.possession`）。
    let dir = if kicking_possession == 0 { 1.0 } else { -1.0 };
    // home 开大脚（dir=+1）：落点 x∈[0.5, 0.84-0.02]；away 开大脚（dir=-1）：x∈[0.16+0.02, 0.5]
    let (lo, hi) = if dir > 0.0 { (0.50, 0.82) } else { (0.18, 0.50) };
    // 落点避开球员（≥2×pickup 半径）：开大脚应是争抢球，避免落在球员脚下立即拾取（p6 语义）
    for _ in 0..8 {
        let x = lo + (rng.next_u64() % 100) as f64 / 100.0 * (hi - lo);
        let y = 0.2 + (rng.next_u64() % 60) as f64 / 100.0;
        let (cx, cy) = (clamp01(x), clamp01(y));
        let land_m = motion::metric::norm_to_m(cx, cy);
        let clear = st.pos_m.iter().all(|&p_m| {
            motion::metric::distance_m(p_m, land_m) > PICKUP_RADIUS_METERS * 2.0
        });
        if clear {
            return (cx, cy);
        }
    }
    let x = lo + (rng.next_u64() % 100) as f64 / 100.0 * (hi - lo);
    let y = 0.2 + (rng.next_u64() % 60) as f64 / 100.0;
    (clamp01(x), clamp01(y))
}

/// 新进攻方（attacking 方）前插最深的外场球员位置（门前/禁区前沿），**米制**。
/// 评分：x 深度为主（离对方球门越近越好）+ y 偏离中线为次（中路禁区优先，避免贴边路）。
/// S2c 起读 `st.pos_m`，返回米制点（下游 `close_down_stop_m` 不再经过归一化）。
fn attacking_forward_m(st: &MatchState, attacking: u32) -> (f64, f64) {
    let goal_x = if attacking == 0 { PITCH_LENGTH_M } else { 0.0 };
    let mut best = (PITCH_LENGTH_M * 0.5, PITCH_WIDTH_M * 0.5);
    let mut best_score = f64::MAX;
    for id in 0..22i32 {
        let is_team = if attacking == 0 { id <= 10 } else { id >= 11 };
        if !is_team { continue; }
        if id == 0 || id == 21 { continue; }
        let p = st.pos_m[id as usize];
        let depth = (p.0 - goal_x).abs();
        let central = (p.1 - PITCH_WIDTH_M * 0.5).abs();
        let score = depth + central * 0.3; // 深度为主，中路为次
        if score < best_score { best_score = score; best = p; }
    }
    best
}

/// C1a：无球目标规划（从旧 `compute_mover_candidates` 抽出的**目标层**）。
///
/// 目标 = 队形目标（`formation_target`，旧归一化输出在入口经唯一 `norm_to_m` 换算），
/// transition 期间 close_down 覆盖；target 层 repulsion 修正同队目标间距；门将目标单独算。
/// **S2c 起目标、距离、步长全部米制**；本函数消费 **0 次 RNG**（`rng` 参数为 S3 签名预留），
/// 只写 `st.targets/target_action/target_mode`，不写 `st.pos`、不产 mover。
fn plan_mover_targets(st: &mut MatchState, rng: &mut SeededRng, t: f64, excluded: &[i32]) -> Vec<Option<Target>> {
    let _ = rng;
    // S3b：planner 直接读 motion 权威的 `pos_m/ball_m`（无入口镜像桥）。
    // transition 期间：新防守方 2 名就近外场 close_down（覆盖队形目标）。
    // 目标按来源区分：tackle → 球位（松散球/持球者）；save-caught → 新进攻方就近前插球员（门前/禁区前沿）
    let (close_down_ids, close_down_target_m): (Vec<i32>, (f64, f64)) = if let Some(tr) = &st.transition {
        let target = match tr.source {
            TransitionSource::Tackle => st.ball_m,
            TransitionSource::SaveCaught => attacking_forward_m(st, tr.attacking),
        };
        (pick_close_down_players(st, 1 - tr.attacking, target, 2), target)
    } else if OPEN_PRESS_N > 0 {
        // [p143r-v4 / def] 开放局逼抢：指派离球最近的 N 名防守外场逼近持球者
        // （停在 `OPEN_PRESS_STOP_M`）。门控 `OPEN_PRESS_GATE`：仅球在防守方本方半场时才逼抢
        // ——避免攻方高位控球时守方前沿被拖成一条线（与 v3 球相对块叠加的已知副作用）。
        let def_home = st.possession != 0; // 防守方是否主队
        let ball_x_m = st.ball_m.0;
        let in_own_half = if def_home {
            ball_x_m < PITCH_LENGTH_M * 0.5
        } else {
            ball_x_m > PITCH_LENGTH_M * 0.5
        };
        let gate_ok = match OPEN_PRESS_GATE {
            0 => true,
            1 => in_own_half,
            2 => {
                if def_home {
                    ball_x_m < PITCH_LENGTH_M * 0.34
                } else {
                    ball_x_m > PITCH_LENGTH_M * 0.66
                }
            }
            _ => true,
        };
        if gate_ok && st.carrier >= 0 {
            let defender_team = if def_home { 0 } else { 1 };
            let t = st.pos_m[st.carrier as usize];
            (pick_close_down_players(st, defender_team, t, OPEN_PRESS_N), t)
        } else {
            (Vec::new(), st.ball_m)
        }
    } else {
        (Vec::new(), st.ball_m)
    };
    // 门球飞行期预判：GoalKick 高亮期间，双方各 1 名离落点最近的外场预判跑向落点（球落地前就开始争抢）
    let goal_kick_anticipate: Option<(f64, f64)> = match &st.highlight {
        Some(h) => match h.outcome {
            HighlightOutcome::GoalKick { land, .. } => Some(land),
            _ => None,
        },
        None => None,
    };
    let mut anticipate_ids: Vec<i32> = Vec::new();
    if let Some(land) = goal_kick_anticipate {
        // nearest_in_team 的入参仍是归一化（其内部读 pos_m + 米制距离）；只取 id，口径安全。
        anticipate_ids.push(nearest_in_team(st, land, 0));
        anticipate_ids.push(nearest_in_team(st, land, 1));
        anticipate_ids.retain(|id| *id >= 0 && !excluded.contains(id));
    }
    // 角球 battle：防方 chaser chase 落点（loose 启动时固定，避免胜者身份漂移）
    let battle_def_chaser: Option<i32> = match &st.loose {
        Some(l) => l.battle.map(|(_, def)| def),
        None => None,
    };
    // 角球准备期站位：RestartPrep 且 kind=Corner 时，攻方禁区包抄、防方回防（而非队形均匀站位）
    let corner_prep: bool = match &st.restart_prep {
        Some(r) => r.kind == RestartKind::Corner,
        None => false,
    };
    // 第一遍：算每个外场球员的目标点（门将单独处理）。以下 `targets` 全是米制。
    let mut targets: Vec<Option<(f64, f64)>> = vec![None; 22];
    let mut actions = vec!["run".to_string(); 22];
    // 注意：B 层调整放在第一遍之后、repulsion 之前（见下方 `b_layer_*` 调用）。
    for id in 0..22i32 {
        if excluded.contains(&id) || id == st.carrier { continue; }
        if st.sent_off[id as usize] { continue; } // 罚下球员不产目标（→ 不产 mover、不参与 repulsion）
        if id == 0 || id == 21 { continue; } // 门将最后单独处理
        if close_down_ids.contains(&id) {
            // transition 2m / 开放局逼抢 5m，均为米制停距。
            let stop_m = if st.transition.is_some() {
                CLOSE_DOWN_STOP_M
            } else {
                OPEN_PRESS_STOP_M
            };
            targets[id as usize] = Some(close_down_stop_m(
                st.pos_m[id as usize],
                close_down_target_m,
                stop_m,
            ));
            actions[id as usize] = "close_down".to_string();
        } else if anticipate_ids.contains(&id) {
            // 门球预判：跑向落点（球落地前争抢位），action='chase'。ball_m 高亮期 = 落点。
            targets[id as usize] = Some(st.ball_m);
            actions[id as usize] = "chase".to_string();
        } else if battle_def_chaser == Some(id) {
            // 角球 battle：防方 chaser 追逐落点（双追逐），action='chase'
            targets[id as usize] = Some(st.ball_m); // ball_m = 松散球落点
            actions[id as usize] = "chase".to_string();
        } else if corner_prep {
            // 角球准备期：攻方禁区包抄、防方回防（旧归一化目标 → 入口唯一换算）
            let ct = corner_setup_target(st, id);
            targets[id as usize] = Some(motion::metric::norm_to_m(ct.0, ct.1));
            actions[id as usize] = "run".to_string();
        } else {
            // 队形目标：旧归一化输出（内部读 ball_m 米制输入）→ 入口唯一换算。
            let ft = formation_target(st, id);
            targets[id as usize] = Some(motion::metric::norm_to_m(ft.0, ft.1));
        }
    }
    // B 层（实验）：无球目标调整——只改目标点，不新增事件/动作、不改 tick。
    b_layer_adjust_targets(st, &mut targets, &actions, excluded, &close_down_ids, t);
    // B 层（第二增量）：B4 角色横向档位（双方、攻守两相位都生效）。
    b_lane_adjust_targets(st, &mut targets, &actions, excluded);
    // 第二遍：repulsion（同队目标间距修正，迭代 ≤3；carrier 不参与）。
    // S2c 起判定与推开都在米制目标空间（`metric::distance_m` + `metric::separate_pair_m`）。
    for _ in 0..3 {
        for a in 0..22i32 {
            if targets[a as usize].is_none() { continue; }
            for b in a + 1..22i32 {
                if targets[b as usize].is_none() { continue; }
                if (a <= 10) != (b <= 10) { continue; } // 同队内部
                let ta = targets[a as usize].unwrap();
                let tb = targets[b as usize].unwrap();
                if motion::metric::distance_m(ta, tb) < SAME_TEAM_MIN_DIST_M {
                    let (na, nb) = motion::metric::separate_pair_m(
                        ta,
                        tb,
                        SAME_TEAM_MIN_DIST_M,
                        true,
                        true,
                    );
                    targets[a as usize] = Some(na);
                    targets[b as usize] = Some(nb);
                }
            }
        }
    }
    // 第三遍：目标层记账（门将目标 + action/mode；不产 mover、不写 st.pos）。
    let mut planned: Vec<Option<Target>> = vec![None; 22];
    for id in 0..22i32 {
        if excluded.contains(&id) || id == st.carrier { continue; }
        if st.sent_off[id as usize] { continue; } // 罚下门将也不产 keeper_return
        let (target_m, action, mode) = if id == 0 || id == 21 {
            // M1b：门将不再恒回门线，改为**随球出/退**——纵向走 `keeper_line_dist_m`
            // （球距本方门线的实测直线），横向按 `GK_TRACK_Y` 跟球 y。S2c 起全米制。
            let ball_line_m = if id == 0 {
                st.ball_m.0
            } else {
                PITCH_LENGTH_M - st.ball_m.0
            };
            let out_m = keeper_line_dist_m(ball_line_m);
            let tx_m = if id == 0 {
                out_m
            } else {
                PITCH_LENGTH_M - out_m
            };
            let ty_m = PITCH_WIDTH_M * 0.5
                + (st.ball_m.1 - PITCH_WIDTH_M * 0.5) * GK_TRACK_Y;
            ((tx_m, ty_m), ActionKind::KeeperReturn, MotionMode::Keeper)
        } else if let Some(ta) = targets[id as usize] {
            // 逼抢者（close_down 指派）不参与近球冲刺：它的目标是显式停点（开放局 5m /
            // transition 2m），速度提到 7 会改变接触时序（实测 per-seed 抢断/犯规边角与
            // latSd 6.77 出带〔带 [7.015,14.015]〕）。近球冲刺只给「按队形目标跑位」的 movers。
            let near_ball =
                motion::metric::distance_m(st.pos_m[id as usize], st.ball_m) <= BALL_LOCAL_SPRINT_RADIUS_M;
            let action = match actions[id as usize].as_str() {
                "close_down" => ActionKind::CloseDown,
                "chase" => ActionKind::Chase,
                _ => ActionKind::Run,
            };
            let mode = match action {
                ActionKind::CloseDown => MotionMode::CloseDown,
                ActionKind::Chase => MotionMode::Chase,
                _ if near_ball => MotionMode::Sprint,
                _ => MotionMode::Run,
            };
            (ta, action, mode)
        } else {
            continue;
        };
        let tgt = Target { pos_m: target_m };
        planned[id as usize] = Some(tgt);
        st.targets[id as usize] = Some(tgt);
        st.target_action[id as usize] = action;
        st.target_mode[id as usize] = mode;
    }
    planned
}

/// `compute_mover_candidates` 适配器（S2c：米制物理 + 归一化发射）。
///
/// 用 `plan_mover_targets` 的米制目标：dead-zone、步长、`move_toward` 全在米制空间；
/// 终点只在发射时 `m_to_norm` 回写 `Mover.to_x/to_y`（`from_x/from_y` 仍是协议归一化起点）。
///
/// 本函数**不消费 RNG**、不写 `st.pos`——最终位置分离与写回仍由 `commit_beat_positions`
/// 统一负责。
/// C1a S3b：普通 mover 的**到达/制动步长**（米/拍）——删除 dead-zone 整拍冻结后的唯一口径。
///
/// D4.4 第 1 步的静态形式：目标进入 `ARRIVE_RADIUS_M=1.0m` → 本拍不再移动（速度归零）；
/// 否则允许速度 `min(mode_cap, sqrt(2·a_brake·(d−R)))`，步长再乘 `dt`（不超过剩余距离）。
/// 因此 1m < d < 2m 的球员**仍会减速前进**（旧 `DEAD_ZONE_METERS=2m` 会整拍冻结），
/// 到点后稳定不产 mover；不再有 2m 开关。
fn mover_arrival_step_m(d_m: f64, mode_cap: f64, dt: f64) -> f64 {
    if !(d_m > motion::ARRIVE_RADIUS_M) || dt <= 0.0 {
        return 0.0;
    }
    let v_brake = (2.0 * motion::A_BRAKE * (d_m - motion::ARRIVE_RADIUS_M)).sqrt();
    (mode_cap.min(v_brake) * dt).min(d_m)
}

fn compute_mover_candidates(st: &mut MatchState, rng: &mut SeededRng, t: f64, excluded: &[i32]) -> Vec<Mover> {
    let planned = plan_mover_targets(st, rng, t, excluded);
    let mut movers = Vec::new();
    for id in 0..22i32 {
        if excluded.contains(&id) || id == st.carrier { continue; }
        if st.sent_off[id as usize] { continue; }
        let target_m = match planned[id as usize] {
            Some(tg) => tg.pos_m,
            None => continue,
        };
        let from_m = st.pos_m[id as usize];
        let action = st.target_action[id as usize];
        let speed = if id == 0 || id == 21 {
            GK_SPEED_MS
        } else if action == ActionKind::CloseDown {
            RUN_SPEED_MS
        } else {
            let near_ball =
                motion::metric::distance_m(from_m, st.ball_m) <= BALL_LOCAL_SPRINT_RADIUS_M;
            if near_ball { BALL_LOCAL_SPRINT_MS } else { RUN_SPEED_MS }
        };
        let d_m = motion::metric::distance_m(from_m, target_m);
        let step_m = mover_arrival_step_m(d_m, speed, DECISION_DT);
        if step_m <= 0.0 { continue; }
        let to_m = motion::metric::move_toward_m(from_m, target_m, step_m);
        let (tox, toy) = motion::metric::m_to_norm(to_m);
        let from = st.pos[id as usize]; // 发射起点：协议归一化缓存
        movers.push(Mover {
            id, from_x: from.0, from_y: from.1, to_x: tox, to_y: toy,
            speed, action: action.as_str().to_string(),
        });
    }
    movers
}

/// 开放比赛传球被拦截的概率（纯函数，零 RNG、零状态）。
/// 分档按**拦截者到落点距离** `def_dist_m`：贴防 ≤ `INTERCEPT_D_TIGHT_M` / 中距 ≤ `INTERCEPT_D_MID_M`
/// / 更远；长传（`meters > LONG_PASS_M`，>35m 再叠一档）额外加成；总概率 cap 60.0。
///
/// 从 `emit_pass_highlight_inner` 抽出只为让「cap 边界」「档位边界」可被单元测试直接钉死
/// （P32 #36 的自洽硬门需要断言 `ceil` 量化在 cap 上的取值）。抽函数不改变任何取值或 RNG 顺序。
fn open_play_interception_p(def_dist_m: f64, meters: f64) -> f64 {
    open_play_interception_p_dir(def_dist_m, meters, 1.0)
}

/// 带方向的拦截概率：`forward_frac` ∈ [0,1] 是传球沿进攻轴的分量占比（|Δx|·dir / 距离）。
/// **长传加成按前向分量缩放**：风险语义是「把球送进防守者身后」，纯横向转移（forward_frac→0）
/// 不受长传/超长传加成。`forward_frac = 1` 时与旧行为逐位等价（旧函数即本函数的包装）。
fn open_play_interception_p_dir(def_dist_m: f64, meters: f64, forward_frac: f64) -> f64 {
    let fwd = forward_frac.clamp(0.0, 1.0);
    let base = if def_dist_m <= INTERCEPT_D_TIGHT_M {
        INTERCEPT_P_TIGHT
    } else if def_dist_m <= INTERCEPT_D_MID_M {
        INTERCEPT_P_MID
    } else {
        INTERCEPT_P_FAR
    };
    // 加成判据复用 `hits_long_pass` / `hits_very_long_pass`——与记账分层同源，防「公式里的
    // 阈值」与「记账分层的阈值」两处字面量将来漂移（审阅 P3-6）。
    let long_bonus = if hits_long_pass(meters) { LONG_PASS_INTERCEPT_BONUS * fwd } else { 0.0 };
    let very_long_bonus = if hits_very_long_pass(meters) { VERY_LONG_PASS_INTERCEPT_BONUS * fwd } else { 0.0 };
    (base + long_bonus + very_long_bonus).min(INTERCEPT_P_CAP)
}

/// 拦截判定的**整数 roll 命中宽度**：判定是 `fail_roll ∈ [0,99]` 的整数与 `interception_p`
/// 比较（`fail_roll as f64 < interception_p`），故实际命中 `ceil(interception_p)` 个 roll 值
/// （7.5 → 8、4.5 → 5、2.0 → 2、60.0 → 60）。期望拦截数 = Σ 本值 / 100。
/// **不得**改用浮点常量本身——那会把每样本期望压低 `(ceil(p)−p)/100` → 系统性下偏。
fn interception_roll_width(interception_p: f64) -> u64 {
    // 概率恒 ≥ 0；ceil 后非负，unwrap_or(0) 只防御 NaN（不会发生，纯常量输入）。
    if interception_p.is_finite() { interception_p.ceil() as u64 } else { 0 }
}

/// 落点距离桶下标（与 `open_play_interception_p` 的分档边界**同源**，用同两个常量）。
fn interception_distance_bucket(def_dist_m: f64) -> usize {
    if def_dist_m <= INTERCEPT_D_TIGHT_M {
        0
    } else if def_dist_m <= INTERCEPT_D_MID_M {
        1
    } else {
        2
    }
}

/// pass 高亮：起点整数 tick，覆盖 [t, t_end)，参与者 = 传球者(静止) + 接球者(落点)。
///
/// P31 D2：**出界由落点误差涌现**——`allow_out=true` 时落点经 `sample_pass_landing` 加确定性
/// 误差（σ 随 `pass_risk` 与传球距离增长），`raw` 越界 → 出界 pass。误差未致越界 → 照常走
/// 拦截/传失/成功三分支。发球重开（角球/界外球/任意球/门球/头球 battle）**不走此函数**，
/// 故 D2「重开不走出界误差」由「唯一调用点」结构性保证（见 `p31_landing_error_only_in_open_play_passes`）。
fn emit_pass_highlight_inner(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    allow_out: bool,
    target_override: Option<i32>,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    let from = st.carrier;
    let from_pos = st.pos[from as usize];
    let home = st.possession == 0;
    // P15 §9.1：出球记 `control_released` 并进入 `BallInFlight`，**不关闭 episode**
    // （episode 处于 pending_outcome，直到 finalize 提交点按结果收束）。
    // 实际提交在各分支 `obs_mark_action_event` 之后（`obs_release_into_flight`）——
    // 出球事实的来源就是那条 pass 事件本身，先 emit 才能拿到它的下标。
    let (to, to_pos) = target_override
        .filter(|target| {
            *target >= 0
                && *target <= 21
                && *target != from
                && (*target <= 10) == home
                && !st.sent_off[*target as usize]
        })
        .map(|target| (target, st.pos[target as usize]))
        .unwrap_or_else(|| nearest_teammate(st, from_pos, home, from));
    // [p143r-v4 / evt] 记下本次传球的有向对，供下一次传球的反乒乓项读（`pass_score`）。
    st.last_pass_pair = Some((from, to));
    let rx = st.pos[to as usize].0;
    let ry = st.pos[to as usize].1;
    let lead = 0.1 + (rng.next_u64() % 30) as f64 / 100.0;
    let (lx, ly) = lead_point(from_pos, to_pos, lead);
    // P31 D2（修订版）：出界走**受 `pass_risk` 调制的出界通道**——纯落点误差在真实引擎上
    // 够不着边界（实测意图落点距边界 p05 已是 14.7m/20.3m，见 `.p31-progress.md`），故落点
    // 误差 (`sample_pass_landing`) 只负责**落点位置**，出界的**触发**由 `open_play_out_probability`
    // 决定；命中后由 `out_side_for_intended` 定方向、落点沿该轴推过边界。
    // `allow_out=false` 的出口（起脚窗口背向球门的转出球）不走通道——它是「稳妥的转移」。
    if allow_out {
        let intended = (clamp01(lx), clamp01(ly));
        // S2c：pass_risk 的米制输入读 A1 桥后的 `st.pos_m`/`st.ball_m` 侧坐标；
        // 归一化落点在入口唯一换算（`pass_m` 与旧 `distance_meters` 同几何、≤1e-9）。
        let from_m = st.pos_m[from as usize];
        let intended_m = motion::metric::norm_to_m(intended.0, intended.1);
        let pass_m = motion::metric::distance_m(from_m, intended_m);
        let (_, _, nearest_def_m) = nearest_defender(st, intended, !home);
        let liveness_bonus = liveness_profile(st.ticks_since_meaningful_action).pass_risk_bonus;
        let risk = open_play_pass_risk(pass_m, nearest_def_m, liveness_bonus);
        // 接入点③ + D2 的**执行层绑定**：记录实际读到的加成与风险分（恒 0 / 无跨度 = 死代码）。
        let p_out = open_play_out_probability(risk);
        let p_out_permille = (p_out * 1000.0) as u64;
        let liveness_permille = (liveness_bonus * 1000.0) as u64;
        {
            let t = &mut st.opportunity_tally;
            t.liveness_pass_risk_bonus_permille_max =
                t.liveness_pass_risk_bonus_permille_max.max(liveness_permille);
            t.out_channel_prob_permille_min = t.out_channel_prob_permille_min.min(p_out_permille);
            t.out_channel_prob_permille_max = t.out_channel_prob_permille_max.max(p_out_permille);
        }
        // 落点误差（保留：raw/projected 会用于非出界的落点微调；出界分支另算越界点）
        let landing = sample_pass_landing(from_pos, intended, risk, rng);
        let channel_hit = (rng.next_u64() % 1000) as f64 / 1000.0 < p_out;
        if channel_hit {
            st.opportunity_tally.out_channel_hits += 1;
        }
        // 出界触发 = 通道命中；落点误差自然越界（罕见但正确）也一并接受。
        let (out_side, own_goal_line) = if channel_hit {
            let (side, own) = out_side_for_intended(home, intended, rng);
            (Some(side), own)
        } else {
            // 落点误差自然越界（罕见）：用落点所在半场判己方/对方底线
            // raw.x < 0.5 是左半场；home 攻右 → 左半场 = 己方底线
            let own = (landing.raw.0 < 0.5) == home;
            (landing.out_side, own)
        };
        if let Some(side) = out_side {
            // 越界点：沿该轴把落点推过边界（通道命中时落点本在场内，需显式越界）。
            let overshoot = 0.01 + (rng.next_u64() % 40) as f64 / 1000.0;
            let (raw_x, raw_y) = match side {
                OutSide::GoalLine => {
                    let x = if intended.0 > 0.5 { 1.0 + overshoot } else { -overshoot };
                    (x, landing.projected.1)
                }
                OutSide::Sideline => {
                    let y = if intended.1 > 0.5 { 1.0 + overshoot } else { -overshoot };
                    (landing.projected.0, y)
                }
            };
            let (x2, y2) = (clamp01(raw_x), clamp01(raw_y));
            let detail = match side {
                OutSide::GoalLine => "out_goal_line",
                OutSide::Sideline => "out_sideline",
            };
            // P31：执行绑定计数（与事件流一一对应）——按 `out_side` 分桶。
            match side {
                OutSide::GoalLine => st.opportunity_tally.exec_pass_out_corner += 1,
                OutSide::Sideline => st.opportunity_tally.exec_pass_out_throw_in += 1,
            }
            let speed = 12.0 + (rng.next_u64() % 130) as f64 / 10.0;
            // C3 补齐（2026-10-29 独立审阅 P1.1）：出界 pass 也走填拍。此前这一支是唯一没接
            // `tick_filling_flight` 的 pass 分支——短出界球的 `speed` 与其他 pass 语义不一致，
            // 且 L2 的填拍门会把它当成「未填拍的短传」。填拍不消耗 RNG、不改任何决策输入；
            // 填后 `t_end` 仍在 [t, t+TICK) 内，finalize tick 照旧是下一个 tick 边界
            // （与 C3 其余分支同一论证）。
            let (speed, flight) = tick_filling_flight(distance_meters(from_pos, (x2, y2)), speed);
            let t_end = t + flight;
            events.push(Event {
                t, type_: EventType::Pass, subject: from, from: Some(from), to: None,
                x: from_pos.0, y: from_pos.1, x2: Some(x2), y2: Some(y2),
                result: Some("out".to_string()), speed: Some(speed), lead: Some(lead),
                h: Some(pass_h(distance_meters(from_pos, (x2, y2)), rng)),
                // out_pos 存真实越界坐标（不 clamp）；x2/y2 是 viewer 渲染用的场内投影。
                out_pos: Some((raw_x, raw_y)),
                out_side: Some(out_side_of(detail).to_string()),
                detail: Some(detail.to_string()),
                ..Event::default()
            });
            let action_event_index = events.len() - 1;
            obs_release_into_flight(
                events,
                obs,
                t,
                observation::FlightAction::Pass,
                action_event_index,
            );
            let goal_kick_plan = if out_restart_for(
                PassOutSource::NormalPass,
                side,
                own_goal_line,
            ) == OutRestart::GoalKick
            {
                Some(plan_goal_kick(st, rng))
            } else {
                None
            };
            let outcome = HighlightOutcome::PassOutOfPlay {
                detail: detail.to_string(),
                out_pos: (raw_x, raw_y),
                source: PassOutSource::NormalPass,
                own_goal_line,
                goal_kick: goal_kick_plan,
            };
            let intent = HighlightIntent {
                t_start: t,
                plans: vec![ParticipantPlan {
                    id: from,
                    target: from_pos,
                    mode: MotionMode::Run,
                    arrive: ArriveMode::Settle,
                }],
                ball_end: (x2, y2),
                outcome: outcome.clone(),
            };
            let ends = live_lookahead(st, &intent, t_end);
            st.highlight = Some(Highlight::from_ends(
                &intent,
                &ends,
                outcome,
                obs_last_event(events),
            ));
            note_highlight_infeasible(st, &ends);
            if !st.segment_mode {
                let movers = beat_movers(st, rng, t, &[from], &[from]);
                st.set_pending_beat(None, None, movers);
            }
            return;
        }
    }
    // P13 fix（失败传球）：出界未命中 → 失败判定（拦截 / 传失/失准）→ 成功。普通传球（槽位 + 过渡）
    // 统一判定——量纲上过渡传球占绝对多数（PASS_BREAK ~400/场），失败必须作用于全体有向传球才能把
    // 整体成功率从 ~95% 拉回真实带（82-90%）。全部用引擎自己的 SeededRng（确定性）。
    let meters = distance_meters(from_pos, (clamp01(lx), clamp01(ly)));
    // 拦截者 = 离落点最近的对方外场球员；拦截概率按"拦截者到落点距离"分档（贴防高、中距中、远离低），
    // 长传额外加成。传失（失准）固定 PASS_MISS_P，球权不直接丢——球到落点变松散球双方争。
    let (def_id, _, def_dist_m) = nearest_defender(st, (clamp01(lx), clamp01(ly)), !home);
    // 前向分量占比：长传拦截加成的方向缩放（纯横向转移免加成；纯前向等价旧行为）
    let dir = if home { 1.0 } else { -1.0 };
    let forward_m = ((clamp01(lx) - from_pos.0) * dir) * PITCH_LENGTH_M;
    let forward_frac = (forward_m / meters.max(1e-9)).clamp(0.0, 1.0);
    let interception_p = open_play_interception_p_dir(def_dist_m, meters, forward_frac);
    let fail_roll = rng.next_u64() % 100;
    // P32（#36）记账：**必须**在 `fail_roll` 之后、任何分支之前。零 RNG、零事件流写入——
    // 只写 `OpportunityTally`，故事件流逐字节不变（golden-v5 守卫）。
    st.opportunity_tally.note_interception_roll(def_dist_m, meters, interception_p, fail_roll);
    if (fail_roll as f64) < interception_p {
        return intercept_pass_highlight(st, rng, events, t, from, from_pos, to, rx, ry, lead, def_id, obs);
    }
    if (fail_roll as f64) < interception_p + PASS_MISS_P {
        return lost_pass_highlight(st, rng, events, t, from, from_pos, to, rx, ry, lead, lx, ly, obs);
    }
    normal_pass_highlight(st, rng, events, t, from, from_pos, home, to, to_pos, rx, ry, lead, lx, ly, obs);
}

/// 传球被拦截：球飞向拦截者（落点 = 拦截者当前位置，不瞬移球），拦截者断球后进入松散球
/// （拦截位置逼抢再夺——复用普通松散球双方可争，拦截者离球最近默认拿到）。事件 result=intercepted、
/// to=原目标、interceptor=拦截者。高亮 = 飞行 [t, t+flight]，结束后 finalize 对账拦截者 pos。
#[allow(clippy::too_many_arguments)]
fn intercept_pass_highlight(st: &mut MatchState, rng: &mut SeededRng, events: &mut Vec<Event>, t: f64,
    from: i32, from_pos: (f64, f64), to: i32, rx: f64, ry: f64, lead: f64, interceptor: i32,
    obs: &mut observation::BehaviorObservationRecorder) {
    let (plan_x, plan_y) = st.pos[interceptor as usize];
    let speed0 = 12.0 + (rng.next_u64() % 130) as f64 / 10.0;
    let (_, flight) = tick_filling_flight(distance_meters(from_pos, (plan_x, plan_y)), speed0);
    let t_end = t + flight;
    let mut intent = HighlightIntent {
        t_start: t,
        plans: vec![
            ParticipantPlan {
                id: from,
                target: from_pos,
                mode: MotionMode::Run,
                arrive: ArriveMode::Settle,
            },
            ParticipantPlan {
                id: interceptor,
                target: (plan_x, plan_y),
                mode: MotionMode::Chase,
                arrive: ArriveMode::Impact,
            },
        ],
        ball_end: (plan_x, plan_y),
        outcome: HighlightOutcome::PassIntercepted {
            interceptor,
            at: (plan_x, plan_y),
        },
    };
    let ends = plan_pass_with_speed_band(st, &mut intent, t_end, from_pos, interceptor);
    let (x2, y2) = ends.anchor(interceptor).unwrap_or((plan_x, plan_y));
    let meters = distance_meters(from_pos, (x2, y2));
    let speed = meters / (ends.t_end - t).max(1e-6);
    events.push(Event {
        t, type_: EventType::Pass, subject: from, from: Some(from), to: Some(to),
        interceptor: Some(interceptor),
        x: from_pos.0,
        y: from_pos.1,
        x2: Some(x2),
        y2: Some(y2),
        result: Some("intercepted".to_string()),
        speed: Some(speed),
        lead: Some(lead),
        receiver_x: Some(rx),
        receiver_y: Some(ry),
        h: Some(pass_h(meters, rng)),
        ..Event::default()
    });
    let action_event_index = events.len() - 1;
    obs_release_into_flight(
        events,
        obs,
        t,
        observation::FlightAction::Pass,
        action_event_index,
    );
    let outcome = HighlightOutcome::PassIntercepted {
        interceptor,
        at: (x2, y2),
    };
    st.highlight = Some(Highlight::from_ends(
        &intent,
        &ends,
        outcome,
        obs_last_event(events),
    ));
    note_highlight_infeasible(st, &ends);
    if !st.segment_mode {
        let movers = beat_movers(st, rng, t, &[from, interceptor], &[from, interceptor]);
        st.set_pending_beat(None, None, movers);
    }
}

/// 传失（失准）：球没传到队友脚下——球到落点附近变松散球（双方可争）。事件 result=lost、to=原目标、
/// 无 detail（viewer 当普通过渡传球演，随后 loose 球表现无人接住）。引擎内 outcome=PassLost：finalize
/// 时在落点启动普通松散球（滚动方向 = 传球方向续滚 = "传过头/传偏"）。接收者 NOT 对账到落点——
/// 只有传球者冻结在起点，接收者照常跑位，使 loose 争抢对双方真实开放（不是接收者必拿）。
#[allow(clippy::too_many_arguments)]
fn lost_pass_highlight(st: &mut MatchState, rng: &mut SeededRng, events: &mut Vec<Event>, t: f64,
    from: i32, from_pos: (f64, f64), to: i32, rx: f64, ry: f64, lead: f64, lx: f64, ly: f64,
    obs: &mut observation::BehaviorObservationRecorder) {
    let (x2, y2) = (clamp01(lx), clamp01(ly));
    let speed0 = 12.0 + (rng.next_u64() % 130) as f64 / 10.0;
    let (speed, flight) = tick_filling_flight(distance_meters(from_pos, (x2, y2)), speed0);
    let t_end = t + flight;
    // 续滚方向 = 传球方向（传过头读法：球沿原方向滚过落点，接球者/防守者追）
    let dx = x2 - from_pos.0;
    let dy = y2 - from_pos.1;
    let len = dx.hypot(dy);
    let dir = if len < 1e-9 { (1.0, 0.0) } else { (dx / len, dy / len) };
    let intent = HighlightIntent {
        t_start: t,
        plans: vec![ParticipantPlan {
            id: from,
            target: from_pos,
            mode: MotionMode::Run,
            arrive: ArriveMode::Settle,
        }],
        ball_end: (x2, y2),
        outcome: HighlightOutcome::PassLost {
            land: (x2, y2),
            dir,
        },
    };
    let ends = live_lookahead(st, &intent, t_end);
    events.push(Event {
        t,
        type_: EventType::Pass,
        subject: from,
        from: Some(from),
        to: Some(to),
        x: from_pos.0,
        y: from_pos.1,
        x2: Some(x2),
        y2: Some(y2),
        result: Some("lost".to_string()),
        speed: Some(speed),
        lead: Some(lead),
        receiver_x: Some(rx),
        receiver_y: Some(ry),
        h: Some(pass_h(distance_meters(from_pos, (x2, y2)), rng)),
        ..Event::default()
    });
    let action_event_index = events.len() - 1;
    obs_release_into_flight(
        events,
        obs,
        t,
        observation::FlightAction::Pass,
        action_event_index,
    );
    let outcome = HighlightOutcome::PassLost {
        land: (x2, y2),
        dir,
    };
    st.highlight = Some(Highlight::from_ends(
        &intent,
        &ends,
        outcome,
        obs_last_event(events),
    ));
    note_highlight_infeasible(st, &ends);
    if !st.segment_mode {
        let movers = beat_movers(st, rng, t, &[from], &[from]);
        st.set_pending_beat(None, None, movers);
    }
}

/// 普通传球高亮（出界 roll 未命中时复用）
#[allow(clippy::too_many_arguments)]
fn normal_pass_highlight(st: &mut MatchState, rng: &mut SeededRng, events: &mut Vec<Event>, t: f64,
    from: i32, from_pos: (f64, f64), home: bool, to: i32, to_pos: (f64, f64),
    rx: f64, ry: f64, lead: f64, lx: f64, ly: f64,
    obs: &mut observation::BehaviorObservationRecorder) {
    // P34（#53）：接球点 = 接球者的**规划目标** → 先与队友（含传球者）当前位置做米制分离。
    // C1a S4：事件的 x2/y2 = 接球者前视到真实 t_end 的**积分结果**（含分离），不是这个静态目标；
    // 目标只用于高亮期的零 RNG 刷新与前视。
    let (plan_x, plan_y) = separate_target_point(st, to, (clamp01(lx), clamp01(ly)));
    let _ = home;
    let _ = to_pos;
    let speed0 = 12.0 + (rng.next_u64() % 130) as f64 / 10.0;
    let (_, flight) = tick_filling_flight(distance_meters(from_pos, (plan_x, plan_y)), speed0);
    let t_end = t + flight;
    let mut intent = HighlightIntent {
        t_start: t,
        plans: vec![
            ParticipantPlan {
                id: from,
                target: from_pos,
                mode: MotionMode::Run,
                arrive: ArriveMode::Settle,
            },
            ParticipantPlan {
                id: to,
                target: (plan_x, plan_y),
                mode: MotionMode::Chase,
                arrive: ArriveMode::Impact,
            },
        ],
        ball_end: (plan_x, plan_y),
        outcome: HighlightOutcome::PassCaught {
            receiver: to,
            catch_pos: (plan_x, plan_y),
        },
    };
    let ends = plan_pass_with_speed_band(st, &mut intent, t_end, from_pos, to);
    let (x2, y2) = ends.anchor(to).unwrap_or((plan_x, plan_y));
    let meters = distance_meters(from_pos, (x2, y2));
    // viewer 用 dist/speed 推导飞行时长：必须与引擎 t_end 一致（速度带由 helper 守）。
    let speed = meters / (ends.t_end - t).max(1e-6);
    let h = pass_h(meters, rng);
    let event = Event {
        t,
        type_: EventType::Pass,
        subject: from,
        from: Some(from),
        to: Some(to),
        x: from_pos.0,
        y: from_pos.1,
        x2: Some(x2),
        y2: Some(y2),
        result: Some("success".to_string()),
        speed: Some(speed),
        lead: Some(lead),
        receiver_x: Some(rx),
        receiver_y: Some(ry),
        h: Some(h),
        ..Event::default()
    };
    events.push(event);
    let action_event_index = events.len() - 1;
    obs_release_into_flight(
        events,
        obs,
        t,
        observation::FlightAction::Pass,
        action_event_index,
    );
    let outcome = HighlightOutcome::PassCaught {
        receiver: to,
        catch_pos: (x2, y2),
    };
    st.highlight = Some(Highlight::from_ends(
        &intent,
        &ends,
        outcome,
        obs_last_event(events),
    ));
    note_highlight_infeasible(st, &ends);
    if !st.segment_mode {
        let movers = beat_movers(st, rng, t, &[from, to], &[from, to]);
        st.set_pending_beat(None, None, movers);
    }
}

/// 普通传球 h 分类（设计 D6）：短传 ≤20m → h=0；中长传 >20m → h>0（0.2-0.4）
fn pass_h(meters: f64, rng: &mut SeededRng) -> f64 {
    if meters <= 20.0 {
        0.0
    } else {
        0.2 + (rng.next_u64() % 20) as f64 / 100.0
    }
}

/// shot 高亮：result=goal/saved/off_target；saved 分扑住/扑出。
/// P29 归因：普通射门**唯一**由起脚窗口的 hazard 提交产生（`shot_window_plan` →
/// `execute_action_resolution` 的 `CarrierExecution::Shoot`），执行点紧邻置 `module_shot_pending`
/// 并在本函数消费 → 计入 `exec_shoot`；未归因 = 有射门绕过模块（守卫会红）。
/// 头球射门走 `emit_header_shot`（角球 battle 派生），不经此处、不计入。
fn emit_shot_highlight(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    if st.module_shot_pending {
        st.module_shot_pending = false;
        st.opportunity_tally.exec_shoot += 1;
    } else {
        st.opportunity_tally.shots_unattributed += 1;
    }
    // P29 D2：射门后重置冷却（hazard 的 `cooldown_penalty` 随之升高，抑制连续起脚）。
    st.shot_cooldown_ticks = SHOT_COOLDOWN_TICKS;
    st.opportunity_tally.shot_cooldown_resets += 1;
    let shooter = st.carrier;
    let shooter_pos = st.pos[shooter as usize];
    let home = st.possession == 0;
    let speed = 22.0 + (rng.next_u64() % 80) as f64 / 10.0;
    // P9 射门质量：按起脚距离分桶（禁区内 7/48、禁区弧 2/32、远射 1/14；见 `shot_bucket`）
    // 主场优势通道①：判定窗口按射门方主客平移（home goal 上移 / away 不压，saved 宽不变）。
    let (goal_p, saved_p) = shot_bucket(dist_to_goal_m(st, shooter));
    let (goal_lo, saved_hi) = clinical_goal_window(st.possession, goal_p, saved_p);
    let score_roll = rng.next_u64() % 100;
    let (result, caught) = if score_roll < goal_lo {
        ("goal", false)
    } else if score_roll < saved_hi {
        let caught = rng.next_u64() % 100 < 40; // 扑出细分：40% 扑住、60% 扑出（角球来源）
        ("saved", caught)
    } else {
        ("off_target", false)
    };
    // 轨迹按 result 区分（P6）：goal/saved 瞄准球门，off_target 偏离球门
    let (x2, aimed_y) = shot_target(rng, home, result);
    let gk_id = if home { 21 } else { 0 };
    let gk_pos = st.pos[gk_id as usize];
    // P34（#53）：门将扑救终点 = 射门在门线上的**落点**（saved 时 finalize 把它写入
    // `st.ball_pos`/`carrier_from`——**不是** `st.pos[gk]`；门将身体本 tick 不动，见 finalize
    // 的 `ShotSavedCaught` 分支），先与**门将本方**队友当前位置做米制分离。
    // 零 RNG，不影响已抽取的 `shot_target`/`gk_pos`。
    let (_sx, sy) = separate_target_point(st, gk_id, (x2, aimed_y));
    // 分离可能把落点推出 result 对应的带（见 `clamp_shot_y`）——夹回，守 L2 `shot_target_violations`。
    let y2 = clamp_shot_y(result, aimed_y, sy);
    // 射门终点必须**落在攻方门线上**（L2 不变量 `shot_target_violations`）：单点分离可能把它
    // 沿 x 推离门线（实测 header 路径把 x=0.02 推到 0.0192）。门线 x 是射门的定义性质，分离
    // 只保留 y 方向——把 x 夹回门线。
    let x2 = if home { 0.98 } else { 0.02 };
    let flight = distance_meters(shooter_pos, (x2, y2)) / speed;
    let t_end = t + flight;
    let event = Event {
        t, type_: EventType::Shot, subject: shooter,
        x: shooter_pos.0, y: shooter_pos.1, x2: Some(x2), y2: Some(y2),
        result: Some(result.to_string()), speed: Some(speed),
        keeper_x: Some(gk_pos.0), keeper_y: Some(gk_pos.1),
        ..Event::default()
    };
    events.push(event);
    let action_event_index = events.len() - 1;
    // P15 §9.1：射门出球记 `control_released` 并进入 `BallInFlight`，但**暂不关闭 episode**
    // （`pending_outcome`）——结局由 finalize 的 goal / saved caught / rebound / off target 决定。
    obs_release_into_flight(
        events,
        obs,
        t,
        observation::FlightAction::Shot,
        action_event_index,
    );
    let outcome = if result == "goal" {
        let kickoff_id = kickoff_pick(st, if home { 12 } else { 9 }, -1);
        // 比分在高亮结束（finalize）确认，不在射门时刻递增
        HighlightOutcome::ShotGoal { kickoff_id, ball_end: (x2, y2) }
    } else if result == "off_target" {
        // C1a S3c：门球 RNG 在发射 decision 预掷（finalize 不掷骰）。
        HighlightOutcome::ShotOffTarget {
            goal_kick: plan_goal_kick(st, rng),
        }
    } else if caught {
        HighlightOutcome::ShotSavedCaught { gk: gk_id, save_pos: (x2, y2) }
    } else {
        // 扑出反弹：先掷越线概率（90%，P7）——越线 → CornerAward（角球）；否则弹回场内松散球
        let corner_roll = rng.next_u64() % 100;
        if corner_roll < 90 {
            // 越线：越线点 = 原射门终点 (x2,y2)（门线前一点，场内 x≈0.02/0.98），仅引擎内部确定角旗侧，不进事件
            HighlightOutcome::CornerAward { rebound_from: (x2, y2) }
        } else {
            // 扑出反弹：弹开方向按 deflectPoint 规则（射手→门将逼近方向的垂线弹开，同 tackle）
            let (loose_x, loose_y) = deflect_point(
                shooter_pos.0, shooter_pos.1, x2, y2,
                TACKLE_DEFLECT_DISTANCE, shooter, gk_id,
            );
            let dx = loose_x - x2;
            let dy = loose_y - y2;
            let len = dx.hypot(dy);
            let dir = if len < 1e-9 {
                (-1.0, 0.0)
            } else {
                (dx / len, dy / len)
            };
            HighlightOutcome::ShotSavedRebound {
                gk: gk_id,
                rebound_from: (x2, y2),
                dir,
            }
        }
    };
    // C1a S4：射手终点=起点（settle），门将终点=扑救点的连续积分结果（本切片不改 save_*）。
    let intent = HighlightIntent {
        t_start: t,
        plans: vec![
            ParticipantPlan {
                id: shooter,
                target: shooter_pos,
                mode: MotionMode::Run,
                arrive: ArriveMode::Settle,
            },
            ParticipantPlan {
                id: gk_id,
                target: (x2, y2),
                mode: MotionMode::Keeper,
                arrive: ArriveMode::Impact,
            },
        ],
        ball_end: (x2, y2),
        outcome: outcome.clone(),
    };
    let ends = live_lookahead(st, &intent, t_end);
    st.highlight = Some(Highlight::from_ends(
        &intent,
        &ends,
        outcome,
        obs_last_event(events),
    ));
    note_highlight_infeasible(st, &ends);
    if !st.segment_mode {
        let movers = beat_movers(st, rng, t, &[shooter, gk_id], &[shooter, gk_id]);
        st.set_pending_beat(None, None, movers);
    }
}

/// P29 D1：标记 `shot_setup` 进入起脚窗口，并记录方向性观测（按起脚距离 / 进入时压迫分桶）。
/// 三个进入点（推进到目标 / 步数耗尽 / `finalize_highlight` 的传球落点）共用，保证桶计数一致。
fn enter_shot_window(st: &mut MatchState, dist_m: f64) {
    let pressure_bucket = {
        let c = st.pos[st.carrier as usize];
        let (_, _, near_m) = nearest_defender(st, c, st.possession != 0);
        shot_pressure_bucket(near_m)
    };
    if let Some(s) = st.shot_setup.as_mut() {
        s.in_window = true;
        s.window_ticks = 0;
        s.entry_pressure_bucket = pressure_bucket;
    }
    st.opportunity_tally.shot_window_entries += 1;
    st.opportunity_tally.shot_window_entries_by_bucket[shot_bucket_index(dist_m)] += 1;
    st.opportunity_tally.shot_window_entries_by_pressure[pressure_bucket] += 1;
}

/// 起脚窗口的过渡 beat（主 beat 落在 carrier 当前点，无位移）：进窗口 tick 与「转」tick 的
/// 通用输出，保持 tick 有 beat（beat 间隙契约）。
fn emit_shot_window_beat(st: &mut MatchState, rng: &mut SeededRng, _events: &mut Vec<Event>, t: f64) {
    let carrier = st.carrier;
    let p = st.pos[carrier as usize];
    set_ball_pos_norm(st, p); // 队形目标读球位；须在 compute_mover_candidates 之前（保持重构前顺序）
    let movers = beat_movers_main(st, rng, t, carrier, p, true);
    // 分离可能把静止的 carrier 推离队友 → main.x2/y2（= 起点，本拍零位移）与状态同步。
    let main = sync_main_after_commit(st, MainAction {
        subject: carrier, x: p.0, y: p.1, x2: p.0, y2: p.1,
        speed: 0.0, touch_freq: 1.5,
    }, false);
    st.set_pending_beat(Some(main), None, movers);
}

/// P9/P29 射门推进 + 起脚窗口（D1 两相状态机）。
///
/// - **推进相**（`!in_window`）：carrier 向球门带球推进（goal-directed main beat），步长 =
///   min(5m, 剩余到目标距离)——与 P9 逐 tick 同构（只沿 x 移动、同 RNG 消费）。
///   到目标 `target_dist` 或步数耗尽 → **进入起脚窗口**（本 tick 只带球一拍，不射）。
/// - **起脚窗口**（`in_window`）：走统一模块 `build_shot_window_plan`——
///   1. hazard 命中（`committed = true`）→ 立即产 Shot（防守侧不再评估，D1 不可回溯）；
///   2. 未提交且被抢断 → 取消射门（内部 `shot_setup = None`）→ tackle（→ 松散球），不产 Shot；
///   3. 未提交且无人抢 → 窗口计时；耗尽 `SHOT_WINDOW_TICKS` → 「转」（放弃射门，继续带球）。
fn advance_shot_setup(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    if st.shot_setup.as_ref().map_or(false, |s| s.in_window) {
        shot_window_plan(st, rng, events, t, obs);
        return;
    }
    let (ticks_left, target) = {
        let s = st.shot_setup.as_ref().unwrap();
        (s.drive_ticks_left, s.target_dist)
    };
    let carrier = st.carrier;
    let dist = dist_to_goal_m(st, carrier);
    if dist <= target + 1e-6 || ticks_left == 0 {
        // 到达目标距离 / 步数耗尽 → 进入起脚窗口（**不立即射**，D1）
        enter_shot_window(st, dist);
        emit_shot_window_beat(st, rng, events, t);
        return;
    }
    // 精确落点：步长 = min(5m, 剩余到目标的距离)。S2c：纯米制步进（与 planner 同口径），
    // 只在发射时 `m_to_norm`；不再混用 `dist_to_goal_m` + `norm_step`。
    let step_m = (dist - target).min(CARRIER_SPEED_MS * DECISION_DT);
    let home = st.possession == 0;
    let p_m = st.pos_m[carrier as usize];
    let p = motion::metric::m_to_norm(p_m);
    let dir = if home { 1.0 } else { -1.0 };
    let nx_m = (p_m.0 + dir * step_m).clamp(0.0, PITCH_LENGTH_M);
    let to = motion::metric::m_to_norm((nx_m, p_m.1));
    set_ball_pos_norm(st, to);
    st.shot_setup.as_mut().unwrap().drive_ticks_left -= 1;
    let movers = beat_movers_main(st, rng, t, carrier, to, true);
    // 分离可能把推进中的 carrier 推离队友 → 同步 main.x2/y2（起点 p 保留）与球位。
    let main = sync_main_after_commit(st, MainAction {
        subject: carrier, x: p.0, y: p.1, x2: to.0, y2: to.1,
        speed: CARRIER_SPEED_MS, touch_freq: 1.5,
    }, false);
    st.set_pending_beat(Some(main), None, movers);
}

/// P29 起脚窗口的一个决策 tick（D1/D2/D3）。
/// 复用 2A 的统一模块：候选（hazard 射门）→ 防守竞争（抢断）→ 结算 → 执行。
///
/// 分支按**结算**分派（不是按候选），保证每种结算都被如实执行——包括 D2 的背向球门转死球
/// （`DeadBall`）、抢断（`InterruptedByTackle`）、以及「等待 / 转」。任何未列出的结算走
/// 「等待」并把窗口计时推进（保持 total、不幻觉事件）。
fn shot_window_plan(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    let plan = build_action_plan(st, rng, OpportunityTrigger::ShotWindow);
    match plan.resolution {
        // D1 提交：hazard 判定命中 → 本 tick 就地起脚（`emit_shot_highlight` 读当前位置为起脚点）
        ActionResolution::CarrierAction(CarrierAction::Shoot) => {
            st.shot_setup = None;
            execute_action_resolution(st, rng, events, t, Some(plan), obs);
        }
        // D3：起脚窗口内被抢断 → 取消射门序列（内部状态 canceled），产 tackle（→ 松散球），
        // 不产 Shot。抢断**成败都取消射门**（高亮占用该 tick，起脚节奏丢失）；成败只决定
        // 球权去向（success → 松散球 / fail → 留在原持球者）。
        ActionResolution::InterruptedByTackle => {
            st.shot_setup = None;
            st.opportunity_tally.shot_window_tackles += 1;
            execute_action_resolution(st, rng, events, t, Some(plan), obs);
        }
        // P30（D4）：起脚窗口内打分选中犯规（被过掉的防守者拉人）→ 取消射门序列，产 foul
        // （哨停 + 任意球重开）——与抢断同构：犯规也打断起脚节奏。**不产 Shot**。
        ActionResolution::InterruptedByFoul => {
            st.shot_setup = None;
            st.opportunity_tally.shot_window_fouls += 1;
            execute_action_resolution(st, rng, events, t, Some(plan), obs);
        }
        // 未提交、未被抢断：本 tick 持球等待，窗口计时推进
        _ => {
            let ticks = {
                let s = st.shot_setup.as_mut().expect("窗口决策 tick 应有 shot_setup");
                s.window_ticks += 1;
                s.window_ticks
            };
            if ticks >= SHOT_WINDOW_TICKS {
                // 「转」：窗口耗尽仍未提交 → 放弃射门，继续带球（观察/分球留待下一次机会）
                st.shot_setup = None;
                st.opportunity_tally.shot_window_expiries += 1;
                // Stage-1：本 boundary 的 legacy 0.5s beat 由 scheduler 原样 flush，
                // 不得被随后的 OpenPlay 段 beat 覆盖（见 `shot_expiry_flush`）。
                st.shot_expiry_flush = st.segment_mode;
            } else {
                st.opportunity_tally.shot_window_holds += 1;
            }
            emit_shot_window_beat(st, rng, events, t);
        }
    }
}

/// P9 射门推进（远段）：向前传球给进攻方向最靠前队友，完成后接射门/带球（shot_pending_after_pass 桥接）。
fn emit_forward_pass_highlight(st: &mut MatchState, rng: &mut SeededRng, events: &mut Vec<Event>, t: f64,
    obs: &mut observation::BehaviorObservationRecorder) {
    let from = st.carrier;
    let from_pos = st.pos[from as usize];
    let home = st.possession == 0;
    // 最靠前的队友（dist_to_goal 最小，非门将；罚下球员不接球）
    let mut best = -1;
    let mut best_d = f64::MAX;
    for id in 1..=20 {
        let is_team = if home { id <= 10 } else { id >= 11 };
        if !is_team || id == from {
            continue;
        }
        if st.sent_off[id as usize] {
            continue;
        }
        let d = dist_to_goal_m(st, id);
        if d < best_d {
            best_d = d;
            best = id;
        }
    }
    let to = if best >= 0 {
        best
    } else {
        // 退化态：该队外场全部罚下（规则可达——每队最多 10 红，门将不产犯规）。门将恒不被
        // 罚下 → 由其顶上，保持 total（不返回 -1，避免 st.pos[-1] 越界）。门将持球不会进入
        // 本函数（上游 shot 槽「门将不射」守卫改普通传球），故回退门将恒 != from。
        let gk = if home { 0 } else { 21 };
        debug_assert!(gk != from, "向前传球退化态回退门将不应等于持球者本人");
        gk
    };
    let to_pos = st.pos[to as usize];
    let lead = 0.1 + (rng.next_u64() % 30) as f64 / 100.0;
    let (plan_x, plan_y) = lead_point(from_pos, to_pos, lead);
    let speed0 = 12.0 + (rng.next_u64() % 130) as f64 / 10.0;
    let (_, flight) = tick_filling_flight(distance_meters(from_pos, (plan_x, plan_y)), speed0);
    let t_end = t + flight;
    let mut intent = HighlightIntent {
        t_start: t,
        plans: vec![
            ParticipantPlan {
                id: from,
                target: from_pos,
                mode: MotionMode::Run,
                arrive: ArriveMode::Settle,
            },
            ParticipantPlan {
                id: to,
                target: (plan_x, plan_y),
                mode: MotionMode::Chase,
                arrive: ArriveMode::Impact,
            },
        ],
        ball_end: (plan_x, plan_y),
        outcome: HighlightOutcome::PassCaught {
            receiver: to,
            catch_pos: (plan_x, plan_y),
        },
    };
    let ends = plan_pass_with_speed_band(st, &mut intent, t_end, from_pos, to);
    let (x2, y2) = ends.anchor(to).unwrap_or((plan_x, plan_y));
    let meters = distance_meters(from_pos, (x2, y2));
    let speed = meters / (ends.t_end - t).max(1e-6);
    let h = pass_h(meters, rng);
    events.push(Event {
        t,
        type_: EventType::Pass,
        subject: from,
        from: Some(from),
        to: Some(to),
        x: from_pos.0,
        y: from_pos.1,
        x2: Some(x2),
        y2: Some(y2),
        result: Some("success".to_string()),
        speed: Some(speed),
        lead: Some(lead),
        receiver_x: Some(to_pos.0),
        receiver_y: Some(to_pos.1),
        h: Some(h),
        ..Event::default()
    });
    let action_event_index = events.len() - 1;
    // P15 §9.1：向前传球也是出球 → 记 `control_released` 进 `BallInFlight`，episode 不关闭。
    obs_release_into_flight(
        events,
        obs,
        t,
        observation::FlightAction::Pass,
        action_event_index,
    );
    let outcome = HighlightOutcome::PassCaught {
        receiver: to,
        catch_pos: (x2, y2),
    };
    st.highlight = Some(Highlight::from_ends(
        &intent,
        &ends,
        outcome,
        obs_last_event(events),
    ));
    note_highlight_infeasible(st, &ends);
    st.shot_pending_after_pass = true;
    if !st.segment_mode {
        let movers = beat_movers(st, rng, t, &[from, to], &[from, to]);
        st.set_pending_beat(None, None, movers);
    }
}

/// P30（D3）：结果只有 success/fail **两态**（`TACKLE_SUCCESS_RATE`）——`same_pair`/`far` 的
/// 补丁式成功率修正已删。资格（距离/冷却/角度）由 `select_defensive_action` 在打分阶段判定。
/// `defender` = 打分选中的防守者（与 `nearest_defender` 同口径，显式传入以免二次求解）。
fn emit_tackle_highlight_impl(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    dt: f64,
    defender: i32,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    let victim = st.carrier;
    let victim_pos = st.pos[victim as usize];
    let def_id = defender;
    let def_pos = st.pos[def_id as usize];
    // [p143r-v4 / evt] 成败按几何：贴身 + 迎面逼近抬高成功率，背后回追（坏角度）压低。
    // `TACKLE_GEOM_ENABLED = false` 时逐字退化为旧平抛（`sigmoid` 分支不消费额外 RNG）。
    let success = if TACKLE_GEOM_ENABLED {
        let f = defensive_features(st, def_id, victim_pos);
        let logit = TACKLE_GEOM_BASE
            + TACKLE_GEOM_CLOSE * f.tackle_closeness()
            + TACKLE_GEOM_APPROACH * f.approach()
            - TACKLE_GEOM_BAD_ANGLE * f.bad_angle();
        let p = 1.0 / (1.0 + (-logit).exp());
        (rng.next_u64() % 100) < (p * 100.0) as u64
    } else {
        (rng.next_u64() % 100) < (TACKLE_SUCCESS_RATE * 100.0) as u64
    };
    let result = if success { "success" } else { "fail" };
    let (loose_x, loose_y) = deflect_point(
        def_pos.0, def_pos.1, victim_pos.0, victim_pos.1,
        TACKLE_DEFLECT_DISTANCE, def_id, victim,
    );
    // 抢断结算空间分离：subject/carrier 不再同落接触点（观感：两圆点叠一个、号码糊）。
    // 终点随事件发出，viewer 在 tackle 演绎里把两人分别画到各自终点——两端一致、不引入额外跳变。
    let (subject_end, carrier_end) = tackle_settle_points(victim_pos, def_pos, success);
    // P34（#53）：结算点 `subject_end`/`carrier_end` 是**跨队**分离（抢断者 vs 被抢者），
    // proposal 明确列为 out of scope（`player_overlap` 只查同队）。被抢者结算点与**其本方
    // 队友**的间距由后续拍的统一分离负责——本拍此处不动，避免与 def↔victim 的跨队结算间距
    // 硬门（`tackle_stream_participants_not_overlapping`）冲突。
    let t_end = t + DECISION_DT;
    // P30（D1）：设置三层 cooldown 中的两层——defender 级（同一防守者不连抢）+ pair 级
    // （同一对不立即重复接触）。全局 foul 冷却由犯规路径设置。cooldown 只改变后续打分。
    st.tackle_cooldown[def_id as usize] = TACKLE_COOLDOWN_TICKS;
    st.last_contact_pair = Some((def_id, victim));
    st.contact_age_ticks = 0;
    // tackle 成功：在 tackle 高亮起点 tick 即武装 transition（接触即得球权，全队前压/回撤立即生效）。
    // S4：这些字段属于前视纯输入闭包（possession/transition），必须在 lookahead 之前提交，
    // 否则前视与 scheduler 的刷新会看到不同的队形目标。
    if success {
        st.possession = if def_id <= 10 { 0 } else { 1 };
        st.transition = Some(Transition { ticks_left: TRANSITION_TICKS, attacking: if def_id <= 10 { 0 } else { 1 }, source: TransitionSource::Tackle });
    }
    let outcome = if success {
        HighlightOutcome::TackleSuccess {
            def: def_id,
            loose: (loose_x, loose_y),
            contact: victim_pos,
        }
    } else {
        HighlightOutcome::TackleFail { victim, contact: victim_pos }
    };
    // S4：双方目标 = 静态结算点；`subject_end/carrier_end` = 分离后连续积分结果。
    let intent = HighlightIntent {
        t_start: t,
        plans: vec![
            ParticipantPlan {
                id: victim,
                target: carrier_end,
                mode: MotionMode::Chase,
                arrive: ArriveMode::Impact,
            },
            ParticipantPlan {
                id: def_id,
                target: subject_end,
                mode: MotionMode::Chase,
                arrive: ArriveMode::Impact,
            },
        ],
        ball_end: outcome_ball_end(&outcome),
        outcome: outcome.clone(),
    };
    let ends = live_lookahead(st, &intent, t_end);
    let subject_end_final = ends.anchor(def_id).unwrap_or(subject_end);
    let carrier_end_final = ends.anchor(victim).unwrap_or(carrier_end);
    st.highlight = Some(Highlight::from_ends(&intent, &ends, outcome, None));
    note_highlight_infeasible(st, &ends);
    if !st.segment_mode {
        let mut movers = beat_movers(st, rng, t, &[victim, def_id], &[victim, def_id]);
        // 被抢者被对账到 `carrier_end`（`finalize_highlight` 会写入 `st.pos`）——若该点落在
        // **被抢者本方队友** 2m 内，把**队友**推开（不是推被抢者：推它会破坏 def↔victim 的
        // 跨队结算间距硬门）。队友不是本事件参与者，其位移不影响该间距。零 RNG。
        // S5a：该路径也走 `SeparationPushBudget`（dt 由调用方传；2Hz 为 DECISION_DT，
        // S3b 子步为 SIM_DT），不得无预算推点。
        let pushed_from = carrier_end_final;
        let mut pushed = push_settle_teammates_within_budget(
            &mut st.pos,
            &mut st.last_emitted,
            &st.sent_off,
            pushed_from,
            victim,
            def_id,
            dt,
            &mut st.separation_tally,
        );
        // 分离推动的队友并入 beat movers。**按 id 去重**：该队友可能已被上面的 `beat_movers`
        // 产过一条 mover（它本拍在跑）——直接 `extend` 会让同一 id 出现在 beat.movers 两次，
        // 触发 viewer 的 `beat mover id duplicate` 契约（实测：队形越「活」越易撞，v2-safe 基线
        // 自己就 ~1% 崩）。命中已有 mover 时**把那条的终点更新为分离后的位置**（`st.pos` 已写），
        // 而不是新增第二条——位移预算等价（同段被拆成一条），契约不破。
        for p in pushed.drain(..) {
            if let Some(m) = movers.iter_mut().find(|m| m.id == p.id) {
                m.to_x = p.to_x;
                m.to_y = p.to_y;
            } else {
                movers.push(p);
            }
        }
        st.set_pending_beat(None, None, movers);
    }
    let event = Event {
        t, type_: EventType::Tackle, subject: def_id,
        carrier: Some(victim),
        x: def_pos.0, y: def_pos.1, x2: Some(victim_pos.0), y2: Some(victim_pos.1),
        result: Some(result.to_string()),
        loose_x: Some(loose_x), loose_y: Some(loose_y),
        carrier_from_x: Some(victim_pos.0), carrier_from_y: Some(victim_pos.1),
        subject_end_x: Some(subject_end_final.0), subject_end_y: Some(subject_end_final.1),
        carrier_end_x: Some(carrier_end_final.0), carrier_end_y: Some(carrier_end_final.1),
        ..Event::default()
    };
    events.push(event);
    // P15 §7「tackle success / fail」：**动作本身不是控制权事实**——`success` 只表示球被捅走，
    // 控制是否易主取决于 finalize 之后球进 loose（→ `Contested`）还是原 carrier 仍控制
    // （→ episode 延续）。故这里只回填「动作事件 = 刚 push 的那条 Tackle」，供 finalize 归属。
    if let Some(h) = st.highlight.as_mut() {
        h.obs_event = obs_last_event(events);
    }
    let _ = obs;
}

/// C1a S4 / H3：finalize 的锚点—网格对账。
///
/// - settle（`v_end ≤ REACH_SPEED_TOL`）：`|anchor − st.pos_s| ≤ min(REACH_TOL_M, 0.05m)`；
/// - impact：额外要求 `v_end ≤ REACH_TOL_M / dt_rem`（`dt_rem = grid − t_end > 0`），
///   因此锚点差 ≤ `REACH_TOL_M`（0.25 不放宽）；
/// - `dt_rem = 0` 时锚点与网格是同一积分点，无额外末速限制；
/// - 终场截断（`dur < t_end`）不适用采样网格上界（外层 `P_eff=dur` 语义）。
///
/// **只写 probe 计数，绝不写 `st.pos`**（S4 占位；S5b 走修复顺序）。
fn check_highlight_anchor_bounds(st: &mut MatchState, h: &Highlight, finalize_grid: f64) {
    let raw_rem = finalize_grid - h.t_end;
    if raw_rem < -1e-9 {
        return;
    }
    let dt_rem = raw_rem.max(0.0);
    for (idx, &(id, anchor)) in h.participants.iter().enumerate() {
        if id < 0 || (id as usize) >= 22 {
            continue;
        }
        let (_, arrive) = h
            .plan_modes
            .get(idx)
            .copied()
            .unwrap_or((MotionMode::Run, ArriveMode::Impact));
        let v_end = h.plan_v_end.get(idx).copied().unwrap_or(0.0);
        let diff = distance_meters(anchor, st.pos[id as usize]);
        let mut fail = false;
        let bound = match arrive {
            ArriveMode::Settle => {
                if v_end > motion::REACH_SPEED_TOL + 1e-9 {
                    fail = true;
                }
                HIGHLIGHT_SETTLE_TOL_M
            }
            ArriveMode::Impact => {
                if dt_rem > 1e-9 && v_end > motion::REACH_TOL_M / dt_rem + 1e-9 {
                    fail = true;
                }
                motion::REACH_TOL_M
            }
        };
        if diff > bound + 1e-9 {
            fail = true;
        }
        if fail {
            st.motion_probe.highlight_infeasible_count += 1;
            if st.motion_probe.first_highlight_infeasible_t.is_none() {
                st.motion_probe.first_highlight_infeasible_t = Some(h.t_end);
                st.motion_probe.first_highlight_infeasible_id = Some(id);
                st.motion_probe.first_highlight_infeasible_amount_m = diff;
            }
        }
    }
}

/// 高亮结束 → 球权交接（D12）：pos[] 对账到高亮结束位置，按结局设置后继
fn finalize_highlight(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    // P31 D3：每个高亮的结算都是一次 meaningful action（传球交接 / 拦截 / 传失 / 射门 /
    // 抢断 / 出界重开 / 角球 / 门球）——统一在此归零停滞计时。
    note_meaningful_action(st);
    let h = st.highlight.take().unwrap();
    // P15：本次结算归属的那条**动作事件** = 高亮自己创建时记下的下标（见 `Highlight::obs_event`）。
    // **不能**用 `events.len() - 1`：那已是飞行期的 beat，不是产生这次结算的动作事件。
    let action_event = h.obs_event;
    let was_pass_caught = matches!(&h.outcome, HighlightOutcome::PassCaught { .. });
    // C1a S4 / H3：finalize 前对账「真实 t_end 锚点」与「整 SIM_DT 网格端点」。
    // 只计数、不改 `st.pos`（不得先写锚点再推；S5b 消费该计数走修复/拒绝）。
    if st.segment_mode {
        check_highlight_anchor_bounds(st, &h, t);
    }
    // 对账参与者 pos + last_emitted 到高亮结束位置（回归 movers 不回弹）。
    // C1a S3c：连续积分模式下参与者位置已是 0.1s 子步的结果，不再瞬移到发射时静态终点
    // （finalize 位置跳变 SHALL 视为失败；锚点对齐留给 S4 的 live lookahead）。
    for (id, end_pos) in &h.participants {
        if st.segment_mode {
            st.last_emitted[*id as usize] = st.pos[*id as usize];
        } else {
            set_player_pos_norm(st, *id as usize, *end_pos);
            st.last_emitted[*id as usize] = *end_pos;
        }
    }
    match h.outcome {
        HighlightOutcome::PassCaught { receiver, catch_pos } => {
            // P143r-v4：接球点是在**传球发出时**就与队友分离过的，但飞行期 mover 可自由跑进
            // 该落点——结算时这里是一次直接写 `pos`（绕过同队分离），于是下一拍 carrier 的
            // **起点**（= 接球点）可能已 <2m 且起点不可动 ⇒ 整拍残留（`p53_...between_anchors`
            // seed 8 观测到）。用既有单点分离把接球者从**当前**队友位置推开（队友冻结、
            // 只推接球者），与 `separate_target_point` 的既有口径一致。
            // C1a S4：连续模式下接球者位置已经是 10Hz 积分（含分离）的网格结果——
            // finalize **不得**再做位置投影/分离推移（D5.4：finalize 跳变 = 失败）。
            // legacy 路径保留旧的事件锚点 + 单点分离语义。
            let (rx, ry) = if st.segment_mode {
                st.pos[receiver as usize]
            } else {
                let (rx, ry) = separate_target_point(st, receiver, catch_pos);
                set_player_pos_norm(st, receiver as usize, (rx, ry));
                (rx, ry)
            };
            st.last_emitted[receiver as usize] = (rx, ry);
            set_ball_pos_norm(st, (rx, ry));
            st.carrier = receiver;
            st.carrier_from = (rx, ry);
            // P15 §7：高亮 finalize、receiver 已成为 carrier —— 这才是「控制已建立」的提交点
            // （不是 pass emit：动作成功 ≠ 控制建立）。
            //
            // start_reason 恒传 `SuccessfulReceive`（本路径的语义就是「接住一次传/交付」）：
            // **是否是定位球交付的控制不由这里判断**——那要读观察层状态，正是
            // `p15_recorder_stays_out_of_the_decision_path` 要禁的形态。判定已搬进
            // `control_established` 自己（开放 restart 存在 → 归一为 `RestartControl`），
            // 于是 throw-in / free-kick 交付与开放比赛传球在这条路径上共用同一个参数。
            obs.control_established(
                observation::ObservedTime::state_commit(t),
                // 接球方 = 引擎当前球权方（普通传球不切 possession）——不靠 id 反推。
                obs_team_id(st.possession),
                Some(receiver),
                // C1a S3c：连续模式下控制建立在实际积分/分离后的接球者位置；legacy 仍用
                // 事件锚点（保持旧观察语义）。
                Some(if st.segment_mode { (rx, ry) } else { catch_pos }),
                observation::EpisodeStartReason::SuccessfulReceive,
                None,
                observation::ControlFactBasis::FinalizedOutcome,
            );
            obs_bind(events, obs, action_event);
            if !st.segment_mode && st.shot_pending_after_pass {
                // P9：射门槽的向前传球完成 → 接射门（到目标距离直接射，否则进入带球推进）
                st.shot_pending_after_pass = false;
                let dist = dist_to_goal_m(st, receiver);
                let target = sample_shot_target(rng);
                // P29 D1：已到射程 → 进入起脚窗口（不直接射）；否则带球推进到射程
                let already_in_range = dist <= target;
                st.shot_setup = Some(ShotSetup::new(target, already_in_range));
                if already_in_range {
                    enter_shot_window(st, dist);
                }
            }
            // C1a S3c：`shot_pending_after_pass` 的 `sample_shot_target` 是 RNG 消费，
            // 不能在任意 0.1s 网格的 finalize 里做；保留 flag 到下一个 decision 边界
            // （`tick_inner` 顶部）再转 shot_setup。
            if !st.segment_mode {
                emit_beat_with_main(st, rng, events, t);
            } else {
                st.motion_valid = true;
            }
        }
        HighlightOutcome::PassIntercepted { interceptor, at } => {
            // 拦截：球权切到拦截方（possession 由拦截者队决定）；拦截者位置已对账到 at。
            // 拦截位置逼抢再夺——置普通松散球双方可争（拦截者离球最近默认拿到），保持 beat.ball 连续。
            set_ball_pos_norm(st, at);
            st.possession = if interceptor <= 10 { 0 } else { 1 };
            st.carrier = -1;
            // P15 §9.1「pass intercepted」：引擎这里**只启动松散球**（`st.carrier = -1`），
            // 拦截者并未获得控制 → 记 `Contested(InterceptionLoose)`，旧 episode 以 `control_lost`
            // 关闭。拦截者的控制一律经同刻 `advance_loose` 的 pickup 提交才建立。
            obs.contest_started(
                observation::ObservedTime::state_commit(t),
                observation::ContestStartReason::InterceptionLoose,
                Some(at),
                observation::EpisodeEndReason::ControlLost,
                observation::ControlFactBasis::FinalizedOutcome,
            );
            obs_bind(events, obs, action_event);
            let dir = (0.0, 0.0); // 拦截球停住（不滚动），追逐者（拦截者）立即拾取
            start_loose_ball(st, at, dir, Some(if interceptor <= 10 { 0 } else { 1 }));
            if !st.segment_mode {
                advance_loose(st, rng, events, t, obs);
            }
        }
        HighlightOutcome::PassLost { land, dir } => {
            // 传失：落点松散球（普通单追逐，双方可争——攻方可能追回 / 防方断下）
            set_ball_pos_norm(st, land);
            st.carrier = -1;
            // P15 §9.1「pass lost」：失准**不是**对手获得控制——记 `Contested(PassLost)`，
            // 旧 episode 立即以 `control_lost` 关闭，等 pickup 才开新 episode。
            obs.contest_started(
                observation::ObservedTime::state_commit(t),
                observation::ContestStartReason::PassLost,
                Some(land),
                observation::EpisodeEndReason::ControlLost,
                observation::ControlFactBasis::FinalizedOutcome,
            );
            obs_bind(events, obs, action_event);
            start_loose_ball(st, land, dir, None);
            if !st.segment_mode {
                advance_loose(st, rng, events, t, obs);
            }
        }
        HighlightOutcome::ShotGoal {
            kickoff_id,
            ball_end,
        } => {
            // 比分在高亮结束（finalize）时确认——不在射门时刻递增（避免比赛在飞行中结束仍计分）
            set_ball_pos_norm(st, ball_end);
            if kickoff_id <= 10 { st.away_score += 1; } else { st.home_score += 1; }
            let receiver = kickoff_pick(st, if st.possession == 0 { 11 } else { 10 }, kickoff_id);
            st.carrier = -1;
            st.dead_ball = Some(DeadBall {
                goal: true,
                remaining: 2 * TPF,
                preparing: false,
                kickoff_id,
                kicked: false,
                receiver,
                kickoff_end: 0.0,
            });
            // P15 §6.3：goal finalize 是**唯一**记 `dead_ball_started` 的地方（重开归属 = 对方队）。
            // 准备期由后面的 `kickoff_again` whistle 记一次（开球专线 3）——此处**不得**再补 prep，
            // 否则第二次调用会因 `state` 已是 `RestartPreparation` 被判非法、每个进球白送一条 gap。
            let scoring_team = obs_team(st.possession);
            obs.dead_ball_started(
                observation::ObservedTime::state_commit(t),
                observation::DeadBallReason::Goal,
                Some((
                    scoring_team.known().map(|t| t.opponent()).into(),
                    observation::RestartKind::Kickoff,
                )),
                observation::EpisodeEndReason::Goal,
                observation::ControlFactBasis::FinalizedOutcome,
            );
            // 死球期的事件不属于任何 episode（episode 已被 goal 关闭），`obs_bind` 里
            // `OpenEpisode` 目标会自动落空 → 只归 restart。
            obs_bind(events, obs, action_event);
            if !st.segment_mode {
                let movers = beat_movers(st, rng, t, &[kickoff_id], &[kickoff_id]);
                st.set_pending_beat(None, None, movers);
            }
        }
        HighlightOutcome::ShotSavedCaught { gk, save_pos } => {
            let anchor = if st.segment_mode { st.pos[gk as usize] } else { save_pos };
            set_ball_pos_norm(st, anchor);
            st.carrier = gk;
            st.possession = if gk <= 10 { 0 } else { 1 };
            st.carrier_from = anchor;
            // P15 §7「saved caught」：原 episode 以 `saved_caught` 结束，门将队建立新控制 episode
            // （无重开安排）——两条事实都由 `control_established` 一次提交完成
            // （`prior_episode_end` 负责旧 episode 的结局）。
            obs.control_established(
                observation::ObservedTime::state_commit(t),
                // 门将队 = 引擎刚在上面提交的 possession。
                obs_team_id(st.possession),
                Some(gk),
                Some(anchor),
                observation::EpisodeStartReason::ControlChange,
                Some(observation::EpisodeEndReason::SavedCaught),
                observation::ControlFactBasis::FinalizedOutcome,
            );
            obs_bind(events, obs, action_event);
            // save-caught 触发 transition（球权易主）：save 高亮终点 tick 后的首个整数 tick 边界武装
            st.transition = Some(Transition {
                ticks_left: TRANSITION_TICKS,
                attacking: st.possession,
                source: TransitionSource::SaveCaught,
            });
            if !st.segment_mode {
                emit_beat_with_main(st, rng, events, t);
                // S3a：`obs_bind_last` 把事实绑到「本拍最后一条事件」——beat 必须先 flush
                // （否则它还在 pending_beat 里，最后一条会退化成上一拍的 beat）。
                emit_segment(st, events, t, None);
                // 门将持球后的这记带球 beat 属于新 episode（控制已在上面的提交点建立）。
                obs_bind_last(events, obs);
            } else {
                st.motion_valid = true;
                st.obs_bind_after_beat = 1;
            }
        }
        HighlightOutcome::ShotSavedRebound {
            gk,
            rebound_from,
            dir,
        } => {
            let _ = gk;
            set_ball_pos_norm(st, rebound_from);
            // save-rebound 不触发 transition（普通松散球，双方可争，拾取后按拾取方刷新）
            st.carrier = -1;
            // P15 §7「saved rebound」：原 episode 以 `shot_rebound` 结束 → `Contested`，等 pickup。
            obs.contest_started(
                observation::ObservedTime::state_commit(t),
                observation::ContestStartReason::ShotRebound,
                Some(rebound_from),
                observation::EpisodeEndReason::ShotRebound,
                observation::ControlFactBasis::FinalizedOutcome,
            );
            obs_bind(events, obs, action_event);
            start_loose_ball(st, rebound_from, dir, None);
            if !st.segment_mode {
                advance_loose(st, rng, events, t, obs);
            }
        }
        HighlightOutcome::ShotOffTarget { goal_kick } => {
            // 门球（goal kick）：possession 切对方，对方门将开大脚。
            // 射门 off-target 在引擎里**必然**导出对方门球（`ShotOffTarget` 的唯一后继），
            // 故死球来源为 `OutGoalLine`、重开为对方 `GoalKick`（§6.3 的 shot off target 行）。
            // 发射 decision 已预掷门球参数；finalize 只做确定性事件构造。
            start_goal_kick(st, goal_kick, events, t);
            obs_goal_kick_delivered(st, events, obs, action_event, t);
        }
        HighlightOutcome::PassOutOfPlay {
            detail,
            out_pos,
            source,
            own_goal_line,
            goal_kick,
        } => {
            // 出界重开（P31 D2）：不设 carrier，重开类型由**纯函数** `out_restart_for`
            // （`out_side` + 最后触球方）决定。
            // out_pos 存真实越界值；重开锚（角旗/掷球点）与球位必须留在场内 → 在此 clamp
            // （start_corner/start_throw_in 内部也会再钳一次，此处钳是为了 st.ball_pos 与
            //  last_emitted 的确定性——探针实测不钳会破逐 seed 一致）。事件字段不受影响。
            let out_pos = (clamp01(out_pos.0), clamp01(out_pos.1));
            set_ball_pos_norm(st, out_pos);
            st.carrier = -1;
            let side = if detail == "out_sideline" { OutSide::Sideline } else { OutSide::GoalLine };
            // P15 §6.3：出界**结果确认**时创建重开（死球来源按 `out_restart_for` 的判定走）。
            match out_restart_for(source, side, own_goal_line) {
                // 门球：对方门将开大脚（`start_goal_kick` 内部切 possession）。
                // 归属与门将相同：`st.possession` 是「出界方」，门球归**对方**。
                OutRestart::GoalKick => {
                    let plan = goal_kick.expect("NormalPass 出对方底线必须在发射处预掷门球参数");
                    start_goal_kick(st, plan, events, t);
                    obs_goal_kick_delivered(st, events, obs, action_event, t);
                }
                // 界外球：普通传球 → 对方掷；防方解围出边线 → 进攻方掷（= 1 − 防方）
                OutRestart::ThrowIn => {
                    let throwing = 1 - st.possession;
                    obs.dead_ball_started(
                        observation::ObservedTime::state_commit(t),
                        observation::DeadBallReason::OutSideline,
                        Some((obs_team(throwing), observation::RestartKind::ThrowIn)),
                        observation::EpisodeEndReason::Out,
                        observation::ControlFactBasis::FinalizedOutcome,
                    );
                    start_throw_in(st, rng, events, t, out_pos, throwing);
                    // `start_throw_in` 立刻建 `restart_prep`（有准备期）→ 同刻补 prep 事实。
                    obs.restart_preparation_started(
                        observation::ObservedTime::state_commit(t),
                        obs_team(throwing),
                        observation::RestartKind::ThrowIn,
                        observation::ControlFactBasis::RestartRule,
                    );
                    // 本次出界确认产出的**全部**事实（死球 + prep）同源 = 那条出界事件；
                    // 归属扫描放在 prep 之后，否则 prep 事实会留到下一次扫描被绑到
                    // 一个**更晚**的事件上（实测：`restart_preparation_started` t=279
                    // 被绑到 t=283 的 throw-in 交付事件）。
                    obs_bind(events, obs, action_event);
                }
                // 角球：防方解围出底线 → 进攻方发（possession 此时 = 防方）
                OutRestart::Corner => {
                    let attacking = 1 - st.possession;
                    obs.dead_ball_started(
                        observation::ObservedTime::state_commit(t),
                        observation::DeadBallReason::OutGoalLine,
                        Some((obs_team(attacking), observation::RestartKind::Corner)),
                        observation::EpisodeEndReason::Out,
                        observation::ControlFactBasis::FinalizedOutcome,
                    );
                    start_corner(st, rng, events, t, out_pos, attacking);
                    obs.restart_preparation_started(
                        observation::ObservedTime::state_commit(t),
                        obs_team(attacking),
                        observation::RestartKind::Corner,
                        observation::ControlFactBasis::RestartRule,
                    );
                    // 同 throw-in 分支：归属扫描必须在 prep 之后（见那里的说明）。
                    obs_bind(events, obs, action_event);
                }
            }
        }
        HighlightOutcome::CornerAward { rebound_from } => {
            // 射门扑出越线 → 角球（进攻方发，possession 保持射门方）
            // P15 坑 2：`CornerAward` 路径上引擎**没有** `dead_ball_started`（它直接
            // `start_corner`），故在此补报死球——否则重开序列缺死球来源。
            obs.dead_ball_started(
                observation::ObservedTime::state_commit(t),
                observation::DeadBallReason::OutGoalLine,
                Some((obs_team(st.possession), observation::RestartKind::Corner)),
                observation::EpisodeEndReason::Out,
                observation::ControlFactBasis::FinalizedOutcome,
            );
            start_corner(st, rng, events, t, rebound_from, st.possession);
            obs.restart_preparation_started(
                observation::ObservedTime::state_commit(t),
                obs_team(st.possession),
                observation::RestartKind::Corner,
                observation::ControlFactBasis::RestartRule,
            );
            // 同 throw-in 分支：归属扫描必须在 prep 之后。
            obs_bind(events, obs, action_event);
        }
        HighlightOutcome::CornerKick { land, dir } => {
            // 角球发球到达落点：落点松散球（battle 双追逐争抢）
            set_ball_pos_norm(st, land);
            st.carrier = -1;
            // P15 §6.2：定位球发出并由某队明确控制后，才开启新的 PossessionEpisode——
            // 交付的落点争抢记 `Contested`（`delivery_loose`），**不**伪装成普通 possession。
            obs.contest_started(
                observation::ObservedTime::state_commit(t),
                observation::ContestStartReason::DeliveryLoose,
                Some(land),
                observation::EpisodeEndReason::ControlLost,
                observation::ControlFactBasis::FinalizedOutcome,
            );
            obs_bind(events, obs, action_event);
            start_battle_loose(st, land, dir);
            if !st.segment_mode {
                advance_loose(st, rng, events, t, obs);
            }
        }
        HighlightOutcome::Clearance { land, dir } => {
            // 防方头球解围落点：禁区外松散球（普通单追逐，重新争）
            set_ball_pos_norm(st, land);
            st.carrier = -1;
            obs.contest_started(
                observation::ObservedTime::state_commit(t),
                observation::ContestStartReason::DeliveryLoose,
                Some(land),
                observation::EpisodeEndReason::ControlLost,
                observation::ControlFactBasis::FinalizedOutcome,
            );
            obs_bind(events, obs, action_event);
            start_loose_ball(st, land, dir, None);
            if !st.segment_mode {
                advance_loose(st, rng, events, t, obs);
            }
        }
        HighlightOutcome::GoalKick { land, dir } => {
            // 门将开大脚球到达落点：沿飞行方向滚动（滚动减速），进入松散球（双方可争），拾取恢复 main
            set_ball_pos_norm(st, land);
            st.carrier = -1;
            // 门球的交付落点：同上，落点争抢 = `Contested(DeliveryLoose)`。
            obs.contest_started(
                observation::ObservedTime::state_commit(t),
                observation::ContestStartReason::DeliveryLoose,
                Some(land),
                observation::EpisodeEndReason::ControlLost,
                observation::ControlFactBasis::FinalizedOutcome,
            );
            obs_bind(events, obs, action_event);
            start_loose_ball(st, land, dir, None);
            if !st.segment_mode {
                advance_loose(st, rng, events, t, obs);
            }
        }
        HighlightOutcome::TackleSuccess {
            def,
            loose,
            contact,
        } => {
            set_ball_pos_norm(st, loose);
            // transition 已在 emit_tackle_highlight（tackle 起点 tick）武装 + possession 已切
            // 滚动方向：沿接触点 → 弹开点方向
            let dx = loose.0 - contact.0;
            let dy = loose.1 - contact.1;
            let len = dx.hypot(dy);
            let dir = if len < 1e-9 { (1.0, 0.0) } else { (dx / len, dy / len) };
            st.carrier = -1;
            // P15 §9.1「tackle success」：抢断动作在 `emit_tackle_highlight_impl` 记（不自动释放控制）；
            // finalize 确认球进入 loose → `Contested(TackleLoose)`，旧 episode 以 `control_lost` 关闭。
            // 只有后续 pickup 才建立控制。
            obs.contest_started(
                observation::ObservedTime::state_commit(t),
                observation::ContestStartReason::TackleLoose,
                Some(loose),
                observation::EpisodeEndReason::ControlLost,
                observation::ControlFactBasis::FinalizedOutcome,
            );
            obs_bind(events, obs, action_event);
            start_loose_ball(st, loose, dir, Some(if def <= 10 { 0 } else { 1 }));
            if !st.segment_mode {
                advance_loose(st, rng, events, t, obs);
            }
        }
        HighlightOutcome::TackleFail { victim, contact } => {
            let anchor = if st.segment_mode { st.pos[victim as usize] } else { contact };
            set_ball_pos_norm(st, anchor);
            st.carrier = victim;
            st.carrier_from = anchor;
            // P15 §9.1「tackle fail」：finalize 后原 carrier 仍控制 → **原 episode 延续**。
            // 这里**不记任何控制权事实**，也**不绑** `action_event`（那是 tackle 事件，属于
            // 失败的抢断动作，而不是本 episode 的进展）——绑上去会把 do-nothing 的事件
            // 混进 episode 的事件序列。
            let _ = action_event;
            if !st.segment_mode {
                emit_beat_with_main(st, rng, events, t);
                // S3a：绑对象同样要求本拍 beat 已在 events 里（见上）。
                emit_segment(st, events, t, None);
                // 原 carrier 继续带球：本拍 beat 是 episode 的进展事件，故**只绑对象**。
                // 不能用 `obs_bind_last`——它会把自上次扫描以来的遗留事实一并绑到这条 beat 上，
                // 而 Beat 并不是它们的动作来源（tackle 事件才是）。
                obs_bind_last_objects(events, obs);
            } else {
                st.motion_valid = true;
                st.obs_bind_after_beat = 2;
            }
        }
    }
    if st.segment_mode && !was_pass_caught {
        // 射门槽的向前传球未接住（拦截/传失/出界等）：清掉挂起标志，避免污染后续
        // 一次成功接球（旧路径同样只在 PassCaught 分支读取，但本切片显式清理）。
        st.shot_pending_after_pass = false;
    }
    // D1：高亮 finalize 是一个持球段边界。S3c 起 finalize 可落在任意 0.1s 网格
    // （`process_boundary_events` 在下一个 decision 之外执行），旧实现里由「高亮分支在
    // 下一 decision 先 invalidate 再 finalize」保证的失效契约不再自动成立——结算进入
    // dead_ball/restart_prep/松散球（或门球链的新高亮）时，机会会跨过边界存活到下一
    // decision 的防御网（`p28` 的 `opportunity_leaks`）。在边界本身失效，reason 与防御网
    // 一致（dead_ball / restart / PlayBroken）。PassCaught/TackleFail 留在开放比赛：
    // `advance_action_opportunity` 的 carrier 变化防御已覆盖（在 finalize 处失效会改变
    // 决策流，超出本条修复的范围）。
    if st.dead_ball.is_some() {
        invalidate_action_opportunity(st, OpportunityReason::DeadBall);
    } else if st.restart_prep.is_some() {
        invalidate_action_opportunity(st, OpportunityReason::Restart);
    } else if st.loose.is_some() || st.highlight.is_some() {
        // 松散球（拦截/抢断）与门球链的新高亮（`start_goal_kick`）在 finalize 内直接建立；
        // 两者的 decision 分支都先走 `assert_opportunity_not_leaked(PlayBroken)`。
        invalidate_action_opportunity(st, OpportunityReason::PlayBroken);
    }
}

/// 门球开大脚（goal kick）：possession 切对方门将，门将开大脚 → 落点松散球（P6 首批先例，P6 批次1 复用）
///
/// P15（§15 A9-3）：门球在引擎里**没有准备期**（本函数同步发 pass 高亮、不设 `restart_prep`），
/// 故观察侧走专用入口 [`observation::BehaviorObservationRecorder::goal_kick_started`]
/// （一次提交记 `dead_ball_started` + `restart_taken`，**不**补 prep 事实），由调用方在本函数
/// 返回后提交——这样门球交付事件（本函数推的那条 pass）才是重开事实的事件来源。
/// C1a S3c：门球的**发射 decision 预掷**结果（落点/速度/高度）。
///
/// 门球在 highlight finalize（可落在任意 0.1s 网格）才创建；若在 finalize 掷骰，
/// 「RNG 只在 decision 边界消耗」的不变量会被破坏。这里在射门/出界 pass 的发射 decision
/// 一次掷定，finalize 只做确定性的事件构造（落点仍按 finalize 时刻的门将位置起算）。
#[derive(Debug, Clone, Copy)]
struct GoalKickPlan {
    land: (f64, f64),
    speed: f64,
    h: f64,
}

fn plan_goal_kick(st: &MatchState, rng: &mut SeededRng) -> GoalKickPlan {
    // 门球归对方：`st.possession` 此时是射门/出界方，开球方 = 1 - possession。
    let kicking_possession = 1 - st.possession;
    GoalKickPlan {
        land: goal_kick_land(st, rng, kicking_possession),
        speed: 16.0 + (rng.next_u64() % 40) as f64 / 10.0, // 16-19.9 m/s（spec ~15-20）
        h: 0.5 + (rng.next_u64() % 30) as f64 / 100.0,     // 0.5-0.8 长弧线高球
    }
}

fn start_goal_kick(st: &mut MatchState, plan: GoalKickPlan, events: &mut Vec<Event>, t: f64) {
    let gk_id = if st.possession == 0 { 21 } else { 0 };
    st.possession = if gk_id <= 10 { 0 } else { 1 };
    let gk_pos = st.pos[gk_id as usize]; // 门将当前位置（门线附近），球瞬移过去，门将不动
    set_ball_pos_norm(st, gk_pos);
    st.last_emitted[gk_id as usize] = gk_pos;
    st.carrier = -1;
    // 门将开大脚：pass 高亮（门线 → 中场偏对方半场落点，无 to——落点是争抢点），带高度 h（长弧线）
    let land = plan.land;
    let (speed, flight) = tick_filling_flight(distance_meters(gk_pos, land), plan.speed);
    let t_end = t + flight;
    events.push(Event {
        t, type_: EventType::Pass, subject: gk_id, from: Some(gk_id), to: None,
        x: gk_pos.0, y: gk_pos.1, x2: Some(land.0), y2: Some(land.1),
        result: Some("contested".to_string()), speed: Some(speed), h: Some(plan.h),
        ..Event::default()
    });
    // P15（§15 A9-3）：门球交付事件 = 重开序列的 `restart_taken` 来源（本函数没有准备期）。
    // 落点滚动方向 = 飞行方向（门线 → 落点），球落地沿此方向滚一段减速停（不是突然停）
    let dx = land.0 - gk_pos.0;
    let dy = land.1 - gk_pos.1;
    let len = dx.hypot(dy);
    let dir = if len < 1e-9 {
        (1.0, 0.0)
    } else {
        (dx / len, dy / len)
    };
    let outcome = HighlightOutcome::GoalKick { land, dir };
    let intent = HighlightIntent {
        t_start: t,
        plans: vec![ParticipantPlan {
            id: gk_id,
            target: gk_pos,
            mode: MotionMode::Keeper,
            arrive: ArriveMode::Settle,
        }],
        ball_end: land,
        outcome: outcome.clone(),
    };
    let ends = live_lookahead(st, &intent, t_end);
    st.highlight = Some(Highlight::from_ends(
        &intent,
        &ends,
        outcome,
        obs_last_event(events),
    ));
    note_highlight_infeasible(st, &ends);
    if !st.segment_mode {
        let mut no_rng = SeededRng::new(0);
        let movers = beat_movers(st, &mut no_rng, t, &[gk_id], &[gk_id]);
        st.set_pending_beat(None, None, movers);
    }
}

/// 开始角球重开：按出底线点 x/y 就近取角，发球者 = 攻方离角旗最近外场球员，进入 RestartPrep 准备期
/// attacking 由调用方显式传入（CornerAward → 射门方；Clearance 解围出底线 → 进攻方 = 1-防方）
fn start_corner(st: &mut MatchState, rng: &mut SeededRng, events: &mut Vec<Event>, t: f64, out_pos: (f64, f64), attacking: u32) {
    let flag = corner_flag(out_pos);
    let player = nearest_in_team(st, flag, attacking);
    st.possession = attacking;
    st.carrier = -1;
    set_ball_pos_norm(st, flag);
    st.restart_prep = Some(RestartPrep { player, target: flag, stand: flag, kind: RestartKind::Corner, ticks: 0 });
    let _ = rng;
    let _ = events;
    let _ = t;
}

/// 角旗区选择：按出底线点 x/y 就近取角（design D3 / spec）
fn corner_flag(out_pos: (f64, f64)) -> (f64, f64) {
    let x = if out_pos.0 > 0.5 { 1.0 } else { 0.0 };
    let y = if out_pos.1 >= 0.5 { 1.0 } else { 0.0 };
    (x, y)
}

/// 开始界外球：掷球者 = 接球方离出界点最近外场球员（正常态非门将；该队外场全罚下时回退门将），进入 RestartPrep 准备期
fn start_throw_in(st: &mut MatchState, rng: &mut SeededRng, events: &mut Vec<Event>, t: f64, out_pos: (f64, f64), throwing: u32) {
    let target = throw_in_spot(out_pos);
    let player = nearest_in_team(st, target, throwing);
    st.possession = throwing;
    st.carrier = -1;
    set_ball_pos_norm(st, target);
    st.restart_prep = Some(RestartPrep { player, target, stand: target, kind: RestartKind::ThrowIn, ticks: 0 });
    let _ = rng;
    let _ = events;
    let _ = t;
}

/// 出界点钳制到边线（掷球点）：y 钳到 0/1，x 保持（界内钳制值）
fn throw_in_spot(out_pos: (f64, f64)) -> (f64, f64) {
    let y = if out_pos.1 >= 0.5 { 1.0 } else { 0.0 };
    (clamp01(out_pos.0), y)
}

/// C1a S3c：走位者站立点（零 RNG）。若同队队友占住固定点，把走位者的**站立点**沿远离
/// 队友的方向推到 `SAME_TEAM_MIN_DIST_M + 0.05m` 外；多队友时迭代 3 轮。球仍在固定点，
/// 这只避免「走位者必须站进队友身体」的不可行几何。
fn restart_stand_point(st: &MatchState, player: i32, target: (f64, f64)) -> (f64, f64) {
    let target_m = motion::metric::norm_to_m(target.0, target.1);
    let mut stand = target_m;
    // 固定点在边线/底线时，走位者的站立点向场内退 `2.2 + 0.05m`：球仍在线上，人站线内。
    // 这样既避免「必须站进贴墙队友身体」，也让 8 m/s 走位不必贴着墙穿过人群。
    let near_wall = target_m.0 <= 0.25
        || target_m.0 >= PITCH_LENGTH_M - 0.25
        || target_m.1 <= 0.25
        || target_m.1 >= PITCH_WIDTH_M - 0.25;
    if near_wall {
        let to_center = (
            PITCH_LENGTH_M * 0.5 - target_m.0,
            PITCH_WIDTH_M * 0.5 - target_m.1,
        );
        let len = (to_center.0 * to_center.0 + to_center.1 * to_center.1).sqrt();
        if len > 1e-9 {
            let step = SAME_TEAM_MIN_DIST_M + 0.05;
            stand = motion::metric::clamp_to_pitch_m((
                target_m.0 + to_center.0 / len * step,
                target_m.1 + to_center.1 / len * step,
            ));
        }
    }
    let team_home = player <= 10;
    for _ in 0..3 {
        let mut moved = false;
        for id in 0..22usize {
            if id as i32 == player || st.sent_off[id] {
                continue;
            }
            if (id <= 10) != team_home {
                continue;
            }
            let p = st.pos_m[id];
            let d = motion::metric::distance_m(stand, p);
            let want = SAME_TEAM_MIN_DIST_M + 0.05;
            if d < want - 1e-9 {
                let dir = if d > 1e-9 {
                    ((stand.0 - p.0) / d, (stand.1 - p.1) / d)
                } else {
                    (1.0, 0.0)
                };
                stand = motion::metric::clamp_to_pitch_m((
                    stand.0 + dir.0 * (want - d),
                    stand.1 + dir.1 * (want - d),
                ));
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    motion::metric::m_to_norm((stand.0, stand.1))
}

/// C1a S3c：重开准备的 **decision 相**（不移动、不写 beat）。
///
/// 走位由 scheduler 连续积分（8 m/s）；本函数只在 decision 边界检查「到位 + 角球包抄等待」，
/// 满足后在 decision 边界发球（消费发球事件构造 RNG，cadence 不变）。
fn advance_restart_prep_decision(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    let (player, target, kind, ticks) = {
        let r = st.restart_prep.as_ref().unwrap();
        (r.player, r.target, r.kind, r.ticks)
    };
    // 每个 decision 刷新站立点（零 RNG）：固定点被同队队友占住时，走位者站到其外沿，
    // 避免「必须站进队友身体」的不可行几何（球仍停固定点）。
    let stand = restart_stand_point(st, player, target);
    st.restart_prep.as_mut().unwrap().stand = stand;
    let d_m = motion::metric::distance_m(
        st.pos_m[player as usize],
        motion::metric::norm_to_m(stand.0, stand.1),
    );
    if d_m > motion::ARRIVE_RADIUS_M + 1e-9 {
        return;
    }
    let min_ticks = if kind == RestartKind::Corner { CORNER_SETUP_MIN_TICKS } else { 0 };
    if ticks < min_ticks {
        st.restart_prep.as_mut().unwrap().ticks += 1;
        return;
    }
    st.restart_prep = None;
    note_meaningful_action(st);
    obs.restart_taken(
        observation::ObservedTime::state_commit(t),
        observation::ControlFactBasis::RestartRule,
    );
    match kind {
        RestartKind::Corner => emit_corner_kick(st, rng, events, t, obs),
        RestartKind::ThrowIn => emit_throw_in(st, rng, events, t, obs),
        RestartKind::FreeKick => emit_free_kick(st, rng, events, t, obs),
    }
    let delivery_event = obs_highlight_event(st);
    obs_bind(events, obs, delivery_event);
}

/// 重开准备期 tick：发球者/掷球者走位到固定点（球停固定点，产 beat.ball 静止锚点）。
/// 角球：发球者到角旗后继续等攻方包抄到位（CORNER_SETUP_MIN_TICKS）再发球——发球时攻方已在禁区。
fn advance_restart_prep(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    let (player, target, kind, ticks) = {
        let r = st.restart_prep.as_ref().unwrap();
        (r.player, r.target, r.kind, r.ticks)
    };
    let pp = st.pos[player as usize];
    let d_mid = dist_norm(pp, target);
    // 发球者尚未到位：继续走位（其他球员同时跑位到站位）
    if d_mid > norm_step(1.0) {
        let step = d_mid.min(norm_step(8.0 * DECISION_DT)); // 快走 8m/s（同 DeadBall preparing）
        let (nx, ny) = move_toward(pp, target, step);
        // 走位者经 mover 候选进入统一分离（不提前写 st.pos——起点须保持为分离输入）。
        let mut movers = compute_mover_candidates(st, rng, t, &[player]);
        movers.push(Mover {
            id: player, from_x: pp.0, from_y: pp.1, to_x: nx, to_y: ny,
            speed: 8.0, action: "run".to_string(),
        });
        let frozen: [i32; 0] = []; // 无人被事件冻结：走位者与队友都可被分离推动
        commit_beat_positions(st, &mut movers, &frozen, &[]);
        for m in &movers { st.last_emitted[m.id as usize] = (m.to_x, m.to_y); }
        let ball = BallState { x: target.0, y: target.1, x2: target.0, y2: target.1, speed: 0.1, loose: true };
        st.set_pending_beat(None, Some(ball), movers);
        return;
    }
    // 发球者已到位：角球需继续等攻方包抄（min ticks），期间其他球员继续跑位
    let min_ticks = if kind == RestartKind::Corner { CORNER_SETUP_MIN_TICKS } else { 0 };
    if ticks < min_ticks {
        st.restart_prep.as_mut().unwrap().ticks += 1;
        // 发球者已在角旗静止（角旗到包抄区 >13m，不会触发分离）；走统一分离路径兜底。
        let frozen: [i32; 0] = [];
        let movers = beat_movers(st, rng, t, &[player], &frozen);
        let ball = BallState { x: target.0, y: target.1, x2: target.0, y2: target.1, speed: 0.1, loose: true };
        st.set_pending_beat(None, Some(ball), movers);
        return;
    }
    // 包抄到位 → 触发发球高亮
    st.restart_prep = None;
    // P31 D3：发球重开（角球 / 界外球 / 任意球）＝ meaningful action。
    note_meaningful_action(st);
    // P15 §5：`restart_taken` 统一负责 `RestartPreparation → BallInFlight`。
    // 三条路径都在这里发球，故在此一次提交（准备期已由 start_corner / start_throw_in /
    // emit_foul_and_free_kick 记过）。
    obs.restart_taken(
        observation::ObservedTime::state_commit(t),
        observation::ControlFactBasis::RestartRule,
    );
    match kind {
        RestartKind::Corner => emit_corner_kick(st, rng, events, t, obs),
        RestartKind::ThrowIn => emit_throw_in(st, rng, events, t, obs),
        RestartKind::FreeKick => emit_free_kick(st, rng, events, t, obs),
    }
    // `restart_taken` 的产出事件就是这次**发球事件本身**：`emit_*` 建的交付高亮把它记在
    // 自己的 `obs_event` 上，落点争抢 / 首次控制（可能在后续 tick）读同一个值即可。
    let delivery_event = obs_highlight_event(st);
    obs_bind(events, obs, delivery_event);
}

/// 角球发球高亮：角旗 → 禁区附近落点（pass detail=corner、to=None、h>0），落点松散球 battle 双追逐
fn emit_corner_kick(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    let flag = st.ball_pos; // 角旗（发球者已走位到角旗附近）
    let attacking = st.possession;
    let home = attacking == 0;
    let kicker = nearest_in_team(st, flag, attacking); // 发球者（走位者）
    // S4：事件起点 = 发球者的**连续积分位置**（走位目标是固定点，settle 在 REACH_TOL_M 内）。
    let kicker_pos = st.pos[kicker as usize];
    let stand = restart_stand_point(st, kicker, flag);
    // 落点：禁区附近（x 贴近门线、y 球门范围）
    let land_x = if home { 0.84 + (rng.next_u64() % 10) as f64 / 100.0 } else { 0.06 + (rng.next_u64() % 10) as f64 / 100.0 };
    let land_y = 0.35 + (rng.next_u64() % 30) as f64 / 100.0; // 0.35-0.65
    let land = (clamp01(land_x), clamp01(land_y));
    let speed = 18.0 + (rng.next_u64() % 40) as f64 / 10.0;
    let h = 0.5 + (rng.next_u64() % 30) as f64 / 100.0; // 0.5-0.8 长弧线
    let (speed, flight) = tick_filling_flight(distance_meters(kicker_pos, land), speed);
    let t_end = t + flight;
    events.push(Event {
        t, type_: EventType::Pass, subject: kicker, from: Some(kicker), to: None,
        x: kicker_pos.0, y: kicker_pos.1, x2: Some(land.0), y2: Some(land.1),
        result: Some("contested".to_string()), speed: Some(speed), h: Some(h),
        detail: Some("corner".to_string()),
        ..Event::default()
    });
    let dx = land.0 - kicker_pos.0;
    let dy = land.1 - kicker_pos.1;
    let len = dx.hypot(dy);
    let dir = if len < 1e-9 {
        (1.0, 0.0)
    } else {
        (dx / len, dy / len)
    };
    let outcome = HighlightOutcome::CornerKick { land, dir };
    let intent = HighlightIntent {
        t_start: t,
        plans: vec![ParticipantPlan {
            id: kicker,
            target: stand,
            mode: MotionMode::Restart,
            arrive: ArriveMode::Settle,
        }],
        ball_end: land,
        outcome: outcome.clone(),
    };
    let ends = live_lookahead(st, &intent, t_end);
    st.highlight = Some(Highlight::from_ends(
        &intent,
        &ends,
        outcome,
        obs_last_event(events),
    ));
    note_highlight_infeasible(st, &ends);
    if !st.segment_mode {
        let movers = beat_movers(st, rng, t, &[kicker], &[kicker]);
        st.set_pending_beat(None, None, movers);
    }    let _ = obs; // P15：交付的观察提交在 finalize（落点争抢 / 接球控制）
}

/// 界外球掷球高亮：出界点（边线）→ 附近队友（pass 短传 h=0），接球者持球（复用 PassCaught）
fn emit_throw_in(st: &mut MatchState, rng: &mut SeededRng, events: &mut Vec<Event>, t: f64,
    obs: &mut observation::BehaviorObservationRecorder) {
    let out_pos = st.ball_pos; // 出界点（掷球者已走位到边线）
    let throwing = st.possession;
    let home = throwing == 0;
    let thrower = nearest_in_team(st, out_pos, throwing); // 掷球者（正常态非门将；退化态回退门将）
    let (to, to_pos) = nearest_teammate(st, out_pos, home, thrower);
    let rx = st.pos[to as usize].0;
    let ry = st.pos[to as usize].1;
    // S4：事件起点 = 掷球者连续积分位置；走位者目标 = 固定点（stand，settle）。
    let thrower_pos = st.pos[thrower as usize];
    let stand = restart_stand_point(st, thrower, out_pos);
    let lead = 0.1 + (rng.next_u64() % 20) as f64 / 100.0;
    // P34（#53）：接球点 = 接球者终点 → 先与队友当前位置米制分离（零 RNG，不影响下方抽取顺序）。
    let (plan_x, plan_y) = separate_target_point(st, to, lead_point(out_pos, to_pos, lead));
    let speed0 = 12.0 + (rng.next_u64() % 20) as f64 / 10.0; // 掷球 12-13.9 m/s（短传偏慢）
    let (_, flight) = tick_filling_flight(distance_meters(thrower_pos, (plan_x, plan_y)), speed0);
    let t_end = t + flight;
    let mut intent = HighlightIntent {
        t_start: t,
        plans: vec![
            ParticipantPlan {
                id: thrower,
                target: stand,
                mode: MotionMode::Restart,
                arrive: ArriveMode::Settle,
            },
            ParticipantPlan {
                id: to,
                target: (plan_x, plan_y),
                mode: MotionMode::Chase,
                arrive: ArriveMode::Impact,
            },
        ],
        ball_end: (plan_x, plan_y),
        outcome: HighlightOutcome::PassCaught {
            receiver: to,
            catch_pos: (plan_x, plan_y),
        },
    };
    let ends = plan_pass_with_speed_band(st, &mut intent, t_end, thrower_pos, to);
    let (x2, y2) = ends.anchor(to).unwrap_or((plan_x, plan_y));
    let meters = distance_meters(thrower_pos, (x2, y2));
    let speed = meters / (ends.t_end - t).max(1e-6);
    events.push(Event {
        t, type_: EventType::Pass, subject: thrower, from: Some(thrower), to: Some(to),
        x: thrower_pos.0, y: thrower_pos.1, x2: Some(x2), y2: Some(y2),
        result: Some("success".to_string()), speed: Some(speed), lead: Some(lead),
        h: Some(0.0), // 界外球无高度
        detail: Some("throw_in".to_string()), // P7：viewer 识别界外球掷球（跳过机制）
        receiver_x: Some(rx),
        receiver_y: Some(ry),
        ..Event::default()
    });
    let outcome = HighlightOutcome::PassCaught {
        receiver: to,
        catch_pos: (x2, y2),
    };
    st.highlight = Some(Highlight::from_ends(
        &intent,
        &ends,
        outcome,
        obs_last_event(events),
    ));
    note_highlight_infeasible(st, &ends);
    if !st.segment_mode {
        let movers = beat_movers(st, rng, t, &[thrower, to], &[thrower, to]);
        st.set_pending_beat(None, None, movers);
    }    let _ = obs; // P15：交付的观察提交在 finalize（`PassCaught` 建立控制）
}

/// 任意球发球高亮（犯规后重开）：犯规点 → 就近队友（pass 短传 h=0、detail=free_kick、subject=发球者），
/// 接球者持球（复用 PassCaught）。发球者 = 重开方离犯规点最近外场球员（已走位到犯规点）。
/// 语义对齐"快发任意球"：不发不可见的摆球/等待，直接短传恢复比赛，保持节奏。
fn emit_free_kick(st: &mut MatchState, rng: &mut SeededRng, events: &mut Vec<Event>, t: f64,
    obs: &mut observation::BehaviorObservationRecorder) {
    let spot = st.ball_pos; // 犯规点（发球者已走位到犯规点）
    let kicking = st.possession; // 犯规后球权方（被犯规方）
    let home = kicking == 0;
    let kicker = nearest_in_team(st, spot, kicking);
    let (to, to_pos) = nearest_teammate(st, spot, home, kicker);
    let rx = st.pos[to as usize].0;
    let ry = st.pos[to as usize].1;
    // S4：事件起点 = 发球者连续积分位置；走位者目标 = 固定点（stand，settle）。
    let kicker_pos = st.pos[kicker as usize];
    let stand = restart_stand_point(st, kicker, spot);
    let lead = 0.1 + (rng.next_u64() % 20) as f64 / 100.0;
    // P34（#53）：接球点 = 接球者终点 → 先与队友当前位置米制分离（零 RNG，不影响下方抽取顺序）。
    let (plan_x, plan_y) = separate_target_point(st, to, lead_point(spot, to_pos, lead));
    let speed0 = 12.0 + (rng.next_u64() % 20) as f64 / 10.0; // 任意球短传 12-13.9 m/s（同掷球）
    let (_, flight) = tick_filling_flight(distance_meters(kicker_pos, (plan_x, plan_y)), speed0);
    let t_end = t + flight;
    let mut intent = HighlightIntent {
        t_start: t,
        plans: vec![
            ParticipantPlan {
                id: kicker,
                target: stand,
                mode: MotionMode::Restart,
                arrive: ArriveMode::Settle,
            },
            ParticipantPlan {
                id: to,
                target: (plan_x, plan_y),
                mode: MotionMode::Chase,
                arrive: ArriveMode::Impact,
            },
        ],
        ball_end: (plan_x, plan_y),
        outcome: HighlightOutcome::PassCaught {
            receiver: to,
            catch_pos: (plan_x, plan_y),
        },
    };
    let ends = plan_pass_with_speed_band(st, &mut intent, t_end, kicker_pos, to);
    let (x2, y2) = ends.anchor(to).unwrap_or((plan_x, plan_y));
    let meters = distance_meters(kicker_pos, (x2, y2));
    let speed = meters / (ends.t_end - t).max(1e-6);
    events.push(Event {
        t, type_: EventType::Pass, subject: kicker, from: Some(kicker), to: Some(to),
        x: kicker_pos.0, y: kicker_pos.1, x2: Some(x2), y2: Some(y2),
        result: Some("success".to_string()), speed: Some(speed), lead: Some(lead),
        h: Some(0.0), // 任意球短传无高度
        detail: Some("free_kick".to_string()),
        receiver_x: Some(rx),
        receiver_y: Some(ry),
        ..Event::default()
    });
    let outcome = HighlightOutcome::PassCaught {
        receiver: to,
        catch_pos: (x2, y2),
    };
    st.highlight = Some(Highlight::from_ends(
        &intent,
        &ends,
        outcome,
        obs_last_event(events),
    ));
    note_highlight_infeasible(st, &ends);
    if !st.segment_mode {
        let movers = beat_movers(st, rng, t, &[kicker, to], &[kicker, to]);
        st.set_pending_beat(None, None, movers);
    }    let _ = obs; // P15：交付的观察提交在 finalize（`PassCaught` 建立控制）
}

/// 开始松散球（D11）：选追逐者，记录滚动方向
fn start_loose_ball(st: &mut MatchState, from: (f64, f64), dir: (f64, f64), winning_team: Option<u32>) {
    let chaser = if let Some(team) = winning_team {
        nearest_in_team(st, from, team)
    } else {
        nearest_any(st, from)
    };
    st.loose = Some(LooseBall { pos: from, dir, speed: 3.0, chaser, ticks: 0, battle: None });
}

/// 开始角球落点 battle 松散球：攻防各 1 名（loose 启动时固定），双追逐争抢
fn start_battle_loose(st: &mut MatchState, from: (f64, f64), dir: (f64, f64)) {
    let attacking = st.possession;
    let atk_chaser = nearest_in_team(st, from, attacking);
    let def_chaser = nearest_in_team(st, from, 1 - attacking);
    st.loose = Some(LooseBall {
        pos: from, dir, speed: 3.0, chaser: atk_chaser, ticks: 0,
        battle: Some((atk_chaser, def_chaser)),
    });
}

/// 松散球 tick：球滚动（阻尼递减）→ 追逐者接近 → 拾取回 main / 继续 beat.ball
fn advance_loose(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    // 拷贝必要字段，避免借用冲突
    let (loose_pos, chaser) = {
        let l = st.loose.as_ref().unwrap();
        (l.pos, l.chaser)
    };
    let chaser_pos = st.pos[chaser as usize];
    let d = dist_norm(chaser_pos, loose_pos);
    if d < norm_step(PICKUP_RADIUS_METERS) {
        // P31 D3：松散球拾取 = meaningful action（球权落定，新的持球段开始）。
        note_meaningful_action(st);
        // 角球 battle 争抢：攻方 chaser 到落点拾取半径 → 就地 roll 攻/防。
        // 主场优势通道②：二点争顶——攻方 home 胜率 58（助威争顶）、攻方 away 52（主队防守更稳）。
        if let Some((atk_chaser, def_chaser)) = st.loose.as_ref().unwrap().battle {
            let lp = st.loose.as_ref().unwrap().pos;
            st.loose = None;
            let roll = rng.next_u64() % 100;
            let atk_home = st.possession == 0;
            let attack_win = if atk_home { BATTLE_ATTACK_WIN_HOME } else { BATTLE_ATTACK_WIN_AWAY };
            if roll < attack_win {
                // 攻方胜：攻方 chaser 就地分支（头球射门/摆渡/拿球）
                obs_contest_pickup(st, obs, t, atk_chaser, lp);
                battle_attack_wins(st, rng, events, t, atk_chaser, lp, obs);
            } else {
                // 防方胜：防方 chaser 移动到位（拾取语义）→ 就地头球解围
                obs_contest_pickup(st, obs, t, def_chaser, lp);
                battle_defend_wins(st, rng, events, t, def_chaser, lp, obs);
            }
            // 分支内已 emit 完（射门/摆渡/解围/带球），绑归属对象 + 本次争抢结算的事实。
            //
            // 事件来源分两种，都**不是**「找不到来源时的兜底」：
            // ① 射门 / 摆渡 / 解围：刚建的高亮自己记着那条动作事件（`Highlight::obs_event`）；
            // ② 「拿球组织」分支：只 `emit_beat_with_main` 产了一记带球 beat，**没有动作事件**
            //    ——拾取本身就是那一拍，beat 就是它的正式事件（与 `advance_loose` 的普通拾取
            //    同源）。故这里读**本拍最后一条事件**是「本拍提交」的正确来源，不是猜。
            // 不能用交付事件：交付在若干 tick 之前，绑它会把争抢结果说成交付时刻的事实。
            let branch_event = obs_highlight_event(st);
            obs_bind(events, obs, branch_event);
            if branch_event.is_none() {
                // S3a：拿球分支的 beat 还在 pending_beat；先 flush 再绑「本拍最后一条事件」。
                emit_segment(st, events, t, None);
                obs_bind_last(events, obs);
            }
            return;
        }
        // 普通拾取：该球员成为 carrier → 下 tick 边界 main 恢复；possession 对账到拾取方
        st.carrier = chaser;
        st.possession = if chaser <= 10 { 0 } else { 1 };
        // 拾取 = 移到球位。球位由松散球轨迹决定、不可动，故对**拾取者**做同队分离：
        // 球恰好落在队友 2m 内时把拾取者（连带球的锚点）推离——否则拾取瞬间就造出
        // 一个 <2m 的同队 pair，而其起点不可动、下一拍也修不回来（实测残留 finding 来源）。
        let snap = separate_target_point(st, chaser, loose_pos);
        set_player_pos_norm(st, chaser as usize, snap);
        st.carrier_from = snap;
        st.last_emitted[chaser as usize] = snap;
        st.loose = None;
        emit_beat_with_main(st, rng, events, t);
        // P15 §7「loose-ball pickup」：`advance_loose` 提交新 carrier = 明确控制建立。
        // 有开放重开时它是定位球/开球的交付控制（→ `open_play_resumed`）；
        // 否则是争抢后的 pickup。开放 episode 若属于别队 → 旧 episode 以 `control_lost` 关闭
        // （由 `control_established` 的 `prior_episode_end` 负责）。
        //
        // 放在 `emit_beat_with_main` **之后**：拾取事件就是本拍那记带球 beat，
        // 这样绑给 episode/restart 的下标才是本拍而不是上一拍（单调性）。
        // 拾取方 = 引擎刚提交的 possession。
        let pickup_team = obs_team_id(st.possession);
        obs.control_established(
            observation::ObservedTime::state_commit(t),
            pickup_team,
            Some(chaser),
            Some(snap),
            observation::EpisodeStartReason::Pickup,
            Some(observation::EpisodeEndReason::ControlLost),
            observation::ControlFactBasis::EngineState,
        );
        // S3a：拾取事实的来源 = 本拍带球 beat；它必须先 flush 才是最后一条事件。
        emit_segment(st, events, t, None);
        obs_bind_last(events, obs);
        return;
    }
    // 追逐者向球移动
    let step = d.min(norm_step(RUN_SPEED_MS * DECISION_DT));
    let (cx, cy) = move_toward(chaser_pos, loose_pos, step);
    set_player_pos_norm(st, chaser as usize, (cx, cy));
    // 球滚动（未超时）或 hold（超时等待，不瞬移）
    let (ball_start, ball_end) = {
        let l = st.loose.as_mut().unwrap();
        l.ticks += 1;
        let s = l.pos;
        if l.ticks <= LOOSE_MAX_TICKS {
            // 沿弹开方向滚动，速度阻尼递减。球位 clamp 到场内：滚动位移可能把球带过边线
            // （`beat.ball` 的坐标契约要求 [0,1]，回灌模拟的球位亦然——同 `highlight_ball_end`
            // 对 `PassOutOfPlay` 越界点的处理）。不 clamp 会产出越界 beat.ball（协议校验拒绝）。
            let dir_vec = (s.0 + l.dir.0, s.1 + l.dir.1);
            let raw = move_toward(s, dir_vec, norm_step(l.speed * DECISION_DT));
            let e = (clamp01(raw.0), clamp01(raw.1));
            l.pos = e;
            l.speed *= 0.5f64.powf(DECISION_DT);
            (s, e)
        } else {
            (s, s) // 超时：球在当前位置 hold 等待（不瞬移）
        }
    };
    // 产 beat.ball（滚动轨迹）+ 追逐者 movers（走统一分离路径；追逐者本身可被分离推动）
    let mut movers = compute_mover_candidates(st, rng, t, &[chaser]);
    movers.push(Mover {
        id: chaser, from_x: chaser_pos.0, from_y: chaser_pos.1, to_x: cx, to_y: cy,
        speed: RUN_SPEED_MS, action: "chase".to_string(),
    });
    let frozen: [i32; 0] = [];
    commit_beat_positions(st, &mut movers, &frozen, &[]);
    for m in &movers { st.last_emitted[m.id as usize] = (m.to_x, m.to_y); }
    let speed_now = st.loose.as_ref().unwrap().speed;
    let ball = BallState {
        x: ball_start.0, y: ball_start.1, x2: ball_end.0, y2: ball_end.1,
        speed: speed_now.max(0.1), loose: true,
    };
    st.set_pending_beat(None, Some(ball), movers);
}

/// C1a S3c：松散球的 **decision 相**（拾取判定只在 0.1s 网格的 decision 边界确认，
/// RNG 只在这里消耗；球滚动/追逐由 scheduler 连续积分）。
fn advance_loose_decision(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    let (loose_pos, chaser) = {
        let l = st.loose.as_ref().unwrap();
        (l.pos, l.chaser)
    };
    let d_m = motion::metric::distance_m(
        st.pos_m[chaser as usize],
        motion::metric::norm_to_m(loose_pos.0, loose_pos.1),
    );
    if d_m > PICKUP_RADIUS_METERS + 1e-9 {
        return;
    }
    note_meaningful_action(st);
    if let Some((atk_chaser, def_chaser)) = st.loose.as_ref().unwrap().battle {
        let lp = st.loose.as_ref().unwrap().pos;
        st.loose = None;
        let roll = rng.next_u64() % 100;
        let atk_home = st.possession == 0;
        let attack_win = if atk_home { BATTLE_ATTACK_WIN_HOME } else { BATTLE_ATTACK_WIN_AWAY };
        if roll < attack_win {
            obs_contest_pickup(st, obs, t, atk_chaser, lp);
            battle_attack_wins(st, rng, events, t, atk_chaser, lp, obs);
        } else {
            obs_contest_pickup(st, obs, t, def_chaser, lp);
            battle_defend_wins(st, rng, events, t, def_chaser, lp, obs);
        }
        let branch_event = obs_highlight_event(st);
        if branch_event.is_some() {
            obs_bind(events, obs, branch_event);
        } else {
            // 拿球组织分支：事件来源 = 本边界 scheduler 发的 main beat。
            st.obs_bind_after_beat = 1;
        }
        return;
    }
    // 普通拾取：到点即获得控制；**不瞬移球员**（Stage-1：拾取位移必须可由上一段
    // mover.to 续接）。球移到拾取者当前位置（距离 ≤ PICKUP_RADIUS=0.5m），同队分离
    // 由连续积分在后续段内以 `A_MAX·SIM_DT` 预算处理，而不是在 decision 上做 2Hz
    // 端点推移。本边界 beat 由 scheduler 发 main（首段锚点）。
    st.carrier = chaser;
    st.possession = if chaser <= 10 { 0 } else { 1 };
    let at = st.pos[chaser as usize];
    set_ball_pos_norm(st, at);
    st.carrier_from = at;
    st.last_emitted[chaser as usize] = at;
    st.loose = None;
    plan_open_play_targets(st, rng, t);
    st.open_play_main_anchor_pending = true;
    st.motion_valid = true;
    let pickup_team = obs_team_id(st.possession);
    obs.control_established(
        observation::ObservedTime::state_commit(t),
        pickup_team,
        Some(chaser),
        Some(at),
        observation::EpisodeStartReason::Pickup,
        Some(observation::EpisodeEndReason::ControlLost),
        observation::ControlFactBasis::EngineState,
    );
    // 拾取事件 = 本边界 scheduler 发的 main beat；段末 flush 后再绑定。
    st.obs_bind_after_beat = 1;
}

// ---- P6 批次1：角球争抢结果分支（battle 攻/防胜）----

/// 攻方胜：就地争抢结果分支（攻方 chaser 即胜者，起点=落点）——头球射门（55%）/ 摆渡（30%）/ 拿球（15%）
fn battle_attack_wins(st: &mut MatchState, rng: &mut SeededRng, events: &mut Vec<Event>, t: f64, atk: i32, _loose_pos: (f64, f64),
    obs: &mut observation::BehaviorObservationRecorder) {
    st.carrier = atk;
    st.possession = if atk <= 10 { 0 } else { 1 };
    // Stage-1：**不瞬移**争抢胜者（上一段 mover.to 已是其积分位置；结算位移必须
    // 由 beat 续接）。球移到胜者当前位置（争抢点在拾取半径内）；同队分离由连续
    // 积分在后续段内以 `A_MAX·SIM_DT` 预算处理。
    let at = st.pos[atk as usize];
    set_ball_pos_norm(st, at);
    st.carrier_from = at;
    st.last_emitted[atk as usize] = at;
    let roll = rng.next_u64() % 100;
    // 事件字段 / 参与者 / `st.pos` 三处同值：都用胜者的连续积分位置 `at`。
    if roll < 55 {
        // 头球射门（shot 高亮 detail=header、h=0）
        emit_header_shot(st, rng, events, t, atk, at, obs);
    } else if roll < 85 {
        // 头球摆渡（pass 给队友，无 detail、h=0）
        emit_header_flick(st, rng, events, t, atk, at, obs);
    } else if st.segment_mode {
        // C1a S3c：拿球组织 → 在 decision 边界规划 carrier 目标；本段由 scheduler 连续积分。
        st.motion_valid = true;
        st.open_play_main_anchor_pending = true;
        plan_open_play_targets(st, rng, t);
    } else {
        // 拿球组织（main 恢复）
        emit_beat_with_main(st, rng, events, t);
    }
}

/// 头球射门：shot 高亮（subject=攻方 chaser，detail=header、h=0），result=goal 15% / saved 30% / off_target 55%（对齐禁区桶）
fn emit_header_shot(st: &mut MatchState, rng: &mut SeededRng, events: &mut Vec<Event>, t: f64, header: i32, pos: (f64, f64),
    obs: &mut observation::BehaviorObservationRecorder) {
    let home = st.possession == 0;
    let speed = 15.0 + (rng.next_u64() % 50) as f64 / 10.0;
    let score_roll = rng.next_u64() % 100;
    // P9：头球全在禁区 → 对齐禁区内桶（goal 15 / saved 30 / off 55）；主场通道①窗口平移。
    let (goal_lo, saved_hi) = clinical_goal_window(st.possession, 15, 30);
    let (result, caught) = if score_roll < goal_lo {
        ("goal", false)
    } else if score_roll < saved_hi {
        let caught = rng.next_u64() % 100 < 40; // 扑出细分：40% 扑住、60% 扑出（角球来源）
        ("saved", caught)
    } else {
        ("off_target", false)
    };
    let (x2, aimed_y) = shot_target(rng, home, result);
    let gk_id = if home { 21 } else { 0 };
    let gk_pos = st.pos[gk_id as usize];
    // P34（#53）：同 `emit_shot_highlight`，门将扑救终点先与门将本方队友米制分离。
    let (_sx, sy) = separate_target_point(st, gk_id, (x2, aimed_y));
    let y2 = clamp_shot_y(result, aimed_y, sy);
    // 同 `emit_shot_highlight`：x 夹回门线（分离只保留 y 方向），守 L2「射门终点在门线」。
    let x2 = if home { 0.98 } else { 0.02 };
    let flight = distance_meters(pos, (x2, y2)) / speed;
    let t_end = t + flight;
    events.push(Event {
        t, type_: EventType::Shot, subject: header,
        x: pos.0, y: pos.1, x2: Some(x2), y2: Some(y2),
        result: Some(result.to_string()), speed: Some(speed), h: Some(0.0),
        detail: Some("header".to_string()),
        keeper_x: Some(gk_pos.0), keeper_y: Some(gk_pos.1),
        ..Event::default()
    });
    // P15：头球射门同普通射门——出球进 `BallInFlight`，结局等 finalize。
    // 走到这里观察状态必是 `Controlled`：角球 battle 的胜方已由 `obs_contest_pickup` 提交控制。
    // **不**在这里读 recorder 状态来判断合法性（那会让比赛逻辑依赖观察层，见
    // `p15_recorder_stays_out_of_the_decision_path`）。
    let action_event_index = events.len() - 1;
    obs_release_into_flight(
        events,
        obs,
        t,
        observation::FlightAction::Shot,
        action_event_index,
    );
    let outcome = if result == "goal" {
        let kickoff_id = kickoff_pick(st, if home { 12 } else { 9 }, -1);
        HighlightOutcome::ShotGoal {
            kickoff_id,
            ball_end: (x2, y2),
        }
    } else if result == "off_target" {
        // C1a S3c：门球 RNG 在发射 decision 预掷（finalize 不掷骰）。
        HighlightOutcome::ShotOffTarget {
            goal_kick: plan_goal_kick(st, rng),
        }
    } else if caught {
        HighlightOutcome::ShotSavedCaught { gk: gk_id, save_pos: (x2, y2) }
    } else {
        // 头球扑出：越线（90%，P7）→ 角球；否则弹回场内松散球（同普通射门 saved-rebound）
        let corner_roll = rng.next_u64() % 100;
        if corner_roll < 90 {
            HighlightOutcome::CornerAward { rebound_from: (x2, y2) }
        } else {
            let (loose_x, loose_y) = deflect_point(pos.0, pos.1, x2, y2, TACKLE_DEFLECT_DISTANCE, header, gk_id);
            let dx = loose_x - x2;
            let dy = loose_y - y2;
            let len = dx.hypot(dy);
            let dir = if len < 1e-9 {
                (-1.0, 0.0)
            } else {
                (dx / len, dy / len)
            };
            HighlightOutcome::ShotSavedRebound {
                gk: gk_id,
                rebound_from: (x2, y2),
                dir,
            }
        }
    };
    // S4：头球射手起点 settle；门将终点 = 扑救点的连续积分结果（本切片不改 save_*）。
    let intent = HighlightIntent {
        t_start: t,
        plans: vec![
            ParticipantPlan {
                id: header,
                target: pos,
                mode: MotionMode::Run,
                arrive: ArriveMode::Settle,
            },
            ParticipantPlan {
                id: gk_id,
                target: (x2, y2),
                mode: MotionMode::Keeper,
                arrive: ArriveMode::Impact,
            },
        ],
        ball_end: (x2, y2),
        outcome: outcome.clone(),
    };
    let ends = live_lookahead(st, &intent, t_end);
    st.highlight = Some(Highlight::from_ends(
        &intent,
        &ends,
        outcome,
        obs_last_event(events),
    ));
    note_highlight_infeasible(st, &ends);
    if !st.segment_mode {
        let movers = beat_movers(st, rng, t, &[header, gk_id], &[header, gk_id]);
        st.set_pending_beat(None, None, movers);
    }
}

/// 头球摆渡：pass 给队友（subject=攻方 chaser，无 detail、h=0），接球者持球
fn emit_header_flick(st: &mut MatchState, rng: &mut SeededRng, events: &mut Vec<Event>, t: f64, header: i32, pos: (f64, f64),
    obs: &mut observation::BehaviorObservationRecorder) {
    let home = st.possession == 0;
    let (to, to_pos) = nearest_teammate(st, pos, home, header);
    let rx = st.pos[to as usize].0;
    let ry = st.pos[to as usize].1;
    let lead = 0.1 + (rng.next_u64() % 30) as f64 / 100.0;
    // P34（#53）：接球点 = 接球者终点 → 先与队友当前位置米制分离（零 RNG，不影响下方抽取顺序）。
    let (plan_x, plan_y) = separate_target_point(st, to, lead_point(pos, to_pos, lead));
    let speed0 = 10.0 + (rng.next_u64() % 40) as f64 / 10.0;
    let (_, flight) = tick_filling_flight(distance_meters(pos, (plan_x, plan_y)), speed0);
    let t_end = t + flight;
    let mut intent = HighlightIntent {
        t_start: t,
        plans: vec![
            ParticipantPlan {
                id: header,
                target: pos,
                mode: MotionMode::Run,
                arrive: ArriveMode::Settle,
            },
            ParticipantPlan {
                id: to,
                target: (plan_x, plan_y),
                mode: MotionMode::Chase,
                arrive: ArriveMode::Impact,
            },
        ],
        ball_end: (plan_x, plan_y),
        outcome: HighlightOutcome::PassCaught {
            receiver: to,
            catch_pos: (plan_x, plan_y),
        },
    };
    let ends = plan_pass_with_speed_band(st, &mut intent, t_end, pos, to);
    let (x2, y2) = ends.anchor(to).unwrap_or((plan_x, plan_y));
    let meters = distance_meters(pos, (x2, y2));
    let speed = meters / (ends.t_end - t).max(1e-6);
    events.push(Event {
        t,
        type_: EventType::Pass,
        subject: header,
        from: Some(header),
        to: Some(to),
        x: pos.0,
        y: pos.1,
        x2: Some(x2),
        y2: Some(y2),
        result: Some("success".to_string()),
        speed: Some(speed),
        lead: Some(lead),
        h: Some(0.0),
        receiver_x: Some(rx),
        receiver_y: Some(ry),
        ..Event::default()
    });
    let action_event_index = events.len() - 1;
    let outcome = HighlightOutcome::PassCaught {
        receiver: to,
        catch_pos: (x2, y2),
    };
    st.highlight = Some(Highlight::from_ends(
        &intent,
        &ends,
        outcome,
        obs_last_event(events),
    ));
    note_highlight_infeasible(st, &ends);
    // P15：摆渡是从控球出球（battle 胜方已由 `obs_contest_pickup` 建立控制）→ 记释放；
    // 接收者的控制建立等 finalize 的 `PassCaught`。
    obs_release_into_flight(
        events,
        obs,
        t,
        observation::FlightAction::Pass,
        action_event_index,
    );
    if !st.segment_mode {
        let movers = beat_movers(st, rng, t, &[header, to], &[header, to]);
        st.set_pending_beat(None, None, movers);
    }
}

/// 防方胜：防方 chaser 移动到位（carrier=防方 chaser）→ 就地头球解围分支（解围 70% / 出底线 20% / 出边线 10%）
fn battle_defend_wins(st: &mut MatchState, rng: &mut SeededRng, events: &mut Vec<Event>, t: f64, def: i32, _loose_pos: (f64, f64),
    obs: &mut observation::BehaviorObservationRecorder) {
    st.carrier = def;
    st.possession = if def <= 10 { 0 } else { 1 };
    // Stage-1：不瞬移胜者（理由同 `battle_attack_wins`）。
    let at = st.pos[def as usize];
    set_ball_pos_norm(st, at);
    st.carrier_from = at;
    st.last_emitted[def as usize] = at;
    let roll = rng.next_u64() % 100;
    if roll < 70 {
        // 头球解围（pass 顶出禁区 detail=clearance、h=0 → 松散球重新争，普通非 battle）
        emit_clearance(
            st,
            rng,
            events,
            t,
            def,
            at,
            ClearanceDirection::IntoPlay,
            obs,
        );
    } else if roll < 90 {
        // 解围出底线（PassOutOfPlay source=Clearance → 角球，攻方进攻端底线）
        emit_clearance(
            st,
            rng,
            events,
            t,
            def,
            at,
            ClearanceDirection::OutGoalLine,
            obs,
        );
    } else {
        // 解围出边线（PassOutOfPlay source=Clearance → 界外球，攻方掷）
        emit_clearance(
            st,
            rng,
            events,
            t,
            def,
            at,
            ClearanceDirection::OutSideline,
            obs,
        );
    }
}

/// 解围的三种去向（取代两个互斥 `bool`——它们**不可能同时为真**，
/// 用两个布尔表达会让 `(true, true)` 这个非法组合在类型上可达）。
#[derive(Clone, Copy, PartialEq)]
enum ClearanceDirection {
    /// 顶出禁区 → 落点松散球重新争（普通）
    IntoPlay,
    /// 越过自家底线 → 角球
    OutGoalLine,
    /// 越出边线 → 界外球
    OutSideline,
}

/// 防方头球解围：正常解围顶出禁区（Clearance 高亮 → 普通松散球重新争）/ 出底线（角球）/ 出边线（界外球）
fn emit_clearance(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    def: i32,
    pos: (f64, f64),
    direction: ClearanceDirection,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    let def_home = st.possession == 0;
    let attack_home = !def_home;
    let clear_dir = if def_home { 1.0 } else { -1.0 }; // 顶离自家球门（朝中场）
    let mut speed = 14.0 + (rng.next_u64() % 40) as f64 / 10.0;
    let y = 0.2 + (rng.next_u64() % 60) as f64 / 100.0;
    let t_end;
    let outcome;
    let detail;
    let (x2, y2);
    let mut out_pos: Option<(f64, f64)> = None;
    if direction == ClearanceDirection::OutGoalLine {
        // 解围出底线：攻方进攻端底线（home 攻 x>1 / away 攻 x<0）→ 角球
        let out_x = if attack_home {
            1.0 + 0.01 + (rng.next_u64() % 40) as f64 / 1000.0
        } else {
            -0.01 - (rng.next_u64() % 40) as f64 / 1000.0
        };
        (x2, y2) = (clamp01(out_x), y);
        t_end = { let (s, f) = tick_filling_flight(distance_meters(pos, (x2, y2)), speed); speed = s; t + f };
        detail = "out_goal_line";
        out_pos = Some((out_x, y));
        outcome = HighlightOutcome::PassOutOfPlay {
            detail: detail.to_string(),
            out_pos: (out_x, y),
            source: PassOutSource::Clearance,
            own_goal_line: true,
            goal_kick: None,
        };
    } else if direction == ClearanceDirection::OutSideline {
        // 解围出边线：y 越界（防方半场边线）→ 界外球（攻方掷）
        let out_y = if y > 0.5 {
            1.0 + 0.01 + (rng.next_u64() % 40) as f64 / 1000.0
        } else {
            -0.01 - (rng.next_u64() % 40) as f64 / 1000.0
        };
        (x2, y2) = (clamp01(pos.0 + clear_dir * 0.15), clamp01(out_y));
        t_end = { let (s, f) = tick_filling_flight(distance_meters(pos, (x2, y2)), speed); speed = s; t + f };
        detail = "out_sideline";
        out_pos = Some((pos.0 + clear_dir * 0.15, out_y));
        outcome = HighlightOutcome::PassOutOfPlay { detail: detail.to_string(), out_pos: (pos.0 + clear_dir * 0.15, out_y), source: PassOutSource::Clearance, own_goal_line: true, goal_kick: None };
    } else {
        // 正常解围：顶出禁区（落点往中场方向 0.18-0.32 归一化）→ 松散球重新争（普通）
        let dist = 0.18 + (rng.next_u64() % 14) as f64 / 100.0;
        (x2, y2) = (clamp01(pos.0 + clear_dir * dist), clamp01(y + (rng.next_u64() % 21) as f64 / 1000.0 - 0.01));
        t_end = { let (s, f) = tick_filling_flight(distance_meters(pos, (x2, y2)), speed); speed = s; t + f };
        detail = "clearance";
        let dx = x2 - pos.0;
        let dy = y2 - pos.1;
        let len = dx.hypot(dy);
        let dir = if len < 1e-9 { (clear_dir, 0.0) } else { (dx / len, dy / len) };
        outcome = HighlightOutcome::Clearance { land: (x2, y2), dir };
    }
    // S4：解围者起点 settle（终点=冻结前位置）；球终点按结局（落点/出界投影）。
    let intent = HighlightIntent {
        t_start: t,
        plans: vec![ParticipantPlan {
            id: def,
            target: pos,
            mode: MotionMode::Run,
            arrive: ArriveMode::Settle,
        }],
        ball_end: outcome_ball_end(&outcome),
        outcome: outcome.clone(),
    };
    let ends = live_lookahead(st, &intent, t_end);
    // 解围出界（out_goal_line / out_sideline）：result="out" + out_side/out_pos；正常解围（clearance）
    // 仍是 contested（落点是争抢点，非出界）。
    let (result_str, out_side) = match out_pos {
        Some(_) => ("out", Some(out_side_of(detail).to_string())),
        None => ("contested", None),
    };
    events.push(Event {
        t,
        type_: EventType::Pass,
        subject: def,
        from: Some(def),
        to: None,
        x: pos.0,
        y: pos.1,
        x2: Some(x2),
        y2: Some(y2),
        result: Some(result_str.to_string()),
        speed: Some(speed),
        h: Some(0.0),
        out_pos,
        out_side,
        detail: Some(detail.to_string()),
        ..Event::default()
    });
    st.highlight = Some(Highlight::from_ends(
        &intent,
        &ends,
        outcome,
        obs_last_event(events),
    ));
    note_highlight_infeasible(st, &ends);
    if !st.segment_mode {
        let movers = beat_movers(st, rng, t, &[def], &[def]);
        st.set_pending_beat(None, None, movers);
    }
    let _ = obs; // P15：解围的观察提交在 finalize（落点松散球 / 出界重开）
}

/// 死球 tick（进球庆祝 / off_target 后 kickoff 重开）
fn advance_dead_ball(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    let (goal, remaining, preparing, kickoff_id, kicked, receiver, kickoff_end) = {
        let d = st.dead_ball.as_ref().unwrap();
        (d.goal, d.remaining, d.preparing, d.kickoff_id, d.kicked, d.receiver, d.kickoff_end)
    };
    if kicked {
        // kickoff 球飞行中：产 beat（movers，无 main/ball——球由 kickoff 事件驱动）。
        // 飞行结束后（t >= kickoff_end）该 tick 产 main（接球者持球）。
        if t < kickoff_end {
            // 排除开球者（kickoff 事件已由传球者锚点驱动，避免双重驱动）
            let movers = beat_movers(st, rng, t, &[kickoff_id], &[kickoff_id]);
            st.set_pending_beat(None, None, movers);
        } else {
            st.dead_ball = None;
            // P15（开球专线 2）：**只有这里等飞行**——`st.dead_ball = None` 是「比赛已恢复」的
            // 提交点（对比 kickoff emit 处虽已 `carrier = receiver`，但死球仍在）。时间 basis 用
            // `deterministic_flight_end`（引擎自己算的 `kickoff_end`，不是事件时间）。
            let resumed_t = observation::ObservedTime::flight_end(kickoff_end);
            let rx = st.pos[receiver as usize];
            obs.control_established(
                resumed_t,
                // 开球接收方 = 引擎在 kickoff emit 处已提交的 possession。
                obs_team_id(st.possession),
                Some(receiver),
                Some(rx),
                observation::EpisodeStartReason::RestartControl,
                None,
                observation::ControlFactBasis::EngineState,
            );
            emit_beat_with_main(st, rng, events, t);
            // S3a：先 flush 本拍 beat，`obs_bind_last` 才会绑到它而不是上一拍。
            emit_segment(st, events, t, None);
            // 本拍那记 `main` beat 就是比赛恢复的事件来源。
            obs_bind_last(events, obs);
        }
        return;
    }
    if remaining > 0 && !preparing {
        // 庆祝阶段（goal 后 2 tick）
        st.dead_ball.as_mut().unwrap().remaining -= 1;
        let movers = beat_movers(st, rng, t, &[kickoff_id], &[kickoff_id]);
        st.set_pending_beat(None, None, movers);
        return;
    }
    if goal && !preparing {
        // 庆祝结束 → whistle → 进入准备阶段
        events.push(whistle_event(t, st.home_score, st.away_score, "kickoff_again"));
        // P15（开球专线 3）：**这条 whistle 不是流边界**，而是「进球庆祝 → 开球准备」的转场。
        // 同一条 kickoff `RestartSequence` 早在 goal finalize 的 `dead_ball_started` 就创建了，
        // 这里只补 `restart_preparation_started`（`preparing = true` 的同一刻）。把它当
        // half_time/full_time 会直接终止整场比赛的观察。
        let kickoff_again_t = observation::ObservedTime::event_emit(t);
        obs.restart_preparation_started(
            kickoff_again_t,
            obs_team_of(kickoff_id),
            observation::RestartKind::Kickoff,
            observation::ControlFactBasis::RestartRule,
        );
        obs_bind(events, obs, obs_last_event(events));
        st.dead_ball.as_mut().unwrap().preparing = true;
        let movers = beat_movers(st, rng, t, &[kickoff_id], &[kickoff_id]);
        st.set_pending_beat(None, None, movers);
        return;
    }
    if preparing {
        // 准备阶段：开球者走向中圈（快走 8m/s），到中圈（<1m）才 kickoff——保证 kickoff 事件（球在中圈）与引擎位置一致
        let kp = st.pos[kickoff_id as usize];
        let d_mid = dist_norm(kp, (0.5, 0.5));
        if d_mid > norm_step(1.0) {
            let step = d_mid.min(norm_step(8.0 * DECISION_DT));
            let (nx, ny) = move_toward(kp, (0.5, 0.5), step);
            // 开球者经 mover 候选进入统一分离（不提前写 st.pos——起点须保持为分离输入）。
            let mut movers = compute_mover_candidates(st, rng, t, &[kickoff_id]);
            movers.push(Mover {
                id: kickoff_id, from_x: kp.0, from_y: kp.1, to_x: nx, to_y: ny,
                speed: 8.0, action: "run".to_string(),
            });
            let frozen: [i32; 0] = []; // 开球者可被分离推动（分离覆盖全员）
            commit_beat_positions(st, &mut movers, &frozen, &[]);
            for m in &movers { st.last_emitted[m.id as usize] = (m.to_x, m.to_y); }
            st.set_pending_beat(None, None, movers);
            return;
        }
        // 到中圈 → fall through 到 kickoff
    }
    // kickoff（丢球方开球者在中圈拨给同队）
    // P31 D3：开球重开 = meaningful action。
    note_meaningful_action(st);
    let receiver_pos = st.pos[receiver as usize];
    let (kx2, ky2) = lead_point((0.5, 0.5), receiver_pos, 0.1);
    events.push(Event {
        t, type_: EventType::Kickoff, subject: kickoff_id, from: Some(kickoff_id), to: Some(receiver),
        x: 0.5, y: 0.5, x2: Some(kx2), y2: Some(ky2),
        result: Some("success".to_string()), speed: Some(12.0), lead: Some(0.1),
        receiver_x: Some(receiver_pos.0), receiver_y: Some(receiver_pos.1),
        ..Event::default()
    });
    // P15（开球专线 2）：`restart_taken` 在 **kickoff emit 处**（球已交出）。
    // `control_established` 必须等 `kickoff_end`（见上面 `kicked` 分支）——「球已交出」≠
    // 「比赛已恢复」，此处若直接记控制建立，就等于把一个引擎里仍在死球态的时段记成开放比赛。
    let kickoff_t = observation::ObservedTime::event_emit(t);
    obs.restart_taken(kickoff_t, observation::ControlFactBasis::RestartRule);
    obs_bind(events, obs, obs_last_event(events));
    // kickoff 球飞行结束时刻：main 在其后首个 tick 边界恢复（避免 beat-main 在球未到落点就开始）
    let (kickoff_speed, kickoff_flight) = tick_filling_flight(distance_meters((0.5, 0.5), (kx2, ky2)), 12.0);
    let _ = kickoff_speed; // 事件 speed 字段保持 12.0（开球拨球不按飞行改写，仅拉长飞行时长）
    let kickoff_end = t + kickoff_flight;
    st.carrier = receiver;
    // 开球接收者移到拨球落点；对接收者做同队分离（落点可能贴着队友——开球者即队友）。
    let snap = separate_target_point(st, receiver, (kx2, ky2));
    set_player_pos_norm(st, receiver as usize, snap);
    st.carrier_from = snap;
    st.last_emitted[receiver as usize] = snap;
    st.possession = if receiver <= 10 { 0 } else { 1 };
    st.dead_ball = Some(DeadBall { goal, remaining: 0, preparing, kickoff_id, kicked: true, receiver, kickoff_end });
}

/// C1a S3c：死球状态的 **decision 相**（零/低 RNG 事件逻辑，不移动、不写 beat）。
///
/// 连续积分由 scheduler 的段推进完成；本函数只在 decision 边界（`DECISION_DT`）处理：
/// 庆祝计时、庆祝结束 whistle、开球者到位判定、kickoff 事件、以及 kickoff 飞行结束后的
/// 恢复开放比赛（此时按 decision 边界允许消费 carrier 规划 RNG）。
fn advance_dead_ball_decision(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    let (goal, remaining, preparing, kickoff_id, kicked, receiver, kickoff_end) = {
        let d = st.dead_ball.as_ref().unwrap();
        (d.goal, d.remaining, d.preparing, d.kickoff_id, d.kicked, d.receiver, d.kickoff_end)
    };
    if kicked {
        if t + 1e-9 < kickoff_end {
            return; // 飞行中：无 main/ball，scheduler 发 movers-only beat
        }
        st.dead_ball = None;
        // P15（开球专线 2）：`st.dead_ball = None` 是「比赛已恢复」的提交点；时间 basis 用
        // 引擎自己算的 `kickoff_end`（不是事件时间）。
        let resumed_t = observation::ObservedTime::flight_end(kickoff_end);
        let rx = st.pos[receiver as usize];
        obs.control_established(
            resumed_t,
            obs_team_id(st.possession),
            Some(receiver),
            Some(rx),
            observation::EpisodeStartReason::RestartControl,
            None,
            observation::ControlFactBasis::EngineState,
        );
        st.carrier = receiver;
        st.possession = if receiver <= 10 { 0 } else { 1 };
        // decision 边界允许消费 carrier 规划 RNG（与 legacy `emit_beat_with_main` 同一时刻）。
        plan_open_play_targets(st, rng, t);
        st.open_play_main_anchor_pending = true;
        st.motion_valid = true;
        // `resumed_t = kickoff_end` 落在 decision 窗口中间：绑定候选必须是「≥ 事实时刻
        // 的第一条事件」（段间飞行/死球 beat 也在此区间内）。
        st.obs_bind_first_at_or_after = kickoff_end;
        return;
    }
    if remaining > 0 && !preparing {
        // 庆祝阶段（goal 后 2s；按 decision 拍计数，与 legacy 语义一致）
        st.dead_ball.as_mut().unwrap().remaining -= 1;
        return;
    }
    if goal && !preparing {
        events.push(whistle_event(t, st.home_score, st.away_score, "kickoff_again"));
        let kickoff_again_t = observation::ObservedTime::event_emit(t);
        obs.restart_preparation_started(
            kickoff_again_t,
            obs_team_of(kickoff_id),
            observation::RestartKind::Kickoff,
            observation::ControlFactBasis::RestartRule,
        );
        obs_bind(events, obs, obs_last_event(events));
        st.dead_ball.as_mut().unwrap().preparing = true;
        return;
    }
    if !preparing {
        return;
    }
    // 准备阶段：开球者走到中圈附近（连续积分由 scheduler 完成），到位后 kickoff。
    let kp_m = st.pos_m[kickoff_id as usize];
    let mid_m = motion::metric::norm_to_m(0.5, 0.5);
    if motion::metric::distance_m(kp_m, mid_m) > motion::ARRIVE_RADIUS_M + 1e-9 {
        return;
    }
    note_meaningful_action(st);
    let receiver_pos = st.pos[receiver as usize];
    let (kx2, ky2) = lead_point((0.5, 0.5), receiver_pos, 0.1);
    events.push(Event {
        t, type_: EventType::Kickoff, subject: kickoff_id, from: Some(kickoff_id), to: Some(receiver),
        x: 0.5, y: 0.5, x2: Some(kx2), y2: Some(ky2),
        result: Some("success".to_string()), speed: Some(12.0), lead: Some(0.1),
        receiver_x: Some(receiver_pos.0), receiver_y: Some(receiver_pos.1),
        ..Event::default()
    });
    let kickoff_t = observation::ObservedTime::event_emit(t);
    obs.restart_taken(kickoff_t, observation::ControlFactBasis::RestartRule);
    obs_bind(events, obs, obs_last_event(events));
    let (kickoff_speed, kickoff_flight) =
        tick_filling_flight(distance_meters((0.5, 0.5), (kx2, ky2)), 12.0);
    let _ = kickoff_speed;
    let kickoff_end = t + kickoff_flight;
    st.carrier = receiver;
    let snap = separate_target_point(st, receiver, (kx2, ky2));
    set_player_pos_norm(st, receiver as usize, snap);
    st.carrier_from = snap;
    st.last_emitted[receiver as usize] = snap;
    st.possession = if receiver <= 10 { 0 } else { 1 };
    st.dead_ball = Some(DeadBall {
        goal,
        remaining: 0,
        preparing,
        kickoff_id,
        kicked: true,
        receiver,
        kickoff_end,
    });
}

/// demo 模式的事件序列（各事件类型独立成段展示；v1 精简序列，非比赛过程）。
/// 与 `match_events` 同源返回事件向量——序列化统一在 `events_to_json`。
fn match_events_demo(seed: u64, config: MatchConfig) -> Vec<Event> {
    let _seed = seed;
    let lineup = default_lineup();
    let mut events = Vec::new();
    let mut t = 0.0;
    let dur = config.match_duration_seconds;

    // 用 helper 简化构造；支持 receiver_x/receiver_y（接球者当前位置）
    // 参数：(t, type, subject, x, y, from, to, x2, y2, result, speed, touch_freq, lead, rx, ry, score, detail, players)
    // 新字段（loose_x/y、carrier_from_x/y）默认 None；tackle 展示段手动补。
    fn ev(t: f64, type_: EventType, subject: i32, x: f64, y: f64,
          from: Option<i32>, to: Option<i32>, x2: Option<f64>, y2: Option<f64>,
          result: Option<String>, speed: Option<f64>, touch_freq: Option<f64>,
          lead: Option<f64>, rx: Option<f64>, ry: Option<f64>,
          score: Option<String>, detail: Option<String>,
          players: Option<Vec<(i32, f64, f64)>>) -> Event {
        Event { t, type_, subject, x, y, from, to, interceptor: None, carrier: None, x2, y2, result, speed, touch_freq, lead, receiver_x: rx, receiver_y: ry, loose_x: None, loose_y: None, carrier_from_x: None, carrier_from_y: None, subject_end_x: None, subject_end_y: None, carrier_end_x: None, carrier_end_y: None, keeper_x: None, keeper_y: None, score, detail, card: None, h: None, out_pos: None, out_side: None, players, movers: None, main: None, ball: None, dt: None }
    }

    // 初始站位（唯一一次 lineup）
    events.push(lineup_event(0.0, &lineup));

    // ===== 每个事件类型单独展示，独立成段，组间间隔足够大 =====
    const GAP: f64 = 25.0;

    // 1. kickoff：中圈一拨（9→10），接球者 10 从站位跑向落点
    t += 1.0;
    events.push(ev(t, EventType::Kickoff, 9, 0.5, 0.5, Some(9), Some(10), Some(0.55), Some(0.5),
        Some("success".into()), Some(14.0), None, Some(0.1),
        Some(0.62), Some(0.65), None, None, None));

    // 2. pass：中场 5 传 6，起点=5 站位(0.40,0.20)，落点=6 附近(0.42,0.42)，接球者 6 从站位跑向落点
    t += GAP;
    events.push(ev(t, EventType::Pass, 5, 0.40, 0.20, Some(5), Some(6), Some(0.42), Some(0.42),
        Some("success".into()), Some(12.0), None, Some(0.15),
        Some(0.42), Some(0.40), None, None, None));

    // 3. dribble：6 从 (0.42,0.42) 带球推进到 (0.60,0.40)
    t += GAP;
    events.push(ev(t, EventType::Dribble, 6, 0.42, 0.42, None, None, Some(0.60), Some(0.40),
        Some("success".into()), Some(6.0), Some(1.2), None,
        None, None, None, None, None));

    // 4. shot（goal）：6 从 (0.60,0.40) 射向球门内（y2=0.53，偏右，在球门范围 0.455~0.545 内）进球。
    //    射门后等球飞到球门（~1.7s）再 whistle，whistle 后开球——避免 whistle 时球还在半空/瞬移回中圈。
    t += GAP;
    events.push(ev(t, EventType::Shot, 6, 0.60, 0.40, None, None, Some(0.98), Some(0.53),
        Some("goal".into()), Some(25.0), None, None,
        None, None, None, None, None));
    t += 2.0; // 等射门飞行完成（43m / 25m/s ≈ 1.7s），球进网
    events.push(ev(t, EventType::Whistle, 0, 0.5, 0.5, None, None, None, None,
        None, None, None, None,
        None, None, Some("1-0".into()), Some("goal".into()), None));
    // 球在门里多停一会（whistle 后 3s），再重新开球回中圈（away 前锋 12 开球拨给 15）
    t += 3.0;
    events.push(ev(t, EventType::Kickoff, 12, 0.5, 0.5, Some(12), Some(15), Some(0.52), Some(0.42),
        Some("success".into()), Some(14.0), None, Some(0.1),
        Some(0.58), Some(0.40), None, None, None));

    // 5. tackle：away 中场 15（站位 0.58,0.40）逼近持球者 6（home，0.44,0.42）抢断。
    //    6 正在带球（carrier_from=0.42,0.42），弹开点按 deflect_point 规则算。
    t += GAP;
    let (loose_x, loose_y) = deflect_point(0.58, 0.40, 0.44, 0.42, TACKLE_DEFLECT_DISTANCE, 15, 6);
    events.push(Event {
        t, type_: EventType::Tackle,
        subject: 15, from: None, to: Some(6), interceptor: None, carrier: None,
        x: 0.58, y: 0.40, x2: Some(0.44), y2: Some(0.42),
        result: Some("success".to_string()), speed: None, touch_freq: None,
        lead: None, score: None, detail: None, card: None, h: None,
        receiver_x: None, receiver_y: None,
        loose_x: Some(loose_x), loose_y: Some(loose_y),
        carrier_from_x: Some(0.42), carrier_from_y: Some(0.42),
        subject_end_x: None, subject_end_y: None,
        carrier_end_x: None, carrier_end_y: None,
        keeper_x: None, keeper_y: None,
        out_pos: None, out_side: None,
        players: None,
        movers: None, main: None, ball: None, dt: None,
    });

    // 6. shot（saved）：6 从 (0.60,0.40) 射向球门内偏左（y2=0.47，门将扑向该侧救下），被扑
    t += GAP;
    events.push(ev(t, EventType::Shot, 6, 0.60, 0.40, None, None, Some(0.98), Some(0.47),
        Some("saved".into()), Some(25.0), None, None,
        None, None, None, None, None));

    // 6b. foul + 任意球（本轮试点展示）：away 中场 15（站位 0.58,0.40）贴身绊倒 home 持球者 6（0.44,0.42）。
    //     foul 事件（subject=犯规者、carrier=被犯规者、detail=foul_trip、card=yellow，x/y=犯规点）；
    //     随后任意球 pass（detail=free_kick，被犯规方 6 从犯规点短传，viewer 识别犯规后的重开）。
    t += GAP;
    events.push(Event {
        t, type_: EventType::Foul,
        subject: 15, from: None, to: None, interceptor: None, carrier: Some(6),
        x: 0.44, y: 0.42, x2: None, y2: None,
        result: None, speed: None, touch_freq: None,
        lead: None, score: None, detail: Some("foul_trip".to_string()), card: Some("yellow".to_string()),
        h: None,
        receiver_x: None, receiver_y: None, loose_x: None, loose_y: None,
        carrier_from_x: None, carrier_from_y: None, subject_end_x: None, subject_end_y: None,
        carrier_end_x: None, carrier_end_y: None, keeper_x: None, keeper_y: None,
        out_pos: None, out_side: None,
        players: None, movers: None, main: None, ball: None, dt: None,
    });
    t += 1.0;
    events.push(ev(t, EventType::Pass, 6, 0.44, 0.42, Some(6), Some(9), Some(0.48), Some(0.46),
        Some("success".into()), Some(12.0), None, Some(0.1),
        Some(0.52), Some(0.50), None, Some("free_kick".into()), None));

    // 7. 结束哨
    t = dur;
    events.push(ev(t, EventType::Whistle, 0, 0.5, 0.5, None, None, None, None,
        None, None, None, None,
        None, None, Some("1-0".into()), Some("half_time".into()), None));

    events
}

/// 归一化距离 → 真实米（考虑球场长宽比）
fn distance_meters(a: (f64, f64), b: (f64, f64)) -> f64 {
    let dx = (a.0 - b.0) * PITCH_LENGTH_M;
    let dy = (a.1 - b.1) * PITCH_WIDTH_M;
    (dx * dx + dy * dy).sqrt()
}

/// 同队间距判定用的米制距离（#53）：就是 `distance_meters`，单列名字把「同队间距 =
/// 米制几何」这一口径钉在调用点，防将来有人换回 `dist_norm`。
fn same_team_dist_m(a: (f64, f64), b: (f64, f64)) -> f64 {
    distance_meters(a, b)
}

/// 米制同队分离纯函数（#53 D1）：两同队点米制间距 < `min_dist_m` 时，沿**米制连线**
/// 推开，写回归一化坐标并 clamp01 到场内。
///
/// 关键：距离与推开方向**都在米制几何算**（dx 用 `PITCH_LENGTH_M`、dy 用 `PITCH_WIDTH_M`），
/// 再换算成归一化位移写回。只把距离比较换成米制、方向仍用归一化欧氏单位向量是错的——
/// 那样推开的终点在米制下仍不满足间距（#53 codex 明确点出）。
///
/// `a_movable` / `b_movable`：单侧不可动（被事件冻结的高亮参与者）时，由可动侧承担
/// **全部** `(min_dist_m - d)` 位移——只推一半的话终态仍 < 阈值。两侧都不可动时原样返回
/// （无解，由上层整场扫描单测暴露）。`d == 0`（完全重合）退化沿米制 +x（确定性方向）。
/// 零 RNG、纯函数。
fn separate_pair_m(
    a: (f64, f64), b: (f64, f64), min_dist_m: f64,
    a_movable: bool, b_movable: bool,
) -> ((f64, f64), (f64, f64)) {
    if !a_movable && !b_movable {
        return (a, b);
    }
    let dx_m = (b.0 - a.0) * PITCH_LENGTH_M;
    let dy_m = (b.1 - a.1) * PITCH_WIDTH_M;
    let d = (dx_m * dx_m + dy_m * dy_m).sqrt();
    if d >= min_dist_m {
        return (a, b);
    }
    let (ux, uy) = if d < 1e-9 { (1.0, 0.0) } else { (dx_m / d, dy_m / d) };
    let (a_share, b_share) = match (a_movable, b_movable) {
        (true, true) => (0.5, 0.5),
        (true, false) => (1.0, 0.0),
        (false, true) => (0.0, 1.0),
        (false, false) => unreachable!("已在函数头返回"),
    };
    let gap_m = min_dist_m - d;
    // 米制位移 → 归一化位移（各轴除以该轴真实长度）
    let a_x = gap_m * a_share * ux / PITCH_LENGTH_M;
    let a_y = gap_m * a_share * uy / PITCH_WIDTH_M;
    let b_x = gap_m * b_share * ux / PITCH_LENGTH_M;
    let b_y = gap_m * b_share * uy / PITCH_WIDTH_M;
    (
        (clamp01(a.0 - a_x), clamp01(a.1 - a_y)),
        (clamp01(b.0 + b_x), clamp01(b.1 + b_y)),
    )
}

/// 同队米制分离 solver（#53 D2）：对 `pos` 中全部同队 pair 反复扫掠，把每对的**终点**
/// 推到米制间距 ≥ `SAME_TEAM_MIN_DIST_M`，扫到无改动即停（轮数上限防御性有界终止——
/// clamp01 边界可能让少数 pair 无解，不得死循环）。
///
/// 一轮 pair sweep 不保证全局无冲突（被后续 pair 推开的球员可能重新靠近先前的球员）
/// → 迭代 + 整场扫描单测终断言。
///
/// - `sent_off`：罚下球员位置已冻结（不再更新），视作不可动，且不因分离被写回。
/// - `frozen`：本拍位置已被事件冻结的球员（高亮参与者等，只作约束、不被推）。
///
/// 只约束**端点**：拍内插值中点由 tools 侧 `player_overlap` detector 观测（design D3），
/// 不在引擎预计算每段中点推开（把 detector 的观测模型硬编码进模拟器 = 过度工程）。
///
/// 零 RNG、固定遍历顺序（id 升序、a<b），结果可复现。
///
/// 本包装器供纯函数测试/无状态调用：插桩写进一个丢弃的局部 tally，行为与插桩前逐位相同。
/// 生产路径统一走 `separate_same_team_m_tallied`（把 tally 累加进 `MatchState`）。
#[allow(dead_code)] // 仅测试/纯函数路径调用；不在源扫描段引入条件编译边界。
fn separate_same_team_m(
    starts: &[(f64, f64); 22],
    pos: &mut [(f64, f64); 22],
    sent_off: &[bool; 22],
    frozen: &[bool; 22],
    swept_light: &[bool; 22],
) {
    let mut tally = SeparationTally::default();
    // TODO(S3b)：dt 由调用方/子步传入；当前 S2b 仍是 2Hz 决策拍，固定 DECISION_DT。
    separate_same_team_m_tallied(starts, pos, sent_off, frozen, swept_light, &mut tally, DECISION_DT);
}

/// **米制分离核心**（plan §3.8）：虽然数组元素是发射/协议归一化编码，但距离
/// （`same_team_dist_m`）、方向（`separate_pair_m` 的米制单位向量）、阈值
/// （`SAME_TEAM_MIN_DIST_M`）、扫掠最近点与预算（`A_MAX·dt²`）全部在米制完成；
/// 归一化只是坐标编码。S3b 把输入换成 `pos_m/starts_m` 时算法本体不变。
///
/// S5a 起几何受硬预算约束：`SeparationPushBudget` 对每条路径（端点/sweep/rescue）
/// 的累计分离位移判 `|Δpos_sep| ≤ A_MAX·dt²`，超预算缩减/记 `constraint_infeasible`；
/// 旧的 `SAME_TEAM_MIN_DIST_M*3` 无预算许可已删除。
fn separate_same_team_m_tallied(
    starts: &[(f64, f64); 22],
    pos: &mut [(f64, f64); 22],
    sent_off: &[bool; 22],
    frozen: &[bool; 22],
    swept_light: &[bool; 22],
    tally: &mut SeparationTally,
    dt: f64,
) {
    // S2b/S5a：入场快照（只读；S2b 用于超预算观察，S5a 起几何被预算约束）。
    let entry = *pos;
    tally.solver_calls += 1;
    // S5a：单次 solver 调用的分离位置预算 `A_MAX·dt²`（2Hz `dt=0.5` ⇒ 2m/人/调用），
    // 取代旧 `SAME_TEAM_MIN_DIST_M*3`（6.6m/拍）无预算许可。超预算经
    // `motion::apply_separation_correction` 按比例缩减；用尽后不再推动该球员。
    let mut budget = SeparationPushBudget::new(dt);
    for _ in 0..SAME_TEAM_SEPARATION_MAX_ROUNDS {
        let mut changed = false;
        for a in 0..22usize {
            if sent_off[a] { continue; } // 罚下者不产位置语义、也不推动
            for b in a + 1..22usize {
                if sent_off[b] { continue; }
                if (a <= 10) != (b <= 10) { continue; } // 同队内部（跨队不适用，spec Scenario）
                let a_movable = !frozen[a] && budget.remaining_m(a) > 1e-9;
                let b_movable = !frozen[b] && budget.remaining_m(b) > 1e-9;
                if !a_movable && !b_movable { continue; }
                let pa = pos[a];
                let pb = pos[b];
                if !same_team_ok_m(pa, pb) {
                    let (na, nb) = separate_pair_m(pa, pb, SAME_TEAM_MIN_DIST_M, a_movable, b_movable);
                    if a_movable && na != pa {
                        let applied = budget.push(a, pa, na);
                        if applied != pa {
                            pos[a] = applied; changed = true;
                            tally.projection_count += 1;
                        }
                    }
                    if b_movable && nb != pb {
                        let applied = budget.push(b, pb, nb);
                        if applied != pb {
                            pos[b] = applied; changed = true;
                            tally.projection_count += 1;
                        }
                    }
                }
                // 拍内扫掠：viewer 在 from→to 间线性插值，两条轨迹中途 <2m 也须修正
                // （只查端点会漏掉「穿过队友」）。**只做侧向推移**：沿最近点方向把终点
                // 推离，不改两人本拍行进距离 ⇒ 对比赛动态的扰动最小。
                // 起点本身已 <2m 时本拍无解，跳过（起点不可动）。
                let a2 = !frozen[a] && budget.remaining_m(a) > 1e-9;
                let b2 = !frozen[b] && budget.remaining_m(b) > 1e-9;
                if !a2 && !b2 { continue; }
                let pa = pos[a];
                let pb = pos[b];
                let (na, nb) = sweep_pair_lateral(starts[a], pa, starts[b], pb, a2, b2, swept_light[a], swept_light[b]);
                if a2 && na != pa {
                    let applied = budget.push(a, pa, na);
                    if applied != pa {
                        pos[a] = applied; changed = true;
                        tally.sweep_count += 1;
                    }
                }
                if b2 && nb != pb {
                    let applied = budget.push(b, pb, nb);
                    if applied != pb {
                        pos[b] = applied; changed = true;
                        tally.sweep_count += 1;
                    }
                }
            }
        }
        if !changed { break; }
    }
    // ---- 兜底 rescue：只能在预算内作防御网 ----
    //
    // 主循环之后仍残留的 <2.2m pair 是异常（边界 clamp、起点已违规、或预算耗尽）。
    // S5a 起 rescue **不再有独立的 6.6m/拍额度**：它与其他路径共用 `A_MAX·dt²` 预算，
    // 每次触发都计数；预算不足时不推，留待末尾记 `constraint_infeasible`。
    for _ in 0..SAME_TEAM_SEPARATION_MAX_ROUNDS {
        let mut changed = false;
        for a in 0..22usize {
            if sent_off[a] { continue; }
            for b in a + 1..22usize {
                if sent_off[b] { continue; }
                if (a <= 10) != (b <= 10) { continue; }
                if same_team_ok_m(pos[a], pos[b]) { continue; }
                let a_movable = !frozen[a] && budget.remaining_m(a) > 1e-9;
                let b_movable = !frozen[b] && budget.remaining_m(b) > 1e-9;
                // 触发计数：只要有一方可动（rescue 正在介入），即使预算已尽也记录。
                if !frozen[a] || !frozen[b] {
                    tally.rescue_count += 1;
                }
                if !a_movable && !b_movable { continue; }
                let (na, nb) = separate_pair_m(pos[a], pos[b], SAME_TEAM_MIN_DIST_M, a_movable, b_movable);
                if a_movable && na != pos[a] {
                    let applied = budget.push(a, pos[a], na);
                    if applied != pos[a] {
                        pos[a] = applied;
                        changed = true;
                    }
                }
                if b_movable && nb != pos[b] {
                    let applied = budget.push(b, pos[b], nb);
                    if applied != pos[b] {
                        pos[b] = applied;
                        changed = true;
                    }
                }
            }
        }
        if !changed { break; }
    }
    // S5a：预算缩减计数 + 残留 `constraint_infeasible`（step=solver 调用序号/pair/量）。
    //
    // 两类残留都计入：① 端点仍 < `SAME_TEAM_MIN_DIST_M`；② 起点合规但拍内轨迹仍
    // < `SAME_TEAM_SWEPT_MIN_M`（扫掠路径在预算内无法收敛）。② 是 S5a 新增：
    // 旧实现只看端点，扫掠失败不会被记为不可行。
    tally.shrink_count += budget.clipped;
    let mut infeasible_now = 0u64;
    let mut worst_gap_m = 0.0f64;
    let mut worst_pair: Option<(i32, i32)> = None;
    for a in 0..22usize {
        if sent_off[a] { continue; }
        for b in a + 1..22usize {
            if sent_off[b] || (a <= 10) != (b <= 10) { continue; }
            let d = same_team_dist_m(pos[a], pos[b]);
            let endpoint_gap = if d < SAME_TEAM_MIN_DIST_M - SAME_TEAM_EPS {
                SAME_TEAM_MIN_DIST_M - d
            } else {
                0.0
            };
            let sweep_gap = if same_team_dist_m(starts[a], starts[b])
                >= SAME_TEAM_SWEPT_MIN_M - SAME_TEAM_EPS
            {
                let dmin = trajectory_min_dist_m(starts[a], pos[a], starts[b], pos[b]);
                if dmin < SAME_TEAM_SWEPT_MIN_M - SAME_TEAM_EPS {
                    SAME_TEAM_SWEPT_MIN_M - dmin
                } else {
                    0.0
                }
            } else {
                0.0
            };
            let gap = endpoint_gap.max(sweep_gap);
            if gap > 0.0 {
                infeasible_now += 1;
                if gap > worst_gap_m {
                    worst_gap_m = gap;
                    worst_pair = Some((a as i32, b as i32));
                }
            }
        }
    }
    tally.constraint_infeasible_count += infeasible_now;
    if worst_gap_m > tally.constraint_infeasible_m {
        tally.constraint_infeasible_m = worst_gap_m;
        tally.constraint_infeasible_pair = worst_pair;
    }
    // S2b：只读记录本次调用的 after-before（累计位移 / 超 A_MAX·dt / B 候选）。
    // 放在几何全部完成后；不写回 pos、不读回 tally 的几何语义。
    tally.observe_call(&entry, pos, sent_off, dt);
}

/// 两条拍内线性轨迹（起点→终点，归一化协议坐标）的最近距离（米）。
///
/// 与 `sweep_pair_lateral` 内部口径一致：viewer 在锚点间线性插值，故按两条线段求
/// 最近点；用于 S5a 的扫掠残留判定（预算耗尽时记 `constraint_infeasible`）。
fn trajectory_min_dist_m(
    a0: (f64, f64), a1: (f64, f64),
    b0: (f64, f64), b1: (f64, f64),
) -> f64 {
    let r0 = ((a0.0 - b0.0) * PITCH_LENGTH_M, (a0.1 - b0.1) * PITCH_WIDTH_M);
    let r1 = ((a1.0 - b1.0) * PITCH_LENGTH_M, (a1.1 - b1.1) * PITCH_WIDTH_M);
    let d = (r1.0 - r0.0, r1.1 - r0.1);
    let vv = d.0 * d.0 + d.1 * d.1;
    let sk = if vv < 1e-12 {
        0.0
    } else {
        (-(r0.0 * d.0 + r0.1 * d.1) / vv).clamp(0.0, 1.0)
    };
    let (rx, ry) = (r0.0 + sk * d.0, r0.1 + sk * d.1);
    (rx * rx + ry * ry).sqrt()
}

/// 拍内扫掠修正（**侧向推移 + 迭代收敛**）：viewer 在锚点间线性插值，两人的拍内轨迹
/// 最近点 < `SAME_TEAM_SWEPT_MIN_M` 时沿最近点方向把终点推离；单次侧推欠修正（推终点会
/// 让最近点漂移），故 pair 内部迭代到收敛。`swept_light` 侧只承担 `SWEPT_LIGHT_SHARE`。
/// 起点不可动；起点本身已 < 阈值时本拍无解、原样返回。零 RNG、确定性。
fn sweep_pair_lateral(
    a0: (f64, f64), a1: (f64, f64),
    b0: (f64, f64), b1: (f64, f64),
    a_movable: bool, b_movable: bool,
    a_light: bool, b_light: bool,
) -> ((f64, f64), (f64, f64)) {
    if !a_movable && !b_movable { return (a1, b1); }
    if same_team_dist_m(a0, b0) < SAME_TEAM_SWEPT_MIN_M { return (a1, b1); }
    let (sa, sb) = match (a_movable, b_movable) {
        (true, false) => (1.0, 0.0),
        (false, true) => (0.0, 1.0),
        (true, true) => match (a_light, b_light) {
            (true, false) => (SWEPT_LIGHT_SHARE, 1.0 - SWEPT_LIGHT_SHARE),
            (false, true) => (1.0 - SWEPT_LIGHT_SHARE, SWEPT_LIGHT_SHARE),
            _ => (0.5, 0.5),
        },
        (false, false) => unreachable!(),
    };
    // 两轮分摊尝试：先用**分摊份额**（保护 carrier 几何）；若仍达不到标（近对穿，
    // 侧推需大位移），退到**对半**再试。代价（carrier 多推一点）只在真正要重叠时才付，
    // 符合「最小必要推移」。
    let shares: [[f64; 2]; 2] = [[sa, sb], if a_movable && b_movable { [0.5, 0.5] } else { [sa, sb] }];
    let mut best = (a1, b1);
    let mut best_dmin = -1.0f64;
    for [wa, wb] in shares {
        let (mut ca, mut cb) = (a1, b1);
        for _ in 0..8 {
            let r0 = ((a0.0 - b0.0) * PITCH_LENGTH_M, (a0.1 - b0.1) * PITCH_WIDTH_M);
            let r1 = ((ca.0 - cb.0) * PITCH_LENGTH_M, (ca.1 - cb.1) * PITCH_WIDTH_M);
            let d = (r1.0 - r0.0, r1.1 - r0.1);
            let vv = d.0 * d.0 + d.1 * d.1;
            let sk = if vv < 1e-12 { 0.0 } else { (-(r0.0 * d.0 + r0.1 * d.1) / vv).clamp(0.0, 1.0) };
            let (rx, ry) = (r0.0 + sk * d.0, r0.1 + sk * d.1);
            let dmin = (rx * rx + ry * ry).sqrt();
            if dmin >= SAME_TEAM_SWEPT_MIN_M || sk < 1e-9 { break; }
            let (ux, uy) = if dmin < 1e-9 {
                let l = vv.sqrt();
                if l < 1e-12 { (1.0, 0.0) } else { (-d.1 / l, d.0 / l) }
            } else { (rx / dmin, ry / dmin) };
            let gap = SAME_TEAM_SWEPT_MIN_M - dmin;
            let la = gap * wa / sk;
            let lb = gap * wb / sk;
            let (nca, ncb) = (
                (clamp01(ca.0 + la * ux / PITCH_LENGTH_M), clamp01(ca.1 + la * uy / PITCH_WIDTH_M)),
                (clamp01(cb.0 - lb * ux / PITCH_LENGTH_M), clamp01(cb.1 - lb * uy / PITCH_WIDTH_M)),
            );
            if nca == ca && ncb == cb { break; }
            if a_movable && same_team_dist_m(nca, a1) > SAME_TEAM_SWEPT_PUSH_CAP_M { break; }
            if b_movable && same_team_dist_m(ncb, b1) > SAME_TEAM_SWEPT_PUSH_CAP_M { break; }
            ca = nca;
            cb = ncb;
        }
        // 复核整条轨迹的最恶劣间距（决定这轮成果取舍）。
        let dm = {
            let r0 = ((a0.0 - b0.0) * PITCH_LENGTH_M, (a0.1 - b0.1) * PITCH_WIDTH_M);
            let r1 = ((ca.0 - cb.0) * PITCH_LENGTH_M, (ca.1 - cb.1) * PITCH_WIDTH_M);
            let d = (r1.0 - r0.0, r1.1 - r0.1);
            let vv = d.0 * d.0 + d.1 * d.1;
            let sk = if vv < 1e-12 { 0.0 } else { (-(r0.0 * d.0 + r0.1 * d.1) / vv).clamp(0.0, 1.0) };
            let (rx, ry) = (r0.0 + sk * d.0, r0.1 + sk * d.1);
            (rx * rx + ry * ry).sqrt()
        };
        if dm > best_dmin { best_dmin = dm; best = (ca, cb); }
        if best_dmin >= SAME_TEAM_SWEPT_MIN_M { break; }
    }
    best
}

/// 抢断结算点的同队队友推移（S5a 预算化）：`victim` 的结算点 `pushed_from` 若落在其
/// 本方队友 2.2m 内，把**队友**推开；该路径与端点/sweep/rescue 共用
/// `SeparationPushBudget` 的 `A_MAX·dt²` 预算，不再有“一次推 2.2m”的无预算路径。
///
/// 只推队友（不推 victim）：`pushed_from` 是跨队结算点，推 victim 会破坏
/// def↔victim 的跨队结算间距硬门。零 RNG、id 升序。
fn push_settle_teammates_within_budget(
    pos: &mut [(f64, f64); 22],
    last_emitted: &mut [(f64, f64); 22],
    sent_off: &[bool; 22],
    pushed_from: (f64, f64),
    victim: i32,
    def_id: i32,
    dt: f64,
    tally: &mut SeparationTally,
) -> Vec<Mover> {
    let entry = *pos;
    let mut budget = SeparationPushBudget::new(dt);
    let mut pushed: Vec<Mover> = Vec::new();
    let mut infeasible_count = 0u64;
    let mut infeasible_gap = 0.0f64;
    let mut infeasible_pair: Option<(i32, i32)> = None;
    for oid in 0..22i32 {
        if oid == victim || oid == def_id || sent_off[oid as usize] {
            continue;
        }
        if (oid <= 10) != (victim <= 10) {
            continue; // 同队
        }
        let op = pos[oid as usize];
        if same_team_dist_m(pushed_from, op) >= SAME_TEAM_MIN_DIST_M {
            continue;
        }
        let (_, np) = separate_pair_m(pushed_from, op, SAME_TEAM_MIN_DIST_M, false, true);
        if np != op {
            let applied = budget.push(oid as usize, op, np);
            if applied != op {
                pos[oid as usize] = applied;
                last_emitted[oid as usize] = applied;
                pushed.push(Mover {
                    id: oid,
                    from_x: op.0,
                    from_y: op.1,
                    to_x: applied.0,
                    to_y: applied.1,
                    speed: RUN_SPEED_MS,
                    action: "run".to_string(),
                });
                tally.projection_count += 1;
            }
        }
        let d = same_team_dist_m(pushed_from, pos[oid as usize]);
        if d < SAME_TEAM_MIN_DIST_M - SAME_TEAM_EPS {
            infeasible_count += 1;
            let gap = SAME_TEAM_MIN_DIST_M - d;
            if gap > infeasible_gap {
                infeasible_gap = gap;
                infeasible_pair = Some((oid.min(victim), oid.max(victim)));
            }
        }
    }
    tally.solver_calls += 1;
    tally.shrink_count += budget.clipped;
    tally.constraint_infeasible_count += infeasible_count;
    if infeasible_gap > tally.constraint_infeasible_m {
        tally.constraint_infeasible_m = infeasible_gap;
        tally.constraint_infeasible_pair = infeasible_pair;
    }
    tally.observe_call(&entry, pos, sent_off, dt);
    pushed
}

/// 单点终点分离（#53 D2 盲区兜底）：把**由事件直接指定的球员终点**（传球接球点 /
/// 射门门将扑救终点 / 抢断结算点等）从同队队友的当前位置推开到 ≥ `SAME_TEAM_MIN_DIST_M`。
///
/// 为什么需要单独一处：这些终点不在 `st.pos` 里（此刻只存在于 highlight 的 `outcome` /
/// 事件字段），`commit_beat_positions` 看不到它们；而它们在 `finalize_highlight` 时会被
/// 直接写进 `st.pos`、在 viewer 里就是接球者/门将的锚点终点。实测「短传回做给自己最近的
/// 队友」正是这样把两人拉到 1.66m 的（传球目标 = 最近队友，落点回调点自然贴近传球者）。
///
/// 只有 `id` 可动：队友位置是**当前真实位置**，不该被这一处推移改写；跨队 pair 不受约束
/// （spec Scenario：同队间距只作用于同队 pair）。零 RNG、确定性。
fn separate_target_point(st: &mut MatchState, id: i32, target: (f64, f64)) -> (f64, f64) {
    separate_target_points(st, &[(id, target)])[0].1
}

/// 多点版 `separate_target_point`：一次提交**同一拍**的多个事件指定终点（如抢断的
/// `subject_end` / `carrier_end`）。返回与输入同序的分离后终点。
///
/// 每个点须与**本方其他球员**（含未参与本事件的队友）的当前位置米制间距 ≥ 阈值；同时
/// 各点**互相之间**的距离不得缩小（跨队结算间距是既有约定，如抢断的 def↔victim，
/// `tackle_stream_participants_not_overlapping` 硬门）。
///
/// 实现：逐点独立分离——把该点推离其**本方队友**，其余指定点按其当前值参与并冻结。若这次
/// 推移让该点与任一**其他指定点**的互距缩小，则**撤销本次推移**（保留原值）。这样互距只
/// 增不减；极端情况下宁可残留同队重叠，也不压缩跨队结算间距。
///
/// **当前调用形态**：现有调用点（传球接球点 / 门将扑救点 / 松散球拾取 / 角球 battle /
/// 开球落点）都只提交**单点**（`separate_target_point` 包一层）。多点分支是为「一格里
/// 同时确定多个事件指定终点」预留的（如未来把抢断的 `subject_end`+`carrier_end` 一起提交），
/// 单点调用时互距检查是空集、行为等价于「把该点推离队友」。零 RNG、确定性。
fn separate_target_points(
    st: &mut MatchState, targets: &[(i32, (f64, f64))],
) -> Vec<(i32, (f64, f64))> {
    let n = targets.len();
    if n == 0 { return Vec::new(); }
    let valid_id = |id: i32| id >= 0 && (id as usize) < 22;
    let base: Vec<(f64, f64)> = targets.iter().map(|&(_, p)| p).collect();
    let mut cur = base.clone();
    for _ in 0..SAME_TEAM_SEPARATION_MAX_ROUNDS {
        let mut changed = false;
        for k in 0..n {
            let id = targets[k].0;
            if !valid_id(id) { continue; }
            let mut pos = st.pos;
            for (m, &(oid, _)) in targets.iter().enumerate() {
                if m != k && valid_id(oid) { pos[oid as usize] = cur[m]; }
            }
            pos[id as usize] = cur[k];
            let mut frozen = [true; 22];
            frozen[id as usize] = false;
            // S2b：插桩写 `st.separation_tally`；`st.pos`/`st.sent_off` 为只读输入，
            // 与 `separation_tally` 是不同字段（借用不重叠）。若下面的互距检查撤销本次
            // 推移，tally 也回滚——计数只反映**最终提交**的修正（当前单点调用恒不撤销）。
            let tally_before = st.separation_tally.clone();
            // TODO(S3b)：dt 由调用方/子步传入；当前 S2b 仍是 2Hz 决策拍，固定 DECISION_DT。
            separate_same_team_m_tallied(
                &st.pos, &mut pos, &st.sent_off, &frozen, &[false; 22],
                &mut st.separation_tally, DECISION_DT,
            );
            let cand = pos[id as usize];
            if cand == cur[k] {
                st.separation_tally = tally_before;
                continue;
            }
            // 互距下限：各指定点之间（抢断 def↔victim 的跨队结算间距）不得跌破
            // `TACKLE_SETTLE_GAP_NORM` 的既有量级（`tackle_stream_participants_not_overlapping`
            // 按该常量 ×0.9 断言）。用**归一化欧氏**口径（与守护测试同源）。
            let floor = TACKLE_SETTLE_GAP_NORM;
            let shrinks = targets.iter().enumerate().any(|(m, &(oid, _))| {
                m != k && valid_id(oid) && {
                    let after = dist_norm(cand, cur[m]);
                    let before = dist_norm(base[k], base[m]);
                    after + 1e-9 < floor.min(before)
                }
            });
            if shrinks {
                st.separation_tally = tally_before;
                continue; // 撤销本次推移（tally 同步回滚）
            }
            cur[k] = cand;
            changed = true;
        }
        if !changed { break; }
    }
    targets.iter().enumerate().map(|(k, &(id, _))| (id, cur[k])).collect()
}

/// 本拍位置统一提交（#53 D2 的**唯一**分离入口）。
///
/// 输入三组候选：
/// - `movers`：本拍无球跑位候选（`to_x/to_y` 为候选终点，`from_x/from_y` 为起点）；
/// - `extras`：非 mover 的位移候选（carrier 的 main 终点），起点取调用前的 `st.pos`；
/// - `st.pos` 其余值：本拍不移动者的当前位置（dead_zone 停者 / 未到位者）。
///
/// 处理：合成 `[f64;22]` 候选数组 → `separate_same_team_m` 固定轮米制分离 → 分离后
/// 位置写回 `st.pos`，`movers` 的 `to_x/to_y` 取分离后值（起点保留）。
///
/// **被分离推动、本拍原本不产 mover 的球员必须补一条 mover**（`from` = 推动前位置、
/// `to` = 分离后位置）：viewer 的位置只来自事件锚点，只改 `st.pos` 不补事件会让下一拍的
/// `from_x` 与画面所示位置不一致 → 瞬移；detector 也仍会看到旧位置的越界 pair。
/// 补出的 mover 用 `RUN_SPEED_MS`——分离位移远小于单拍步长，语义上与跑位同构。
///
/// `frozen`：位置已被事件冻结的球员（高亮参与者 / 本拍被传播的传球者等），既不被推动、
/// 也不补 mover——它们的 `st.pos` 已与已发射的事件字段一致。
fn commit_beat_positions(
    st: &mut MatchState,
    movers: &mut Vec<Mover>,
    frozen: &[i32],
    extras: &[(i32, (f64, f64))],
) {
    commit_beat_positions_ex(st, movers, frozen, extras, &[])
}

/// `commit_beat_positions` 的完整形态。`swept_light` = **豁免拍内扫掠侧推**的球员：
/// 只做端点分离，不做「沿轨迹最近点侧向推移」。
///
/// 为什么需要豁免：carrier 在射门推进 / 起脚窗口期间**本就刻意奔向球门**（`shot_setup` 的
/// 目标推进），侧向推移会直接改变它的起脚位置 → 射门距离分布与射门质量系统性漂移
/// （实测把禁区内进球占比从 0.758 压到 0.699，破 L3 参考带）。carrier 与队友的**端点**
/// 仍照常分离（≥阈值），只是不做轨迹级的横向修正。
fn commit_beat_positions_ex(
    st: &mut MatchState,
    movers: &mut Vec<Mover>,
    frozen: &[i32],
    extras: &[(i32, (f64, f64))],
    swept_light: &[i32],
) {
    let mut frozen_mask = [false; 22];
    for &id in frozen {
        if id >= 0 && (id as usize) < 22 { frozen_mask[id as usize] = true; }
    }
    let mut exempt_mask = [false; 22];
    for &id in swept_light {
        if id >= 0 && (id as usize) < 22 { exempt_mask[id as usize] = true; }
    }
    let mut moved_mask = [false; 22];
    for m in movers.iter() {
        if m.id >= 0 { moved_mask[m.id as usize] = true; }
    }
    for &(id, _) in extras {
        if id >= 0 { moved_mask[id as usize] = true; }
    }
    // 分离 solver 的**起点** = 各 mover 的 `from_x/from_y`（本拍真实起点）；未产 mover 的
    // 球员才回退 `st.pos`。调用方（`advance_loose` / `advance_restart_prep` / 开球走位）
    // 会把候选终点**预写**进 `st.pos` 以保持决策输入不变——若 solver 直接读 `st.pos` 当起点，
    // 这些球员的扫掠线段会退化成一点、拍内越界漏修（审阅 P0-1 根因①）。`mover.from` 不受
    // 预写影响，是唯一可靠的起点来源。
    let mut before = st.pos;
    for m in movers.iter() {
        if m.id >= 0 && (m.id as usize) < 22 { before[m.id as usize] = (m.from_x, m.from_y); }
    }
    let mut pos = st.pos;
    for m in movers.iter() { pos[m.id as usize] = (m.to_x, m.to_y); }
    for &(id, p) in extras { pos[id as usize] = p; }
    // S2b：同一几何调用，插桩写 `st.separation_tally`（只累加；不读回）。
    // TODO(S3b)：dt 由调用方/子步传入；当前 S2b 仍是 2Hz 决策拍，固定 DECISION_DT。
    separate_same_team_m_tallied(
        &before, &mut pos, &st.sent_off, &frozen_mask, &exempt_mask,
        &mut st.separation_tally, DECISION_DT,
    );
    // 协议边界（S2c p16 修复）：所有提交到 st.pos/movers 的归一化点必须 ∈ [0,1]。
    // `move_toward` 在“恰好到达”时可能因浮点求和留下 `-1.7e-18`（p16 seed2 t=2852.5
    // 的重开走位实测），这是表示层边界泄漏、不是运动语义；S3b 米制权威后由 `pos_m`
    // 钳制接管。此处只吸收 ±1e-12 的表示层噪声，更大越界由 `clamp01_repr` 断言暴露。
    for p in pos.iter_mut() {
        *p = (clamp01_repr(p.0), clamp01_repr(p.1));
    }
    for id in 0..22usize {
        if st.sent_off[id] || frozen_mask[id] { continue; }
        // S3b：legacy 位置提交同步写 motion 权威（速度归零；开放比赛段不走本函数）。
        set_player_pos_norm(st, id, pos[id]);
    }
    for m in movers.iter_mut() {
        m.to_x = pos[m.id as usize].0;
        m.to_y = pos[m.id as usize].1;
    }
    // 补 mover：本拍原本不动、却被分离推动了的球员（dead_zone 停者 / 特殊站位兜底）。
    for id in 0..22usize {
        if st.sent_off[id] || frozen_mask[id] || moved_mask[id] { continue; }
        if pos[id] != before[id] {
            movers.push(Mover {
                id: id as i32, from_x: before[id].0, from_y: before[id].1,
                to_x: pos[id].0, to_y: pos[id].1,
                speed: RUN_SPEED_MS, action: "run".to_string(),
            });
        }
    }
}

/// 本拍无球跑位（#53 D2 统一路径）：候选 → 分离 → 写回 `st.pos` + `last_emitted`。
/// `excluded` = 本拍不产 mover 的球员（`compute_mover_candidates` 口径）；
/// `frozen` = 其中位置已被事件冻结、不得被分离推动的高亮参与者（它们的 `st.pos` 与
/// 已发射的事件字段一致，推动它们会让事件与状态错位）。
/// 多数调用点二者相同；仅当 `excluded` 里含本拍实际走位者（重开走位者 / 松散球追逐者）
/// 时把该 id 从 `frozen` 剔除——它必须参与分离。
fn beat_movers(
    st: &mut MatchState, rng: &mut SeededRng, t: f64,
    excluded: &[i32], frozen: &[i32],
) -> Vec<Mover> {
    let mut movers = compute_mover_candidates(st, rng, t, excluded);
    // C1a S4：参与者「显示线」机制退役——高亮参与者由连续积分进入 movers，
    // 不再需要按事件锚点合成滑行线段参与分离。
    commit_beat_positions_ex(st, &mut movers, frozen, &[], &[]);
    for m in &movers { st.last_emitted[m.id as usize] = (m.to_x, m.to_y); }
    movers
}

// C1a S4：参与者显示滑行线段机制已退役——高亮参与者由连续积分进入 movers，
// 分离 solver 直接约束参与者 mover 线段，不再需要合成显示线。

/// 本拍「carrier（main）+ 无球跑位」的统一分离提交：carrier 的候选终点经 `extras` 参与
/// 同一分离（#53：carrier 必须与队友一起被处理，不能独立走位留下重叠）。
/// `carrier_swept_light` = 是否豁免 carrier 的拍内扫掠侧推（射门推进 / 起脚窗口用，见
/// `commit_beat_positions_ex`）。
fn beat_movers_main(
    st: &mut MatchState, rng: &mut SeededRng, t: f64,
    carrier: i32, cand: (f64, f64), carrier_swept_light: bool,
) -> Vec<Mover> {
    let mut movers = compute_mover_candidates(st, rng, t, &[carrier]);
    let light: &[i32] = if carrier_swept_light { &[carrier] } else { &[] };
    commit_beat_positions_ex(st, &mut movers, &[], &[(carrier, cand)], light);
    for m in &movers { st.last_emitted[m.id as usize] = (m.to_x, m.to_y); }
    movers
}

/// 统一分离提交后回填 carrier（main 主体）终态（#53 D2「五处一致」中的四处）：
/// `main.x2/y2`、`st.ball_pos`、`st.last_emitted[carrier]` 取分离后 `st.pos[carrier]`；
/// `main.x/y`（起点）保留不动。`set_carrier_from` 为真时一并把 `st.carrier_from` 同步到终点
/// （普通带球 / 门将接球语义是「带球起点 = 终点」；射门推进与起脚窗口不维护 carrier_from）。
fn sync_main_after_commit(st: &mut MatchState, main: MainAction, set_carrier_from: bool) -> MainAction {
    let (cx, cy) = st.pos[main.subject as usize];
    set_ball_pos_norm(st, (cx, cy));
    st.last_emitted[main.subject as usize] = (cx, cy);
    if set_carrier_from { st.carrier_from = (cx, cy); }
    MainAction { x2: cx, y2: cy, ..main }
}

/// 球员到对方球门的距离（米）。possession = 持球方：home 攻右（x=1），away 攻左（x=0）。
/// 简化：只按 x 距离（球场纵深），不含 y 角向斜距——边路球员按纵深进桶。P9 推进只沿 x，
/// 使分桶更集中；y 角向建模留给 B 档 xG 升级。
fn dist_to_goal_m(st: &MatchState, id: i32) -> f64 {
    // S2c：读 A1 桥后的米制位置，直接得到米制纵深距离（不再先归一化再 ×105）。
    let home = st.possession == 0;
    let x_m = st.pos_m[id as usize].0;
    if home {
        PITCH_LENGTH_M - x_m
    } else {
        x_m
    }
}

/// P9 射门分桶：(goal%, saved%) 按起脚距离。
/// **当前值：禁区内 (7,48)、禁区弧 (2,32)、远射 (1,14)**（C1 in-box 谱系；出处见本节末）。
/// ⚠️ 以下 M5 推导（2026-10-17）是**上一代取值**（禁区内 15/30、禁区弧 3/22、远射 2/11）的
/// 校准依据——保留作历史出处，**不是当前值**；两者不可混引。
///
/// **禁区外两档（M5，2026-10-17 重标定）**：`(7,22)`→`(3,22)`、`(4,11)`→`(2,11)`。
/// **依据是真实侧的「聚合」锚，不是逐段 xG 取整**：PL 官方 2024-25 / Opta Analyst 给的是
/// **整个禁区外**的转化率 **4.2%**（近十年 3.5%）；旧值把「禁区弧 xG 5-10%」与「禁区外 4.2%」
/// 两把尺子混用——占了禁区外射门 **76%** 的禁区弧档取 7%，按射门构成加权后聚合到 **7.5%**，
/// 是真实锚的 1.8 倍。`l3_shot_ratios` 的分母看的是**聚合值**，不是 xG 分段值。
///
/// **`(3,2)` 的推导分三步（后两步缺在 M5 首版里，2026-10-17 补）**：
/// 1. **远射档必须动**（最硬，不需要单调性）：`far = 4`（原值）时弧档取 2/3/4/7 **全都出带**
///    （声明聚合 3.43 / 4.21 / 4.99 / 7.33%）⇒ 没有弧档取值能在远射档不动时落进 `[3.5, 4.2]`。
///    ⚠️ **本步的构成与第 3 步不同、不可互相代回**：本步四个值的逐档增量恒 **0.78/档**
///    （隐含弧档权重 0.78），第 3 步的仿射式权重是 **0.759**。两者都不改结论（都出带）。
///    ⇒ 「只缩禁区弧一根杆」是**死路**（与聚合锚自身冲突）。实测佐证来自**只动远射档**——
///    弧档保持 `7/22` 时 `rect` 只到 **0.7432**，破 `[0.80,0.91]`。
///    ⚠️ **别把这条读成「弧档单独改会破带」**：只动弧档（`7/22`→`3/22`、远射不动）实测
///    `rect` **过带**（`0.8055` @ 门禁窗、余量 `+0.0055`）——它被排除的理由是第 2 步的单调性，不是这条带。
///    **该读数可自证**：arc-only 树的复现命令与逐字输出（含 `shots=4768 … saved=1213`）落盘在
///    `.scratch/notes/p-looks-like-football-2026-10-16/M5-M1B-20BLOCK-READINGS.md` §4.3。
/// 2. **单调性排除 `far ≥ arc`**：实测转化**禁区弧 4.18% > 远射 3.49%**（10 块逐块先算再平均，
///    池化 554/13260 vs 132/3777）；反例（弧档 7→3、远射不动）实测 **弧 4.11% < 远射 5.57%**，
///    **8/10 块稳定违规** ⇒ 反物理。真实足球的转化率随起脚距离单调递减。
/// 3. **「取 2 不取 1」= 「按桶权重同比例缩放」的建模选择**（**不是**锚或单调性推出的）：
///    `0.759·(7k+0.94) + 0.241·(4k+0.94) = 4.2`（0.94 = 主场优势通道①的 +pp）⇒ `k ≈ 0.52`
///    ⇒ `arc 3.6 / far 2.1` ⇒ 取整 `(3,2)`。**声明期望聚合（本式口径）= 3.70%**，落在真实区间 `[3.5, 4.2]` 内。
///    ⚠️ **`(3,1)` 的处境取决于口径**——按**本式**算是 **3.46%**（**低于**下沿 3.5% ⇒ **出带**）；
///    按**实际桶构成的精确式**算则是 **3.55%**（带内，但离下沿只剩 0.05 pp）。
///    **两套口径不可混引**（本仓既有教训：效应量不跨口径迁移）。⇒ 无论取哪套，`(3,1)` 都**很薄**；
///    取 2 而非 1 靠的仍是上面这条同比例缩放规则。
///    （`(4,0)` 本式 3.98% 带内且单调，但「25 m 外不可能进球」是反事实，不取；`(4,2)` 本式 4.46% 出带。）
/// 实测亦证实这一边：`(4,2)` 实跑禁区外聚合 5.02%（区间外）、`(3,2)` 实跑 3.98%。
///
/// 实测校准自证：同 seed 窗探针逐桶把声明概率求和与实测进球比 —— **禁区内桶 445.0 期望 / 445 实测
/// （逐位命中）**，禁区弧 +2σ、远射 +0.5σ（见 M5-READINGS「校准自证」）。
///
/// ⚠️ **当前取值（C1 in-box 谱系「去荒谬化」B 版，R6 重放）**：
///   禁区内 `(7,48)`、禁区弧 `(2,32)`、远射 `(1,14)`（goal_pp/saved_pp）。
/// 与上文 M5 时代的 `(15,30)/(3,22)/(2,11)` 相比，门前把握被整体下调到现实转化率
/// （原因：门前优先档落地后射门集中禁区，旧概率让禁区转化严重超真实）。
/// 出处：`.scratch/notes/RECORD.md` R0 节「机制现状 #3」（in-box 提交 `3cab5f9`/`ca889fc`）；
/// 当前 L1 实测禁区 goal 0.062（低于带 [0.10,0.20]，谱系已知红）见 RECORD R6。
/// 取值由 `tests::c1_shot_bucket_probabilities_are_pinned` 钉死（防静默漂移）。
fn shot_bucket(dist_m: f64) -> (u64, u64) {
    if dist_m <= BOX_DIST_M {
        (7, 48)
    } else if dist_m <= ARC_DIST_M {
        (2, 32)
    } else {
        (1, 14)
    }
}

// ==== P29 射门 hazard 五因子（#25 阶段 2B，D1/D2）====
//
// 全部为纯函数（几何量进、打分/概率出，零 RNG、零状态），便于方向性单测。

/// 一次起脚机会的几何特征（D2 五因子的输入）。量纲：距离米、余弦无量纲、冷却 tick。
#[derive(Debug, Clone, Copy, PartialEq)]
struct ShotOpportunityFeatures {
    /// 到所攻球门的纵深距离（米，`dist_to_goal_m`）
    distance_m: f64,
    /// 持球者→所攻球门中心方向 与 进攻方向 的夹角余弦（-1..1）。
    /// ≤ 0 = 背向/平行球门线（D2：禁止 Shoot 候选）。
    angle_cos: f64,
    /// 最近防守者距离（米，门将/罚下者不计，同 `nearest_defender` 口径）
    nearest_defender_m: f64,
    /// 第二近防守者距离（米）
    second_defender_m: f64,
    /// **剩余**射门冷却 tick 数（局部倒计时，0 = 无冷却；刚射完 = `SHOT_COOLDOWN_TICKS`）
    cooldown_ticks: u32,
    /// P30（#25 阶段 2C，D5）：持球者压迫状态 ∈ [0,1]（contain/jockey 无事件防守的持续逼抢）。
    /// 由 `pressure_state_ticks / PRESSURE_STATE_HOLD_TICKS` 得出，是 contain/jockey
    /// 「只调状态不产事件」的唯一可观测后果。
    pressure_state: f64,
}

impl ShotOpportunityFeatures {
    /// D2：背向球门 → 禁止 Shoot 候选（不进 hazard 掷定，窗口内该 tick 无射门候选）
    fn facing_goal(&self) -> bool {
        self.angle_cos > 0.0
    }

    /// 距离因子：分段复用 `shot_bucket` 的桶边界（禁区内/禁区弧/远射），线性内插：
    /// 6-16.5m → 0.9-1.0、16.5-25m → 0.45-0.9、25-35m → 0.05-0.45、>35m → 0-0.05。
    fn distance_quality(&self) -> f64 {
        let d = self.distance_m;
        if d <= 6.0 {
            1.0
        } else if d <= BOX_DIST_M {
            lerp(1.0, 0.9, (d - 6.0) / (BOX_DIST_M - 6.0))
        } else if d <= ARC_DIST_M {
            lerp(0.9, 0.45, (d - BOX_DIST_M) / (ARC_DIST_M - BOX_DIST_M))
        } else if d <= 35.0 {
            lerp(0.45, 0.05, (d - ARC_DIST_M) / (35.0 - ARC_DIST_M))
        } else {
            lerp(0.05, 0.0, (d - 35.0) / (PITCH_LENGTH_M - 35.0))
        }
    }

    /// 角度因子：正对球门中路→1；边路→低；背向→0（`min(0)` 钳制，D2）。
    fn angle_quality(&self) -> f64 {
        clamp01(self.angle_cos.max(0.0))
    }

    /// 可用空间（D2）：`0.65 * 最近防守者空间 + 0.35 * 第二防守者空间`。
    /// 单个防守者的空间打分：≤2m→0、2-8m 线性、≥8m→1。
    fn space_available(&self) -> f64 {
        0.65 * shot_space_score(self.nearest_defender_m)
            + 0.35 * shot_space_score(self.second_defender_m)
    }

    /// 防守压迫（D2）：`0.65 * 最近 + 0.35 * 第二`，各自按尺度线性衰减到 0；
    /// P30（D5）再叠加持球者压迫状态（contain/jockey 无事件防守的持续逼抢），权重
    /// `PRESSURE_STATE_GAIN`——这是「只调状态」的 state 真正被消费的地方。
    fn defensive_pressure(&self) -> f64 {
        0.65 * clamp01(1.0 - self.nearest_defender_m / SHOT_PRESSURE_NEAR_M)
            + 0.35 * clamp01(1.0 - self.second_defender_m / SHOT_PRESSURE_SECOND_M)
            + self.pressure_state * PRESSURE_STATE_GAIN
    }

    /// 冷却惩罚（D2）：`shot_cooldown_ticks / SHOT_COOLDOWN_TICKS` ∈ [0,1]（`shot_cooldown_ticks`
    /// 是**剩余**冷却的倒计时）。局部计时器衰减——不读全场射门数（C 路原则）。
    fn cooldown_penalty(&self) -> f64 {
        (self.cooldown_ticks.min(SHOT_COOLDOWN_TICKS) as f64) / SHOT_COOLDOWN_TICKS as f64
    }
}

/// 线性内插（`t` 先钳制到 [0,1]）
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * clamp01(t)
}

/// 单个防守者的「可用空间」打分（D2）：≤2m→0、2-8m 线性、≥8m→1。
fn shot_space_score(d_m: f64) -> f64 {
    clamp01((d_m - SHOT_SPACE_MIN_M) / (SHOT_SPACE_MAX_M - SHOT_SPACE_MIN_M))
}

/// 起脚距离桶下标（0=禁区内 / 1=禁区弧 / 2=远射），与 `shot_bucket` 边界及 realism 的
/// `n_box/n_arc/n_far` 同口径。供起脚窗口的**方向性**观测分桶（非配额）。
fn shot_bucket_index(dist_m: f64) -> usize {
    if dist_m <= BOX_DIST_M {
        0
    } else if dist_m <= ARC_DIST_M {
        1
    } else {
        2
    }
}

/// D2：`score = base + gain * (distance + angle + space - pressure - cooldown)`。
/// 纯函数、零 RNG、零状态；越界输入由各因子内部钳制（不 panic）。
fn compute_shot_score(f: &ShotOpportunityFeatures) -> f64 {
    let factors = f.distance_quality() + f.angle_quality() + f.space_available()
        - f.defensive_pressure()
        - f.cooldown_penalty();
    BASE_SHOT_TENDENCY + SHOT_FACTOR_GAIN * factors
}

/// D2：`p = 1 - exp(-exp(score) * window)`——hazard 为 `exp(score)` 的泊松率。
/// `window = 1.0` 即单 tick 起脚概率；`window = n` 为几何不变时 n tick 的累计概率
/// （`1 - (1-p_1)^n` 的等价闭式）。返回值恒 ∈ [0,1)。
fn shot_hazard_probability(score: f64, window: f64) -> f64 {
    let hazard = score.exp();
    1.0 - (-(hazard * window.max(0.0))).exp()
}

/// 每秒 hazard 率 `r` 在机会时长 `Δt` 内的累计概率：`1 − (1 − r)^Δt`。
/// 机会间隔 Δt 由 natural-deadline 的实际 deadline 秒数给出——拍频 / 机会密度变化时
/// **每秒率恒定**，单机会概率随 Δt 缩放（射门/90min ≈ 率 × 可起脚时长，而不是率 × 机会次数）。
fn per_second_hazard(rate_per_s: f64, dt_s: f64) -> f64 {
    1.0 - (1.0 - rate_per_s.clamp(0.0, 1.0)).powf(dt_s.max(0.0))
}

/// 持球者→所攻球门中心 与 进攻方向 的夹角余弦（真实米，含 y 角向）。
/// x/y 前向分量：home 攻 x=1、away 攻 x=0，球门中心恒在 y=0.5。
/// 退化（持球者恰在球门中心点）→ 1.0（正对，贴门必进形态）。
fn shot_angle_cos(st: &MatchState, id: i32) -> f64 {
    // S2c：读米制位置（A1 桥），角度几何全米制。
    let home = st.possession == 0;
    let p = st.pos_m[id as usize];
    let dx = if home { PITCH_LENGTH_M - p.0 } else { p.0 };
    let dy = if home { PITCH_WIDTH_M * 0.5 - p.1 } else { p.1 - PITCH_WIDTH_M * 0.5 };
    let len = dx.hypot(dy);
    if len < 1e-9 {
        1.0
    } else {
        (dx / len).clamp(-1.0, 1.0)
    }
}

/// 从 MatchState 提取起脚几何特征（零 RNG、零状态）。
/// S2c：位置读 A1 桥后的 `st.pos_m`；`nearest_*` 的归一化入参在入口唯一换算。
fn shot_opportunity_features(st: &MatchState, carrier: i32) -> ShotOpportunityFeatures {
    let c_m = st.pos_m[carrier as usize];
    let c_norm = motion::metric::m_to_norm(c_m);
    let def_home = st.possession != 0;
    let (_, _, near_m) = nearest_defender(st, c_norm, def_home);
    ShotOpportunityFeatures {
        distance_m: dist_to_goal_m(st, carrier),
        angle_cos: shot_angle_cos(st, carrier),
        nearest_defender_m: near_m,
        second_defender_m: second_nearest_defender_m(st, c_norm, def_home),
        cooldown_ticks: st.shot_cooldown_ticks,
        pressure_state: st.pressure_state_ticks.min(PRESSURE_STATE_HOLD_TICKS) as f64
            / PRESSURE_STATE_HOLD_TICKS as f64,
    }
}

// ==== P30 防守动作打分（#25 阶段 2C，D1/D2/D3/D4）====
//
// 纯函数（几何 + 局部冷却进、4 个 score 出，零 RNG、零状态）。每个防守机会点对候选防守者算
// tackle/foul/contain/jockey 四个 score，取最高 → 一个 `DefensiveAction`（**不既抢又犯**，D2/D4）。
// 资格在打分阶段判定（D3）：不在资格内的动作给 `f64::NEG_INFINITY` 分，永不入选（而非事后修正）。

/// 一次防守机会的几何特征（D2 打分的输入）。量纲：距离米、比例 [0,1]、冷却比例 [0,1]。
#[derive(Debug, Clone, Copy, PartialEq)]
struct DefensiveFeatures {
    /// 候选防守者到持球者的距离（米）
    dist_m: f64,
    /// 持球者危险度 ∈ [0,1]（复用 `opportunity_geometry` 的 danger：近门 × 中路 × 向前空间）
    danger: f64,
    /// 防守者相对持球者的**纵深领先**（米，沿进攻轴；>0 = 防守者在持球者与所攻球门之间）。
    depth_lead_m: f64,
    /// defender 级抢断冷却的**剩余比例** ∈ [0,1]（0 = 无冷却）
    tackle_cd_ratio: f64,
    /// pair 级接触冷却的**剩余比例** ∈ [0,1]（0 = 无冷却）
    pair_cd_ratio: f64,
    /// 全局犯规冷却的**剩余比例** ∈ [0,1]（0 = 无冷却）
    foul_cd_ratio: f64,
    /// 候选防守者是否已吃黄（犯规打分打折，D4）
    yellowed: bool,
    /// 是否允许犯规（禁区外）：禁区内防守犯规 = 点球，本试点不做点球语义 → 不给犯规资格
    foul_allowed: bool,
}

impl DefensiveFeatures {
    /// 抢断的贴身度 ∈ [0,1]：≤0m 满、≥`DEF_CONTACT_SCALE_M`(2m) 归 0。**窄尺度**——抢断是
    /// 「脚下」动作，只在极近处成立（这是 D3「资格在打分阶段判定」的落点）。
    fn tackle_closeness(&self) -> f64 {
        clamp01(1.0 - self.dist_m / DEF_CONTACT_SCALE_M)
    }

    /// 犯规的贴身度 ∈ [0,1]：≤0m 满、≥`FOUL_PRESS_DIST_M`(6.7m) 归 0。**宽尺度**——犯规是
    /// 缠斗动作，与犯规资格阈值同尺度（2C 打分阶段取代旧 `FOUL_OPEN_TICK_P` 概率）。
    fn foul_closeness(&self) -> f64 {
        clamp01(1.0 - self.dist_m / FOUL_PRESS_DIST_M)
    }

    /// **无接触的远距逼抢** ∈ [0,1]（`score_contain` 的因子）：接触距离内为 0（那是 tackle/foul
    /// 的地盘），向 `DEF_CONTAIN_PEAK_M`(9m) 升满，再向抢断阈值(12m) 衰减回 0。
    /// 与 `distance_fit` 的 4m 峰值形状错开，使 contain 与 jockey 各占一段距离：
    /// jockey ~3.5-6m（贴身护送）、contain ~7-12m（中距延缓）。
    fn pressure_without_contact(&self) -> f64 {
        let d = self.dist_m;
        if d <= DEF_CONTAIN_ZERO_M {
            0.0
        } else if d <= DEF_CONTAIN_PEAK_M {
            (d - DEF_CONTAIN_ZERO_M) / (DEF_CONTAIN_PEAK_M - DEF_CONTAIN_ZERO_M)
        } else {
            clamp01(
                1.0 - (d - DEF_CONTAIN_PEAK_M)
                    / (TACKLE_DISTANCE_THRESHOLD_METERS - DEF_CONTAIN_PEAK_M),
            )
        }
    }

    /// **迎面逼近度** ∈ [0,1]（`score_tackle` 的 `approach` 项）：防守者越深入持球者与球门
    /// 之间越高（迎面拦截 / 正面关门）。领先 ≥ `DEF_APPROACH_SCALE_M` 即为满。
    fn approach(&self) -> f64 {
        clamp01(self.depth_lead_m / DEF_APPROACH_SCALE_M)
    }

    /// **坏角度** ∈ [0,1]（`score_tackle` 的 `bad_angle` 项）：防守者在持球者身后（回追）越远
    /// 越高——背后铲球容易犯规/失位，是**犯规的入口**（`score_foul` 无此项）。
    fn bad_angle(&self) -> f64 {
        clamp01(-self.depth_lead_m / DEF_APPROACH_SCALE_M)
    }

    /// 跟防距离契合度 ∈ [0,1]：距理想距离（`DEF_JOCKEY_IDEAL_M`）越远越低；
    /// ≤ `DEF_JOCKEY_IDLE_MIN_M`（已贴身，该去抢）→ 0。
    fn distance_fit(&self) -> f64 {
        let d = self.dist_m;
        if d <= DEF_JOCKEY_IDLE_MIN_M {
            0.0
        } else if d <= DEF_JOCKEY_IDEAL_M {
            (d - DEF_JOCKEY_IDLE_MIN_M) / (DEF_JOCKEY_IDEAL_M - DEF_JOCKEY_IDLE_MIN_M)
        } else {
            clamp01(1.0 - (d - DEF_JOCKEY_IDEAL_M) / DEF_PRESS_SCALE_M)
        }
    }
}

/// `score_tackle = base + eagerness + closeness·gain + goal_side_bonus - bad_angle
///                - cd·def_cd - pair_cd·pair_cd`（D2）。
/// 资格（D3）：≥ 抢断距离阈值 → 无资格（不产 tackle 事件）。
fn score_tackle(f: &DefensiveFeatures) -> f64 {
    if f.dist_m > TACKLE_DISTANCE_THRESHOLD_METERS {
        return f64::NEG_INFINITY;
    }
    BASE_DEF_TACKLE
        + TACKLE_EAGERNESS
        + f.tackle_closeness() * TACKLE_CLOSENESS_GAIN
        + f.approach() * TACKLE_APPROACH_GAIN
        - f.bad_angle() * TACKLE_BAD_ANGLE_PENALTY
        - f.tackle_cd_ratio * TACKLE_CD_PENALTY
        - f.pair_cd_ratio * TACKLE_PAIR_CD_PENALTY
}

/// `score_foul = base + danger·gain + closeness·gain - yellow_penalty - foul_cd·gain`（D2/D4）。
/// 资格：禁区外 + 贴身（≤ `FOUL_PRESS_DIST_M`）+ 全局犯规冷却已过（`foul_cd_ratio == 0`）。
/// 犯规无 `bad_angle` 惩罚 —— 这正是「被过掉的防守者只能拉人」的机制来源（见
/// `TACKLE_BAD_ANGLE_PENALTY`）。
fn score_foul(f: &DefensiveFeatures) -> f64 {
    if !f.foul_allowed || f.dist_m > FOUL_PRESS_DIST_M || f.foul_cd_ratio > 0.0 {
        return f64::NEG_INFINITY;
    }
    BASE_DEF_FOUL
        + f.danger * FOUL_DANGER_GAIN
        + f.foul_closeness() * FOUL_CLOSENESS_GAIN
        + f.bad_angle() * FOUL_BEATEN_GAIN
        - if f.yellowed { FOUL_YELLOW_PENALTY } else { 0.0 }
        - f.foul_cd_ratio * FOUL_CD_PENALTY
}

/// `score_contain = base + pressure_without_contact·gain`（D2）。
/// 封堵 = 中距延缓型防守（不进入接触距离，等队友回位）——`pressure_without_contact` 在
/// `DEF_CONTAIN_ZERO_M`(4m) 以内为 0、向 `DEF_CONTAIN_PEAK_M`(9m) 升满再向 12m 衰减，
/// 故它天然让位于更近的 contact 动作，只在 6-12m 的中距接管。
fn score_contain(f: &DefensiveFeatures) -> f64 {
    BASE_DEF_CONTAIN + f.pressure_without_contact() * CONTAIN_PRESS_GAIN
}

/// `score_jockey = base + fit·gain`（D2）。
/// 跟防 = 近身护送型防守（贴住但不进入抢断距离，把持球者往边路赶）——`distance_fit` 在
/// `DEF_JOCKEY_IDEAL_M`(4m) 附近最高，故它接管「贴身逼抢但没抢」的那一段距离。
fn score_jockey(f: &DefensiveFeatures) -> f64 {
    BASE_DEF_JOCKEY + f.distance_fit() * JOCKEY_FIT_GAIN
}

/// 得分最高的防守动作 + 其得分（并列取 `DefensiveAction` 声明序靠前者 → 确定性）。零 RNG。
///
/// **不既抢又犯（D2/D4）**：函数返回**恰好一个** `DefensiveAction`，调用方据此产恰好一个结算
/// （`resolve_action_opportunity` 的优先级里 Tackle/Foul 互斥）——同一机会点不可能既抢又犯。
///
/// 资格门槛（D3）：候选防守者超出就近阈值（`TACKLE_DISTANCE_THRESHOLD_METERS`）→ `None`
/// （沿用 2A 的「不跨半场逼抢」语义，此时也不该有 contain/jockey——没人在附近）。
fn select_defensive_action(f: &DefensiveFeatures) -> (DefensiveAction, f64) {
    if f.dist_m > TACKLE_DISTANCE_THRESHOLD_METERS {
        return (DefensiveAction::None, f64::NEG_INFINITY);
    }
    let mut best = (DefensiveAction::None, f64::NEG_INFINITY);
    for (action, score) in [
        (DefensiveAction::Tackle, score_tackle(f)),
        (DefensiveAction::Foul, score_foul(f)),
        (DefensiveAction::Contain, score_contain(f)),
        (DefensiveAction::Jockey, score_jockey(f)),
    ] {
        // 严格 `>`：并列时保留先声明的动作（Tackle > Foul > Contain > Jockey）。
        if score > best.1 {
            best = (action, score);
        }
    }
    best
}

/// 从 `MatchState` 提取候选防守者（`nearest_defender` 口径：排除门将/罚下/无该队语义）的
/// 防守几何特征。零 RNG、零状态。
fn defensive_features(st: &MatchState, defender_id: i32, victim_pos: (f64, f64)) -> DefensiveFeatures {
    let d_pos = st.pos[defender_id as usize];
    let dist_m = distance_meters(d_pos, victim_pos);
    let (danger, _, _) = opportunity_geometry(st, st.carrier);
    // 纵深领先（米）：防守者比持球者更靠近所攻球门的量。>0 = 正面拦在持球者与球门之间
    // （好角度 / 迎面逼近）；<0 = 在持球者身后（回追，坏角度）。沿进攻轴的真实米差。
    let home = st.possession == 0;
    let depth = |p: (f64, f64)| if home { p.0 } else { -p.0 };
    let depth_lead_m = (depth(d_pos) - depth(victim_pos)) * PITCH_LENGTH_M;
    DefensiveFeatures {
        dist_m,
        danger,
        depth_lead_m,
        tackle_cd_ratio: st.tackle_cooldown[defender_id as usize] as f64 / TACKLE_COOLDOWN_TICKS as f64,
        pair_cd_ratio: pair_cooldown_ratio(st, defender_id),
        foul_cd_ratio: st.foul_cooldown_ticks as f64 / FOUL_MIN_GAP_TICKS as f64,
        yellowed: st.has_yellow[defender_id as usize],
        // 禁区内防守犯规 = 点球（本试点不做）→ 不给犯规资格（同旧 `maybe_open_foul` 守卫）
        foul_allowed: dist_to_goal_m(st, st.carrier) > BOX_DIST_M,
    }
}

/// pair 级冷却的**剩余**比例 ∈ [0,1]（0 = 已到期 / 不是当前接触对）。
/// 只在 `(defender, victim)` 恰为最近那次接触对时非零——不同防守者之间不互相锁死（Q1 理由）。
/// **接触当刻最接近 1**（刚接触完，最该避免立刻再接触），随 `contact_age_ticks` 增长线性衰减，
/// 达到 `CONTACT_PAIR_COOLDOWN_TICKS` 后归 0（D1：pair 级 5-8 tick 窗口内降低再次接触，**到期恢复**）。
fn pair_cooldown_ratio(st: &MatchState, defender_id: i32) -> f64 {
    match st.last_contact_pair {
        Some((d, v)) if d == defender_id && v == st.carrier => {
            CONTACT_PAIR_COOLDOWN_TICKS.saturating_sub(st.contact_age_ticks) as f64
                / CONTACT_PAIR_COOLDOWN_TICKS as f64
        }
        _ => 0.0,
    }
}

/// 主场优势通道①：射门/头球判定窗口（goal 下界, saved 上界）。主队把握略高（goal 窗口上移 x，
/// off→goal 平移）；客队不压（CLINICAL_GOAL_PP_AWAY=0，客队进球不被机械压低）。saved 窗口宽保持 →
/// 双方 saved 占比稳定（门将扑救不受主场影响）。合并统计（home+away 合计）goal/saved/off 比例基本
/// 不变 → 不挤 P9 桶 L1 带（home/away 射门数不完全对称会有轻微净偏移，带内自证）。possession=射门方。
fn clinical_goal_window(possession: u32, goal_p: u64, saved_p: u64) -> (u64, u64) {
    let off = if possession == 0 { CLINICAL_GOAL_PP_HOME } else { CLINICAL_GOAL_PP_AWAY };
    let goal_lo = (goal_p as i64 + off).clamp(0, 100) as u64;
    let saved_hi = (goal_lo as i64 + saved_p as i64).clamp(0, 100) as u64;
    (goal_lo, saved_hi)
}

/// 进球后开球者/接球者选择：默认用固定 id（开球者 home 丢球→9 / away 丢球→12；接球者丢球方
/// 10/11），若默认者已被罚下则在该队外场（1-10 / 11-20）中按 id 顺序确定性取下一个未被罚下者。
/// 罚下球员不得成为开球者/接球者——否则会以 `subject`/`carrier` 身份重新进入比赛（P23）。
/// `avoid`：额外排除的 id（接球者选择时传开球者，避免 `from == to` 的自传退化——两 id 都是
/// 合法未罚下球员，P23 零参与不变量抓不到，需此处显式排除）。
/// 无人被罚下时恒返回 default_id → 不改变既有事件流。
fn kickoff_pick(st: &MatchState, default_id: i32, avoid: i32) -> i32 {
    if !st.sent_off[default_id as usize] && default_id != avoid {
        return default_id;
    }
    let (lo, hi) = if default_id <= 10 { (1, 10) } else { (11, 20) }; // 门将不参与开球
    let span = hi - lo + 1;
    for step in 1..span {
        let id = lo + (default_id - lo + step) % span;
        if !st.sent_off[id as usize] && id != avoid {
            return id;
        }
    }
    // 退化态：该队外场全部罚下或仅剩 avoid（规则上可达的边界——每队最多 10 张红牌，门将不产
    // 犯规）。门将恒不被罚下，由其顶上；优于返回已罚下球员或自传（那会违反 P23 不变量）。
    let gk = if default_id <= 10 { 0 } else { 21 };
    if gk != avoid { gk } else { default_id }
}

/// 找离位置 target 最近的防守方球员（tackle/拦截用：防守者只抢附近的人，避免跨半场狂奔）。
/// 用实时 pos[]（非静态站位）。`def_home` = 防守方是否 home。
/// 排除门将（home GK id=0，away GK id=21）——门将不参与抢断；排除罚下球员（红牌/二黄）。
/// 返回 (id, 位置, 距离米)。
fn nearest_defender(st: &MatchState, target: (f64, f64), def_home: bool) -> (i32, (f64, f64), f64) {
    // S2c：候选位置读 A1 桥后的 `st.pos_m`、距离米制；归一化入参在入口唯一换算。
    // 返回的位置仍是归一化（调用方/协议口径），由 m_to_norm 转回。
    let target_m = motion::metric::norm_to_m(target.0, target.1);
    let mut best = None;
    let mut best_dist = f64::MAX;
    for id in 0..22usize {
        if st.sent_off[id] { continue; } // 罚下球员不参与抢断/拦截
        let is_def = if def_home { id <= 10 } else { id >= 11 };
        if !is_def { continue; }
        // 门将不参与抢断（避免门将跑出禁区铲人）
        if id == 0 || id == 21 { continue; }
        let d = motion::metric::distance_m(st.pos_m[id], target_m);
        if d < best_dist {
            best_dist = d;
            best = Some((id as i32, st.pos_m[id]));
        }
    }
    let (id, p_m, dist) = match best {
        Some((id, p_m)) => (id, p_m, best_dist),
        // 退化态：防守方外场全部罚下（规则可达的极端——每队最多 10 张红牌，门将不产犯规）。
        // 门将恒不被罚下 → 由其顶上，保持函数 total（不 panic）且不返回罚下球员。
        // 距离必须按门将实际位置计算（否则 f64::MAX 会被调用方误判为"最远档"→ 强制远距抢断/
        // 最低拦截概率，见 tackle 槽与拦截分档）。
        None => {
            let gk = if def_home { 0usize } else { 21 };
            let p_m = st.pos_m[gk];
            (gk as i32, p_m, motion::metric::distance_m(p_m, target_m))
        }
    };
    (id, motion::metric::m_to_norm(p_m), dist)
}

/// 无球跑位目标：从当前位置随机方向碎步移动 OFF_BALL_RUN_DIST（1-2m），越界钳制。
/// 产出一条无球跑位事件：选一个非持球者随机碎步移动，并更新引擎 pos。
/// `exclude` = 额外排除的球员 id（-1 不排除；进球后重新开球前排除开球者）。
/// 返回事件时长（距离÷跑速）。
/// 持球者短带球（人球同步）：控球间隔内给持球者小幅盘带，避免其长时间静止
/// （用户报告"dribble 卡住不动"）。返回事件时长。
/// 用无球跑位事件填满 [t, t+span] 时间段，推进 t。事件按各自时长背靠背产出，
/// 中间留极小节奏停顿（0.1-0.4s），画面持续有动作。
/// `carrier_active` = true 时每 3 个队友跑位给持球者 1 个短带球（人球同步，持球者不静止）。
/// 进球后庆祝/准备期传 false（球在门内，持球者带球会瞬移球）。
/// 弹开点：被铲者位置 + 逼近方向垂线 × 距离。确定性选边，优先场内，越界钳制，零距离退化。
/// 与 viewer deflectPoint 同规则（保证两端一致）。
fn deflect_point(sx: f64, sy: f64, vx: f64, vy: f64, dist: f64, tackler: i32, victim: i32) -> (f64, f64) {
    let dx = vx - sx;
    let dy = vy - sy;
    let len = dx.hypot(dy);
    // 零距离（防守者已在被铲者脚下）时退化：视作从左侧逼近 → 弹开沿垂直方向，保证有方向
    let (ux, uy) = if len == 0.0 { (1.0, 0.0) } else { (dx / len, dy / len) };
    let cand1 = (vx - uy * dist, vy + ux * dist);
    let cand2 = (vx + uy * dist, vy - ux * dist);
    let in1 = cand1.0 >= 0.0 && cand1.0 <= 1.0 && cand1.1 >= 0.0 && cand1.1 <= 1.0;
    let in2 = cand2.0 >= 0.0 && cand2.0 <= 1.0 && cand2.1 >= 0.0 && cand2.1 <= 1.0;
    let loose = if in1 && !in2 {
        cand1
    } else if in2 && !in1 {
        cand2
    } else if in1 && in2 {
        // 都在场内：按球员 id 确定性选边（与 viewer deflectPoint 的 (tackler*7+victim*3)%2 一致）
        if (tackler * 7 + victim * 3) % 2 == 1 { cand2 } else { cand1 }
    } else {
        cand1
    };
    (loose.0.clamp(0.0, 1.0), loose.1.clamp(0.0, 1.0))
}

/// 抢断结算终点：让 subject(防守者) 与 carrier(被抢者) 在高亮结束时不重合（观感 bug：两圆点叠一个）。
/// success：防守者留接触点（随后争抢 loose）；被抢者沿"背离防守者"方向回撤 GAP（被断后踉跄/惯性）。
/// fail：被抢者留接触点（继续持球，main 恢复）；防守者停在被抢者外侧 GAP 处（逼抢不贴身）。
/// 全纯几何（无 RNG，保确定性）；返回 (subject 终点, carrier 终点)，均在界内。
fn tackle_settle_points(contact: (f64, f64), def_pos: (f64, f64), success: bool) -> ((f64, f64), (f64, f64)) {
    let gap = TACKLE_SETTLE_GAP_NORM;
    if success {
        // 被抢者回撤方向 = 接触点背离防守者（tackler 逼近方向延伸）；退化朝球场中心
        let dir = unit_from(def_pos, contact);
        (contact, offset_in_bounds(contact, dir, gap))
    } else {
        // 防守者所在侧 = 接触点指向防守者起点的方向；退化朝球场中心
        let dir = unit_from(contact, def_pos);
        (offset_in_bounds(contact, dir, gap), contact)
    }
}

/// 从 `from` 指向 `to` 的单位方向；退化（同点）时朝球场中心 (0.5,0.5)。
fn unit_from(from: (f64, f64), to: (f64, f64)) -> (f64, f64) {
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    let len = dx.hypot(dy);
    if len < 1e-9 {
        unit_toward_center(from)
    } else {
        (dx / len, dy / len)
    }
}

/// 朝球场中心 (0.5,0.5) 的单位方向（同点退化兜底；恰在中心时退化为 +y）。
fn unit_toward_center(p: (f64, f64)) -> (f64, f64) {
    let dx = 0.5 - p.0;
    let dy = 0.5 - p.1;
    let len = dx.hypot(dy);
    if len < 1e-9 { (0.0, 1.0) } else { (dx / len, dy / len) }
}

/// from 沿 dir 外推 dist 的界内点：主方向越界（极贴边）则退回球场中心方向，钳制在 [0,1]。
fn offset_in_bounds(from: (f64, f64), dir: (f64, f64), dist: f64) -> (f64, f64) {
    let cand = (from.0 + dir.0 * dist, from.1 + dir.1 * dist);
    if cand.0 >= 0.0 && cand.0 <= 1.0 && cand.1 >= 0.0 && cand.1 <= 1.0 {
        return cand;
    }
    let cdir = unit_toward_center(from);
    let c = (from.0 + cdir.0 * dist, from.1 + cdir.1 * dist);
    // 朝中心的方向在极靠边时仍可能被 clamp 截短（`dist` 被吃掉一部分），导致「结算间距
    // 退化」——退化为**沿边界切向**（把位移转 90°）直到落回场内，保住 `dist` 的量级。
    let clipped = (c.0.clamp(0.0, 1.0), c.1.clamp(0.0, 1.0));
    if same_team_dist_m(from, clipped) + 1e-9 >= dist {
        return clipped;
    }
    let tang = (-cdir.1, cdir.0);
    let t = (from.0 + tang.0 * dist, from.1 + tang.1 * dist);
    let tc = (t.0.clamp(0.0, 1.0), t.1.clamp(0.0, 1.0));
    if same_team_dist_m(from, tc) + 1e-9 >= dist {
        return tc;
    }
    // 切向也被截（角点退化）：尽量远离 from 取场内最远点。
    let corners = [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)];
    let mut best = clipped;
    let mut best_d = f64::MAX;
    for c in corners {
        let d = same_team_dist_m(from, c);
        if d >= dist && d < best_d { best = c; best_d = d; }
    }
    best
}

/// 找离位置 pos 最近的队友（pass 用：传球者把球传给附近的人，避免乱传给远端的"看起来像对手"的位置）
/// from_id = 传球者，排除自己。用**当前** pos[]（实时位置）选人，
/// 而非静态站位——Phase C 的 off_ball_run 让球员漂移，若用静态站位选人，
/// 接球者会在极短球飞行时间内被迫冲刺超远距离（审阅 major：receiver sprint）。
/// 传球/发球目标选择（含角球/界外球/头球摆渡）。罚下球员（红牌/二黄）不得成为目标
/// ——否则其随后会成为 carrier（PassCaught → main.subject），重新"上场"。
fn nearest_teammate(st: &MatchState, from_pos: (f64, f64), home: bool, from_id: i32) -> (i32, (f64, f64)) {
    // S2c：候选位置读 `st.pos_m` + 米制距离；`from_pos` 是归一化旧口径，入口唯一换算。
    // 返回的位置转回归一化（协议/落点几何仍用归一化）。
    let from_m = motion::metric::norm_to_m(from_pos.0, from_pos.1);
    let mut best = None;
    let mut best_dist = f64::MAX;
    for id in 0..22usize {
        let is_teammate = if home { id <= 10 } else { id >= 11 };
        if !is_teammate || id as i32 == from_id { continue; }
        if st.sent_off[id] { continue; } // 罚下球员不接球
        let d = motion::metric::distance_m(st.pos_m[id], from_m);
        if d < best_dist {
            best_dist = d;
            best = Some((id as i32, st.pos_m[id]));
        }
    }
    match best {
        Some((id, p_m)) => (id, motion::metric::m_to_norm(p_m)),
        // 退化态：己方外场全部罚下。门将恒不被罚下 → 由其接球；若传球者本人就是门将
        // （无队友可传），返回自身位置保持 total（不 panic、不返回罚下球员）。
        None => {
            let gk = if home { 0i32 } else { 21 };
            if gk != from_id {
                (gk, motion::metric::m_to_norm(st.pos_m[gk as usize]))
            } else {
                (from_id, from_pos)
            }
        }
    }
}

/// 传球落点：在传球者与接球者之间，偏向接球者前方（lead）
fn lead_point(from: (f64, f64), to: (f64, f64), lead: f64) -> (f64, f64) {
    let x = from.0 + (to.0 - from.0) * (0.6 + lead);
    let y = from.1 + (to.1 - from.1) * (0.6 + lead);
    (clamp01(x), clamp01(y))
}

/// 射门目标（按 result 区分，P6）：goal/saved 瞄准球门（y 在球门范围 0.455-0.545）；
/// off_target 擦柱偏出一点点（y 贴近球门边缘外侧 0.40-0.445 / 0.555-0.60，约偏出 0.7-3.7m）
fn shot_target(rng: &mut SeededRng, home: bool, result: &str) -> (f64, f64) {
    let x = if home { 0.98 } else { 0.02 };
    if result == "off_target" {
        // 打偏：擦着门柱偏出（球门范围 0.455-0.545，偏出 0.01-0.055 ≈ 0.7-3.7m，视觉"差一点点进门"）
        let high = rng.next_u64() % 2 == 0;
        let y = if high {
            0.555 + (rng.next_u64() % 5) as f64 / 100.0 // 0.555-0.60 偏高偏出
        } else {
            0.40 + (rng.next_u64() % 5) as f64 / 100.0 // 0.40-0.445 偏低偏出
        };
        (x, clamp01(y))
    } else {
        // goal/saved：瞄准球门范围内（y 0.455-0.545）
        let y = 0.455 + (rng.next_u64() % 10) as f64 / 100.0;
        (x, clamp01(y))
    }
}

fn clamp01(v: f64) -> f64 {
    if v < 0.0 { 0.0 } else if v > 1.0 { 1.0 } else { v }
}

/// 提交边界的**表示层**钳制：只吸收浮点求和噪声 `|越界| ≤ 1e-12`。
/// 更大的越界是运动/几何错误，必须断言暴露，不能被全局 clamp 掩盖。
fn clamp01_repr(v: f64) -> f64 {
    if v < 0.0 {
        assert!(
            v >= -1e-12,
            "表示层位置越界（<0）：{v}——只允许 ±1e-12 浮点噪声；更大越界是几何错误"
        );
        0.0
    } else if v > 1.0 {
        assert!(
            v <= 1.0 + 1e-12,
            "表示层位置越界（>1）：{v}——只允许 ±1e-12 浮点噪声；更大越界是几何错误"
        );
        1.0
    } else {
        v
    }
}

/// 射门终点 y 夹回 **result 对应的带**（L2 不变量 `shot_target_violations`）：射门「落点在其
/// result 该在的带内」是**定义性质**——goal/saved 必须在两柱之间（0.455–0.545）、off_target
/// 必须擦柱偏出（偏低 0.40–0.445 / 偏高 0.555–0.60）。这与 `emit_shot_*` 把 x 夹回门线**同源**。
///
/// 为什么需要：`separate_target_point`（门将↔本方队友米制间距，P34 #53）会推移门将扑救终点
/// ——该终点就是**球在门线上的落点**（finalize 写 `st.ball_pos`，非门将身体位置）。若队友
/// 贴柱，落点会被推出门柱之外（实测 seed 234 的 header goal：aim y=0.455 → 分离后
/// 0.4548 < 0.4549 下界）。分离是「间距」的目的，不该把 **已判定为 on-target 的射门**改成
/// 落在门外（否则「goal/saved」与落点自相矛盾）。
///
/// ⚠️ **取舍（如实记录）**：夹回会**部分抵消** #53 那次分离——极端情形（队友正贴柱、分离
/// 位移较大）下，落点可能仍 < 2.14m 于该队友。当前**没有任何自动门**断言「扑救落点 ↔ 队友
/// 米制间距」（`realism.rs` 只查落点是否在 result 对应的带内），故该残余不产生红。
/// 但夹回量在实测里极小（本例 0.0002），且 x 已被夹回门线、分离量本就主要被丢弃——故
/// 以「落点在带内」（定义性质、有 L2 硬门）优先。
///
/// `aimed_y` 用于判定 off_target 落在球门哪一侧（偏低/偏高），取夹回带时保持同一侧。
fn clamp_shot_y(result: &str, aimed_y: f64, y: f64) -> f64 {
    match result {
        "goal" | "saved" => y.clamp(0.455, 0.545),
        "off_target" => {
            if aimed_y < 0.5 { y.clamp(0.400, 0.445) } else { y.clamp(0.555, 0.600) }
        }
        _ => y,
    }
}

/// P27：出界 detail → 协议 `out_side` 枚举（"goal_line" 底线 / "sideline" 边线）。
/// detail 唯一取值为 out_goal_line / out_sideline（既有引擎编码），故映射是全的。
fn out_side_of(detail: &str) -> &'static str {
    if detail == "out_goal_line" { "goal_line" } else { "sideline" }
}

// ---- 犯规/纪律牌：判定链（全部走 SeededRng，同 seed 同流）----

/// 犯规类型（foul 事件 detail 枚举：foul_tackle/foul_hold/foul_push/foul_trip/foul_handball）。
fn roll_foul_type(rng: &mut SeededRng) -> &'static str {
    let roll = rng.next_u64() % 100;
    if roll < FOUL_TYPE_TACKLE_P {
        "foul_tackle"
    } else if roll < FOUL_TYPE_TACKLE_P + FOUL_TYPE_HOLD_P {
        "foul_hold"
    } else if roll < FOUL_TYPE_TACKLE_P + FOUL_TYPE_HOLD_P + FOUL_TYPE_PUSH_P {
        "foul_push"
    } else if roll < FOUL_TYPE_TACKLE_P + FOUL_TYPE_HOLD_P + FOUL_TYPE_TRIP_P + FOUL_TYPE_PUSH_P {
        "foul_trip"
    } else {
        "foul_handball"
    }
}

/// 掷卡决定（原始概率，未含二黄升级）。‰档：红牌 CARD_RED_P 独立于黄牌（与真实"直红"一致）；
/// 无牌犯规不产卡字段。
fn roll_foul_card(rng: &mut SeededRng) -> Option<&'static str> {
    let roll = rng.next_u64() % 1000;
    if roll < (CARD_RED_P * 1000.0) as u64 {
        Some("red")
    } else if roll < (CARD_RED_P * 1000.0) as u64 + (CARD_YELLOW_P * 1000.0) as u64 {
        Some("yellow")
    } else {
        None
    }
}

/// 应用纪律牌到状态：黄牌记到球员；同人第二黄 → 升级红牌罚下；红牌直接罚下。
/// 返回实际出示的卡（viewer 展示）：黄牌二犯升级返回 "red"（事件 card=red）。
fn apply_card(st: &mut MatchState, fouler: i32, card: Option<&'static str>) -> Option<&'static str> {
    if card.is_none() {
        return None;
    }
    let i = fouler as usize;
    if card == Some("red") {
        st.sent_off[i] = true;
        return Some("red");
    }
    if st.has_yellow[i] {
        st.sent_off[i] = true;
        return Some("red"); // 二黄变红：罚下，事件按红牌展示
    }
    st.has_yellow[i] = true;
    Some("yellow")
}

/// 产出一条犯规 + 进入任意球重开准备期。
/// 犯规主体 = 贴身防守者（def），位置 = 持球者（被犯规方 carrier）脚下（任意球重开点）。
/// 牌语义：subject 吃牌；红/二黄后 subject 罚下。任意球重开给当前 possession（被犯规方）。
/// 之后由 restart_prep 驱动：被犯规方就近球员走向犯规点，发短任意球（pass detail=free_kick）。
// P15：`obs` 是贯穿全引擎提交点的观察 recorder（同 `intercept_pass_highlight` 等既有先例），
// 它把本函数从 7 个参数顶到 8 个——与文件里既有的三处 `too_many_arguments` 同理，
// 拆参数包只会让调用点更难读。
#[allow(clippy::too_many_arguments)]
fn emit_foul_and_free_kick(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<Event>,
    t: f64,
    carrier: i32,
    spot: (f64, f64),
    def: i32,
    obs: &mut observation::BehaviorObservationRecorder,
) {
    let detail = roll_foul_type(rng);
    let card = roll_foul_card(rng);
    let shown = apply_card(st, def, card);
    // foul 事件：subject=犯规者，x/y=犯规点（= 持球者位置），carrier=被犯规者（可空：无持球犯规）。
    // card 缺省表示无牌犯规；有牌才输出 card 字段（协议最小同步）。
    let mut e = Event {
        t, type_: EventType::Foul, subject: def,
        x: spot.0, y: spot.1,
        carrier: Some(carrier),
        detail: Some(detail.to_string()),
        ..Event::default()
    };
    if let Some(c) = shown {
        e.card = Some(c.to_string());
    }
    events.push(e);
    // 进入任意球重开：球放犯规点，被犯规方（当前 possession）就近球员走向犯规点发球。
    // 注意：不 pos-sync 犯规者到犯规点——犯规者保持其真实缠斗位置，后续 restart beat 的 mover
    // 从该位置出发，viewer 保持上拍末态到重开 beat 天然连续（pos-sync 会在非豁免的下一拍露出跳变）。
    // P30（D1）：三层 cooldown 的第三层（全局犯规冷却）+ pair 级接触冷却（犯规也是一次接触）
    // + defender 级冷却（犯规者本人也要冷却，与抢断共用同一 defender 冷却数组）。
    st.foul_cooldown_ticks = FOUL_MIN_GAP_TICKS;
    st.tackle_cooldown[def as usize] = TACKLE_COOLDOWN_TICKS;
    st.last_contact_pair = Some((def, carrier));
    st.contact_age_ticks = 0;
    st.carrier = -1;
    set_ball_pos_norm(st, spot);
    let kicker = nearest_in_team(st, spot, st.possession);
    // P15 §7「foul」：判罚确认时释放控制并关闭开放 episode（原因 `foul`），创建任意球重开。
    // **同时**记 `restart_preparation_started`——犯规路径没有对应的哨声或事件提交点
    // （引擎在此直接建 `restart_prep`），故必须显式准备（见 observation 模块头坑 1）。
    // 受益方 = 被犯规方 = `st.possession`（犯规不切球权，球权仍在被犯规方）。
    //
    // **本段的书写顺序 = 领域事实顺序**：先 `dead_ball_started`（哨停），再
    // `restart_preparation_started`（准备），最后才落到 `st.restart_prep`（状态）。读起来与
    // §6.2 的生命周期表同序，为后续演进留出可读的骨架。
    //
    // ⚠️ **但这只是书写约定，没有行为判别力**（2026-09-24 独立 mutation 实测）：把
    // `st.restart_prep = Some(..)` 整体提到两次 `obs.*` **之前**，全量 `cargo test`
    // （211 + 7 + 4）**仍全绿**——两次 `obs.*` 与赋值之间没有任何代码读 `restart_prep`，
    // 而 tick 顶部的 1b 分支（`if st.restart_prep.is_some() { advance_restart_prep(..); return }`）
    // 早已在本函数被调用**之前**判定过：`restart_prep` 一旦存在，接管发生在**下一 tick**，
    // 本拍落在哪一行都不产生可观察差异。
    //
    // 故**不得**把这里的行序说成「否则会走成 `RestartPreparation → DeadBall →
    // RestartPreparation`」或「否则让 `SupersededByDeadBall` 永不出现在引擎里、设计缺口被掩盖」
    // ——那是错误的因果（两句顺序在当前 engine 中不可观测）。`SupersededByDeadBall` 在生产
    // 不可达的真正依据是 design §15 A9-2 的**结构理由**（每个死球结果都在同一 tick 内建立
    // 对应重开；一次 `finalize_highlight` 至多产一个死球结果），与赋值行序无关。
    let foul_team = obs_team(st.possession);
    obs.dead_ball_started(
        observation::ObservedTime::state_commit(t),
        observation::DeadBallReason::Foul,
        Some((foul_team, observation::RestartKind::FreeKick)),
        observation::EpisodeEndReason::Foul,
        observation::ControlFactBasis::EngineState,
    );
    obs.restart_preparation_started(
        observation::ObservedTime::state_commit(t),
        foul_team,
        observation::RestartKind::FreeKick,
        observation::ControlFactBasis::RestartRule,
    );
    st.restart_prep = Some(RestartPrep {
        player: kicker,
        target: spot,
        stand: spot,
        kind: RestartKind::FreeKick,
        ticks: 0,
    });
    // 犯规事件（本函数开头 push 的那条）是这一组事实（死球 + prep）的共同来源。
    // 用它的下标而不是此刻的 `events.len() - 1`：后者可能已被随后追加的 beat 顶掉。
    let foul_event = events.iter().rposition(|e| e.type_ == EventType::Foul);
    obs_bind(events, obs, foul_event);
    // 犯规 tick 不产 beat（同进球后 kickoff 发球 tick）：哨停后走位由 restart_prep beat 表达。
    let _ = rng;
}

/// 暴露默认站位 JSON（B1：viewer 需要 22 球员初始位置）。
/// 格式：[{id,team,x,y}, ...]
pub fn default_lineup_json() -> String {
    let lineup = default_lineup();
    let parts: Vec<String> = lineup.iter().map(|p| {
        let team = if p.id <= 10 { "home" } else { "away" };
        format!("{{\"id\":{},\"team\":\"{}\",\"x\":{:.4},\"y\":{:.4}}}", p.id, team, p.x, p.y)
    }).collect();
    format!("[{}]", parts.join(","))
}

/// **仅测试用**的归一化→motion 同步：旧 S2a/S2c 测试直接改 `st.pos` 后调用本函数，
/// 让 planner 读到对应 `pos_m/ball_m`。**生产段没有它**——生产位置写入必须经
/// [`set_player_pos_norm`]/[`set_ball_pos_norm`]（`zero_pos_m_bridge_references` 守）。
#[cfg(test)]
fn sync_pos_m_from_pos(st: &mut MatchState) {
    for id in 0..22usize {
        let p_m = motion::metric::norm_to_m(st.pos[id].0, st.pos[id].1);
        st.pos_m[id] = p_m;
        st.motion[id].pos_m = p_m;
        st.motion[id].vel_mps = (0.0, 0.0);
    }
    let b_m = motion::metric::norm_to_m(st.ball_pos.0, st.ball_pos.1);
    st.ball_m = b_m;
    st.ball_motion.pos_m = b_m;
    st.ball_motion.vel_mps = (0.0, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// P15（#8）接线守卫：**终场时间只有一个来源——正式事件流里的尾哨**。
    ///
    /// 为什么必须是源码守卫而不是行为测试：本引擎恰好在 `config.match_duration_seconds` 处推
    /// 尾哨，于是 `whistle.t == config` 在真实路径上恒成立 —— 旧实现
    /// `recorder.full_time(config.match_duration_seconds)` 与正确接线**观测等价**，任何黑盒断言
    /// 都区分不了（这正是审阅发现「测试无判别力」的根因）。`commit_stream_end_boundary` 只收
    /// `events`、不收时长参数，所以「来源」这件事只能靠接线层来守：
    /// 本测试扫描 `simulate_with_behavior_observations` 的函数体，钉住它
    /// ① 不直接调 `full_time`（免得绕过那个不接收时长的收敛点）、
    /// ② 不读 `config.match_duration_seconds`、
    /// ③ 确实经 `observation::commit_stream_end_boundary` 提交边界。
    /// 判别力见 observation.rs 里 `full_time_time_comes_from_the_formal_whistle_not_config`
    /// 的手工 `whistle@123.0` 流。
    #[test]
    fn p15_full_time_source_is_the_stream_not_the_config_duration() {
        let src = include_str!("lib.rs");
        let prod = src.split("#[cfg(test)]").next().expect("源文件应有测试段");
        let fname = "pub fn simulate_with_behavior_observations(";
        let i = prod
            .find(fname)
            .unwrap_or_else(|| panic!("找不到 {}（函数改名？守卫失效）", fname));
        let body = &prod[i..];
        // 函数体到下一个顶层 `fn ` 或文件末尾（签名多行，故按下一个 `\nfn ` / `\npub fn ` 截取）。
        let next = body[1..]
            .find("\nfn ")
            .map(|k| k + 1)
            .or_else(|| body[1..].find("\npub fn ").map(|k| k + 1))
            .unwrap_or(body.len());
        let body = &body[..next];
        assert!(
            body.contains("observation::commit_stream_end_boundary("),
            "opt-in 路径必须经 `commit_stream_end_boundary` 提交流末边界（它不接收时长参数，\
             是「终场时间只有一个来源」的结构性保证）"
        );
        for forbidden in [".full_time(", "match_duration_seconds"] {
            assert!(
                !body.contains(forbidden),
                "`simulate_with_behavior_observations` 出现 `{}`——终场时间不得绕过事件流取自 \
                 config 长度，也不得直接调 full_time（见 observation 模块头坑 6）",
                forbidden
            );
        }
    }

    /// P15（Slice 2）接线守卫：**recorder 不得进入任何决策路径**。
    ///
    /// design §4 的硬约束是「recorder 不成为第二个比赛状态机、不参与决策」。它没法靠行为测试
    /// 守——recorder 若只是「读了但没影响输出」，事件流照样逐字节相同；而一旦它开始影响决策，
    /// 症状是 RNG 流漂移，与「P15 之外的改动」无法区分。
    ///
    /// 因此扫源码，钉住三件事：
    /// ① `simulate()` 传的是 `disabled()`（正式路径零观察、开销近零，见 design §15 A9-9）；
    /// ② `match_events` 里**没有**读 recorder 状态的分支（`.is_enabled()` /
    ///    `.state()` / `.facts()` / `.episodes()` / `.restarts()`）——只允许 `obs.<命令>(...)` 与
    ///    把它按值往下一层传；
    /// ③ `match_events` / `tick` 里没有 RNG 消费被 recorder 影响（`rng` 与 `obs` 不得出现在
    ///    同一行的条件表达式里）。
    #[test]
    fn p15_recorder_stays_out_of_the_decision_path() {
        let src = include_str!("lib.rs");
        let prod = src.split("#[cfg(test)]").next().expect("源文件应有测试段");

        // ① 正式路径必须是 disabled recorder。
        let sim = prod
            .find("pub fn simulate(seed: u64, config: MatchConfig) -> String {")
            .expect("找不到 simulate（函数改名？守卫失效）");
        let sim_body = &prod[sim..sim + 400];
        assert!(
            sim_body.contains("BehaviorObservationRecorder::disabled()"),
            "`simulate()` 必须传 disabled recorder（正式路径零观察）；实际片段 = {:?}",
            sim_body
        );

        // ② `match_events` 不得读 recorder 状态做判断。
        let me = prod
            .find("fn match_events_with_probe(")
            .expect("找不到 match_events_with_probe（函数改名？守卫失效）");
        let me_body = &prod[me..];
        let me_end = me_body[1..]
            .find("\nfn ")
            .map(|k| k + 1)
            .unwrap_or(me_body.len());
        let me_body = &me_body[..me_end];
        for forbidden in [
            "obs.is_enabled()",
            "obs.state()",
            "obs.facts()",
            "obs.episodes()",
            "obs.restarts()",
            "obs.gap_count()",
            "obs.invariant_violations()",
        ] {
            assert!(
                !me_body.contains(forbidden),
                "`match_events` 出现 `{}`——recorder 只能被调用、不得参与决策",
                forbidden
            );
        }
        // 反向定位（防御网）：`match_events` 里**应当**有 recorder 的调用点，否则上面的禁止
        // 清单在「变量改名」后依旧全绿而在「接线被整体删掉」时也全绿——那是空转守卫。
        assert!(
            me_body.contains("obs."),
            "`match_events` 里找不到任何 `obs.` 调用（接线被删？守卫失效）"
        );

        // ③ **读 recorder 状态只允许发生在观察层自己的函数里**（`obs_*` 辅助族）。
        //
        // 这是能真正守住「recorder 不参与决策」的那条线：把 recorder 当**输出 sink**（调它的
        // 命令、按值往下一层传）永远是合法的，无所谓在哪个函数里；但**读它的状态**一旦出现在
        // 比赛逻辑函数里，就具备了「据此改变决策/RNG」的能力。
        // 实测第一版写成「RNG 与 obs 不得同行」——太粗：`emit_tackle_highlight_impl(st, rng,
        // events, t, defender, obs)` 这种正常传参会被误报，而真正危险的
        // `if obs.is_enabled() { rng.next_u64() }` 反而可以靠换行绕过。
        // 覆盖 recorder 的**全部**读方法（含 `DiagnosticMatch` 侧的同族 API——
        // `terminal_state` / `invalid_violations` / `gap_reason_counts` 同样是「读观察状态」）。
        const RECORDER_READS: [&str; 14] = [
            ".is_enabled()",
            ".state()",
            ".facts()",
            ".episodes()",
            ".restarts()",
            ".gap_count()",
            ".invariant_violations()",
            ".terminal_state()",
            ".gap_reason_counts()",
            ".is_coherent()",
            ".event_index_binding_suspended()",
            ".state_snapshots()",
            // P124（#124）的意图观测读取口——与 `state_snapshots()` 同族。
            ".intent_snapshots()",
            ".defensive_intents()",
        ];
        // 按顶层 `fn ` 切块，函数名取紧随其后的标识符。
        let mut chunks: Vec<(String, String)> = Vec::new();
        let mut cur_name: Option<String> = None;
        let mut cur = String::new();
        for line in prod.lines() {
            if let Some(rest) = line.strip_prefix("fn ").or_else(|| {
                // 允许 `pub fn ` / `pub(crate) fn ` 等形式
                line.find(" fn ").map(|i| &line[i + 4..])
            }) {
                if let Some(name) = rest.split(['(', '<', ' ']).next() {
                    if !name.is_empty() {
                        if let Some(n) = cur_name.take() {
                            chunks.push((n, std::mem::take(&mut cur)));
                        }
                        cur_name = Some(name.to_string());
                    }
                }
            }
            cur.push_str(line);
            cur.push('\n');
        }
        if let Some(n) = cur_name {
            chunks.push((n, cur));
        }
        // **判据是「谁在读」，不是「名字像不像观察层」**。
        //
        // 旧实现按 `obs_` 前缀豁免，于是 `fn obs_restart_open(obs) -> bool { obs.restarts()... }`
        // 这种「名字像观察层、实际被 `finalize_highlight` 调用来决定语义」的函数被整体放过
        // （审阅实测：往 finalize 里插 `if obs_restart_open(obs) { st.home_score += 1 }`，
        // 守卫与 golden 全绿）。改为**让 `lib.rs` 里除了 `obs_bind*`（纯写入，不读）之外
        // 没有任何函数读 recorder 状态**——连观察辅助函数也不读。所有需要「按观察状态决定
        // 记录什么」的逻辑都搬进 recorder 自己（例如 `EventIndexTarget::LastFactOfKind`），
        // 于是这条守卫变成一句无例外的全量断言。
        const WRITE_ONLY_HELPERS: [&str; 5] = [
            "obs_bind",
            "obs_bind_objects",
            "obs_bind_last",
            "obs_bind_last_objects",
            "obs_last_event",
        ];
        // S3b 的 RNG 读数辅助：只读 `SeededRng::state()`（测试构建）以证明子步/beat 不消费
        // RNG；它**不接触 recorder**。这是 `.state()` 文本命中的唯一白名单，且要求函数体
        // 确实只出现 `SeededRng`（防止将来把 recorder 读取藏进同名函数）。
        const RNG_ONLY_HELPERS: [&str; 1] = ["rng_state_of"];
        for (name, body) in &chunks {
            if WRITE_ONLY_HELPERS.contains(&name.as_str()) {
                continue; // 纯写入辅助（不读观察状态）
            }
            if RNG_ONLY_HELPERS.contains(&name.as_str()) {
                assert!(
                    body.contains("SeededRng") && !body.contains("obs"),
                    "RNG-only 白名单函数 `{name}` 必须只读 SeededRng、不得接触 recorder"
                );
                continue;
            }
            // **先剥注释**：本守卫自己的文档里就写着 `.is_enabled()` 这些串，
            // 不剥的话「解释这条规则的注释」会被当成违规代码（实测：`MatchState::new`
            // 之后的辅助函数注释块让守卫误报）。
            let code: String = body
                .lines()
                .map(|l| l.split("//").next().unwrap_or(""))
                .collect::<Vec<_>>()
                .join("\n");
            for read in RECORDER_READS {
                assert!(
                    !code.contains(read),
                    "函数 `{}` 读取了 recorder 状态（`{}`）——只有 `obs_*` 观察辅助函数可以读；\
                     比赛逻辑不得据观察层状态改变决策或 RNG 消费",
                    name,
                    read
                );
            }
        }
        // 反证（防空转）：清单里的每个方法都必须**真实存在于 recorder 上**（否则
        // `RECORDER_READS` 可能是拼错的死字符串——「lib.rs 没读」与「名字写错了」就分不开）。
        // 查的是**定义**（`pub fn <name>(`）而不是调用点：本约束只针对 `lib.rs`
        // （比赛逻辑所在），recorder 内部读自己的字段是它的本职。
        let obs_prod = include_str!("observation.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("observation.rs 应有测试段");
        for read in RECORDER_READS {
            let name = read.trim_start_matches('.').trim_end_matches("()");
            assert!(
                obs_prod.contains(&format!("pub fn {}(", name)),
                "`observation.rs` 里没有 `pub fn {}`——`RECORDER_READS` 清单已过期（守卫在空转）",
                name
            );
        }
        // **反向覆盖（防空转）**：`RECORDER_READS` 是**手写清单**，它只能证明「清单里的这些读
        // 方法没被 lib.rs 读到」，**不能**证明「将来新增的读方法也会被抓到」。反证方式：把
        // **recorder 自己**（`impl BehaviorObservationRecorder`）里「读状态」的 `pub fn`
        // 枚举出来，逐个要求在清单里。
        //
        // 只看 recorder 的 impl 块，不看同文件其它类型的 `pub fn`——`ObservedTime::is_finite`
        // 这类名字同样命中启发式，但它是值对象的方法、lib.rs 读它不构成「读观察状态」
        // （实测：不限范围会把 `is_finite` 误报成缺口）。
        //
        // 判据故意取得很窄，避免误报（本测试的目的是「新增读方法时当场红」，不是完备的接口
        // 分类器）：凡是返回类型里出现 `&BehaviorControlState` / `&[`（借出内部视图）/
        // 返回 `bool` 且以 `is_` / `event_index_binding_` 开头 / 方法名以 `_count` 结尾或
        // 名字里含 `violations`，都算「读」。
        //
        // **这条反证本身也不是结构证明**：判据是名字与签名的启发式，一个返回 `Vec<usize>` 的
        // 新读方法（名字两者都不沾）仍会漏过。因此 §15 A9-7 把「用什么接口隔离」留成了后续
        // 议题（见 tasks）——本守卫的定位是**回归下限**，不是「所有未来读方法都被捕获」的证明。
        let impl_start = obs_prod
            .find("impl BehaviorObservationRecorder {")
            .expect("找不到 recorder 的 impl 块（改名？守卫失效）");
        // 该 impl 块没有嵌套块，故第一个行首 `}` 就是它的结尾。
        let rec_impl = &obs_prod[impl_start..];
        let impl_end = rec_impl
            .find("\n}\n")
            .expect("找不到 recorder impl 块的结尾（结构变了？守卫失效）");
        let rec_impl = &rec_impl[..impl_end];
        let mut derived: Vec<String> = Vec::new();
        for chunk in rec_impl.split("pub fn ").skip(1) {
            let name = chunk
                .split(['(', '<', ' '])
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if name.is_empty() {
                continue;
            }
            let sig: String = chunk.chars().take_while(|c| *c != '\n').collect();
            let looks_like_read = sig.contains("-> &BehaviorControlState")
                || sig.contains("-> &[")
                || (sig.contains("-> bool")
                    && (name.starts_with("is_") || name.starts_with("event_index_binding_")))
                || name.ends_with("_count")
                || name.contains("violations");
            if looks_like_read {
                derived.push(name);
            }
        }
        for name in &derived {
            let probe = format!(".{}()", name);
            assert!(
                RECORDER_READS.contains(&probe.as_str()),
                "`observation.rs` 的 `pub fn {}` 看起来会读观察状态，但 `RECORDER_READS` 里没有 \
                 `{}`——新增读方法必须同步登记，否则 lib.rs 将来读它不会被本守卫抓到",
                name,
                probe
            );
        }
        // 反证的反证：上面的启发式必须真的枚举出东西（否则 `looks_like_read` 写错也全绿）。
        assert!(
            derived.len() >= 8,
            "反向覆盖只枚举出 {} 个读方法（启发式写错？）：{:?}",
            derived.len(),
            derived
        );
    }

    /// P15（Slice 2）接线守卫：**尾部压缩边界必须真的登记，且登记早于排空循环**。
    ///
    /// Slice 1 的 `events_note_compaction_boundary` 是无副作用空实现，生产 opt-in 路径上
    /// `stable_event_prefix` 恒为 `None`、拒绝分支一次都不触发。Slice 2 把它接上——但**接线位置
    /// 同样是判据的一部分**：第一版用返回值把 `drain_start` 带出 `match_events`、在函数**返回之后**
    /// 才登记，于是排空期全程不受保护、且此后没有任何绑定会去查该边界（审阅实测：把登记改成
    /// 空操作，全部测试照旧全绿）。故本守卫钉住的是：
    /// ① `note_event_stream_compaction(drain_start)` 出现在 `while st.highlight.is_some()` **之前**；
    /// ② 它早于 `suspend_event_index_binding(true)`（暂停不得掩盖边界失效）；
    /// ③ 循环之后恢复暂停；
    /// ④ 拒绝分支（`EventIndexOutOfStableRange`）仍在 `observation.rs` 里、且 `lib.rs` 生产段
    ///    确实调用 `note_event_stream_compaction`。
    ///
    /// 行为侧的对应门是 `drain_period_bindings_are_suspended_not_gap_reported`
    /// （seed 33 上删掉暂停即产出 2 条 gap）——两条一起才既有「位置对」又有「真在跑」。
    /// P15（#8）：观测开销的口径测量（**不进 gate**，`#[ignore]`）。
    ///
    /// design §15 A9-9 只作「正式行为 / 事件流不变 + 观测关闭路径开销近零」这种**非绝对**表述，
    /// 不作性能承诺。这个 ignored 测试是那句表述背后的**可复现口径**：同 seed 集合、同 config，
    /// 直接比 `match_events` 在 `disabled()` / `enabled()` 两种 recorder 下的**纯引擎耗时**
    /// （不含 JSON 序列化——那才是 `simulate()` 的开销大头，`examples/p15_timing.rs` 的比值会被
    /// 它带偏，勿用它当口径）。
    ///
    /// 跑法：`cargo test --release --lib p15_observation_overhead_caliber -- --ignored --nocapture`
    /// 实测（release，seed 1..=20，dur 5400，2026-09-23）：关闭 913ms / 开启 936ms
    /// → **比值 ~1.03（+3%）**，产出 19,280 条事实。**不要**把任何阈值写成本测试的断言，
    /// 也不要把「+3%」当成跨机器承诺——机器/编译选项相关（见 A9-9）。
    #[test]
    #[ignore = "口径测量，不是门（见 A9-9）"]
    fn p15_observation_overhead_caliber() {
        let config = MatchConfig {
            match_duration_seconds: 5400.0,
            ..MatchConfig::default_()
        };
        let seeds: Vec<u64> = (1..=20).collect();
        // 预热
        for &s in seeds.iter().take(2) {
            let mut off = observation::BehaviorObservationRecorder::disabled();
            std::hint::black_box(match_events(s, config, &mut off));
            let mut on = observation::BehaviorObservationRecorder::enabled();
            std::hint::black_box(match_events(s, config, &mut on));
        }
        let t0 = std::time::Instant::now();
        for &s in &seeds {
            let mut off = observation::BehaviorObservationRecorder::disabled();
            std::hint::black_box(match_events(s, config, &mut off));
        }
        let off = t0.elapsed();
        let t1 = std::time::Instant::now();
        let mut facts = 0usize;
        for &s in &seeds {
            let mut on = observation::BehaviorObservationRecorder::enabled();
            let ev = match_events(s, config, &mut on);
            facts += on.facts().len();
            std::hint::black_box(ev);
        }
        let on = t1.elapsed();
        println!(
            "match_events 纯引擎耗时：关闭 {:?} / 开启 {:?} → 比值 {:.2}；产出事实 {} 条",
            off,
            on,
            on.as_secs_f64() / off.as_secs_f64(),
            facts
        );
    }

    #[test]
    fn p15_compaction_boundary_is_actually_registered() {
        let src = include_str!("lib.rs");
        let prod = src.split("#[cfg(test)]").next().expect("源文件应有测试段");
        let me = prod.find("fn match_events_with_probe(").expect("找不到 match_events_with_probe");
        let me_body = &prod[me..];
        let me_end = me_body[1..]
            .find("\nfn ")
            .map(|k| k + 1)
            .unwrap_or(me_body.len());
        let me_body = &me_body[..me_end];

        let drain_loop = me_body
            .find("while st.highlight.is_some()")
            .expect("找不到排空循环（结构变了？守卫失效）");
        let (head, tail) = me_body.split_at(drain_loop);
        assert!(
            head.contains("suspend_event_index_binding(true)"),
            "排空期之前必须先暂停事件下标绑定（否则排空期的绑定会被误判为稳定）"
        );
        assert!(
            tail.contains("suspend_event_index_binding(false)"),
            "排空期结束后必须恢复事件下标绑定"
        );
        // **边界必须在排空循环之前登记**——这是本守卫真正的判别力所在。
        // 旧实现把 `drain_start` 用返回值带出函数、在 `match_events` **返回之后**才登记，
        // 于是整段排空期从未受边界保护，而边界本身也再没有任何绑定会去查它（装饰性接线，
        // 审阅实测：把 `register` 改成空操作，全部测试照旧全绿）。
        assert!(
            head.contains("note_event_stream_compaction(drain_start)"),
            "压缩边界必须在**排空循环之前**登记到 recorder（推迟到循环之后 = 排空期不受保护、\
             且此后没有任何绑定会查它）"
        );
        // 顺序断言：登记必须早于暂停（两者都在循环之前，但相对次序也要对——
        // 先暂停再登记也能工作，但「先登记」让「暂停掩盖了边界失效」这件事不可能发生）。
        let reg = me_body.find("note_event_stream_compaction(drain_start)").unwrap();
        let sus = me_body.find("suspend_event_index_binding(true)").unwrap();
        assert!(reg < sus, "应先登记边界、再暂停绑定");
        // 反证（防空转）：`bind_event_index` 的压缩拒绝分支必须**存在**且被 `lib.rs` 依赖。
        // 本测试无法在真实 seed 上触发它（排空期的绑定已被暂停挡掉），所以守住「分支还在、
        // 且 observation.rs 里仍有它的测试」这一层——真正的行为验证在
        // `event_index_binding_is_guarded_against_tail_compaction`（手工边界）。
        let obs_src = include_str!("observation.rs");
        assert!(
            obs_src.contains("ObservationGapReason::EventIndexOutOfStableRange"),
            "`bind_event_index` 的压缩拒绝分支被删了？"
        );
        assert!(
            prod.contains("note_event_stream_compaction"),
            "`lib.rs` 生产段必须真的调用 `note_event_stream_compaction`（否则边界永不登记）"
        );
    }

    /// 主场优势通道语义（pilot 3）：两个通道都只改比较阈值、不增/减 RNG 消费，且主队方向不弱于客队。
    /// 纯函数/常量断言——不依赖具体 seed（机制偏置是统计性的，单 seed 事件流未必翻转）。
    /// 注：推进强度（carrier 前插率）因会大幅改写持球段 RNG 流→统计噪声大，标定中弃用，此处不设常量。
    #[test]
    fn home_advantage_channel_semantics() {
        // 通道① 机会把握：saved 窗口宽不变（门将扑救不随主客变化）；主队 goal 窗口上移、客队不压。
        let (h_lo, h_hi) = clinical_goal_window(0, 15, 30);
        let (a_lo, a_hi) = clinical_goal_window(1, 15, 30);
        assert_eq!(h_hi - h_lo, 30, "home saved 窗口宽应保持 30");
        assert_eq!(a_hi - a_lo, 30, "away saved 窗口宽应保持 30");
        // 2026-10-26 标定：关闭主队把握优势通道（本分支去荒谬化：主客转化补充相等）。
        assert_eq!(h_lo, 15, "home 禁区 goal 阈值不上移（CLINICAL_GOAL_PP_HOME=0）");
        assert_eq!(a_lo, 15, "away goal 阈值同样为 15（主客对称）");
        assert_eq!(CLINICAL_GOAL_PP_HOME, CLINICAL_GOAL_PP_AWAY, "本标定关闭主队转化优势（主客相等）");
        // 通道② 二点争顶：攻方 home 胜率 ≥ 攻方 away（主队无论攻防争顶更拼），都以 55 为中心对称。
        assert!(BATTLE_ATTACK_WIN_HOME >= BATTLE_ATTACK_WIN_AWAY, "攻方 home 争顶不应弱于攻方 away");
        assert!(BATTLE_ATTACK_WIN_HOME > 50 && BATTLE_ATTACK_WIN_AWAY > 50, "攻方胜率基线应 >50%");
        assert_eq!(BATTLE_ATTACK_WIN_HOME + BATTLE_ATTACK_WIN_AWAY, 110, "争顶偏移应围绕 55/45 对称");
    }

    fn json_events(s: &str) -> Vec<String> {
        // 把 "[{...},{...}]" 按顶层 `}` 深度感知拆分（正确处理 beat 的嵌套 movers/main/ball）
        let inner = s.trim_start_matches('[').trim_end_matches(']');
        let mut out = Vec::new();
        let mut depth = 0i32;
        let mut cur = String::new();
        for c in inner.chars() {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            cur.push(c);
            if c == '}' && depth == 0 {
                let trimmed = cur.trim().trim_start_matches(',').trim().to_string();
                if !trimmed.is_empty() {
                    out.push(trimmed);
                }
                cur.clear();
            }
        }
        out.retain(|e| !e.trim().is_empty());
        out
    }

    #[test]
    fn simulate_same_seed_deterministic() {
        let cfg = MatchConfig::default_();
        let a = simulate(42, cfg);
        let b = simulate(42, cfg);
        assert_eq!(a, b);
    }

    #[test]
    fn simulate_different_seed_differs() {
        let cfg = MatchConfig::default_();
        let a = simulate(42, cfg);
        let b = simulate(43, cfg);
        assert_ne!(a, b);
    }

    #[test]
    fn simulate_produces_minimal_match() {
        // P31：seed 7 在 2700s 内不出射门（删槽位后射门由 hazard 涌现、机会数随 seed 波动，
        // 短比赛可能整场无射门）。改用 90 分钟默认时长——本测试只验事件流**类型齐全**，不验频率。
        let cfg = MatchConfig { match_duration_seconds: 5400.0, demo_mode: false, model_version: MODEL_VERSION };
        let s = simulate(7, cfg);
        let types: Vec<String> = json_events(&s).iter().map(|e| type_of(e)).collect();
        // v2：kickoff + beat 节拍流 + pass/shot 高亮 + whistle + lineup；无顶层 dribble
        assert!(types.iter().any(|t| t == "kickoff"));
        assert!(types.iter().any(|t| t == "pass"));
        assert!(types.iter().any(|t| t == "shot"));
        assert!(types.iter().any(|t| t == "whistle"));
        assert!(types.iter().any(|t| t == "lineup"));
        assert!(types.iter().any(|t| t == "beat"));
        assert!(!has_top_level_dribble(&s), "v2 非 demo 流不应有顶层 dribble");
    }

    #[test]
    fn simulate_config_duration_respected() {
        let cfg_short = MatchConfig { match_duration_seconds: 60.0, demo_mode: false, model_version: MODEL_VERSION };
        let cfg_long = MatchConfig { match_duration_seconds: 2700.0, demo_mode: false, model_version: MODEL_VERSION };
        let s_short = simulate(7, cfg_short);
        let s_long = simulate(7, cfg_long);
        // 短比赛事件少
        assert!(s_short.len() < s_long.len());
    }

    #[test]
    fn coordinates_in_range() {
        let cfg = MatchConfig::default_();
        let s = simulate(7, cfg);
        // 所有 "x":N 和 "y":N 应在 0-1
        for cap in ["x", "y", "x2", "y2"].iter() {
            let needle = format!("\"{}\":", cap);
            let mut idx = 0;
            while let Some(pos) = s[idx..].find(&needle) {
                let start = idx + pos + needle.len();
                let end = s[start..].find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(s[start..].len());
                let val: f64 = s[start..start + end].parse().unwrap();
                assert!(val >= 0.0 && val <= 1.0, "coord {}={} out of range", cap, val);
                idx = start + end;
            }
        }
    }

    #[test]
    fn lineup_has_22_players() {
        let json = default_lineup_json();
        let count = json.matches("\"id\"").count();
        assert_eq!(count, 22);
    }

    // ---- Phase B：tackle 语义补全 ----

    fn has_tackle_with_new_fields(s: &str) -> bool {
        let events = json_events(s);
        events.iter().any(|e| {
            e.contains("\"type\":\"tackle\"")
                && e.contains("\"loose_x\":")
                && e.contains("\"loose_y\":")
                && e.contains("\"carrier_from_x\":")
                && e.contains("\"carrier_from_y\":")
        })
    }

    #[test]
    fn tackle_events_carry_loose_and_carrier_from() {
        // 多 seed 扫：tackle 由防守动作竞争在几何满足时涌现（P30 起），不保证每个 seed 都有
        // tackle，故多 seed 扫描确保至少有一个带新字段。
        for seed in 1..30u64 {
            let cfg = MatchConfig { match_duration_seconds: 2700.0, demo_mode: false, model_version: MODEL_VERSION };
            let s = simulate(seed, cfg);
            if has_tackle_with_new_fields(&s) {
                return;
            }
        }
        panic!("没有任何 seed 产出带 loose/carrier_from 的 tackle 事件");
    }

    #[test]
    fn tackle_new_fields_coordinates_in_range() {
        for seed in 1..20u64 {
            let cfg = MatchConfig::default_();
            let s = simulate(seed, cfg);
            for cap in ["loose_x", "loose_y", "carrier_from_x", "carrier_from_y"].iter() {
                let needle = format!("\"{}\":", cap);
                let mut idx = 0;
                while let Some(pos) = s[idx..].find(&needle) {
                    let start = idx + pos + needle.len();
                    let end = s[start..].find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(s[start..].len());
                    let val: f64 = s[start..start + end].parse().unwrap();
                    assert!(val >= 0.0 && val <= 1.0, "coord {}={} out of range", cap, val);
                    idx = start + end;
                }
            }
        }
    }

    #[test]
    fn tackle_success_and_fail_both_reachable() {
        // 50/50：多 seed 扫，断言 success 与 fail 都能出现（用户确认 50/50）
        let mut saw_success = false;
        let mut saw_fail = false;
        for seed in 1..60u64 {
            let cfg = MatchConfig::default_();
            let s = simulate(seed, cfg);
            for e in json_events(&s) {
                if e.contains("\"type\":\"tackle\"") {
                    if e.contains("\"result\":\"success\"") { saw_success = true; }
                    if e.contains("\"result\":\"fail\"") { saw_fail = true; }
                }
            }
            if saw_success && saw_fail { break; }
        }
        assert!(saw_success, "应有 success 抢断");
        assert!(saw_fail, "应有 fail 抢断");
    }

    #[test]
    fn tackle_deterministic_with_new_fields() {
        // 同 seed → 新字段也一致
        let cfg = MatchConfig::default_();
        let a = simulate(42, cfg);
        let b = simulate(42, cfg);
        assert_eq!(a, b);
        // 至少一个 tackle 带 loose（不再用 || 逃生门）
        assert!(has_tackle_with_new_fields(&a), "seed 42 应产出带 loose/carrier_from 的 tackle");
    }

    #[test]
    fn demo_tackle_has_carrier_from_and_loose() {
        let cfg = MatchConfig { match_duration_seconds: 200.0, demo_mode: true, model_version: MODEL_VERSION };
        let s = simulate(42, cfg);
        let events = json_events(&s);
        let tackle = events.iter().find(|e| e.contains("\"type\":\"tackle\"")).expect("demo 应有 tackle");
        assert!(tackle.contains("\"carrier_from_x\":"));
        assert!(tackle.contains("\"loose_x\":"));
    }

    // ---- 犯规/纪律牌（本轮试点）----

    /// 单场事件里所有 foul 事件
    fn foul_events_of(s: &str) -> Vec<String> {
        json_events(s).into_iter().filter(|e| e.contains("\"type\":\"foul\"")).collect()
    }

    #[test]
    fn demo_has_foul_and_free_kick() {
        let cfg = MatchConfig { match_duration_seconds: 200.0, demo_mode: true, model_version: MODEL_VERSION };
        let s = simulate(42, cfg);
        let events = json_events(&s);
        let foul = events.iter().find(|e| e.contains("\"type\":\"foul\"")).expect("demo 应有 foul");
        // 犯规主体（subject）在场、detail 为 foul_ 类型、任意球重开 pass detail=free_kick
        assert!(json_num(&foul, "subject").unwrap_or(-1.0) >= 0.0, "foul 应有 subject");
        let detail = json_str(&foul, "detail").unwrap_or_default();
        assert!(detail.starts_with("foul_"), "foul detail 应为 foul_ 前缀，got {}", detail);
        let fk = events.iter().find(|e| e.contains("\"type\":\"pass\"") && e.contains("\"detail\":\"free_kick\""));
        assert!(fk.is_some(), "demo 犯规后应有任意球重开 pass（detail=free_kick）");
    }

    #[test]
    fn non_demo_produces_fouls_with_valid_shape() {
        // 多 seed 扫到至少一场含 foul：事件结构 = subject/carrier/detail(foul_*)/x/y ∈[0,1]，
        // 有卡时 card ∈ yellow/red；且每场犯规后都跟 free_kick 重开（计数一致）。
        let cfg = MatchConfig::default_();
        for seed in 1..40u64 {
            let s = simulate(seed, cfg);
            let fouls = foul_events_of(&s);
            if fouls.is_empty() { continue; }
            let fk_count = json_events(&s).iter().filter(|e| e.contains("\"type\":\"pass\"") && e.contains("\"detail\":\"free_kick\"")).count();
            // 允许「比赛末段犯规来不及重开」的短差（同 `l1_fouls_and_cards` 的口径：≤0.5%）——
            // 末 tick 犯规后即终场哨，`restart_prep` 走不完，没有 free_kick。
            let shortfall = fouls.len().saturating_sub(fk_count);
            assert!(
                shortfall <= (fouls.len() as f64 * 0.005).ceil() as usize,
                "seed {} 犯规 {} 与 free_kick {} 短差 {} 过大",
                seed, fouls.len(), fk_count, shortfall
            );
            for f in &fouls {
                assert!(json_num(f, "subject").unwrap_or(-1.0) >= 0.0, "foul 缺 subject: {}", f);
                assert!(json_num(f, "carrier").is_some(), "foul 缺 carrier（被犯规方持球者）: {}", f);
                let detail = json_str(f, "detail").unwrap_or_default();
                assert!(detail.starts_with("foul_"), "foul detail 应为 foul_ 前缀: {}", f);
                for c in ["x", "y"] {
                    let v = json_num(f, c).unwrap_or(-1.0);
                    assert!((0.0..=1.0).contains(&v), "foul {}={} 越界: {}", c, v, f);
                }
                if let Some(card) = json_str(f, "card") {
                    assert!(card == "yellow" || card == "red", "card 应为 yellow/red: {}", card);
                }
            }
            return; // 一场含 foul 即足够验证结构（数量断言归 realism L1）
        }
        panic!("40 seed 内无任何 foul 事件——机制未生效？");
    }

    #[test]
    fn foul_deterministic() {
        let cfg = MatchConfig::default_();
        assert_eq!(simulate(42, cfg), simulate(42, cfg));
    }


    /// 从单条事件 JSON 片段取指定字段（number/string）
    fn json_field(e: &str, name: &str) -> Option<String> {
        let needle = format!("\"{}\":", name);
        let idx = e.find(&needle)?;
        let rest = &e[idx + needle.len()..];
        let end = rest.find(|c: char| c == ',' || c == '}').unwrap_or(rest.len());
        Some(rest[..end].trim().to_string())
    }

    /// json_field 的字符串值去引号（foul detail/card 读取用）
    fn json_str(e: &str, name: &str) -> Option<String> {
        json_field(e, name).map(|s| s.trim_matches('"').to_string())
    }

    fn json_num(e: &str, name: &str) -> Option<f64> {
        json_field(e, name)?.parse().ok()
    }

    // ---- v2 并行节拍测试 ----

    fn type_of(e: &str) -> String {
        // 取顶层 type（第一个 "type":" 出现后到下一个引号）
        let needle = "\"type\":\"";
        match e.find(needle) {
            Some(i) => {
                let rest = &e[i + needle.len()..];
                rest.split('"').next().unwrap_or("?").to_string()
            }
            None => "?".to_string(),
        }
    }

    fn has_top_level_dribble(s: &str) -> bool {
        json_events(s).iter().any(|e| {
            let t = type_of(e);
            t == "dribble"
        })
    }

    fn top_level_types(s: &str) -> std::collections::HashMap<String, usize> {
        let mut m = std::collections::HashMap::new();
        for e in json_events(s) {
            if e.contains("\"type\":") {
                *m.entry(type_of(&e)).or_insert(0) += 1;
            }
        }
        m
    }

    /// 提取 beat main 的 subject（被铲者/持球者 id）
    fn extract_main_subject(e: &str) -> Option<i32> {
        let needle = "\"main\":{\"type\":\"dribble\",\"subject\":";
        let i = e.find(needle)?;
        let rest = &e[i + needle.len()..];
        let num: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
        num.parse().ok()
    }

    /// 提取 beat movers 数组中的球员 id 列表
    fn extract_movers_ids(e: &str) -> Vec<i32> {
        let needle = "\"movers\":[";
        let i = match e.find(needle) {
            Some(i) => i,
            None => return vec![],
        };
        let rest = &e[i + needle.len()..];
        let end = rest.find(']').unwrap_or(rest.len());
        let arr = &rest[..end];
        let mut ids = Vec::new();
        for tok in arr.split("{\"id\":").skip(1) {
            let num: String = tok.chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
            if let Ok(n) = num.parse() {
                ids.push(n);
            }
        }
        ids
    }

    /// 提取 beat main 对象内字段（f64）
    fn main_field(e: &str, name: &str) -> Option<f64> {
        let needle = "\"main\":{";
        let i = e.find(needle)?;
        let rest = &e[i + needle.len()..];
        let end = rest.find('}')?;
        let obj = &rest[..end];
        let f = format!("\"{}\":", name);
        let j = obj.find(&f)?;
        let val = &obj[j + f.len()..];
        let num: String = val.chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
        num.parse().ok()
    }

    #[test]
    fn v2_beat_stream_structure() {
        // v2 非 demo 流：beat 存在且最多；无顶层 dribble；含高亮与 whistle
        let cfg = MatchConfig::default_();
        let s = simulate(42, cfg);
        let counts = top_level_types(&s);
        assert!(*counts.get("beat").unwrap_or(&0) > 2000, "应产 ~2700 beat（实际 {}", counts.get("beat").unwrap_or(&0));
        assert!(!has_top_level_dribble(&s), "v2 不应有顶层 dribble 事件");
        assert!(*counts.get("pass").unwrap_or(&0) > 0);
        assert!(*counts.get("shot").unwrap_or(&0) > 0);
        assert!(*counts.get("kickoff").unwrap_or(&0) >= 1);
        assert!(*counts.get("whistle").unwrap_or(&0) >= 1);
        assert!(json_events(&s).iter().any(|e| type_of(e) == "lineup"));
    }

    #[test]
    fn v2_beat_has_no_top_level_subject() {
        // beat 无顶层 subject/x/y。C1a S3b 起 beat 允许 `dt`（段长，design D5.2 的
        // 时序字段，不是运动矢量字段）；`type:"beat"` 之后只能是 dt/movers/main/ball。
        let cfg = MatchConfig::default_();
        let s = simulate(42, cfg);
        let all = json_events(&s);
        let beat = all.iter().find(|e| type_of(e) == "beat").expect("应有 beat");
        // 顶层顺序检查（不扫嵌套 main/movers 的 x/y 字段）。
        let ok = beat.contains("\"type\":\"beat\",\"dt\"")
            || beat.contains("\"type\":\"beat\",\"movers\"")
            || beat.contains("\"type\":\"beat\",\"main\"")
            || beat.contains("\"type\":\"beat\",\"ball\"");
        assert!(ok, "beat 应紧跟 dt/movers/main/ball: {}", beat);
    }

    #[test]
    fn v2_carrier_not_in_movers() {
        // main-only：有 main 的 beat，carrier（main.subject）不在 movers 里
        let cfg = MatchConfig::default_();
        let s = simulate(42, cfg);
        let mut checked = 0;
        for e in json_events(&s) {
            if type_of(&e) != "beat" || !e.contains("\"main\"") { continue; }
            let subj = extract_main_subject(&e).expect("main 应有 subject");
            let ids = extract_movers_ids(&e);
            assert!(!ids.contains(&subj), "carrier {} 不应在 movers: {}", subj, e);
            checked += 1;
            if checked >= 20 { break; }
        }
        assert!(checked > 0, "应有带 main 的 beat");
    }

    #[test]
    fn v2_ball_ownership_exclusive() {
        // 球所有权唯一：同一 beat 不同时含 main 和 ball
        let cfg = MatchConfig::default_();
        let s = simulate(42, cfg);
        let mut checked = 0;
        for e in json_events(&s) {
            if type_of(&e) != "beat" { continue; }
            let has_main = e.contains("\"main\"");
            let has_ball = e.contains("\"ball\"");
            assert!(!(has_main && has_ball), "beat 不应同时含 main 和 ball: {}", e);
            checked += 1;
        }
        assert!(checked > 2000);
    }

    #[test]
    fn v2_tick_monotonic() {
        // beat t 严格单调递增
        let cfg = MatchConfig::default_();
        let s = simulate(42, cfg);
        let mut prev = f64::NEG_INFINITY;
        let mut n = 0;
        for e in json_events(&s) {
            if type_of(&e) != "beat" { continue; }
            let t = json_num(&e, "t").expect("beat 应有 t");
            assert!(t > prev, "beat t 应严格递增: {} <= {}", t, prev);
            prev = t;
            n += 1;
        }
        assert!(n > 2000);
    }

    #[test]
    fn v2_highlight_participants_in_movers() {
        // C1a S4：高亮参与者**不再被排除**出 movers；有位移时 action 必须是 "highlight"。
        // 零位移段仍按 ε_move 省略——因此这里只断言「出现者动作正确」，并用计数防空转。
        let cfg = MatchConfig::default_();
        let s = simulate(42, cfg);
        let evts: Vec<String> = json_events(&s);
        let mut checked = 0usize;
        for (i, e) in evts.iter().enumerate() {
            if type_of(e) != "pass" { continue; }
            let from = json_num(e, "from").unwrap() as i32;
            let to = match json_num(e, "to") { Some(t) => t as i32, None => continue };
            if json_field(e, "result").as_deref() != Some("\"success\"") { continue; }
            let pt = json_num(e, "t").unwrap();
            let speed = json_num(e, "speed").unwrap();
            let flight = distance_meters(
                (json_num(e, "x").unwrap(), json_num(e, "y").unwrap()),
                (json_num(e, "x2").unwrap(), json_num(e, "y2").unwrap()),
            ) / speed;
            if flight <= 1.0 { continue; }
            for b in evts.iter().skip(i + 1) {
                if type_of(b) != "beat" { continue; }
                let bt = json_num(b, "t").unwrap_or(-1.0);
                if bt >= pt + flight - 1e-9 { break; }
                let Some(ms) = b.find("\"movers\":[") else { continue };
                let arr = &b[ms..];
                for tok in arr.split("{\"id\":").skip(1) {
                    let id_str: String = tok
                        .chars()
                        .take_while(|c| c.is_ascii_digit() || *c == '-')
                        .collect();
                    let Ok(id) = id_str.parse::<i32>() else { continue };
                    if id != from && id != to {
                        continue;
                    }
                    // 该 id 在飞行期 beat movers 中出现 → 必须是参与者高亮 mover。
                    assert!(
                        tok.contains("\"action\":\"highlight\""),
                        "pass 参与者 {id} 在飞行期 movers 中出现但 action 不是 highlight: {b}"
                    );
                    checked += 1;
                }
                if checked >= 5 { break; }
            }
            if checked >= 5 { break; }
        }
        assert!(checked > 0, "应有 pass 高亮参与者出现在飞行期 beat movers（测试空转）");
    }

    #[test]
    fn v2_loose_ball_produced() {
        // 松散球：多 seed 扫描，至少一个 beat 携带 ball loose:true
        let cfg = MatchConfig::default_();
        for seed in 1..20u64 {
            let s = simulate(seed, cfg);
            if json_events(&s).iter().any(|e| e.contains("\"loose\":true")) {
                return;
            }
        }
        panic!("没有任何 seed 产出松散球（beat.ball loose:true）");
    }

    #[test]
    fn v2_highlight_gate_frequency() {
        // 高亮门控（pass + shot + tackle 三类顶层事件之和）。
        //
        // **p143r-v4 重标定：band [300,500]（~410）→ [600,1400]（~914）。** 原带是**P7 槽位时代**
        // 的产物（「24 槽 + carrier 每 12s 一次过渡传球」）。P31 删槽位后事件由 hazard 涌现，
        // p143r-v4 的事件密度层又把 deadline 7→2 tick（传球 394 → 830/场）——「每 12s 一次传球」
        // 这条前提**已不存在**，原带必然红。
        //
        // 新带的**真实锚**：一场真实 90 分钟比赛的传球总量约 800–1000（双方合计）+ 射门 ~25
        // + 抢断（含成败两态）~37 ≈ 860–1060 次「顶层事件」。引擎实测 ~914 正落其中，
        // 故本带宽取 ±~40% 作粗粒度护栏（守「密度塌缩/爆炸」，不做拟合判据）。
        let cfg = MatchConfig::default_();
        let mut total = 0usize;
        let n = 10usize;
        for seed in 1..=n as u64 {
            let c = top_level_types(&simulate(seed, cfg));
            total += c.get("pass").unwrap_or(&0) + c.get("shot").unwrap_or(&0) + c.get("tackle").unwrap_or(&0);
        }
        let avg = total as f64 / n as f64;
        assert!(avg >= 600.0, "高亮数过低（平均 {:.1}/场），应 ~914（p143r-v4 密度层；真实锚 ~860-1060）", avg);
        assert!(avg <= 1400.0, "高亮数过高（平均 {:.1}/场），应 ~914（p143r-v4 密度层；真实锚 ~860-1060）", avg);
    }

    #[test]
    fn v2_tackle_frequency_in_target_range() {
        // ⚠️ **#104 语义已重写。** 原注释与断言是 **P7 槽位时代**的产物：
        //   「tackle 槽 22% × 32 ≈ 7 槽/场」→ 带 `[3,14]`。
        // 槽位层已在 **P31 删除**，抢断改由「防守接触竞争」涌现（P30/P31）——
        // 原带的前提**已不存在**，它断言的「7 槽/场」在引擎里没有任何对应物。
        // #104 把抢断抬到真实量级后实测 30.2/场，原带 `[3,14]` 必然红。
        //
        // **这不是「放宽上界以通过改动」**：原带守的是一条**已被删除的机制**，
        // 保留它等于让本测试守护一个不存在的设计。改法是**换成语义正确的体量断言**，
        // 口径与 `tests/realism.rs::l1_tackle_dilution_and_slot_mix` 的抢断体量带**同源**：
        // 真实侧 StatsBomb Open Data 大五联赛子集 n=170 的 `Duel/Tackle`（含成功+失败两态，
        // 与本引擎 `tackle` 同口径）mean 36.90 / sd 8.87，`mean ± 1.5·sd` = `[24, 50]`。
        //
        // 分层：本测试是**默认套件**里的快速体量哨兵（20 seed，~2s），L1 那条是 200 seed 的统计门。
        // ⚠️ 20 seed 的均值标准误实测 ~1.3（200 seed sd 5.80）→ 本带的判别力弱于 L1 那条，
        // **定位是「机制塌缩/爆炸」的粗粒度哨兵**，不是拟合度判据。
        let cfg = MatchConfig::default_();
        let mut total = 0usize;
        let n = 20usize;
        for seed in 1..=n as u64 {
            let c = top_level_types(&simulate(seed, cfg));
            total += c.get("tackle").unwrap_or(&0);
        }
        let avg = total as f64 / n as f64;
        assert!(
            avg >= 24.0,
            "tackle 频率过低（平均 {:.1}/场），应在真实量级（#104 体量带下界 24）",
            avg
        );
        assert!(
            avg <= 50.0,
            "tackle 频率过高（平均 {:.1}/场），应在真实量级（#104 体量带上界 50）",
            avg
        );
    }

    #[test]
    fn v2_tackle_fail_resumes_main_from_contact() {
        // v2 fail：被铲者保持，main 在首个 tick 边界恢复（last-emitted-pos=接触点）
        let cfg = MatchConfig::default_();
        let mut checked = 0;
        for seed in 1..40u64 {
            let s = simulate(seed, cfg);
            let evts: Vec<String> = json_events(&s);
            for (i, e) in evts.iter().enumerate() {
                if type_of(e) != "tackle" || !e.contains("\"result\":\"fail\"") { continue; }
                let victim = json_num(e, "carrier").expect("v2 fail tackle 应有 carrier") as i32;
                let contact_x = json_num(e, "x2").expect("fail tackle 应有 x2");
                let contact_y = json_num(e, "y2").expect("fail tackle 应有 y2");
                let tt = json_num(e, "t").unwrap();
                // 下一 tick 的 beat，其 main 应是被铲者从接触点带球
                let next_beat = evts.iter().skip(i + 1)
                    .find(|n| type_of(n) == "beat" && json_num(n, "t").unwrap_or(-1.0) >= tt + 1.0);
                if let Some(b) = next_beat {
                    if !b.contains("\"main\"") { continue; }
                    let m_subj = extract_main_subject(b).expect("main 应有 subject");
                    if m_subj != victim { continue; }
                    let mx = main_field(b, "x").expect("main 应有 x");
                    let my = main_field(b, "y").expect("main 应有 y");
                    let d = distance_meters((mx, my), (contact_x, contact_y));
                    assert!(d < 3.0, "fail 后 main 应从接触点出发（victim {}，距接触点 {:.1}m）", victim, d);
                    checked += 1;
                    if checked >= 10 { return; }
                }
            }
        }
        assert!(checked > 0, "应有 v2 fail tackle 的 main 恢复被检查");
    }

    // ---- P5 队形/攻防转换测试 ----

    /// 从 beat 事件提取 movers 数组中的指定球员目标
    fn mover_target(e: &str, pid: i32) -> Option<(f64, f64, String)> {
        let needle = "\"movers\":[";
        let i = e.find(needle)?;
        let rest = &e[i + needle.len()..];
        let end = rest.find(']')?;
        let arr = &rest[..end];
        // 按 "{" 拆分每个 mover
        for tok in arr.split("{\"id\":") {
            let tok2 = tok.trim_start_matches(',').trim_start_matches('{');
            if !tok2.starts_with(&format!("{}", pid)) && !tok2.starts_with(&format!("\"{}\"", pid)) {
                continue;
            }
            // id 匹配：解析 from_x/to_x/action
            let fx = extract_num_field(tok2, "to_x");
            let fy = extract_num_field(tok2, "to_y");
            let act = extract_str_field(tok2, "action");
            if let (Some(fx), Some(fy), Some(act)) = (fx, fy, act) {
                return Some((fx, fy, act));
            }
        }
        None
    }

    fn extract_num_field(s: &str, name: &str) -> Option<f64> {
        let f = format!("\"{}\":", name);
        let j = s.find(&f)?;
        let val = &s[j + f.len()..];
        let num: String = val.chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
        num.parse().ok()
    }

    fn extract_str_field(s: &str, name: &str) -> Option<String> {
        let f = format!("\"{}\":\"", name);
        let j = s.find(&f)?;
        let rest = &s[j + f.len()..];
        Some(rest.split('"').next().unwrap_or("").to_string())
    }

    /// 提取 beat 全部 movers：[(id, from_x, from_y, to_x, to_y, speed)]
    fn movers_of(e: &str) -> Vec<(i32, f64, f64, f64, f64, f64)> {
        let needle = "\"movers\":[";
        let i = match e.find(needle) { Some(i) => i, None => return vec![] };
        let rest = &e[i + needle.len()..];
        let end = rest.find(']').unwrap_or(rest.len());
        let arr = &rest[..end];
        let mut out = Vec::new();
        for tok in arr.split("{\"id\":").skip(1) {
            let id_str: String = tok.chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
            let id: i32 = match id_str.parse() { Ok(v) => v, Err(_) => continue };
            let fx = extract_num_field(tok, "from_x").unwrap_or(0.0);
            let fy = extract_num_field(tok, "from_y").unwrap_or(0.0);
            let tx = extract_num_field(tok, "to_x").unwrap_or(0.0);
            let ty = extract_num_field(tok, "to_y").unwrap_or(0.0);
            let sp = extract_num_field(tok, "speed").unwrap_or(4.0);
            out.push((id, fx, fy, tx, ty, sp));
        }
        out
    }

    #[test]
    fn p5_formation_and_transition() {
        let cfg = MatchConfig::default_();
        let mut close_down_total = 0usize;
        let mut front_avg = 0.0;
        let mut front_n = 0usize;
        let mut back_avg = 0.0;
        let mut back_n = 0usize;
        for seed in 1..6u64 {
            let s = simulate(seed, cfg);
            let evts: Vec<String> = json_events(&s);
            for e in &evts {
                if type_of(e) != "beat" { continue; }
                // action 统计
                let needle = "\"movers\":[";
                if let Some(i) = e.find(needle) {
                    let rest = &e[i + needle.len()..];
                    let end = rest.find(']').unwrap_or(rest.len());
                    let arr = &rest[..end];
                    close_down_total += arr.matches("close_down").count();
                }
                // 防线采样：home 持球（main 存在且 subject ≤10），球 x 分桶
                let has_main = e.contains("\"main\"");
                if !has_main { continue; }
                let main_subj = extract_main_subject(e);
                if main_subj.is_none() || main_subj.unwrap() > 10 { continue; } // home 持球
                let mx = main_field(e, "x").unwrap_or(0.5);
                if let Some((fx, _, _)) = mover_target(e, 4) { // home 后卫 id4
                    if mx > 0.7 { front_avg += fx; front_n += 1; }
                    else if mx < 0.3 { back_avg += fx; back_n += 1; }
                }
            }
        }
        if front_n > 0 { front_avg /= front_n as f64; }
        if back_n > 0 { back_avg /= back_n as f64; }
        println!("P5 防线(id4): 球前场(>0.7) avg_x={:.3} n={} / 球后场(<0.3) avg_x={:.3} n={}", front_avg, front_n, back_avg, back_n);
        println!("P5 close_down 总数: {}", close_down_total);
        assert!(close_down_total > 0, "应有 close_down 动作（transition 触发）");
        // 防线前压：球在前场时防线 x 应显著大于球在后场时
        if front_n > 0 && back_n > 0 {
            assert!(front_avg > back_avg + 0.02, "防线应随球前压（前场 {:.3} vs 后场 {:.3}）", front_avg, back_avg);
        }
    }

    /// 按主队/客队持球分桶采样某球员（id）的 mover to_x 平均
    fn sample_player_x(seed: u64, pid: i32, home_ball: Option<bool>) -> (f64, usize) {
        let cfg = MatchConfig::default_();
        let s = simulate(seed, cfg);
        let mut sum = 0.0;
        let mut n = 0usize;
        for e in json_events(&s) {
            if type_of(&e) != "beat" || !e.contains("\"main\"") { continue; }
            let subj = extract_main_subject(&e);
            if subj.is_none() { continue; }
            let is_home_ball = subj.unwrap() <= 10;
            if let Some(hb) = home_ball { if is_home_ball != hb { continue; } }
            for (id, _, _, tx, _, _) in movers_of(&e) {
                if id == pid {
                    sum += tx;
                    n += 1;
                }
            }
        }
        (if n > 0 { sum / n as f64 } else { 0.0 }, n)
    }

    #[test]
    fn p5_ball_side_shift() {
        // 球侧平移：直接验证 formation_target（home 持球、球在左半 vs 右半时，id5 目标 x 偏左 vs 偏右）。
        // 不依赖事件流采样（槽位机制下开放比赛分布变化，采样法不稳定）。
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.possession = 0; // home 持球
        st.ball_pos = (0.2, 0.5);
        // S2c：formation_target 读 A1 桥后的米制球位（生产路径在 decision 边界刷新）。
        crate::sync_pos_m_from_pos(&mut st);
        let left_x = formation_target(&st, 5).0;
        st.ball_pos = (0.8, 0.5);
        crate::sync_pos_m_from_pos(&mut st);
        let right_x = formation_target(&st, 5).0;
        assert!(right_x > left_x + 0.005, "球在右半时 id5 应偏右（left={:.3} right={:.3}）", left_x, right_x);
    }

    #[test]
    fn p5_press_up_and_gk_exempt() {
        // 控球阶段压上：home 持球 vs away 持球时 home 中场目标 x 前压；门将不走 `formation_target`
        let (home_x, home_n) = sample_player_x(42, 5, Some(true));
        let (away_x, away_n) = sample_player_x(42, 5, Some(false));
        assert!(home_n > 0 && away_n > 0, "应采到两方样本（home_n={} away_n={}）", home_n, away_n);
        assert!(home_x > away_x + 0.01, "己方持球时前压（home {:.3} vs away {:.3}）", home_x, away_x);
        // 门将豁免：门将**不走** `formation_target` 的平移/压上——这一条仍然成立。
        // ⚠️ **2026-10-17（M1b）本条判据换过**：旧断言写的是「门将**不受球位置影响**、恒回门线
        // x≈0.02」，而那正是 M1b 删掉的不变量。现按**新**语义断言：门将目标由**球距本方门线**决定——
        // 同一个门将起点上，球贴本方门线时目标在身后（回退）、球在对面半场时目标在身前（出击）。
        // （不能再断言「恒回门线」：那会让 `dead_zone` 把 mover 吃掉，断言变成空转。）
        let gk_step = |ball_x: f64| -> f64 {
            let lineup = default_lineup();
            let mut st = MatchState::new(&lineup);
            // 门将出到门前 10.5m：离「球贴门线」与「球在对面半场」两种目标**都**超出
            // `DEAD_ZONE_METERS`（2m），保证两种情况都真的产 mover。
            st.pos[0] = (0.10, 0.5);
            st.ball_pos = (ball_x, 0.5);
            // S3b：planner 直接读 motion 权威的 pos_m/ball_m；测试直写归一化源后同步。
            crate::sync_pos_m_from_pos(&mut st);
            st.possession = 0;
            st.carrier = 9; // 门将不能是 carrier（carrier 不产 mover）
            let mut rng = SeededRng::new(1);
            let movers = compute_mover_candidates(&mut st, &mut rng, 0.0, &[]);
            let gk = movers.iter().find(|m| m.id == 0).expect("门将应产 keeper_return mover");
            assert_eq!(gk.action, "keeper_return", "门将 mover action 应为 keeper_return");
            gk.to_x - gk.from_x
        };
        // 球贴本方门线（x=0.02 ⇒ 球距门线 2.1m）：目标 ≈ 地板 2.0m，门将在 10.5m 处 ⇒ **回退**
        let step_near = gk_step(0.02);
        // 球在对面半场（x=0.80 ⇒ 球距门线 84m）：目标 ≈ 20m，门将在 10.5m 处 ⇒ **出击**
        let step_far = gk_step(0.80);
        assert!(step_near < 0.0, "球贴本方门线时门将应回退（步进 {step_near:.4}）");
        assert!(step_far > 0.0, "球在对面半场时门将应出击（步进 {step_far:.4}）");
        assert!(step_far > step_near, "门将目标应随球距本方门线单调变远（near {step_near:.4} far {step_far:.4}）");
    }

    #[test]
    fn p5_approach_cap() {
        // approach cap：单拍 from→to 距离 ≤ RUN_SPEED×1s（归一化）+ 容差 + 分离预算
        // （防球员超速横穿）。P34（#53）起 mover 的 `to` 是**同队间距分离后**的位置，可能
        // 比候选终点多推一段几何修正；单侧可动时该修正最坏 = 阈值本身（`SAME_TEAM_MIN_DIST_M`，
        // 两人完全重合），故上限放宽一个分离预算（不是无界放宽——预算有明确的物理来源）。
        let cfg = MatchConfig::default_();
        // S5a：分离位置预算按米计 `A_MAX·DECISION_DT²`（2Hz 每拍 2m/人）。
        // 单拍位移 = 自身运动 + 分离修正，三角不等式给出上界 `speed·dt + 预算`；
        // 全程在**米制**比较（避免归一化轴向尺子差异）。
        let sep_budget_m = A_MAX * DECISION_DT * DECISION_DT;
        let mut checked_cap = 0usize;
        let mut max_excess_m = 0.0f64;
        for seed in 1..5u64 {
            let s = simulate(seed, cfg);
            for e in json_events(&s) {
                if type_of(&e) != "beat" { continue; }
                for (id, fx, fy, tx, ty, sp) in movers_of(&e) {
                    // 单拍位移 ≤ 该 mover 自身 speed×1 拍（开球者快走 8m/s 等特殊速度用自身 speed）
                    let max_step_m = sp * DECISION_DT;
                    let d_m = distance_meters((fx, fy), (tx, ty));
                    assert!(
                        d_m <= max_step_m * 1.05 + sep_budget_m + 1e-6,
                        "单拍位移超速: id={id} d={d_m:.4}m max={max_step_m:.4}m sp={sp:.1}"
                    );
                    max_excess_m = max_excess_m.max(d_m - max_step_m * 1.05);
                    checked_cap += 1;
                }
            }
        }
        assert!(checked_cap > 100, "应检查足够多 mover（{}）", checked_cap);
        // 分离推移量必须**有界**：`commit_beat_positions` 把单拍分离位移限幅到
        // `A_MAX·DECISION_DT²`（S5a 硬预算），故超出量不会超过预算本身
        // （无界 = 多轮扫掠累积，曾实测把 mover 推出 7.5m/拍）。
        assert!(max_excess_m <= sep_budget_m * 1.05 + 1e-6,
            "分离推移超出量 {:.5}m 超出预算 {:.5}m——分离累积失控", max_excess_m, sep_budget_m);
    }

    // ---- P34（#53）同队间距米制口径 ----

    /// 从事件流取「发射位置」：lineup 初始站位、mover 终点 `to_x/to_y`、main 终点 `x2/y2`
    /// ——三处均为引擎**发射**的位置采样点（#53 D3 的引擎硬门口径，不含 0.5s 插值中点）。
    fn emission_points(s: &str) -> Vec<(f64, i32, f64, f64)> {
        let mut out = Vec::new();
        for e in json_events(s) {
            let t = extract_num_field(&e, "t").unwrap_or(0.0);
            if let Some(inside) = e.find("\"players\":[") {
                let rest = &e[inside + "\"players\":[".len()..];
                let end = rest.find(']').unwrap_or(rest.len());
                for tok in rest[..end].split("{\"id\":").skip(1) {
                    let id: i32 = tok.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(-1);
                    if let (Some(x), Some(y)) = (extract_num_field(tok, "x"), extract_num_field(tok, "y")) {
                        out.push((t, id, x, y));
                    }
                }
            }
            for (id, _fx, _fy, tx, ty, _sp) in movers_of(&e) {
                out.push((t, id, tx, ty));
            }
            if let Some(i) = e.find("\"main\":{") {
                let rest = &e[i..];
                let subj: i32 = extract_num_field(rest, "subject").unwrap_or(-1.0) as i32;
                if let (Some(x2), Some(y2)) = (extract_num_field(rest, "x2"), extract_num_field(rest, "y2")) {
                    out.push((t, subj, x2, y2));
                }
            }
        }
        out
    }

    #[test]
    fn p53_same_team_spacing_ge_2m() {
        // **S5a 显式例外：2Hz 发射点间距只报告，不作硬门（含 detector <2.0m）。**
        //
        // 2Hz 路径没有预测层，每人每拍分离修正被 `A_MAX·DECISION_DT² = 2m` 硬预算限死；
        // 拥挤/扫掠场景会残留 2.0–2.2m 甚至个别 <2.0m 的 pair（S5a
        // `constraint_infeasible` 只报告）。2.2m 与 detector <2.0m 硬门在 S3b 的 10Hz
        // 实际调度 + `projection_trigger_zero_over_20_seeds_harness` 恢复。
        //
        // **S3b 硬门清单（不得静默放掉）**：本测试的 `below_2_0 == 0` 且
        // `worst >= DETECTOR_MIN_M`。S5a 2Hz 实测（10 seed）：worst=0.9189m
        // （seed9 t=2230.5 id13/14），checked=5,222,186，`below_2.2`=4,149，
        // `at_or_below_2.0`=1。S5a 只报告、不判门、不 accept。
        const DETECTOR_MIN_M: f64 = 2.0;
        let cfg = MatchConfig::default_();
        let mut checked = 0usize;
        let mut below_2_0 = 0usize;
        let mut below_2_2 = 0usize;
        let mut worst = f64::MAX;
        let mut worst_at = String::new();
        for seed in 1..=10u64 {
            let s = simulate(seed, cfg);
            let pts = emission_points(&s);
            // 按 tick 分组：同一 tick 的发射位置互相比较（不同 tick 之间无「同时性」语义）
            let mut by_t: std::collections::BTreeMap<i64, Vec<(i32, f64, f64)>> = std::collections::BTreeMap::new();
            for (t, id, x, y) in pts {
                by_t.entry((t * 1000.0).round() as i64).or_default().push((id, x, y));
            }
            for (tick, list) in &by_t {
                for i in 0..list.len() {
                    for j in i + 1..list.len() {
                        let (ia, xa, ya) = list[i];
                        let (ib, xb, yb) = list[j];
                        if ia < 0 || ib < 0 { continue; }
                        if (ia <= 10) != (ib <= 10) { continue; } // 同队内部
                        let d = distance_meters((xa, ya), (xb, yb));
                        checked += 1;
                        if d < SAME_TEAM_MIN_DIST_M {
                            below_2_2 += 1;
                        }
                        if d <= DETECTOR_MIN_M {
                            below_2_0 += 1;
                        }
                        if d < worst { worst = d; worst_at = format!("seed {} t={:.3}s id{}/{}", seed, *tick as f64 / 1000.0, ia, ib); }
                    }
                }
            }
        }
        assert!(checked > 10_000, "应检查足够多同队发射 pair（{}）", checked);
        // S5a 实测：seed 9 t=2230.5 id13/14 = 0.921m（highlight finalize 的 mover 对穿；
        // 2Hz sweep 需 >2m/人 的侧推，被 `A_MAX·DECISION_DT²` 预算截断）。
        // 这是**预算化行为变化**，不是 solver 接线错误；S3b 10Hz 预测层复跑再作硬门。
        // P0B-M2：最坏值只报告；2.2m/detector 门由 S3b 恢复（见函数头）。
        println!(
            "[p53 spacing][S3c hard] 多 seed 发射点 worst={:.4}m（{}）checked={} \
             below_2.2={} at_or_below_detector({DETECTOR_MIN_M})={}",
            worst, worst_at, checked, below_2_2, below_2_0
        );
        // C1a S3c：全状态 10Hz 后恢复硬门（S5a/S3b 期间只报告）。
        assert_eq!(below_2_0, 0, "同队发射点出现 ≤{DETECTOR_MIN_M}m 的 pair（worst={worst:.4}m {worst_at}）");
        assert!(worst >= DETECTOR_MIN_M, "同队发射点 worst={worst:.4}m < {DETECTOR_MIN_M}m（{worst_at}）");
    }

    /// 从事件流取「每 tick 每人的 (起点, 终点)」轨迹（mover from→to、main x/y→x2/y2）。
    /// 每 tick 每人的 (id, from, to, 是否 10Hz 连续段)。`false` = legacy shot_setup
    /// （S3c 仍 2Hz，S7 迁移）；拍内扫掠硬门只覆盖 10Hz 连续段（端点门仍覆盖二者）。
    fn tick_trajectories(
        s: &str,
    ) -> std::collections::BTreeMap<i64, Vec<(i32, f64, f64, f64, f64, bool)>> {
        let mut by_t: std::collections::BTreeMap<i64, Vec<(i32, f64, f64, f64, f64, bool)>> =
            std::collections::BTreeMap::new();
        for e in json_events(s) {
            let t = extract_num_field(&e, "t").unwrap_or(0.0);
            let key = (t * 1000.0).round() as i64;
            let continuous = extract_num_field(&e, "dt").is_some();
            for (id, fx, fy, tx, ty, _sp) in movers_of(&e) {
                by_t.entry(key).or_default().push((id, fx, fy, tx, ty, continuous));
            }
            if let Some(i) = e.find("\"main\":{") {
                let rest = &e[i..];
                let subj: i32 = extract_num_field(rest, "subject").unwrap_or(-1.0) as i32;
                if let (Some(x), Some(y), Some(x2), Some(y2)) = (
                    extract_num_field(rest, "x"), extract_num_field(rest, "y"),
                    extract_num_field(rest, "x2"), extract_num_field(rest, "y2"),
                ) {
                    by_t.entry(key).or_default().push((subj, x, y, x2, y2, continuous));
                }
            }
        }
        by_t
    }


    #[test]
    fn p53_same_team_spacing_holds_between_anchors() {
        // **S5a 显式例外：2Hz 拍内轨迹只报告，不作门。**
        //
        // viewer 在锚点间线性插值，故扫掠门要覆盖整条 `from→to` 轨迹。但 S5a 的分离开销
        // 被 `A_MAX·DECISION_DT² = 2m/人/拍` 硬预算限死，全对穿/多 pair 场景会残留
        // <2.0m 的拍内中点（已由 `p53_constructed_sweep_contract` 的预算化断言证明是
        // 预算不足而非几何错误）。S3b 的 10Hz 预测层 + 逐子步硬预算恢复该门；
        // 本测试在 S5a 只报告最坏值与破阈计数，供 S3b 前后对照。
        //
        // **S3b 硬门清单（不得静默放掉）**：本测试的 `below_2_0` 计数必须回到 0，
        // 且 `worst >= DETECTOR_MIN_M`（strict `<2.0m` 是 detector 真门）。S5a 2Hz
        // 实测（8 seed）：worst=0.6612m（seed8 t=3962.5 id14/15），
        // checked=4,168,998，`at_or_below_2.0`=376。S3b 必须把这些读数压到 0/≥2.0m；
        // S5a 不判门、不 accept。
        const DETECTOR_MIN_M: f64 = 2.0;
        let cfg = MatchConfig::default_();
        let mut checked = 0usize;
        let mut below_2_0 = 0usize;
        let mut legacy_skipped = 0usize;
        let mut worst = f64::MAX;
        let mut worst_at = String::new();
        for seed in 1..=8u64 {
            let s = simulate(seed, cfg);
            for (tick, list) in &tick_trajectories(&s) {
                for i in 0..list.len() {
                    for j in i + 1..list.len() {
                        let (ia, afx, afy, atx, aty, a_cont) = list[i];
                        let (ib, bfx, bfy, btx, bty, b_cont) = list[j];
                        if ia < 0 || ib < 0 { continue; }
                        if (ia <= 10) != (ib <= 10) { continue; }
                        // C1a S3c：shot_setup 仍 legacy 2Hz（S7 迁移）；其 0.5s 段内线性
                        // 插值可穿过队友（仿真端点 ≥2.2m，端点门由 ge_2m 测试覆盖）。
                        // 拍内扫掠硬门只判 10Hz 连续段（open/高亮/松球/重开/死球）。
                        if !a_cont || !b_cont {
                            legacy_skipped += 1;
                            continue;
                        }
                        let r0 = ((afx - bfx) * PITCH_LENGTH_M, (afy - bfy) * PITCH_WIDTH_M);
                        let r1 = ((atx - btx) * PITCH_LENGTH_M, (aty - bty) * PITCH_WIDTH_M);
                        let dd = (r1.0 - r0.0, r1.1 - r0.1);
                        let vv = dd.0 * dd.0 + dd.1 * dd.1;
                        let sk = if vv < 1e-12 { 0.0 }
                            else { (-(r0.0 * dd.0 + r0.1 * dd.1) / vv).clamp(0.0, 1.0) };
                        let (rx, ry) = (r0.0 + sk * dd.0, r0.1 + sk * dd.1);
                        let d = (rx * rx + ry * ry).sqrt();
                        checked += 1;
                        if d <= DETECTOR_MIN_M {
                            below_2_0 += 1;
                        }
                        if d < worst {
                            worst = d;
                            worst_at = format!("seed {} t={:.3}s id{}/{}", seed, *tick as f64 / 1000.0, ia, ib);
                        }
                    }
                }
            }
        }
        assert!(
            checked > 10_000,
            "应检查足够多 10Hz 同队轨迹 pair（{}）",
            checked
        );
        println!("[p53 sweep] legacy(shot_setup) 段内 pair 跳过 {legacy_skipped} 个（S7 迁移）");
        // P0B-M2：最坏值只报告；预算化扫掠的可复现证据在
        // `p53_constructed_sweep_contract`（几何 2.14m + solver 预算断言）。
        println!(
            "[p53 sweep][S3c hard] 多 seed 拍内轨迹 worst={:.4}m（{}）checked={} \
             at_or_below_2.0={}",
            worst, worst_at, checked, below_2_0
        );
        // C1a S3c：全状态 10Hz 后恢复硬门（S5a/S3b 期间只报告）。
        assert_eq!(
            below_2_0, 0,
            "拍内轨迹出现 ≤{DETECTOR_MIN_M}m 的 pair（worst={worst:.4}m {worst_at}）"
        );
        assert!(
            worst >= DETECTOR_MIN_M,
            "拍内轨迹 worst={worst:.4}m < {DETECTOR_MIN_M}m（{worst_at}）"
        );
    }

    #[test]
    fn p53_separate_pair_x_axis_2m1_not_separated() {
        // 口径根治的判定面：同一 0.02 归一化偏移，**x 轴**（×105 = 2.1m）比 **y 轴**
        // （×68 = 1.36m）远 1.54 倍。钉「x 轴同归一化偏移的实际米数」，与下面 y 轴那条
        // （1.36m、必须分离）成对，防将来误把米制阈值套回归一化距离。
        let a = (0.30, 0.50);
        let b = (0.32, 0.50);
        assert!((same_team_dist_m(a, b) - 2.1).abs() < 1e-9, "x 轴 0.02 归一化应为 2.1m");
        // 2.1m < 当前阈值（含序列化余量）→ 会被推到阈值；断言方向沿 x 轴。
        let (na, nb) = separate_pair_m(a, b, SAME_TEAM_MIN_DIST_M, true, true);
        assert!(same_team_dist_m(na, nb) >= SAME_TEAM_MIN_DIST_M - 1e-9, "分离后应达阈值");
        assert!((na.1 - a.1).abs() < 1e-12 && (nb.1 - b.1).abs() < 1e-12, "x 轴对推开方向应沿 x");
    }

    #[test]
    fn p53_separate_pair_y_axis_1m36_separated_to_min() {
        // 口径根治的核心面：0.02 归一化在 **y 轴** = 0.02×68 = 1.36m < 2.05m → 必须分离。
        // 旧口径（归一化欧氏 dist_norm=0.02，阈值 0.02）判「够远」不分离——正是 #53 的病灶。
        let a = (0.5, 0.40);
        let b = (0.5, 0.42);
        assert!((same_team_dist_m(a, b) - 1.36).abs() < 1e-9, "y 轴 0.02 归一化应为 1.36m");
        let (na, nb) = separate_pair_m(a, b, SAME_TEAM_MIN_DIST_M, true, true);
        let d = same_team_dist_m(na, nb);
        assert!(d >= SAME_TEAM_MIN_DIST_M - 1e-9, "y 轴 1.36m 应被分离到 ≥2.05m（d={:.4}）", d);
        // 对称推开：两人各让一半（沿 y 轴，各自 (阈值 − 1.36m)/2）
        assert!((na.0 - a.0).abs() < 1e-12 && (nb.0 - b.0).abs() < 1e-12, "推开方向应为 y 轴");
        let back = 0.40 - na.1;
        let fwd = nb.1 - 0.42;
        assert!((back - fwd).abs() < 1e-9, "y 推力应对称均分（back={:.6} fwd={:.6}）", back, fwd);
        let want = (SAME_TEAM_MIN_DIST_M - 1.36) / 2.0;
        assert!((back * PITCH_WIDTH_M - want).abs() < 1e-6, "各推 {:.3}m（实推 {:.4}m）", want, back * PITCH_WIDTH_M);
    }

    #[test]
    fn p53_separate_pair_uses_metric_direction_not_normalized() {
        // codex 点出的「半吊子」反例：距离用米制、方向用归一化欧氏单位向量是错的。
        // 取一对**米制**等距但轴向不同的点：Δ=(0.01, 0.005) → 米制 (1.05m, 0.34m)。
        // 归一化欧氏方向 ≈ (0.894, 0.447)；米制方向 ≈ (0.951, 0.308)。二者不同。
        // 正确的米制对称推开后，米制距离恰为 min_dist；用归一化方向推会差出可测的偏差。
        let a = (0.500, 0.500);
        let b = (0.510, 0.505);
        let (na, nb) = separate_pair_m(a, b, SAME_TEAM_MIN_DIST_M, true, true);
        let d = same_team_dist_m(na, nb);
        assert!((d - SAME_TEAM_MIN_DIST_M).abs() < 1e-9, "分离后米制距离应恰为阈值（d={:.6}）", d);
        // 若方向错用归一化单位向量，推开量在米制下会偏小（≈1.87m）——钉死终态距离即覆盖。
        let nx = (nb.0 - na.0) * PITCH_LENGTH_M;
        let ny = (nb.1 - na.1) * PITCH_WIDTH_M;
        let len = (nx * nx + ny * ny).sqrt();
        assert!((nx / len - 1.05 / len.max(1e-9)).abs() < 0.5, "米制方向应保持原轴向比");
        assert!(ny / len > 0.0, "推开方向应沿原点连线（不反向）");
    }

    #[test]
    fn p53_separate_pair_coincident_degenerates_along_x() {
        // 完全重合（d==0）无连线可依 → 确定性退化沿米制 +x：a 向 -x、b 向 +x，各推半程。
        let p = (0.5, 0.5);
        let (na, nb) = separate_pair_m(p, p, SAME_TEAM_MIN_DIST_M, true, true);
        let d = same_team_dist_m(na, nb);
        assert!((d - SAME_TEAM_MIN_DIST_M).abs() < 1e-9, "重合退化应推到恰为阈值（d={:.6}）", d);
        assert!(na.1 == p.1 && nb.1 == p.1, "退化方向应沿 x 轴");
        assert!(na.0 < p.0 && nb.0 > p.0, "应沿 x 双向对称推开");
    }

    #[test]
    fn p53_separate_pair_clamps_to_pitch() {
        // 边界：靠边线的球员被推开时 clamp01 吃掉越界位移。钉住「不越界」这一硬约束
        // （若 clamp 导致分离不足，`p53_same_team_spacing_ge_2m` 整场扫描会暴露）。
        let a = (0.5, 0.0); // 贴下边线
        let b = (0.5, 0.01);
        let (na, nb) = separate_pair_m(a, b, SAME_TEAM_MIN_DIST_M, true, true);
        for (x, y) in [na, nb] {
            assert!((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y), "分离后必须留在场内 ({x:.4},{y:.4})");
        }
        // a 已在边线上，无处可退 → 只有 b 能移动，终态间距会 < 阈值。这正是 design D2
        // 「边界可能使分离不足，需边界感知推开方向」的已知残留：此处只钉「不越界」。
        assert!(same_team_dist_m(na, nb) < SAME_TEAM_MIN_DIST_M, "边界场景下纯几何分离不足（已知残留）");
    }

    /// P1 Phase 0 / 2.2：同队间距 solver 的**确定性构造场景**。
    ///
    /// 22 人沿 x 排开、相邻同队 pair 间距 2.625m（≥ 阈值），不干扰目标 pair；再把 id 1/2
    /// （同为 home）放成指定的起点/终点。返回 `(starts, pos)` 供 `separate_same_team_m` 使用。
    /// ——不依赖任何 seed 恰好产出「两人逼近 <2.2m」的局面。
    fn spacing_scene(
        start_1: (f64, f64), end_1: (f64, f64),
        start_2: (f64, f64), end_2: (f64, f64),
    ) -> ([(f64, f64); 22], [(f64, f64); 22]) {
        let mut starts = [(0.5, 0.5); 22];
        let mut pos = [(0.5, 0.5); 22];
        for i in 0..22usize {
            let p = (0.03 + 0.025 * i as f64, 0.85);
            starts[i] = p;
            pos[i] = p;
        }
        starts[1] = start_1; pos[1] = end_1;
        starts[2] = start_2; pos[2] = end_2;
        (starts, pos)
    }

    #[test]
    fn p53_constructed_endpoint_contract() {
        // 端点契约（#53 D3）：同队 1/2 号**终点**相距 1.36m（y 轴 0.02 归一化）< 2.2m。
        // 直接喂 solver 的输入并断言输出，不依赖整场扫描里恰好出现的重叠。
        let (starts, mut pos) = spacing_scene(
            (0.5, 0.40), (0.5, 0.40),
            (0.5, 0.42), (0.5, 0.42),
        );
        let before = same_team_dist_m(pos[1], pos[2]);
        assert!((before - 1.36).abs() < 1e-9, "构造场景应先违规 1.36m（实 {:.6}m）", before);
        assert!(before < SAME_TEAM_MIN_DIST_M, "构造场景必须先低于阈值");
        let sent_off = [false; 22];
        let frozen = [false; 22];
        let swept_light = [false; 22];
        separate_same_team_m(&starts, &mut pos, &sent_off, &frozen, &swept_light);
        let after = same_team_dist_m(pos[1], pos[2]);
        assert!(
            after >= SAME_TEAM_MIN_DIST_M - SAME_TEAM_EPS,
            "构造的 1.36m 同队 pair 分离后应 ≥ {:.2}m（实 {:.4}m）",
            SAME_TEAM_MIN_DIST_M, after
        );
        // 「扫到无改动即停」契约：已达标的终态再跑一遍不得再推动（幂等）。
        let mut again = pos;
        separate_same_team_m(&starts, &mut again, &sent_off, &frozen, &swept_light);
        assert_eq!(again[1], pos[1], "端点契约：已达标 pair 不应被二次推动");
        assert_eq!(again[2], pos[2], "端点契约：已达标 pair 不应被二次推动");
    }

    #[test]
    fn p53_constructed_sweep_contract() {
        // 拍内扫掠契约（#53 D2 / viewer 线性插值）：两人本拍**路径对穿**——
        // 起点相距 52.5m、终点也相距 52.5m（端点都合规），但线性插值在中点重合（0m）。
        // 只查端点会漏掉「快跑者从队友身边穿过」，故必须断言拍中距离。
        let (starts, mut pos) = spacing_scene(
            (0.25, 0.5), (0.75, 0.5),
            (0.75, 0.5), (0.25, 0.5),
        );
        let mid_dist = |s: &[(f64, f64); 22], p: &[(f64, f64); 22]| {
            let ma = ((s[1].0 + p[1].0) * 0.5, (s[1].1 + p[1].1) * 0.5);
            let mb = ((s[2].0 + p[2].0) * 0.5, (s[2].1 + p[2].1) * 0.5);
            same_team_dist_m(ma, mb)
        };
        assert!(mid_dist(&starts, &pos) < 1e-9, "构造场景：拍中轨迹应先重合（实 {:.4}m）", mid_dist(&starts, &pos));
        let sent_off = [false; 22];
        let frozen = [false; 22];
        let swept_light = [false; 22];

        // (a) **纯几何**契约（不留预算）：`sweep_pair_lateral` 对全对穿应收敛到
        // 扫掠阈值 2.14m、只做 y 侧推。该函数是几何原语，预算由调用方施加。
        let (na, nb) = sweep_pair_lateral(
            starts[1], (0.75, 0.5), starts[2], (0.25, 0.5),
            true, true, false, false,
        );
        let mid = {
            let ma = ((starts[1].0 + na.0) * 0.5, (starts[1].1 + na.1) * 0.5);
            let mb = ((starts[2].0 + nb.0) * 0.5, (starts[2].1 + nb.1) * 0.5);
            same_team_dist_m(ma, mb)
        };
        assert!(
            mid >= SAME_TEAM_SWEPT_MIN_M - 1e-6,
            "sweep_pair_lateral 几何应达扫掠阈值 {:.2}m（实 {:.4}m）",
            SAME_TEAM_SWEPT_MIN_M, mid
        );
        let geo_dx_1_m = (na.0 - 0.75).abs() * PITCH_LENGTH_M;
        let geo_dx_2_m = (nb.0 - 0.25).abs() * PITCH_LENGTH_M;
        assert!(
            geo_dx_1_m < 1e-3 && geo_dx_2_m < 1e-3,
            "sweep_pair_lateral 只应侧向推移（实 {:.2e}m/{:.2e}m）",
            geo_dx_1_m, geo_dx_2_m
        );
        assert!(
            (na.1 - 0.5) * (nb.1 - 0.5) < 0.0,
            "两条轨迹应向相反侧推离（y：{:.4}/{:.4}）",
            na.1, nb.1
        );

        // (b) **S5a solver 路径**（有预算）：全对穿每侧需 2.14m > `A_MAX·DECISION_DT²`
        // = 2m，故只能在预算内推、中点恰在 detector 门（strict `<2.0m`）附近，并记
        // `constraint_infeasible`。完整 2.14m 余量由 S3b 的 10Hz 预测层恢复（plan §S5a）。
        let mut tallied = SeparationTally::default();
        separate_same_team_m_tallied(
            &starts, &mut pos, &sent_off, &frozen, &swept_light, &mut tallied, DECISION_DT,
        );
        let m = mid_dist(&starts, &pos);
        let budget_m = A_MAX * DECISION_DT * DECISION_DT;
        let d1 = same_team_dist_m((0.75, 0.5), pos[1]);
        let d2 = same_team_dist_m((0.25, 0.5), pos[2]);
        assert!(
            d1 <= budget_m + 1e-9 && d2 <= budget_m + 1e-9,
            "solver sweep 超预算：{d1:.6}/{d2:.6}m > {budget_m:.3}m"
        );
        assert!(
            m >= SAME_TEAM_OVERLAP_MIN_M - 1e-9,
            "预算内扫掠仍须守住 detector 门 {:.1}m（实 {:.4}m）",
            SAME_TEAM_OVERLAP_MIN_M, m
        );
        assert!(
            m < SAME_TEAM_SWEPT_MIN_M - 1e-6,
            "全对穿在 2m/拍预算下不应假装达到 {:.2}m（实 {:.4}m）",
            SAME_TEAM_SWEPT_MIN_M, m
        );
        assert!(
            tallied.constraint_infeasible_count > 0,
            "全对穿 + 预算不足必须记 constraint_infeasible（{tallied:?}）"
        );
        println!(
            "[p53 sweep S5a] geometry_mid={:.4}m budgeted_mid={:.4}m \
             displacement={:.4}/{:.4}m budget={budget_m:.3}m infeasible={}",
            mid, m, d1, d2, tallied.constraint_infeasible_count
        );
    }

    #[test]
    fn p53_constructed_sweep_start_unresolvable() {
        // 已知残留契约：**起点**本身已 < 扫掠阈值时本拍无解，solver 不得硬推终点
        // （否则会把「上一拍已违规」的锅甩给本拍、制造无谓位移）。
        let (starts, mut pos) = spacing_scene(
            (0.5, 0.50), (0.75, 0.50),
            (0.5, 0.51), (0.25, 0.50),
        );
        assert!(same_team_dist_m(starts[1], starts[2]) < SAME_TEAM_SWEPT_MIN_M, "构造：起点应先低于扫掠阈值");
        let sent_off = [false; 22];
        let frozen = [false; 22];
        let swept_light = [false; 22];
        separate_same_team_m(&starts, &mut pos, &sent_off, &frozen, &swept_light);
        assert_eq!(pos[1], (0.75, 0.50), "起点不可动且已违规 → 本拍无解，终点应原样返回");
        assert_eq!(pos[2], (0.25, 0.50), "起点不可动且已违规 → 本拍无解，终点应原样返回");
    }

    #[test]
    fn p53_same_team_frozen_participant_separates_mover() {
        // 覆盖「高亮参与者位置冻结、同拍 mover 必须绕开」这一路径：参与者是事件指定终点
        // （不可动，`frozen`），靠它最近的队友 mover 必须被推到 ≥2m。
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.ball_pos = (0.8, 0.5);
        st.possession = 0;
        st.carrier = 9;
        st.pos[1] = (0.4, 0.5);
        st.pos[2] = (0.4, 0.5); // id1 冻结在 id2 身旁
        let mut rng = SeededRng::new(1);
        let movers = beat_movers(&mut st, &mut rng, 1.0, &[9, 1], &[1]);
        assert!(same_team_dist_m(st.pos[1], st.pos[2]) >= SAME_TEAM_MIN_DIST_M - SAME_TEAM_EPS,
            "冻结参与者应把队友 mover 推开（d={:.4}m）",
            same_team_dist_m(st.pos[1], st.pos[2]));
        assert!(st.pos[1] == (0.4, 0.5), "冻结参与者自身不得被推动");
        assert!(movers.iter().any(|m| m.id == 2), "被推开的 id2 应出现在 movers");
    }

    #[test]
    fn p53_sent_off_not_separated() {
        // 罚下球员不产位置语义、也不参与分离（其位置保持不动）。
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.ball_pos = (0.8, 0.5);
        st.possession = 0;
        st.carrier = 9;
        st.pos[1] = (0.4, 0.5);
        st.pos[2] = (0.4, 0.5);
        st.sent_off[2] = true; // id2 罚下
        let mut rng = SeededRng::new(1);
        let _ = beat_movers(&mut st, &mut rng, 1.0, &[9, 2], &[2]);
        assert!(st.pos[2] == (0.4, 0.5), "罚下球员位置不得被分离改变");
    }

    #[test]
    fn p53_cross_team_not_constrained() {
        // 跨队 pair 不受同队 2m 约束：两名对手贴近（如抢断瞬间）不应被本 solver 推开。
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.ball_pos = (0.8, 0.5);
        st.possession = 0;
        st.carrier = 9;
        st.pos[5] = (0.4, 0.5);
        st.pos[15] = (0.405, 0.5); // home 5 与 away 15 贴近（~0.5m）
        let mut rng = SeededRng::new(1);
        let _ = beat_movers(&mut st, &mut rng, 1.0, &[9, 5, 15], &[5, 15]);
        assert!(same_team_dist_m(st.pos[5], st.pos[15]) < 2.0,
            "跨队 pair 不应被同队 2m 约束推开（d={:.4}m）",
            same_team_dist_m(st.pos[5], st.pos[15]));
    }

    #[test]
    fn p5_repulsion_separates_overlap() {
        // P34（#53）改**米制最终位置**断言：两个同队球员完全重叠、球在远处 →
        // 统一分离提交（`commit_beat_positions`）应把最终 `st.pos` 推到米制间距
        // ≥ `SAME_TEAM_MIN_DIST_M`。旧断言 `dist_norm > 0.005`（≈0.34m）既非米制、
        // 又只查 target 层，覆盖不到 carrier/dead_zone 停者的最终位置。
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.ball_pos = (0.8, 0.5);
        st.possession = 0; // home 持球
        st.carrier = 9;
        st.pos[1] = (0.4, 0.5);
        st.pos[2] = (0.4, 0.5); // 两个 home 外场球员完全重叠
        let mut rng = SeededRng::new(1);
        let movers = beat_movers(&mut st, &mut rng, 1.0, &[9], &[]);
        // 最终位置（st.pos）与 mover 终点都应满足米制阈值。
        let d_final = same_team_dist_m(st.pos[1], st.pos[2]);
        assert!(d_final >= SAME_TEAM_MIN_DIST_M - SAME_TEAM_EPS,
            "重叠球员最终位置应被米制分离（d={:.4}m）", d_final);
        let mut t1 = None;
        let mut t2 = None;
        for m in &movers {
            if m.id == 1 { t1 = Some((m.to_x, m.to_y)); }
            if m.id == 2 { t2 = Some((m.to_x, m.to_y)); }
        }
        if let (Some(a), Some(b)) = (t1, t2) {
            let d = same_team_dist_m(a, b);
            assert!(d >= SAME_TEAM_MIN_DIST_M - SAME_TEAM_EPS,
                "重叠球员 mover 终点应被米制分离（d={:.4}m）", d);
        }
    }

    // ---- P23 罚下球员不得再参与比赛 ----

    /// 构造"某球员被罚下"的确定场景：球在右半、home 持球、carrier=9。
    /// 返回一个已知会产 mover 的球员 id（其队形目标离当前位置足够远）。
    fn sent_off_scene() -> (MatchState, SeededRng) {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.ball_pos = (0.8, 0.5);
        st.possession = 0;
        st.carrier = 9;
        // 把 id 5 放离其队形目标足够远的位置，保证未罚下时必产 mover（对照组）
        st.pos[5] = (0.95, 0.05);
        (st, SeededRng::new(7))
    }

    #[test]
    fn p23_sent_off_produces_no_mover() {
        // 对照组：未罚下时 id 5 应产 mover（证明场景有效——不是"本来就不动"）
        let (mut st, mut rng) = sent_off_scene();
        let movers = compute_mover_candidates(&mut st, &mut rng, 1.0, &[9]);
        assert!(
            movers.iter().any(|m| m.id == 5),
            "对照组失败：未罚下的 id 5 应产 mover（场景设置无效）"
        );
        // 实验组：罚下后 id 5 不得出现在 movers
        let (mut st, mut rng) = sent_off_scene();
        st.sent_off[5] = true;
        let movers = compute_mover_candidates(&mut st, &mut rng, 1.0, &[9]);
        assert!(
            !movers.iter().any(|m| m.id == 5),
            "罚下球员 id 5 仍产 mover：{:?}",
            movers.iter().map(|m| m.id).collect::<Vec<_>>()
        );
    }

    #[test]
    fn p23_sent_off_keeper_produces_no_keeper_return() {
        // 对照组：门将离门 → 产 keeper_return
        // ⚠️ **2026-10-17（M1b）对照组起点由 0.2 改为 0.10**：M1b 后门将目标随球距出/退
        // （球在 x=0.8 ⇒ 目标 ≈ 0.19），起点 0.2 离目标只有 0.0092 < `DEAD_ZONE_METERS`（2m）
        // ⇒ 静区把 mover 吃掉、对照组会**空转**。0.10 离目标超出静区，mover 真的产出。
        // **本条的判据（罚下门将零 mover）本身未动。**
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.pos[0] = (0.10, 0.5);
        st.ball_pos = (0.8, 0.5);
        st.possession = 0;
        st.carrier = 9;
        let mut rng = SeededRng::new(7);
        let movers = compute_mover_candidates(&mut st, &mut rng, 1.0, &[9]);
        assert!(
            movers.iter().any(|m| m.id == 0 && m.action == "keeper_return"),
            "对照组失败：未罚下门将离门应产 keeper_return"
        );
        // 实验组：门将被罚下 → 不产 keeper_return（罚下门将不得再上场）
        let mut st = MatchState::new(&lineup);
        st.pos[0] = (0.2, 0.5);
        st.ball_pos = (0.8, 0.5);
        st.possession = 0;
        st.carrier = 9;
        st.sent_off[0] = true;
        let movers = compute_mover_candidates(&mut st, &mut rng, 1.0, &[9]);
        assert!(
            !movers.iter().any(|m| m.id == 0),
            "罚下门将 id 0 仍产 mover：{:?}",
            movers.iter().map(|m| (m.id, m.action.clone())).collect::<Vec<_>>()
        );
    }

    #[test]
    fn p23_sent_off_not_picked_as_tackler() {
        // 罚下球员比合法防守者更近，也不得被 nearest_defender 选中
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        let target = (0.5, 0.5);
        st.pos[4] = (0.51, 0.5); // 罚下者最近（home 防守方）
        st.pos[5] = (0.6, 0.5); // 合法防守者较远
        // S2c：nearest_defender 读 A1 桥后的 pos_m；直接单测改 st.pos 后刷新桥。
        crate::sync_pos_m_from_pos(&mut st);
        // 对照组：未罚下时 id 4 最近，应被选中
        let (id, _, _) = nearest_defender(&st, target, true);
        assert_eq!(id, 4, "对照组失败：未罚下的 id 4 应被选为抢断者");
        // 实验组：罚下后不得被选中（改选次近的合法防守者 id 5）
        st.sent_off[4] = true;
        let (id, _, _) = nearest_defender(&st, target, true);
        assert_eq!(id, 5, "罚下球员 id 4 被选为抢断者");
    }

    #[test]
    fn p23_sent_off_not_picked_as_close_down() {
        // 罚下球员比队友更近，也不得被 pick_close_down_players 选中
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        // S2c：pick_close_down_players 的 target 是**米制**点（函数已迁米制域）。
        let target = motion::metric::norm_to_m(0.5, 0.5);
        st.pos[11] = (0.51, 0.5); // 罚下者最近（away）
        st.pos[12] = (0.55, 0.5); // 合法队友次近
        for id in 13..=20usize {
            st.pos[id] = (0.9, 0.9); // 其余队友远处（米制最近者必须是 12）
        }
        st.sent_off[11] = true;
        crate::sync_pos_m_from_pos(&mut st);
        let picked = pick_close_down_players(&st, 1, target, 2);
        assert!(!picked.contains(&11), "罚下球员 id 11 被选为 close_down：{:?}", picked);
        assert!(picked.contains(&12), "合法队友 id 12 应被选中：{:?}", picked);
    }

    /// S2c owner 批准的例外：`pick_close_down_players` 在米制域用 S2b 归一化欧氏的
    /// y 权重 `k=105/68` 排序。构造「纯米制更近」与「k 度规更近」不同的两点，断言取后者。
    #[test]
    fn s2c_pick_close_down_uses_anisotropic_metric_rule() {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.carrier = -1; // 不排除任何外场
        for id in 0..22usize {
            st.pos_m[id] = (100.0, 60.0); // 其余人远
        }
        let target_m = (PITCH_LENGTH_M * 0.5, PITCH_WIDTH_M * 0.5);
        // id11: dx=3, dy=0
        st.pos_m[11] = (target_m.0 + 3.0, target_m.1);
        // id12: dx=2, dy=2
        st.pos_m[12] = (target_m.0 + 2.0, target_m.1 + 2.0);
        let k = PITCH_LENGTH_M / PITCH_WIDTH_M;
        let pure11 = 3.0f64;
        let pure12 = (2.0f64 * 2.0 + 2.0 * 2.0).sqrt();
        let k11 = 3.0f64;
        let k12 = (2.0f64 * 2.0 + (k * 2.0) * (k * 2.0)).sqrt();
        assert!(pure12 < pure11, "夹具失效：纯米制应取 12");
        assert!(k11 < k12, "夹具失效：k 度规应取 11");
        let picked = pick_close_down_players(&st, 1, target_m, 1);
        assert_eq!(
            picked,
            vec![11],
            "pick_close_down_players 必须用 k=105/68 各向异性米制度规（纯米制会取 12）"
        );
    }

    #[test]
    fn p23_kickoff_pick_skips_sent_off() {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        // 无人罚下：恒返回默认（不改变既有事件流）
        assert_eq!(kickoff_pick(&st, 9, -1), 9);
        assert_eq!(kickoff_pick(&st, 12, -1), 12);
        assert_eq!(kickoff_pick(&st, 10, -1), 10);
        assert_eq!(kickoff_pick(&st, 11, -1), 11);
        // 默认被罚下 → 按 id 顺序取该队下一个未被罚下者
        st.sent_off[9] = true;
        assert_eq!(kickoff_pick(&st, 9, -1), 10);
        st.sent_off[10] = true;
        assert_eq!(kickoff_pick(&st, 9, -1), 1); // 9,10 已罚下 → 回绕到 1
        st.sent_off[12] = true;
        assert_eq!(kickoff_pick(&st, 12, -1), 13);
        // avoid（接球者选择时=开球者）：默认未罚下但与 avoid 相同 → 跳过，取下一个
        assert_eq!(kickoff_pick(&st, 11, -1), 11);
        assert_eq!(kickoff_pick(&st, 11, 11), 13, "receiver 应跳过 kickoff_id 12（12 被罚下）与 avoid 11");
        // 全队外场罚下 → 回退门将（home 0 / away 21；理论不可达但规则允许）
        for id in 1..=10 {
            st.sent_off[id] = true;
        }
        assert_eq!(kickoff_pick(&st, 9, -1), 0);
        // 跨队不串：9 被罚下只影响 home 侧（11-20）
        assert_eq!(kickoff_pick(&st, 11, -1), 11);
    }

    #[test]
    fn p23_kickoff_receiver_never_equals_kicker() {
        // 自传退化守卫：开球者与接球者不得为同一人（两 id 都合法未罚下，L2 零参与抓不到）。
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        // 最坏情形：home 丢球，开球者 9 被罚下 → 开球者回绕到 10；接球者默认 10 被 avoid 排除 → 11？
        // 构造：home 侧 9 罚下，away 侧 11 罚下，验证 kicker/receiver 不相等。
        st.sent_off[9] = true;
        st.sent_off[11] = true;
        let kicker = kickoff_pick(&st, 9, -1); // home 丢球开球者
        let receiver = kickoff_pick(&st, 10, kicker); // home 丢球接球者
        assert_ne!(kicker, receiver, "开球者与接球者不得相同（kicker={} receiver={}）", kicker, receiver);
    }

    #[test]
    fn p23_all_outfield_sent_off_is_total_and_never_returns_sent_off() {
        // 退化态：某队 10 名外场全部罚下（每队最多 10 红，门将不产犯规）。三个选择器都必须
        // total（不 panic）且不返回罚下球员——由恒不被罚下的门将顶上。
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        for id in 1..=10 {
            st.sent_off[id] = true; // home 外场清空（门将 0 保留）
        }
        let target = (0.5, 0.5);
        // nearest_defender：home 防守方无可选外场 → 回退门将 0（非罚下），且距离按门将实际位置算
        // （不能是 f64::MAX——调用方按距离分档，f64::MAX 会被误判为"最远档"）
        st.pos[0] = (0.3, 0.5);
        // S2c：nearest_* 读 A1 桥后的 pos_m；直接单测改 st.pos 后刷新桥。
        crate::sync_pos_m_from_pos(&mut st);
        let (id, p, d) = nearest_defender(&st, (0.31, 0.5), true);
        assert_eq!(id, 0, "home 外场全罚下时应回退门将 0，而非 panic 或返回罚下球员");
        assert!(
            (p.0 - 0.3).abs() <= 1e-12 && (p.1 - 0.5).abs() <= 1e-12,
            "回退门将位置应保持归一化 (0.3,0.5)，got {p:?}"
        );
        let want = distance_meters((0.3, 0.5), (0.31, 0.5));
        assert!(
            (d - want).abs() < 1e-9,
            "回退门将的距离应按实际位置算（got {} want {}，f64::MAX={}）",
            d, want, f64::MAX
        );
        // nearest_teammate：home 传球者 id=1（已罚下，仅用于构造）→ 回退门将 0
        let (id, _) = nearest_teammate(&st, target, true, 3);
        assert_eq!(id, 0, "home 队友全罚下时应回退门将 0");
        // 传球者本人是门将 → 无队友可传，返回自身（仍 total，不 panic）
        let (id, _) = nearest_teammate(&st, target, true, 0);
        assert_eq!(id, 0);
        // kickoff_pick：home 外场全罚下 → 回退门将 0（不返回罚下球员）
        assert_eq!(kickoff_pick(&st, 9, -1), 0);
        // away 侧不受影响
        assert_eq!(kickoff_pick(&st, 12, -1), 12);
        // nearest_in_team（P24）：home 外场全罚下 → 回退门将 0（不返回 -1，避免 st.pos[-1] panic）
        assert_eq!(nearest_in_team(&st, target, 0), 0, "home 外场全罚下时 nearest_in_team 应回退门将 0");
        // away 侧对称：away 外场全罚下 → 回退门将 21
        let mut st3 = MatchState::new(&lineup);
        for id in 11..=20 {
            st3.sent_off[id] = true; // away 外场清空（门将 21 保留）
        }
        assert_eq!(nearest_in_team(&st3, target, 1), 21, "away 外场全罚下时 nearest_in_team 应回退门将 21");
        // 对照组：未全罚下 → 返回最近外场（非门将 0）
        let mut st2 = MatchState::new(&lineup);
        st2.pos[1] = (0.6, 0.5); // 把外场 id 1 放离 target 更近
        st2.pos[0] = (0.05, 0.5);
        crate::sync_pos_m_from_pos(&mut st2);
        let picked = nearest_in_team(&st2, target, 0);
        assert!(picked >= 1 && picked <= 10, "未全罚下时应返回最近外场，got {}", picked);

        // nearest_any（P25/#46）：两队外场全罚下 → 回退 home 门将 0（不返回 -1）
        let mut st4 = MatchState::new(&lineup);
        for id in 1..=10 {
            st4.sent_off[id] = true;
        }
        for id in 11..=20 {
            st4.sent_off[id] = true;
        }
        assert_eq!(nearest_any(&st4, target), 0, "两队外场全罚下时 nearest_any 应回退 home 门将 0");
        // 对照组：有合法外场 → 返回外场（非门将 0/21）
        assert!(nearest_any(&st2, target) >= 1 && nearest_any(&st2, target) <= 20, "有合法外场时 nearest_any 不应回退门将");
    }

    #[test]
    fn p25_forward_pass_degenerate_returns_keeper_not_panic() {
        // P25/#45：该队外场全罚下且仅存球员持球需向前推进时，emit_forward_pass_highlight
        // 内联选择器不得返回 -1（否则 st.pos[-1] 越界 panic），应回退该队门将。
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        // home 外场 1..=9 罚下，仅存 10 持球；把 10 放离球门足够远触发向前传球路径
        for id in 1..=9 {
            st.sent_off[id] = true;
        }
        st.possession = 0;
        st.carrier = 10;
        st.pos[10] = (0.1, 0.5); // 深处己方半场，dist_to_goal 大
        crate::sync_pos_m_from_pos(&mut st);
        let mut rng = SeededRng::new(7);
        let mut events = Vec::new();
        // 不应 panic；且产出的 pass to 应是门将 0
        emit_forward_pass_highlight(&mut st, &mut rng, &mut events, 1.0, &mut observation::BehaviorObservationRecorder::disabled());
        let pass = events.iter().find(|e| e.type_ == EventType::Pass).expect("应产出一条向前传球");
        assert_eq!(pass.to, Some(0), "退化态向前传球应回退门将 0，而非 -1 或罚下球员");
    }

    // ---- P6 门球 + 进球回中圈测试 ----

    /// 门球开大脚 pass：无 to、subject = 门将、球从门线飞向中场
    fn find_goal_kick_pass(s: &str) -> Option<String> {
        // A 冻结流下门将也会有**开放比赛**的长传（同样无 `to`），起点不必在门线；
        // 本测试的语义是门球（“从门线飞向中场”），故查找器同时要求起点贴门线，
        // 避免把开放比赛长传误判为门球。判据（起点门线 + 落点范围）未变。
        json_events(s).iter().find(|e| {
            if type_of(e) != "pass" || json_num(e, "to").is_some() {
                return false;
            }
            let Some(subject) = json_num(e, "subject") else { return false };
            if subject != 0.0 && subject != 21.0 {
                return false;
            }
            let line = if subject == 0.0 { 0.02 } else { 0.98 };
            json_num(e, "x").map(|x| (x - line).abs() < 0.01).unwrap_or(false)
        }).cloned()
    }

    #[test]
    fn p6_goal_kick_produced_on_off_target() {
        // off_target → 门球：找到门将开大脚 pass（无 to、subject=门将、从门线飞向中场）
        let cfg = MatchConfig::default_();
        for seed in 1..15u64 {
            let s = simulate(seed, cfg);
            if let Some(gk_pass) = find_goal_kick_pass(&s) {
                // 门将开大脚：起点门线（x≈0.02 或 0.98），落点在中场偏对方半场
                let x = json_num(&gk_pass, "x").unwrap();
                let x2 = json_num(&gk_pass, "x2").unwrap();
                let gk = json_num(&gk_pass, "subject").unwrap() as i32;
                let gk_line = if gk == 0 { 0.02 } else { 0.98 };
                assert!((x - gk_line).abs() < 0.01, "门将开大脚起点应在门线: x={}", x);
                // 落点在中场偏对方半场：中线和对方禁区前之间（离门线 0.12-0.42 之外）
                let dist_from_goal = (x2 - gk_line).abs();
                assert!(dist_from_goal > 0.35 && dist_from_goal < 0.9, "落点应在中场偏对方半场: x2={} gk_line={}", x2, gk_line);
                return;
            }
        }
        panic!("没有任何 seed 产出门球（门将开大脚 pass 无 to）");
    }

    #[test]
    fn p6_goal_kick_then_loose_ball() {
        // 门球后：开大脚球到达落点 → 松散球（beat.ball loose:true）→ 拾取恢复
        let cfg = MatchConfig::default_();
        let mut checked = 0;
        for seed in 1..20u64 {
            let s = simulate(seed, cfg);
            if let Some(gk_pass) = find_goal_kick_pass(&s) {
                // 找门球 pass 之后是否出现 loose ball
                let evts = json_events(&s);
                let idx = evts.iter().position(|e| *e == gk_pass).unwrap();
                let after: Vec<&String> = evts.iter().skip(idx + 1).collect();
                // 门球开大脚：飞行期 beat 无 main/ball，finalize 后解析为两种合法结果——
                // (a) 争抢球：beat.ball loose:true；(b) 外场球员控下：beat main（subject 非门将）。
                // 门球落点已避开球员（goal_kick_land），但追逐者飞行期可能到位 → 两种都可能。
                // C1a S3c：beat 密度 6/s（全状态 10Hz），窗口按**时间**（8s）而不是 beat 条数，
                // 否则飞行 ~2-4s 会吃掉 12 条 beat 的旧窗口（旧 2Hz 下 12 beat ≈ 6s+）。
                let pass_t = extract_num_field(&gk_pass, "t").unwrap_or(0.0);
                let resolved = after.iter().find(|e| {
                    extract_num_field(e, "t").map(|t| t <= pass_t + 8.0).unwrap_or(false)
                        && (e.contains("\"main\":") || e.contains("\"ball\":"))
                });
                let ok = match resolved {
                    Some(e) if e.contains("\"loose\":true") => true,
                    Some(e) if e.contains("\"main\":") => {
                        extract_main_subject(e).map(|s| s != 0 && s != 21).unwrap_or(false)
                    }
                    _ => false,
                };
                assert!(ok, "门球后 12 beat 内应解析为争抢球（loose）或外场球员控下（main）");
                checked += 1;
                if checked >= 3 { return; }
            }
        }
        assert!(checked > 0, "应有门球被检查");
    }

    #[test]
    fn p6_goal_direct_center_spot() {
        // 进球后：球直接回中圈（dead_ball 阶段 ball_pos=中圈，事件流 kickoff 起点球在中圈）
        let cfg = MatchConfig::default_();
        let mut checked = 0;
        for seed in 1..25u64 {
            let s = simulate(seed, cfg);
            let evts = json_events(&s);
            for (i, e) in evts.iter().enumerate() {
                if type_of(e) != "shot" || !e.contains("\"result\":\"goal\"") { continue; }
                // 进球后应有 kickoff（回中圈重开），其 x=0.5,y=0.5
                let next_kickoff = evts.iter().skip(i + 1).find(|n| type_of(n) == "kickoff");
                if let Some(k) = next_kickoff {
                    let x = json_num(k, "x").unwrap_or(-1.0);
                    let y = json_num(k, "y").unwrap_or(-1.0);
                    assert!((x - 0.5).abs() < 0.01 && (y - 0.5).abs() < 0.01, "进球后 kickoff 应从中圈: ({},{})", x, y);
                    checked += 1;
                    if checked >= 3 { return; }
                }
            }
        }
        assert!(checked > 0, "应有进球被检查");
    }

    // ---- P6 批次1：出界重开 + 角球 + 界外球 + 头球 + 协议 h ----

    fn find_pass_detail(s: &str, detail: &str) -> Option<String> {
        let target = format!("\"{}\"", detail);
        json_events(s).iter().find(|e| {
            type_of(e) == "pass" && json_field(e, "detail").as_deref() == Some(target.as_str())
        }).cloned()
    }

    fn find_shot_detail(s: &str, detail: &str) -> Option<String> {
        let target = format!("\"{}\"", detail);
        json_events(s).iter().find(|e| {
            type_of(e) == "shot" && json_field(e, "detail").as_deref() == Some(target.as_str())
        }).cloned()
    }

    fn h_of(e: &str) -> Option<f64> {
        json_num(e, "h")
    }

    /// 取 `"out_pos":[x,y]` 的二元组（P27 出界真实坐标）。
    fn out_pos_of(e: &str) -> Option<(f64, f64)> {
        let idx = e.find("\"out_pos\":[")?;
        let rest = &e[idx + "\"out_pos\":[".len()..];
        let end = rest.find(']')?;
        let inner = &rest[..end];
        let mut it = inner.split(',');
        let x: f64 = it.next()?.trim().parse().ok()?;
        let y: f64 = it.next()?.trim().parse().ok()?;
        Some((x, y))
    }

    /// P27 出界 pass 字段契约（三条出界路径共用断言）：
    /// result="out"、out_side ∈ {goal_line,sideline} 且与 detail 一致、x2/y2 ∈[0,1]（场内投影）、
    /// out_pos 存在且**真的越界**（至少一维 <0 或 >1）、out_pos 与 x2/y2 语义不同（投影≠真实点）。
    fn assert_out_fields(e: &str, expect_detail: &str) {
        assert_eq!(type_of(e), "pass", "出界事件应为 pass: {}", e);
        assert_eq!(json_str(e, "result").as_deref(), Some("out"), "出界 pass result 应为 out: {}", e);
        let expect_side = if expect_detail == "out_goal_line" { "goal_line" } else { "sideline" };
        assert_eq!(json_str(e, "out_side").as_deref(), Some(expect_side), "out_side 应为 {}: {}", expect_side, e);
        assert_eq!(json_str(e, "detail").as_deref(), Some(expect_detail), "detail 应保留: {}", e);
        assert!(json_num(e, "to").is_none(), "出界 pass to 应为 None: {}", e);
        let x2 = json_num(e, "x2").expect("出界 pass 应有 x2（场内投影）");
        let y2 = json_num(e, "y2").expect("出界 pass 应有 y2（场内投影）");
        assert!(x2 >= 0.0 && x2 <= 1.0 && y2 >= 0.0 && y2 <= 1.0, "x2/y2 应钳制 [0,1]（协议不破）: {}", e);
        let (opx, opy) = out_pos_of(e).unwrap_or_else(|| panic!("出界 pass 应有 out_pos: {}", e));
        assert!(
            opx < 0.0 || opx > 1.0 || opy < 0.0 || opy > 1.0,
            "out_pos 应为真实越界坐标（至少一维越界）: ({}, {}) in {}",
            opx, opy, e
        );
        // 语义区分：投影点必然有一维等于边界（0/1），真实点不是投影点本身。
        assert!(
            (opx != x2) || (opy != y2),
            "out_pos（真实越界点）不应等于 x2/y2（投影点）: {}", e
        );
    }

    #[test]
    fn p27_out_pass_fields_all_paths() {
        // P27 D2/D1：三条出界路径（槽位出界 / 普通传球出界 / 头球解围出界）都发
        // result="out" + out_side + 真实越界 out_pos，且 x2/y2 保持场内投影。
        // 用 find_pass_detail 命中 detail=out_* 即覆盖三条路径的事件形状（detail 由各路径唯一确定）。
        let cfg = MatchConfig::default_();
        let mut seen = std::collections::HashSet::new();
        for seed in 1..80u64 {
            let s = simulate(seed, cfg);
            for e in json_events(&s) {
                let detail = json_str(&e, "detail");
                match detail.as_deref() {
                    Some("out_sideline") => { assert_out_fields(&e, "out_sideline"); seen.insert("sideline"); }
                    Some("out_goal_line") => { assert_out_fields(&e, "out_goal_line"); seen.insert("goal_line"); }
                    _ => {}
                }
            }
            if seen.len() == 2 { break; }
        }
        assert_eq!(seen.len(), 2, "应同时覆盖出边线与出底线两条出界边: {:?}", seen);
    }

    #[test]
    fn p27_contested_preserved_for_restart_passes() {
        // P27 D1：门球开大脚 / 角球发球 pass 的 result 仍是 "contested"（落点是争抢点，非出界），
        // 且**不带** out_side/out_pos（那是出界字段）。这是本 change 最容易改错的地方。
        let cfg = MatchConfig::default_();
        let mut saw_goal_kick = false;
        let mut saw_corner = false;
        for seed in 1..80u64 {
            let s = simulate(seed, cfg);
            for e in json_events(&s) {
                if type_of(e.as_str()) != "pass" { continue; }
                let has_to = json_num(&e, "to").is_some();
                let detail = json_str(&e, "detail");
                let is_corner = detail.as_deref() == Some("corner");
                let subj = json_num(&e, "subject").unwrap_or(-1.0) as i32;
                // 门球开大脚：无 to + 门将 subject + **无 lead**（重开发球不带走位/落点演绎字段；
                // 开放比赛里门将自己的出球也满足前两条，但它带 lead，不是重开）。
                let is_gk_pass = !has_to && (subj == 0 || subj == 21) && json_num(&e, "lead").is_none();
                if is_corner {
                    assert_eq!(json_str(&e, "result").as_deref(), Some("contested"), "角球发球应仍为 contested: {}", e);
                    assert!(out_pos_of(&e).is_none(), "角球发球不应带 out_pos: {}", e);
                    saw_corner = true;
                }
                if is_gk_pass {
                    assert_eq!(json_str(&e, "result").as_deref(), Some("contested"), "门球开大脚应仍为 contested: {}", e);
                    assert!(out_pos_of(&e).is_none(), "门球不应带 out_pos: {}", e);
                    saw_goal_kick = true;
                }
            }
            if saw_goal_kick && saw_corner { break; }
        }
        assert!(saw_goal_kick, "应扫到门球开大脚 pass");
        assert!(saw_corner, "应扫到角球发球 pass");
    }

    #[test]
    fn p27_clearance_normal_still_contested() {
        // 正常头球解围（detail=clearance，非出界）仍是 contested、无出界字段；
        // 只有解围**出界**（detail=out_*）才改 result=out。
        let cfg = MatchConfig::default_();
        for seed in 1..80u64 {
            let s = simulate(seed, cfg);
            if let Some(e) = find_pass_detail(&s, "clearance") {
                assert_eq!(json_str(&e, "result").as_deref(), Some("contested"), "正常解围应为 contested: {}", e);
                assert!(out_pos_of(&e).is_none(), "正常解围不应带 out_pos: {}", e);
                return;
            }
        }
        panic!("没有任何 seed 产出正常头球解围（detail=clearance）");
    }

    #[test]
    fn p6_pass_out_sideline_throw_in() {
        // 传球出边线 → 界外球：detail=out_sideline、to=None、坐标钳制；后续掷球 pass（外场、h=0）
        let cfg = MatchConfig::default_();
        for seed in 1..60u64 {
            let s = simulate(seed, cfg);
            if let Some(out) = find_pass_detail(&s, "out_sideline") {
                assert!(json_num(&out, "to").is_none(), "出界 pass to 应为 None: {}", out);
                let x2 = json_num(&out, "x2").unwrap();
                let y2 = json_num(&out, "y2").unwrap();
                assert!(x2 >= 0.0 && x2 <= 1.0 && y2 >= 0.0 && y2 <= 1.0, "出界落点应钳制 [0,1]");
                // 后续掷球：下一个有 to 的 pass（掷球者非门将、h=0）
                let evts = json_events(&s);
                let idx = evts.iter().position(|e| *e == out).unwrap();
                let throw_in = evts.iter().skip(idx + 1).find(|e| {
                    type_of(e) == "pass" && json_num(e, "to").is_some()
                });
                if let Some(ti) = throw_in {
                    let subj = json_num(ti, "subject").unwrap() as i32;
                    assert!(subj != 0 && subj != 21, "掷球者应为外场球员非门将: {}", subj);
                    assert_eq!(h_of(ti), Some(0.0), "界外球掷球 h 应为 0: {}", ti);
                }
                return;
            }
        }
        panic!("没有任何 seed 产出传球出边线（detail=out_sideline）");
    }

    #[test]
    fn p6_pass_out_goal_line_goal_kick() {
        // 传球出底线 → 门球 / 解围出底线 → 角球：detail=out_goal_line、to=None。
        // 区分 source：普通传球出底线带 lead 字段（lead_point 提前量），防方解围无 lead。
        let cfg = MatchConfig::default_();
        let mut saw_normal = false;
        let mut saw_clearance = false;
        // 路径组合是确定性 RNG 级联的结果：犯规机制重排了事件流，把范围放宽到 400 seed
        // 保证两类出底线路径（普通传球→门球 / 解围→角球）都扫到（组合事件，非每场必有）。
        for seed in 1..400u64 {
            let s = simulate(seed, cfg);
            if let Some(out) = find_pass_detail(&s, "out_goal_line") {
                // 跳过太靠近终场的出底线：比赛结束(<5400)前没有足够时间走完重开(角球/门球)准备期，
                // 引擎会直接吹 whistle。tackle 修复等 RNG 级联会改变"首个出底线"落在哪个 seed 的时刻，
                // 这类样本不代表"解围→角球"链路失效。
                let out_t = json_num(&out, "t").unwrap_or(0.0);
                if out_t > 5300.0 {
                    continue;
                }
                assert!(json_num(&out, "to").is_none(), "出底线 pass to 应为 None: {}", out);
                let has_lead = json_field(&out, "lead").is_some();
                let evts = json_events(&s);
                let idx = evts.iter().position(|e| *e == out).unwrap();
                if has_lead {
                    // 普通传球出底线（source=NormalPass）→ 门球：门将开大脚（subject=门将、无 to）
                    let has_gk_kick = evts.iter().skip(idx + 1).any(|e| {
                        type_of(e) == "pass" && json_num(e, "to").is_none()
                            && json_num(e, "subject").map(|s| s == 0.0 || s == 21.0).unwrap_or(false)
                    });
                    assert!(has_gk_kick, "普通传球出底线后应出现门将开大脚");
                    saw_normal = true;
                } else {
                    // 防方解围出底线（source=Clearance）→ 角球发球（detail=corner）
                    let has_corner = evts.iter().skip(idx + 1).any(|e| {
                        type_of(e) == "pass" && json_field(e, "detail").as_deref() == Some("\"corner\"")
                    });
                    assert!(has_corner, "防方解围出底线后应出现角球发球");
                    saw_clearance = true;
                }
                if saw_normal && saw_clearance { return; }
            }
        }
        assert!(saw_normal, "应见到普通传球出底线→门球路径");
        assert!(saw_clearance, "应见到防方解围出底线→角球路径");
    }

    #[test]
    fn p6_shot_off_target_no_detail() {
        // 射门打偏：不加 out_goal_line detail（负向断言，协议 spec）
        let cfg = MatchConfig::default_();
        for seed in 1..30u64 {
            let s = simulate(seed, cfg);
            let evts = json_events(&s);
            let off = evts.iter().find(|e| {
                type_of(e) == "shot" && e.contains("\"result\":\"off_target\"")
            });
            if let Some(shot) = off {
                assert!(!shot.contains("\"out_goal_line\""), "射门打偏不应带 out_goal_line detail: {}", shot);
                return;
            }
        }
        panic!("没有任何 seed 产出 off_target 射门");
    }

    #[test]
    fn p6_corner_kick_structure() {
        // 长角球发球：detail=corner、to=None、h>0、起点 = **发球者连续积分位置**（C1a S4 起
        // 走位目标是固定角旗点、settle 在 REACH_TOL/站立退让内，因此起点在角旗附近而非精确 0/1）、
        // 落点禁区附近。
        let cfg = MatchConfig::default_();
        for seed in 1..80u64 {
            let s = simulate(seed, cfg);
            if let Some(corner) = find_pass_detail(&s, "corner") {
                assert!(json_num(&corner, "to").is_none(), "角球发球 to 应为 None: {}", corner);
                let h = h_of(&corner).expect("角球发球应有 h");
                assert!(h > 0.0, "角球发球 h 应>0: {}", corner);
                let x = json_num(&corner, "x").unwrap();
                let y = json_num(&corner, "y").unwrap();
                let x2 = json_num(&corner, "x2").unwrap();
                // 起点在角旗附近：走位者站立点最多退让 ~2.3m + 1m 到达半径 + 分离余量。
                let cx = if x < 0.5 { 0.0 } else { 1.0 };
                let cy = if y < 0.5 { 0.0 } else { 1.0 };
                let d_m = distance_meters((x, y), (cx, cy));
                assert!(
                    d_m <= 4.0,
                    "角球发球起点应在角旗附近（实测 {d_m:.2}m，起点 ({x},{y})）"
                );
                // 落点禁区附近（按角旗侧判断攻方：cx=1 → home 攻；cx=0 → away 攻）
                if cx == 1.0 {
                    assert!(x2 > 0.5, "home 攻角球落点应在禁区: x2={}", x2);
                } else {
                    assert!(x2 < 0.5, "away 攻角球落点应在禁区: x2={}", x2);
                }
                return;
            }
        }
        panic!("没有任何 seed 产出角球发球（detail=corner）");
    }

    #[test]
    fn p6_corner_battle_double_chase() {
        // P1 Phase 0 / 2.2：**显式构造**角球落点 battle，替换旧的「扫 80 个 seed 找角球」夹具。
        // 旧写法两处脆弱：(a) 没有角球时 panic；(b) 有角球但没有松散球 beat 时**静默通过**
        // （断言写在 if let 里）——契约实际上可能从未被检查。
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.possession = 0; // home 攻
        st.carrier = -1;   // 角球落点无人持球
        let land = (0.92, 0.50);
        st.ball_pos = land;
        // 两队外场先铺开，再放一个「离落点最近」的攻/防 chaser。
        for id in 1..=10usize { st.pos[id] = (0.30, 0.10); }
        for id in 11..=20usize { st.pos[id] = (0.70, 0.90); }
        st.pos[4] = (0.60, 0.50);  // home 离落点最近（33.6m）
        st.pos[14] = (0.80, 0.55); // away 离落点最近（~13.1m）
        // S2c：nearest_in_team 读 A1 桥后的 pos_m；直接夹具改 st.pos 后刷新桥。
        crate::sync_pos_m_from_pos(&mut st);
        let mut rng = SeededRng::new(1);
        start_battle_loose(&mut st, land, (1.0, 0.0));
        assert_eq!(
            st.loose.as_ref().unwrap().battle,
            Some((4, 14)),
            "角球 battle 应在 loose 启动时固定攻/防双追逐者（各队最近者）"
        );

        // 契约①：防方 chaser 以 action=chase 追**落点**（不是 close_down / 队形目标），
        // 且 loose 生命周期内身份固定（不随 tick 漂移）。
        for step in 0..3 {
            let t = 1.0 + step as f64 * DECISION_DT;
            let st_before = st.loose.as_ref().unwrap().battle;
            let mut events = Vec::new();
            advance_loose(
                &mut st,
                &mut rng,
                &mut events,
                t,
                &mut observation::BehaviorObservationRecorder::disabled(),
            );
            // S3a：advance_* 只写 pending_beat；直接驱动路径需自行 flush 后才可见 beat。
            emit_segment(&mut st, &mut events, t, None);
            assert_eq!(st.loose.as_ref().and_then(|l| l.battle), st_before,
                "第 {} 拍后 battle 双追逐者身份漂移", step);
            let beat = events.iter().find(|e| e.type_ == EventType::Beat)
                .unwrap_or_else(|| panic!("第 {} 拍 advance_loose 应产 beat（球未到拾取半径）", step));
            let json = beat.to_json();
            let chases = json.matches("\"action\":\"chase\"").count();
            assert!(chases >= 2, "角球 battle 松散球 beat 应有攻防双追逐（≥2 chase），实得 {}: {}", chases, json);
            assert!(json.contains("\"id\":14"), "防方固定 chaser id14 应出现在 beat movers 中: {}", json);
        }
        // 球还在滚（atk chaser 33.6m 外，3 拍走不到拾取半径）⇒ battle 仍存活。
        assert!(st.loose.is_some(), "3 拍内不应被拾取（构造距离 33.6m）");
    }

    #[test]
    fn p6_header_shot_h_zero() {
        // 头球射门：shot detail=header、h=0、result 三值之一
        let cfg = MatchConfig::default_();
        for seed in 1..100u64 {
            let s = simulate(seed, cfg);
            if let Some(header) = find_shot_detail(&s, "header") {
                assert_eq!(h_of(&header), Some(0.0), "头球射门 h 应为 0: {}", header);
                let has_result = ["\"result\":\"goal\"", "\"result\":\"saved\"", "\"result\":\"off_target\""]
                    .iter().any(|r| header.contains(r));
                assert!(has_result, "头球射门应有 result 三值之一: {}", header);
                return;
            }
        }
        panic!("没有任何 seed 产出头球射门（shot detail=header）");
    }

    #[test]
    fn p6_clearance_structure() {
        // 头球解围：pass detail=clearance、h=0、落点禁区外
        let cfg = MatchConfig::default_();
        for seed in 1..100u64 {
            let s = simulate(seed, cfg);
            if let Some(clr) = find_pass_detail(&s, "clearance") {
                assert_eq!(h_of(&clr), Some(0.0), "头球解围 h 应为 0: {}", clr);
                // 落点禁区外：x2 在 0.16-0.84（禁区外）
                let x2 = json_num(&clr, "x2").unwrap();
                assert!(x2 > 0.16 && x2 < 0.84, "解围落点应在禁区外: x2={}", x2);
                return;
            }
        }
        panic!("没有任何 seed 产出头球解围（pass detail=clearance）");
    }

    #[test]
    fn p6_throw_in_h_zero_non_gk() {
        // 界外球掷球：外场球员、h=0、有 to（掷向附近队友）
        let cfg = MatchConfig::default_();
        for seed in 1..60u64 {
            let s = simulate(seed, cfg);
            if let Some(out) = find_pass_detail(&s, "out_sideline") {
                let evts = json_events(&s);
                let idx = evts.iter().position(|e| *e == out).unwrap();
                let throw_in = evts.iter().skip(idx + 1).find(|e| {
                    type_of(e) == "pass" && json_num(e, "to").is_some()
                });
                if let Some(ti) = throw_in {
                    let subj = json_num(ti, "subject").unwrap() as i32;
                    assert!(subj != 0 && subj != 21, "掷球者应为外场球员: {}", subj);
                    assert_eq!(h_of(ti), Some(0.0), "界外球掷球 h 应为 0: {}", ti);
                    assert!(json_num(ti, "to").is_some(), "界外球应掷向队友: {}", ti);
                }
                return;
            }
        }
        panic!("没有任何 seed 产出界外球");
    }

    #[test]
    fn p6_h_field_serialization() {
        // 协议 h 字段：门球开大脚 h>0；角球发球 h>0；界外球掷球 h=0；头球类 h=0
        let cfg = MatchConfig::default_();
        let mut saw_goal_kick_h = false;
        let mut saw_corner_h = false;
        for seed in 1..80u64 {
            let s = simulate(seed, cfg);
            if let Some(gk) = find_goal_kick_pass(&s) {
                let h = h_of(&gk).expect("门球开大脚应有 h");
                assert!(h > 0.0, "门球开大脚 h 应>0: {}", gk);
                saw_goal_kick_h = true;
            }
            if let Some(corner) = find_pass_detail(&s, "corner") {
                let h = h_of(&corner).expect("角球发球应有 h");
                assert!(h > 0.0, "角球发球 h 应>0: {}", corner);
                saw_corner_h = true;
            }
            if saw_goal_kick_h && saw_corner_h { return; }
        }
        assert!(saw_goal_kick_h, "应有门球 h>0");
        assert!(saw_corner_h, "应有角球发球 h>0");
    }

    #[test]
    fn p6_pass_h_classification() {
        // 普通传球 h 分类（P7 槽位）：普通 pass 是短传（nearest 队友）→ h=0；
        // 长传（>20m）由角球/门球（h 0.5-0.8）覆盖（p6_h_field_serialization）。这里验证短传 h=0。
        let cfg = MatchConfig::default_();
        let mut saw_short = false;
        let mut saw_long = false;
        for seed in 1..80u64 {
            let s = simulate(seed, cfg);
            let evts = json_events(&s);
            for e in evts {
                if type_of(&e) != "pass" { continue; }
                if json_num(&e, "to").is_none() { continue; } // 跳过重开 pass（角球/门球）
                if json_field(&e, "detail").is_some() { continue; } // 跳过出界/掷球 pass
                let y = json_num(&e, "y").unwrap();
                if y < 0.05 || y > 0.95 { continue; } // 跳过边线起点（掷球/边线传球）
                let x2 = json_num(&e, "x2").unwrap();
                let y2 = json_num(&e, "y2").unwrap();
                let (x, y) = (json_num(&e, "x").unwrap(), y);
                let meters = distance_meters((x, y), (x2, y2));
                let h = h_of(&e).expect("普通 pass 应有 h");
                if meters <= 20.0 {
                    assert_eq!(h, 0.0, "短传(≤20m) h 应为 0: {}", e);
                    saw_short = true;
                } else {
                    assert!(h > 0.0, "长传(>20m) h 应>0: {}", e);
                    saw_long = true;
                }
                if saw_short && saw_long { return; }
            }
        }
        assert!(saw_short, "应有短传 h=0");
        assert!(saw_long, "应有长传 h>0");
    }

    #[test]
    fn p6_corner_award_saved_rebound_path() {
        // 射门扑出越线 → 角球（CornerAward）：shot saved 后出现角球发球 detail=corner（可达性验证）
        let cfg = MatchConfig::default_();
        let mut saw_corner_after_saved = false;
        for seed in 1..120u64 {
            let s = simulate(seed, cfg);
            let evts = json_events(&s);
            for (i, e) in evts.iter().enumerate() {
                if type_of(e) != "shot" || !e.contains("\"result\":\"saved\"") { continue; }
                let after: Vec<&String> = evts.iter().skip(i + 1).collect();
                let has_corner = after.iter().any(|n| {
                    type_of(n) == "pass" && json_field(n, "detail").as_deref() == Some("\"corner\"")
                });
                if has_corner {
                    saw_corner_after_saved = true;
                    return;
                }
            }
        }
        assert!(saw_corner_after_saved, "应有射门扑出越线→角球（CornerAward）路径");
    }

    #[test]
    fn p6_restart_prep_ball_anchor() {
        // RestartPrep 准备期：角球发球前球停在角旗（beat.ball 静止 x==x2 且 y==y2）
        let cfg = MatchConfig::default_();
        for seed in 1..120u64 {
            let s = simulate(seed, cfg);
            if let Some(corner) = find_pass_detail(&s, "corner") {
                let evts = json_events(&s);
                let idx = evts.iter().position(|e| *e == corner).unwrap();
                // 发球 pass 之前最近的 beat 应为准备期（球停角旗：x==x2 且 y==y2）
                let prep = evts.iter().skip(idx.saturating_sub(8)).take(8).rev().find(|e| {
                    type_of(e) == "beat" && e.contains("\"loose\":true")
                });
                assert!(prep.is_some(), "角球发球前应有准备期 beat");
                let p = prep.unwrap();
                let bx = json_num(p, "x").unwrap();
                let by = json_num(p, "y").unwrap();
                let bx2 = json_num(p, "x2").unwrap();
                let by2 = json_num(p, "y2").unwrap();
                assert_eq!(bx, bx2, "准备期球应静止（x==x2）: {}", p);
                assert_eq!(by, by2, "准备期球应静止（y==y2）: {}", p);
                return;
            }
        }
        panic!("没有任何 seed 产出角球发球");
    }

    #[test]
    fn p6_clearance_restart_team_attribution() {
        // blocker 回归：防方解围出界后重开给进攻方（解围者队 ≠ 重开方队）
        // 解围出底线（detail=out_goal_line 无 lead）→ 角球发球者非解围者队
        // 解围出边线（detail=out_sideline 无 lead）→ 掷球者非解围者队
        let cfg = MatchConfig::default_();
        let mut og_ok = 0;
        let mut os_ok = 0;
        for seed in 1..120u64 {
            let s = simulate(seed, cfg);
            let evts = json_events(&s);
            for (i, e) in evts.iter().enumerate() {
                if type_of(e) != "pass" { continue; }
                let detail = json_field(e, "detail");
                if detail.as_deref() == Some("\"out_goal_line\"") && json_field(e, "lead").is_none() {
                    // 解围出底线 → 后续角球发球，不同队
                    let corner = evts.iter().skip(i + 1).find(|n| {
                        type_of(n) == "pass" && json_field(n, "detail").as_deref() == Some("\"corner\"")
                    });
                    if let Some(c) = corner {
                        let def = json_num(e, "from").unwrap() as i32;
                        let taker = json_num(c, "from").unwrap() as i32;
                        if (def <= 10) != (taker <= 10) { og_ok += 1; }
                    }
                } else if detail.as_deref() == Some("\"out_sideline\"") && json_field(e, "lead").is_none() {
                    // 解围出边线 → 后续掷球 pass（有 to、h=0），不同队
                    let throw_in = evts.iter().skip(i + 1).find(|n| {
                        type_of(n) == "pass" && json_num(n, "to").is_some() && h_of(n) == Some(0.0)
                    });
                    if let Some(t) = throw_in {
                        let def = json_num(e, "from").unwrap() as i32;
                        let thrower = json_num(t, "from").unwrap() as i32;
                        if (def <= 10) != (thrower <= 10) { os_ok += 1; }
                    }
                }
            }
            if og_ok >= 2 && os_ok >= 2 { return; }
        }
        assert!(og_ok >= 1, "解围出底线→角球应给进攻方（不同队），实测 {} 例", og_ok);
        assert!(os_ok >= 1, "解围出边线→界外球应给进攻方（不同队），实测 {} 例", os_ok);
    }

    #[test]
    fn p6_battle_attack_win_branches() {
        // 攻方胜分支可达：头球摆渡（角球后 pass 无 detail、h=0、禁区起点、有 to）
        let cfg = MatchConfig::default_();
        for seed in 1..160u64 {
            let s = simulate(seed, cfg);
            if let Some(corner) = find_pass_detail(&s, "corner") {
                let evts = json_events(&s);
                let idx = evts.iter().position(|e| *e == corner).unwrap();
                // 角球后的摆渡：pass 有 to、无 detail、h=0、起点=争抢点（禁区 x<0.2 或 x>0.8）
                let flick = evts.iter().skip(idx + 1).find(|n| {
                    type_of(n) == "pass" && json_num(n, "to").is_some()
                        && json_field(n, "detail").is_none() && h_of(n) == Some(0.0)
                        && {
                            let x = json_num(n, "x").unwrap_or(0.5);
                            x < 0.2 || x > 0.8 // 起点=争抢点（角球落点禁区）
                        }
                });
                if flick.is_some() { return; }
            }
        }
        panic!("没有任何 seed 产出攻方胜头球摆渡（角球后 pass 无 detail h=0）");
    }

    // ---- P7：频率区间断言（90 分钟基准，接近真实比赛）----

    fn count_detail(s: &str, detail: &str) -> usize {
        let target = format!("\"{}\"", detail);
        json_events(s).iter().filter(|e| {
            json_field(e, "detail").as_deref() == Some(target.as_str())
        }).count()
    }

    fn count_goals(s: &str) -> usize {
        json_events(s).iter().filter(|e| {
            type_of(e) == "shot" && e.contains("\"result\":\"goal\"")
        }).count()
    }

    // ---- tackle 空间分离回归：subject/carrier 高亮结算不重合 ----
    // 观感 bug 复现（跨 seed 确定性）：tackle 后一拍 subject 与 carrier 距离恒为 0。
    // 事件带 subject_end/carrier_end（结算终点），两者间距 ≥ TACKLE_SETTLE_GAP_NORM×0.9 即断言通过。

    #[test]
    fn tackle_settle_endpoints_separated() {
        // 直接测纯函数：contact=(0.5,0.5)（非边角），success/fail 两路终点都在界内且相隔 GAP
        let def = (0.46, 0.5);
        let (s1, c1) = tackle_settle_points((0.5, 0.5), def, true);
        let d1 = dist_norm(s1, c1);
        assert!(d1 >= TACKLE_SETTLE_GAP_NORM * 0.9, "success settle 间距 {:.4} 过小", d1);
        assert!(s1.0 >= 0.0 && s1.0 <= 1.0 && s1.1 >= 0.0 && s1.1 <= 1.0, "success subject 终点越界 {:?}", s1);
        assert!(c1.0 >= 0.0 && c1.0 <= 1.0 && c1.1 >= 0.0 && c1.1 <= 1.0, "success carrier 终点越界 {:?}", c1);
        let (s2, c2) = tackle_settle_points((0.5, 0.5), def, false);
        let d2 = dist_norm(s2, c2);
        assert!(d2 >= TACKLE_SETTLE_GAP_NORM * 0.9, "fail settle 间距 {:.4} 过小", d2);
        assert!(s2.0 >= 0.0 && s2.0 <= 1.0 && s2.1 >= 0.0 && s2.1 <= 1.0, "fail subject 终点越界 {:?}", s2);
        assert!(c2.0 >= 0.0 && c2.0 <= 1.0 && c2.1 >= 0.0 && c2.1 <= 1.0, "fail carrier 终点越界 {:?}", c2);
        // 同点退化（防守者在接触点上）也必须产生分离终点
        let (s3, c3) = tackle_settle_points((0.5, 0.5), (0.5, 0.5), true);
        let d3 = dist_norm(s3, c3);
        assert!(d3 >= TACKLE_SETTLE_GAP_NORM * 0.9, "退化 settle 间距 {:.4} 过小", d3);
    }

    #[test]
    #[ignore = "S4 事件端点间距；S5b 可达性/修复迁移（不得静默删）"]
    fn tackle_stream_participants_not_overlapping() {
        // 事件流级断言：每个带 subject_end/carrier_end 的 tackle（引擎当前必发）两终点间距 ≥ GAP×0.9
        let mut seen = 0usize;
        for seed in 1..30u64 {
            let cfg = MatchConfig::default_();
            let s = simulate(seed, cfg);
            for e in json_events(&s) {
                if !e.contains("\"type\":\"tackle\"") { continue; }
                let (sex, sey) = (json_num(&e, "subject_end_x"), json_num(&e, "subject_end_y"));
                let (cex, cey) = (json_num(&e, "carrier_end_x"), json_num(&e, "carrier_end_y"));
                if let (Some(a), Some(b), Some(c), Some(d)) = (sex, sey, cex, cey) {
                    seen += 1;
                    let d = ((a - c).powi(2) + (b - d).powi(2)).sqrt();
                    assert!(d >= TACKLE_SETTLE_GAP_NORM * 0.9,
                        "seed {} tackle 结算 subject/carrier 间距 {:.4} 过小（重合 bug 回归）", seed, d);
                }
            }
        }
        assert!(seen > 0, "没有任何 seed 产出带结算终点的 tackle");
    }

    // ==== P28 持球行动机会（#25 阶段 2A）纯函数测试 ====

    /// D2：deadline 公式的方向、边界与钳制（不依赖 MatchState，零 RNG）。
    #[test]
    fn p28_action_deadline_formula() {
        // p143r-v4 重标定：BASE 7→2、MIN 3→2。后果——**基线已在下界上**（BASE == MIN == 2），
        // 故危险度 / 压迫**不再能压低 deadline**（它们的压缩被地板吃掉）；它们仍可把 deadline
        // 保持在地板、但不产生「更急」的差。可达区间成为 `[MIN, BASE+ESCAPE_BONUS]` = `[2, 7]`。
        // 本测试据此改断言：方向性用「≤」守（饱和后相等也是合法），上界断言改为
        // `BASE + ESCAPE_BONUS`（不是 MAX——MAX 只在 BASE 更大时才可达）。
        assert_eq!(BASE_ACTION_DEADLINE_TICKS, MIN_ACTION_DEADLINE_TICKS, "p143r-v4：基线即下界");
        // 基线：无危险、无压迫、无出球空间 → BASE(2)
        assert_eq!(compute_action_deadline(0.0, 0.0, 0.0), BASE_ACTION_DEADLINE_TICKS);
        // 危险度 / 压迫把 deadline 压向地板（不许抬高）
        assert!(compute_action_deadline(1.0, 0.0, 0.0) <= compute_action_deadline(0.0, 0.0, 0.0));
        assert!(compute_action_deadline(0.0, 1.0, 0.0) <= compute_action_deadline(0.0, 0.0, 0.0));
        // 出球空间抬高 deadline
        assert!(compute_action_deadline(0.0, 0.0, 1.0) > compute_action_deadline(0.0, 0.0, 0.0));
        // 「近门 + 受压」短于「后场 + 无压 + 有出球空间」
        let desperate = compute_action_deadline(1.0, 1.0, 0.0);
        let settled = compute_action_deadline(0.0, 0.0, 1.0);
        assert!(
            desperate < settled,
            "近门受压 deadline({}) 应短于后场从容 deadline({})",
            desperate,
            settled
        );
        // 钳制边界：下界 = MIN（BASE 已在地板上）；上界 = BASE + ESCAPE_BONUS（= 7），
        // 因为本公式里只有 escape 能抬高 deadline，而 MAX(12) 只在 BASE 更大时才够得着。
        assert_eq!(compute_action_deadline(1.0, 1.0, 0.0), MIN_ACTION_DEADLINE_TICKS);
        assert_eq!(
            compute_action_deadline(0.0, 0.0, 1.0),
            BASE_ACTION_DEADLINE_TICKS + ESCAPE_BONUS as u32
        );
        assert!(BASE_ACTION_DEADLINE_TICKS + ESCAPE_BONUS as u32 <= MAX_ACTION_DEADLINE_TICKS);
        for di in 0..=10 {
            for pi in 0..=10 {
                for ei in 0..=10 {
                    let d = compute_action_deadline(di as f64 / 10.0, pi as f64 / 10.0, ei as f64 / 10.0);
                    assert!(
                        (MIN_ACTION_DEADLINE_TICKS..=MAX_ACTION_DEADLINE_TICKS).contains(&d),
                        "deadline {} 越界（{}/{}/{}）", d, di, pi, ei
                    );
                }
            }
        }
        // 越界输入按 [0,1] 钳制后再套公式（不 panic、不越界）：负值 → 全 0 → BASE；
        // 全 1 → 2 - 4 - 3 + 5 = 0 → 钳到 MIN(2)。
        assert_eq!(compute_action_deadline(-5.0, -5.0, -5.0), BASE_ACTION_DEADLINE_TICKS);
        assert_eq!(compute_action_deadline(9.0, 9.0, 9.0), MIN_ACTION_DEADLINE_TICKS);
    }

    /// D3：结算优先级——防守中断 > 持球终结 > 持球普通 > 无事件防守 > beat。
    /// P31：槽位时代的「持球侧直接产死球」级已删（出界改由 pass_risk 调制通道涌现）。
    #[test]
    fn p28_resolution_priority() {
        let pass = CarrierPlan {
            action: Some(CarrierAction::Pass { target: Some(3) }),
            exec: CarrierExecution::Pass { allow_out: true },
        };
        let shoot = CarrierPlan {
            action: Some(CarrierAction::Shoot),
            exec: CarrierExecution::Shoot,
        };
        let idle = CarrierPlan {
            action: None,
            exec: CarrierExecution::ContinueDribble,
        };
        let tackle = DefensiveAction::Tackle;
        let contain = DefensiveAction::Contain;
        let jockey = DefensiveAction::Jockey;
        let none = DefensiveAction::None;

        // 第 1 级：防守中断压过持球终结
        assert_eq!(resolve_action_opportunity(&shoot, tackle), ActionResolution::InterruptedByTackle);
        assert_eq!(resolve_action_opportunity(&shoot, DefensiveAction::Foul), ActionResolution::InterruptedByFoul);
        // 第 2 级：持球终结压过无事件防守
        assert_eq!(resolve_action_opportunity(&shoot, contain), ActionResolution::CarrierAction(CarrierAction::Shoot));
        assert_eq!(resolve_action_opportunity(&shoot, jockey), ActionResolution::CarrierAction(CarrierAction::Shoot));
        // 第 3 级：持球普通（pass）压过无事件防守
        assert_eq!(resolve_action_opportunity(&pass, contain), ActionResolution::CarrierAction(CarrierAction::Pass { target: Some(3) }));
        // 第 4 级：无事件防守（持球侧未承诺行动时才可见）
        assert_eq!(resolve_action_opportunity(&idle, contain), ActionResolution::DefensiveContainment);
        assert_eq!(resolve_action_opportunity(&idle, jockey), ActionResolution::DefensiveJockey);
        // 第 5 级：无显著行动
        assert_eq!(resolve_action_opportunity(&idle, none), ActionResolution::NoAction);
    }

    /// D3 契约：结算是两侧候选的忠实函数（每个可达组合都自洽）。
    #[test]
    fn p28_resolution_consistent_with_candidates() {
        let carriers = [
            ("pass", Some(CarrierAction::Pass { target: Some(5) })),
            ("shoot", Some(CarrierAction::Shoot)),
            ("idle", None),
        ];
        let defensives = [
            DefensiveAction::Tackle,
            DefensiveAction::Foul,
            DefensiveAction::Contain,
            DefensiveAction::Jockey,
            DefensiveAction::None,
        ];
        for (name, action) in carriers {
            for d in defensives {
                let plan = CarrierPlan {
                    action,
                    exec: CarrierExecution::ContinueDribble,
                };
                let full = ActionPlan {
                    carrier: plan,
                    defensive: d,
                    defensive_exec: DefensiveExecution::None,
                    resolution: resolve_action_opportunity(&plan, d),
                };
                full.assert_resolution_consistent();
                // 结算必须落在「优先级最高」的那一条上
                let expected = if matches!(d, DefensiveAction::Tackle { .. }) {
                    ActionResolution::InterruptedByTackle
                } else if matches!(d, DefensiveAction::Foul) {
                    ActionResolution::InterruptedByFoul
                } else {
                    match action {
                        Some(CarrierAction::Shoot) => ActionResolution::CarrierAction(CarrierAction::Shoot),
                        Some(a @ CarrierAction::Pass { .. }) => ActionResolution::CarrierAction(a),
                                        None => match d {
                            DefensiveAction::Contain => ActionResolution::DefensiveContainment,
                            DefensiveAction::Jockey => ActionResolution::DefensiveJockey,
                            _ => ActionResolution::NoAction,
                        },
                    }
                };
                assert_eq!(full.resolution, expected, "carrier={} defensive={:?}", name, d);
            }
        }
    }

    /// D2 + 几何：MatchState 上算出的 deadline 方向正确，且门将持球放宽。
    #[test]
    fn p28_deadline_geometry_directions() {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.carrier = 9;
        st.possession = 0;
        for id in 0..22usize {
            st.pos[id] = (0.5, 0.5);
        }

        // 后场、无防守者靠近、队友散开 → 偏长
        st.pos[9] = (0.2, 0.5);
        for id in 11..=20usize { st.pos[id] = (0.95, 0.5); } // 防守者全在对面半场
        st.pos[7] = (0.1, 0.15);
        st.pos[8] = (0.1, 0.85);
        // S2c：opportunity_geometry 读 pos_m；直接夹具改 st.pos 后刷新桥。
        crate::sync_pos_m_from_pos(&mut st);
        let backfield = action_deadline_for(&st, 9);

        // 近门 + 贴身双人包夹 → 偏短
        st.pos[9] = (0.88, 0.5);
        st.pos[11] = (0.885, 0.5);
        st.pos[12] = (0.89, 0.5);
        crate::sync_pos_m_from_pos(&mut st);
        let boxed_in = action_deadline_for(&st, 9);

        assert!(
            boxed_in < backfield,
            "近门受压 deadline({}) 应短于后场无压 deadline({})",
            boxed_in,
            backfield
        );
        assert!((MIN_ACTION_DEADLINE_TICKS..=MAX_ACTION_DEADLINE_TICKS).contains(&backfield));
        assert!((MIN_ACTION_DEADLINE_TICKS..=MAX_ACTION_DEADLINE_TICKS).contains(&boxed_in));

        // 门将持球：同一几何量下 deadline 不短于其几何基线（D2「门将允许更长」）
        st.pos[0] = (0.05, 0.5);
        crate::sync_pos_m_from_pos(&mut st);
        let gk_deadline = action_deadline_for(&st, 0);
        let (gd, gp, ge) = opportunity_geometry(&st, 0);
        assert_eq!(
            gk_deadline,
            (compute_action_deadline(gd, gp, ge) + GK_DEADLINE_BONUS_TICKS).min(MAX_ACTION_DEADLINE_TICKS),
            "门将 deadline 应为几何基线 + 放宽（上限封顶）"
        );
        assert!(
            gk_deadline >= compute_action_deadline(gd, gp, ge),
            "门将 deadline({}) 不应低于其几何基线",
            gk_deadline
        );
        assert!(gk_deadline <= MAX_ACTION_DEADLINE_TICKS);
    }

    /// P31：开放比赛的持球决策是**几何状态**的函数（无事件类型配额）。
    /// 方向性断言：
    /// - 被贴身逼抢 → 出球档（普通传球）；
    /// - 无压 + 正对球门近门 → 射门推进档（进窗口 / 带球推进 / 长传推进三选一）；
    /// - 无压 + 远在自家后场背向 → 带球档。
    #[test]
    fn p31_open_play_carrier_decision_is_geometric() {
        let setup = |carrier_x: f64, nearest_x: f64| {
            let lineup = default_lineup();
            let mut st = MatchState::new(&lineup);
            st.possession = 0;
            st.carrier = 9;
            for id in 0..22usize {
                st.pos[id] = (0.5, 0.5);
            }
            st.pos[9] = (carrier_x, 0.5);
            for id in 11..=20usize {
                st.pos[id] = (0.05, 0.5); // 防守者全部远离（营造「无压」）
            }
            st.pos[11] = (nearest_x, 0.5); // 最近防守者
            // S2c：决策几何读 pos_m；直接夹具改 st.pos 后刷新桥。
            crate::sync_pos_m_from_pos(&mut st);
            st
        };
        // ① 贴身逼抢 → 出球（普通传球，且允许出界误差）
        let mut st = setup(0.5, 0.505);
        let mut rng = SeededRng::new(1);
        let plan = evaluate_open_play_carrier_action(&mut st, &mut rng);
        assert!(
            matches!(plan.action, Some(CarrierAction::Pass { .. })),
            "贴身逼抢应出球，实得 {:?}",
            plan.action
        );
        assert_eq!(plan.exec, CarrierExecution::Pass { allow_out: true }, "出球档应允许落点误差出界");

        // ② 无压 + 近门正对 → 射门推进档（起始点必须在射程外或射程内，但一定不是「带球无动作」）
        let mut st = setup(0.88, 0.05); // 距右门 ~12.6m，最近防守者 ~90m 外
        let mut saw_shot_engage = false;
        for seed in 1..=50u64 {
            let mut rng = SeededRng::new(seed);
            let plan = evaluate_open_play_carrier_action(&mut st, &mut rng);
            if matches!(
                plan.exec,
                CarrierExecution::EnterShotWindow { .. }
                    | CarrierExecution::DriveThenShoot { .. }
                    | CarrierExecution::ForwardPass
            ) {
                saw_shot_engage = true;
                break;
            }
        }
        assert!(saw_shot_engage, "近门无压站定 50 次从未启动射门推进（hazard 塌缩？）");

        // ③ 无压 + 后场远离球门 → 以带球为主（射门推进档概率应显著更低）
        let mut st = setup(0.15, 0.05);
        let mut engage = 0;
        for seed in 1..=100u64 {
            let mut rng = SeededRng::new(seed);
            let plan = evaluate_open_play_carrier_action(&mut st, &mut rng);
            if !matches!(plan.exec, CarrierExecution::ContinueDribble) {
                engage += 1;
            }
        }
        let mut near_engage = 0;
        let mut st_near = setup(0.88, 0.05);
        for seed in 1..=100u64 {
            let mut rng = SeededRng::new(seed);
            let plan = evaluate_open_play_carrier_action(&mut st_near, &mut rng);
            if !matches!(plan.exec, CarrierExecution::ContinueDribble) {
                near_engage += 1;
            }
        }
        assert!(
            near_engage > engage,
            "近门启动射门推进的次数({}) 应多于后场({})——推进方向错误",
            near_engage, engage
        );
    }

    /// P31：开放比赛持球决策**零配额**——同几何同 RNG 必得同计划（确定性），且不存在
    /// 「第 N 次机会必产某类事件」。
    #[test]
    fn p31_natural_deadline_is_deterministic() {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.carrier = 9;
        st.pos[9] = (0.5, 0.5);
        for id in 11..=20usize {
            st.pos[id] = (0.05, 0.5); // 无压后场：确定性最高（带球档）
        }
        // S2c：决策几何读 pos_m；直接夹具改 st.pos 后刷新桥。
        crate::sync_pos_m_from_pos(&mut st);
        // 同 seed 两次评估（各自独立 rng）→ 同计划
        for seed in 1..=20u64 {
            let mut a = SeededRng::new(seed);
            let mut b = SeededRng::new(seed);
            let pa = build_action_plan(&mut st, &mut a, OpportunityTrigger::NaturalDeadline);
            let pb = build_action_plan(&mut st, &mut b, OpportunityTrigger::NaturalDeadline);
            assert_eq!(pa.carrier.action, pb.carrier.action, "同几何同 seed 应得同候选动作");
            assert_eq!(pa.carrier.exec, pb.carrier.exec, "同几何同 seed 应得同执行绑定");
            assert_eq!(pa.resolution, pb.resolution, "同几何同 seed 应得同结算");
        }
    }

    /// deadline 实测范围：跑满一场，每条机会的 deadline 都落在 [MIN, MAX]。
    #[test]
    fn p28_deadline_bounds_over_full_match() {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        let mut rng = SeededRng::new(3);
        let mut events = Vec::new();
        let mut t = DECISION_DT;
        while t < 5400.0 {
            tick(&mut st, &mut rng, &mut events, t, &mut observation::BehaviorObservationRecorder::disabled());
            t += DECISION_DT;
        }
        let tally = st.opportunity_tally;
        assert!(tally.deadline_max >= tally.deadline_min, "deadline 范围记录异常");
        assert!(
            (MIN_ACTION_DEADLINE_TICKS..=MAX_ACTION_DEADLINE_TICKS).contains(&tally.deadline_min),
            "实测 deadline 下界 {} 越界",
            tally.deadline_min
        );
        assert!(
            (MIN_ACTION_DEADLINE_TICKS..=MAX_ACTION_DEADLINE_TICKS).contains(&tally.deadline_max),
            "实测 deadline 上界 {} 越界",
            tally.deadline_max
        );
    }

    // ==== P29 射门 hazard + 起脚窗口（#25 阶段 2B）测试 ====

    /// P29 D2：hazard 五因子的**方向**（控制变量法——每个因子单独变化，其余固定）。
    /// 这是 D2「近门/正对/无压 → 高；远射/边路/贴身 → 低」的最强证据（不受真实数据
    /// 联合分布混淆；引擎级分桶对比会被压力/角度的联合分布污染，见 progress 记录）。
    #[test]
    fn p29_hazard_factor_directions() {
        let p = |f: &ShotOpportunityFeatures| shot_hazard_probability(compute_shot_score(f), 1.0);
        // 基准：正对球门、10m、无防守者、无冷却
        let base = ShotOpportunityFeatures {
            distance_m: 10.0,
            angle_cos: 1.0,
            nearest_defender_m: 12.0,
            second_defender_m: 20.0,
            cooldown_ticks: 0,
            pressure_state: 0.0,
        };
        let p_base = p(&base);

        // 距离：越远越低（同角度/同空间）
        let far = ShotOpportunityFeatures { distance_m: 30.0, ..base };
        assert!(p(&far) < p_base, "远射 p({}) 应低于近门 p({})", p(&far), p_base);
        // 单调：距离递增，p 不增
        let mut prev = f64::INFINITY;
        for d in [6.0f64, 12.0, 18.0, 25.0, 32.0, 40.0] {
            let cur = p(&ShotOpportunityFeatures { distance_m: d, ..base });
            assert!(cur <= prev + 1e-12, "距离 {}m 处 p 应不增（{:.4} → {:.4}）", d, prev, cur);
            prev = cur;
        }

        // 角度：边路（cos 小）低于正对（cos 大）
        let wide = ShotOpportunityFeatures { angle_cos: 0.2, ..base };
        assert!(p(&wide) < p_base, "边路 p({}) 应低于正对 p({})", p(&wide), p_base);

        // 压迫：贴身（最近防守者 1m）低于无人贴身
        let pressed = ShotOpportunityFeatures { nearest_defender_m: 1.0, ..base };
        assert!(p(&pressed) < p_base, "贴身 p({}) 应低于无压 p({})", p(&pressed), p_base);

        // 空间：两个防守者都很远 > 一个近
        let crowded = ShotOpportunityFeatures { nearest_defender_m: 3.0, second_defender_m: 4.0, ..base };
        assert!(p(&crowded) < p_base, "被包围 p({}) 应低于开阔 p({})", p(&crowded), p_base);

        // 冷却：刚射过低于无冷却
        let hot = ShotOpportunityFeatures { cooldown_ticks: SHOT_COOLDOWN_TICKS, ..base };
        assert!(p(&hot) < p_base, "冷却中 p({}) 应低于无冷却 p({})", p(&hot), p_base);

        // 综合方向：近门+正对+无压 vs 远射+边路+贴身
        let good = ShotOpportunityFeatures {
            distance_m: 8.0, angle_cos: 0.98, nearest_defender_m: 15.0,
            second_defender_m: 25.0, cooldown_ticks: 0, pressure_state: 0.0,
        };
        let bad = ShotOpportunityFeatures {
            distance_m: 32.0, angle_cos: 0.1, nearest_defender_m: 1.0,
            second_defender_m: 2.0, cooldown_ticks: SHOT_COOLDOWN_TICKS, pressure_state: 0.0,
        };
        assert!(p(&good) > 0.5, "好机会 p_shot 应很高（实测 {:.3}）", p(&good));
        assert!(p(&bad) < 0.05, "差机会 p_shot 应很低（实测 {:.3}）", p(&bad));
        assert!(p(&good) > p(&bad) * 10.0, "好/差机会 p_shot 应拉开量级");
    }

    /// P29 D2：`p_shot = 1 - exp(-exp(score) * window)` 的形状与边界。
    #[test]
    fn p29_hazard_probability_shape() {
        // 概率恒 ∈ [0,1]。score 很大时 hazard = e^score 天文数字 → `1 - exp(-huge)` 在 f64
        // 下饱和到恰好 1.0（正确行为：几乎必然起脚，不是缺陷）；score 很小时 → 0。
        for score in [-20.0f64, -5.0, -1.0, 0.0, 1.0, 5.0, 20.0] {
            let p = shot_hazard_probability(score, 1.0);
            assert!((0.0..=1.0).contains(&p), "score {} → p {} 越界", score, p);
        }
        assert!(shot_hazard_probability(-20.0, 1.0) < 1e-6, "极低 score 应几近不射");
        assert_eq!(shot_hazard_probability(20.0, 1.0), 1.0, "天文 hazard 应饱和到 1.0");
        // 单调递增
        assert!(shot_hazard_probability(-3.0, 1.0) < shot_hazard_probability(-1.0, 1.0));
        // window 线性放大累计概率：p(2 tick) > p(1 tick)，且 1-(1-p1)^2 等价
        let p1 = shot_hazard_probability(-1.0, 1.0);
        let p2 = shot_hazard_probability(-1.0, 2.0);
        assert!(p2 > p1, "2 tick 累计概率应高于 1 tick");
        assert!((p2 - (1.0 - (1.0 - p1).powi(2))).abs() < 1e-12, "窗口自洽：p2 应等于 1-(1-p1)^2");
        // window = 0 → 不射
        assert_eq!(shot_hazard_probability(0.0, 0.0), 0.0);
    }

    /// C1 shot-rate anchor：`per_second_hazard` 的语义 = 每秒 Bernoulli 率。
    /// 关键不变量：**机会变密（Δt 减半、机会数翻倍）时，每秒起脚率不变**——
    /// 两次独立的 1 s 窗口掷定 ≡ 一次 2 s 窗口掷定（`1-(1-p1)^2`）。
    #[test]
    fn c1_per_second_hazard_composes_over_opportunity_windows() {
        // 边界：rate=0 / dt=0 → 0；单秒 dt=1 时 p 就是 rate；rate≥1 → 必中。
        assert_eq!(per_second_hazard(0.0, 2.0), 0.0);
        assert_eq!(per_second_hazard(0.5, 0.0), 0.0);
        assert!((per_second_hazard(0.25, 1.0) - 0.25).abs() < 1e-12);
        assert_eq!(per_second_hazard(1.0, 0.5), 1.0);
        assert_eq!(per_second_hazard(1.5, 0.5), 1.0, "rate > 1 被钳制到必中");
        // 机会窗口组合律：两个独立 1 s 窗口 = 一个 2 s 窗口（率恒定）。
        let p1 = per_second_hazard(0.2, 1.0);
        let p2 = per_second_hazard(0.2, 2.0);
        assert!((p2 - (1.0 - (1.0 - p1).powi(2))).abs() < 1e-12);
        // 机会间隔减半 → 单次概率严格下降（但同一时长内的累计率不变）。
        let dense = per_second_hazard(0.2, 0.5);
        assert!(dense < p1, "Δt 减半时单次机会概率必须下降");
        assert!(per_second_hazard(0.2, 4.0) > p2, "Δt 加倍时单次机会概率上升");
    }

    /// C1 shot-rate anchor：Δt 取自**刚过期**的自然机会（不是重开后的新 deadline）。
    #[test]
    fn c1_natural_deadline_dt_uses_expired_opportunity() {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.action_opportunity = None;
        assert_eq!(
            natural_deadline_dt_s(&st),
            BASE_ACTION_DEADLINE_TICKS as f64 * DECISION_DT,
            "无机会（防御性兜底）→ 基线 deadline 的秒数"
        );
        // age ≠ deadline：Δt 必须取 deadline（到期前它可能被重置/继承），不是已走拍数。
        // 这条 fixture 让「改成读 age」的变异必红（age=1、deadline=4）。
        st.action_opportunity = Some(ActionOpportunity {
            carrier: 5,
            age_ticks: 1,
            deadline_ticks: 4,
            reason: OpportunityReason::DeadlineElapsed,
        });
        assert_eq!(natural_deadline_dt_s(&st), 4.0 * DECISION_DT);
    }

    /// P29 D2：背向球门 → 禁止 Shoot 候选（`facing_goal` 为假）。
    #[test]
    fn p29_back_to_goal_forbids_shoot_candidate() {
        let facing = |cos: f64| ShotOpportunityFeatures {
            distance_m: 12.0, angle_cos: cos, nearest_defender_m: 20.0,
            second_defender_m: 30.0, cooldown_ticks: 0, pressure_state: 0.0,
        }.facing_goal();
        assert!(facing(1.0), "正对球门应允许 Shoot");
        assert!(facing(0.01), "略微面向球门应允许 Shoot");
        assert!(!facing(0.0), "平行门线应禁止 Shoot");
        assert!(!facing(-0.5), "背向球门应禁止 Shoot");
        // 角度因子对背向钳制为 0（不产生负贡献）
        assert_eq!(
            ShotOpportunityFeatures { distance_m: 12.0, angle_cos: -0.9, nearest_defender_m: 20.0,
                second_defender_m: 30.0, cooldown_ticks: 0, pressure_state: 0.0 }.angle_quality(),
            0.0
        );
    }

    /// C1 in-box 谱系：`shot_bucket` 的三桶概率对**钉死**（审阅 P2-4 的补强——
    /// 此前只有桶边界测试，goal/saved 概率改错不会红，而注释里的旧值 `(15,30)/(3,22)/(2,11)`
    /// 已经和代码不符）。改这三个数 = 改射门水平，必须同时更新
    /// `.scratch/notes/RECORD.md` 与 L1 读数，故这里显式钉值。
    #[test]
    fn c1_shot_bucket_probabilities_are_pinned() {
        assert_eq!(shot_bucket(BOX_DIST_M), (7, 48), "禁区内 goal/saved 概率");
        assert_eq!(shot_bucket(BOX_DIST_M + 0.1), (2, 32), "禁区弧 goal/saved 概率");
        assert_eq!(shot_bucket(ARC_DIST_M + 0.1), (1, 14), "远射 goal/saved 概率");
        // 边界是 ≤：恰在边界上属内桶。
        assert_eq!(shot_bucket(ARC_DIST_M), (2, 32));
    }

    /// P29 D2：距离分段复用 `shot_bucket` 边界（6-16.5→0.9-1.0 / 16.5-25→0.45-0.9 /
    /// 25-35→0.05-0.45 / >35→0-0.05），且在边界处连续。
    #[test]
    fn p29_distance_quality_reuses_shot_bucket_bands() {
        let dq = |d: f64| ShotOpportunityFeatures {
            distance_m: d, angle_cos: 1.0, nearest_defender_m: 20.0,
            second_defender_m: 30.0, cooldown_ticks: 0, pressure_state: 0.0,
        }.distance_quality();
        assert!((dq(6.0) - 1.0).abs() < 1e-9, "6m 应为满分 1.0");
        assert!((dq(BOX_DIST_M) - 0.9).abs() < 1e-9, "禁区线应为 0.9");
        assert!((dq(ARC_DIST_M) - 0.45).abs() < 1e-9, "禁区弧线应为 0.45");
        assert!((dq(35.0) - 0.05).abs() < 1e-9, "35m 应为 0.05");
        // 桶边界与 shot_bucket 一致：边界两侧同桶（≤ 而非 <）
        assert!(dq(16.5) > dq(16.6), "禁区线内应高于线外");
        assert!(dq(25.0) > dq(25.1), "弧线内应高于弧线外");
        // 单调不增
        let mut prev = f64::INFINITY;
        for d in [0.0f64, 6.0, 11.0, 16.5, 20.0, 25.0, 30.0, 35.0, 50.0, 105.0] {
            let c = dq(d);
            assert!(c <= prev + 1e-12 && (0.0..=1.0).contains(&c), "距离 {}m 的 dq {} 越界/非单调", d, c);
            prev = c;
        }
    }

    /// P29 D2：`cooldown_penalty` 只读**局部**倒计时（非「本场射门数」）——C 路原则。
    /// 纯函数层：惩罚只随 `cooldown_ticks` 变、上下限正确。
    #[test]
    fn p29_cooldown_penalty_shape() {
        let cp = |ticks: u32| ShotOpportunityFeatures {
            distance_m: 12.0, angle_cos: 1.0, nearest_defender_m: 20.0,
            second_defender_m: 30.0, cooldown_ticks: ticks, pressure_state: 0.0,
        }.cooldown_penalty();
        assert_eq!(cp(0), 0.0, "无冷却 → 无惩罚");
        assert_eq!(cp(SHOT_COOLDOWN_TICKS), 1.0, "满冷却 → 满惩罚");
        assert!((cp(SHOT_COOLDOWN_TICKS / 2) - 0.5).abs() < 1e-9);
        // 超上限钳制（不产生 >1 的惩罚，避免负 hazard）
        assert_eq!(cp(SHOT_COOLDOWN_TICKS * 10), 1.0, "冷却惩罚应钳制到 1");
    }

    /// P29 D2 + C 路原则**执行层绑定**（比纯函数更硬）：跑满多场真实比赛，断言
    /// 1. 喂进 hazard 的冷却值恒 ∈ [0, SHOT_COOLDOWN_TICKS]（局部倒计时的值域）；
    /// 2. 每次射门都重置冷却（`shot_cooldown_resets == shot_window_commits`）——否则
    ///    `shot_cooldown_ticks` 是死字段、五因子退化四因子。
    /// 因子在公式路径上的**活性**由 `p29_cooldown_feature_is_live` 单独证明（直接构造状态）——
    /// 本测试不做「非零样本」断言：当前标定下射门间隔（~700 tick）远大于冷却窗口（8 tick），
    /// 真实比赛中喂进 hazard 的冷却值恒 0（见 `.p29-progress.md` 待确认②）。
    ///
    /// 变异绑定：把 `shot_opportunity_features` 的冷却输入源换成全场累计量
    /// （如 `opportunity_tally.shot_window_commits`，随比赛单调增、无上界）→ 条件 1 立刻被
    /// 打破（值会超过 `SHOT_COOLDOWN_TICKS`）→ 红。这正是审阅 M8 变异要抓的 C 路违规。
    #[test]
    fn p29_cooldown_is_local_not_match_wide() {
        let mut agg = OpportunityTally::default();
        agg.shot_cooldown_feature_min = u64::MAX;
        for seed in 401..=600u64 {
            let (st, _events) = run_match(seed, 5400.0);
            let t = st.opportunity_tally;
            // 逐场：喂进 hazard 的冷却值不得越界（局部倒计时的值域）
            assert!(
                t.shot_cooldown_feature_max <= SHOT_COOLDOWN_TICKS as u64,
                "seed {}：喂进 hazard 的冷却值上限 {} > SHOT_COOLDOWN_TICKS({})——输入源不是局部倒计时",
                seed, t.shot_cooldown_feature_max, SHOT_COOLDOWN_TICKS
            );
            agg.shot_cooldown_feature_min = agg.shot_cooldown_feature_min.min(t.shot_cooldown_feature_min);
            agg.shot_cooldown_feature_max = agg.shot_cooldown_feature_max.max(t.shot_cooldown_feature_max);
            agg.shot_cooldown_resets += t.shot_cooldown_resets;
            agg.shot_window_commits += t.shot_window_commits;
        }
        assert!(agg.shot_window_commits > 0, "200 场无窗口提交——本测试空跑");
        // 冷却被真正写过（射门后重置）——否则五因子退化为四因子（`shot_cooldown_ticks` 死字段，
        // 审阅 P1-1）。重置次数 == 提交次数 = 每次射门都重置。
        assert_eq!(
            agg.shot_cooldown_resets, agg.shot_window_commits,
            "冷却重置次数({}) 应等于窗口提交数({})——每次射门都重置冷却",
            agg.shot_cooldown_resets, agg.shot_window_commits
        );
        // 范围不变量：喂进 hazard 的冷却值恒 ∈ [0, SHOT_COOLDOWN_TICKS]。
        // 变异绑定（审阅 M8）：把输入源换成全场累计量（单调增、无上界）→ 上限立刻被打破。
        assert_eq!(agg.shot_cooldown_feature_min, 0, "冷却值下界应为 0（倒计时正常归零）");
        assert!(
            agg.shot_cooldown_feature_max <= SHOT_COOLDOWN_TICKS as u64,
            "喂进 hazard 的冷却值上限 {} 越界（应 ≤ {}）——输入源不是局部倒计时（C 路违规）",
            agg.shot_cooldown_feature_max, SHOT_COOLDOWN_TICKS
        );
        // 注：实测 200 场里 `shot_cooldown_feature_max == 0`——射门间隔（~700 tick）远大于
        // `SHOT_COOLDOWN_TICKS`(8)，故窗口进入时冷却几乎总已衰减到 0（冷却因子在当前标定下
        // 近乎惰性）。这是**标定观察**（改 `SHOT_COOLDOWN_TICKS` 属系数级，见 `.p29-progress.md`
        // 待确认），不影响本测试的门：范围不变量 + 重置计数已把「死字段 / C 路违规」钉死，
        // 因子在公式路径上的活性由 `p29_cooldown_feature_is_live`（直接构造状态）单独证明。
    }

    /// P29 D2：冷却因子在公式路径上确实活着（直接构造状态，不依赖标定是否让它在真实比赛里非零）。
    /// 设 `shot_cooldown_ticks > 0` → `p_shot` 应低于无冷却；且射门后字段被重置为 `SHOT_COOLDOWN_TICKS`。
    #[test]
    fn p29_cooldown_feature_is_live() {
        let p_at = |cool: u32| {
            let mut s = window_state(&[]);
            s.pos[9] = (0.80, 0.5); // 正对球门、~21m → 中档 p_shot（冷却能明显改变它）
            crate::sync_pos_m_from_pos(&mut s);
            s.shot_cooldown_ticks = cool;
            shot_hazard_probability(compute_shot_score(&shot_opportunity_features(&s, 9)), 1.0)
        };
        let cold = p_at(0);
        let hot = p_at(SHOT_COOLDOWN_TICKS);
        assert!(cold > 0.0 && cold < 1.0, "基准 p_shot 应落在 (0,1)（实测 {}）", cold);
        assert!(hot < cold, "冷却中 p_shot({}) 应低于无冷却 p_shot({})——冷却因子未接入公式", hot, cold);

        // 写路径活性：射门后字段被重置
        let mut st = window_state(&[]);
        st.pos[9] = (0.99, 0.5); // 贴门 → hazard 必中
        crate::sync_pos_m_from_pos(&mut st);
        st.shot_cooldown_ticks = 0;
        st.shot_setup = Some(ShotSetup::new(5.0, true));
        let mut rng = SeededRng::new(1);
        let mut events = Vec::new();
        advance_shot_setup(&mut st, &mut rng, &mut events, 1.0, &mut observation::BehaviorObservationRecorder::disabled());
        assert!(events.iter().any(|e| e.type_ == EventType::Shot), "贴门应提交射门");
        assert_eq!(st.shot_cooldown_ticks, SHOT_COOLDOWN_TICKS, "射门后应重置冷却");
    }

    /// P29 D1：把 MatchState 摆成「carrier 已到射程、进入起脚窗口」的几何，供窗口行为测试。
    /// 默认：home 9 持球、距门 ~7m、正对球门、防守者远（无压）。
    fn window_state(defenders_at: &[(i32, f64, f64)]) -> MatchState {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.possession = 0;
        st.carrier = 9;
        for id in 0..22usize {
            st.pos[id] = (0.5, 0.5);
        }
        // 9 在 x=0.933（距右门 7m）、y=0.5（正对球门中心）
        st.pos[9] = (0.9333, 0.5);
        // 防守者（away 11-20）默认全部摆到远端（无压）
        for id in 11..=20usize {
            st.pos[id] = (0.05, 0.5);
        }
        for &(id, x, y) in defenders_at {
            st.pos[id as usize] = (x, y);
        }
        // S2c：射门几何读 A1 桥后的 pos_m/ball_m；直接夹具改 st.pos 后刷新桥。
        crate::sync_pos_m_from_pos(&mut st);
        st
    }

    /// P29 D1：推进到射程 → 进入起脚窗口（**不立即射**）。推进相与窗口相的区分。
    #[test]
    fn p29_window_not_shot_on_arrival() {
        let mut st = window_state(&[]);
        // 距门 7m > target 3m → 推进相（一 tick 只推进，不射）
        st.shot_setup = Some(ShotSetup::new(3.0, false));
        let mut rng = SeededRng::new(11);
        let mut events = Vec::new();
        advance_shot_setup(&mut st, &mut rng, &mut events, 1.0, &mut observation::BehaviorObservationRecorder::disabled());
        // 推进相：仍无 shot_setup 终局、无 shot 事件
        assert!(st.shot_setup.is_some(), "推进相不应清空 shot_setup");
        assert!(!st.shot_setup.as_ref().unwrap().in_window, "距门 7m 尚未进窗口");
        assert!(!events.iter().any(|e| e.type_ == EventType::Shot), "推进相不应产 Shot");
    }

    /// P29 D1：到射程 → 进窗口（不射）；窗口内 hazard 命中才产 Shot。
    #[test]
    fn p29_window_arrival_enters_window_without_shooting() {
        let mut st = window_state(&[]);
        // target = 10m > 当前 7m → 已在射程内 → 本 tick 应进窗口
        st.shot_setup = Some(ShotSetup::new(10.0, false));
        let mut rng = SeededRng::new(3);
        let mut events = Vec::new();
        advance_shot_setup(&mut st, &mut rng, &mut events, 1.0, &mut observation::BehaviorObservationRecorder::disabled());
        let s = st.shot_setup.as_ref().expect("进窗口后 shot_setup 应存活（等待 hazard）");
        assert!(s.in_window, "到射程应进入起脚窗口");
        assert_eq!(s.window_ticks, 0, "进窗口 tick 尚未消耗窗口决策 tick");
        assert!(!s.committed, "进窗口 tick 不应提交");
        assert!(!events.iter().any(|e| e.type_ == EventType::Shot), "进窗口 tick 不应产 Shot（D1）");
        assert_eq!(st.opportunity_tally.shot_window_entries, 1, "应记录一次窗口进入");
    }

    /// P29 D1：**提交后不可回溯**——`committed` 是唯一变量，控制对照：
    /// 同一几何（防守者**贴身**，`dist ≤ 阈值` → 未提交时必产 Tackle）下，
    /// - `committed = false` → 防守评估应产 Tackle（抢断分支可达）
    /// - `committed = true`  → 防守评估必须返回 None 且**不消耗 RNG**（射门不可被改写）
    /// 若二者结果相同，说明 committed 短路由未生效（测试变红）。
    #[test]
    fn p29_committed_is_irreversible() {
        // 防守者 11 与 carrier 9 同点（0m，必在抢断阈值内）→ 未提交易被抢
        let build = |committed: bool| {
            let mut st = window_state(&[(11, 0.90, 0.5)]);
            st.pos[9] = (0.90, 0.5); // carrier 与防守者同点（dist=0）
            crate::sync_pos_m_from_pos(&mut st);
            st.shot_setup = Some(ShotSetup::new(5.0, true));
            st.shot_setup.as_mut().unwrap().committed = committed;
            st
        };
        let carry_plan = CarrierPlan {
            action: Some(CarrierAction::Shoot),
            exec: CarrierExecution::Shoot,
        };

        // 对照臂：未提交 → 贴身防守者必产 Tackle（证明这套几何下抢断确实可达）
        {
            let st = build(false);
            let mut rng = SeededRng::new(9);
            let (d, _) = evaluate_defensive_action(&st, &mut rng, OpportunityTrigger::ShotWindow);
            assert!(
                matches!(d, DefensiveAction::Tackle { .. }),
                "对照臂：未提交 + 贴身应产 Tackle（geometry 未触发抢断则本测试空跑），实得 {:?}", d
            );
        }

        // 主臂：已提交 → 防守侧必须 None 且不消耗 RNG（不可回溯）
        {
            let st = build(true);
            let mut rng = SeededRng::new(9);
            let mut probe = SeededRng::new(9);
            let (d, _) = evaluate_defensive_action(&st, &mut rng, OpportunityTrigger::ShotWindow);
            assert_eq!(d, DefensiveAction::None, "提交后防守动作应为 None（不可回溯）");
            assert_eq!(rng.next_u64(), probe.next_u64(), "提交后防守评估不应消耗 RNG");
        }
    }

    /// P29 D1：提交射门 → 立即产 Shot 事件，`shot_setup` 清空（序列终结）。
    #[test]
    fn p29_commit_produces_shot_and_clears_setup() {
        let mut st = window_state(&[]);
        st.pos[9] = (0.99, 0.5); // 贴门、正对 → hazard 必中
        crate::sync_pos_m_from_pos(&mut st);
        st.shot_setup = Some(ShotSetup::new(5.0, true));
        let mut rng = SeededRng::new(1);
        let mut events = Vec::new();
        advance_shot_setup(&mut st, &mut rng, &mut events, 1.0, &mut observation::BehaviorObservationRecorder::disabled());
        assert!(st.shot_setup.is_none(), "提交射门后 shot_setup 应清空");
        assert_eq!(
            events.iter().filter(|e| e.type_ == EventType::Shot).count(), 1,
            "提交应恰好产出一条 Shot"
        );
        assert_eq!(st.opportunity_tally.shot_window_commits, 1);
        assert_eq!(st.opportunity_tally.exec_shoot, 1, "射门应归因到模块执行绑定");
    }

    /// P29 D3：起脚窗口内被抢断 → **不产 Shot**，产 tackle（→ 松散球），射门序列取消。
    #[test]
    fn p29_window_tackle_cancels_without_shot() {
        // 每个 seed 重建状态（MatchState 非 Clone）：远射距离（hazard 低）+ 防守者贴身
        // （同点 0m，dist ≤ 阈值上抢恒真）。
        let build = || {
            let mut st = window_state(&[(11, 0.58, 0.5)]);
            st.pos[9] = (0.58, 0.5); // 中圈附近 → 远射距离
            crate::sync_pos_m_from_pos(&mut st);
            st.shot_setup = Some(ShotSetup::new(30.0, true));
            st
        };
        let mut saw_tackle = false;
        for seed in 1..=40u64 {
            let mut st = build();
            let mut rng = SeededRng::new(seed);
            let mut events = Vec::new();
            advance_shot_setup(&mut st, &mut rng, &mut events, 1.0, &mut observation::BehaviorObservationRecorder::disabled());
            let shots = events.iter().filter(|e| e.type_ == EventType::Shot).count();
            let tackles = events.iter().filter(|e| e.type_ == EventType::Tackle).count();
            assert!(shots + tackles <= 1, "seed {}：同一 tick 不得既产 Shot 又产 Tackle", seed);
            if tackles > 0 {
                saw_tackle = true;
                assert_eq!(shots, 0, "seed {}：被抢断的窗口 tick 不得同时产 Shot（D3 因果正确）", seed);
                assert!(st.shot_setup.is_none(), "seed {}：被抢断后射门序列应取消", seed);
                assert_eq!(st.opportunity_tally.shot_window_tackles, 1);
            }
        }
        assert!(saw_tackle, "40 seed 内应至少出现一次窗口内被抢断（否则测试空跑）");
    }

    /// P30 D4：起脚窗口内打分选**犯规**（被过掉的防守者拉人）→ 射门序列取消、产 foul、
    /// **不产 Shot**。与抢断打断同构（D4 犯规并入竞争后的窗口落点）。
    #[test]
    fn p30_window_foul_cancels_without_shot() {
        // carrier 中圈附近（远射、禁区外 → 犯规有资格），防守者落后（depth_lead < 0 →
        // 抢断被 bad_angle 压、犯规胜出）。
        //
        // ⚠️ **#104 几何已重选。** 原几何是 `d ≈ 1.05m`（0.57 vs 0.58），在**旧的**
        // `BASE_DEF_TACKLE = -1.10` 下是「犯规带」；#104 把基线抬到 `-0.65` 后，
        // `score_tackle` 整体上移 → **同一几何现在选 `Tackle`**（实测 t=0.806 > fo=0.650），
        // 前置断言失败。**这是打分基线变更的正常后果，不是缺陷**——
        // 本测试要守的是「窗口 tick 上犯规取消射门」这条**机制**，与具体距离无关。
        // 重扫后的犯规带（两防守动作的序在 `score_foul > max(tackle, contain, jockey)` 处翻转）：
        //   d ≈ 1.16–2.99m 且 depth_lead < 0 → Foul。
        // ⚠️ **p143r-v4 收尾再次重扫**：把 `BASE_DEF_FOUL` −0.19 → −0.22 后，foul 基线整体下移，
        //   上侧翻转点从 3.2m 收到 2.99m（3.05m 起改选 Jockey）。取 d ≈ 2.10m（0.02 back）——
        //   `score_foul = 0.4176` 显著高于 `score_jockey = 0.2150`（次高）与 `score_tackle = -0.307`，
        //   离两侧翻转点（1.10m / 3.05m）都有 ≥0.9m 余量，不贴边界。
        let build = || {
            let mut st = window_state(&[(11, 0.56, 0.5)]);
            st.pos[9] = (0.58, 0.5);  // carrier 在防守者前方
            st.pos[11] = (0.56, 0.5); // 约 2.10m，在身后 → 犯规带（p143r-v4 重扫后）
            crate::sync_pos_m_from_pos(&mut st);
            st.shot_setup = Some(ShotSetup::new(30.0, true));
            st
        };
        // 几何前置断言：该几何确实由打分选出 Foul（否则本测试的前提不成立 → 空跑）
        {
            let st = build();
            let f = defensive_features(&st, 11, st.pos[9]);
            assert_eq!(select_defensive_action(&f).0, DefensiveAction::Foul,
                "构造几何应选出犯规（否则测试空跑）：{:?}", select_defensive_action(&f));
        }
        // 跑多 seed（hazard 掷定随 seed 变，未提交的窗口 tick 才轮到防守评估）：
        // 每个窗口 tick 至多一个防守事件；出现犯规时必须取消射门序列、不产 Shot。
        let mut n_foul = 0u64;
        let mut n_other = 0u64;
        for seed in 1..=80u64 {
            let mut st = build();
            let mut rng = SeededRng::new(seed);
            let mut events = Vec::new();
            advance_shot_setup(&mut st, &mut rng, &mut events, 1.0, &mut observation::BehaviorObservationRecorder::disabled());
            let shots = events.iter().filter(|e| e.type_ == EventType::Shot).count();
            let fouls = events.iter().filter(|e| e.type_ == EventType::Foul).count();
            let tackles = events.iter().filter(|e| e.type_ == EventType::Tackle).count();
            assert!(shots + fouls + tackles <= 1, "seed {}：同一 tick 至多一个防守事件", seed);
            assert!(!(fouls > 0 && shots > 0), "seed {}：被犯规的窗口 tick 不得产 Shot", seed);
            if fouls > 0 {
                n_foul += 1;
                assert!(st.shot_setup.is_none(), "seed {}：被犯规后射门序列应取消", seed);
                assert_eq!(st.opportunity_tally.shot_window_fouls, 1, "seed {}：窗口犯规未记账", seed);
            } else {
                n_other += 1;
            }
        }
        assert!(n_foul > 0, "80 seed 内窗口应至少出现一次犯规打断（否则测试空跑）");
        // 覆盖口径诚实：未全部走犯规（否则「至多一个」的对照不成立）
        assert!(n_other > 0, "80 seed 全部走犯规——对照组缺失（hazard 未参与？）");
    }

    /// P29 D2/D4：起脚窗口的**方向性**——无压窗口的提交率高于贴身窗口。
    /// 这是「射门不是配置的数量，而是 hazard 在真实几何下涌现」的引擎内直接证据：
    /// 进入窗口的机会按**进入时压迫**分桶，**提交率**应随压迫下降。
    ///
    /// 为什么用压迫而非距离做这条门：距离方向在真实数据里被**联合分布混淆**——推进相的
    /// 射门序列在远射距离进入窗口，往往正是因为 carrier 已摆脱防守（无压）才能推进那么远，
    /// 于是「远射」桶的样本天然偏无压、提交率反而不低（实测近门 99.3% vs 远射 100%）。
    /// 压迫维度没有这层混淆：它是 hazard 里 `defensive_pressure` 因子的直接对照。
    /// 距离因子的方向由 `p29_hazard_factor_directions`（纯函数控制变量）钉死。
    // ==== P30 防守接触竞争（#25 阶段 2C）测试 ====

    /// 构造一个 `DefensiveFeatures`（默认：不贴身、无冷却、无黄、可犯规），便于控制变量。
    fn feat() -> DefensiveFeatures {
        DefensiveFeatures {
            dist_m: 1.0,
            danger: 0.0,
            depth_lead_m: 0.0,
            tackle_cd_ratio: 0.0,
            pair_cd_ratio: 0.0,
            foul_cd_ratio: 0.0,
            yellowed: false,
            foul_allowed: true,
        }
    }

    /// P30 D2：`score_tackle` 随 closeness/approach 上升、随 bad_angle/冷却下降。
    #[test]
    fn p30_tackle_score_directions() {
        let base = score_tackle(&feat());
        // 越贴身越高（0m 处满 closeness）
        let closer = score_tackle(&DefensiveFeatures { dist_m: 0.1, ..feat() });
        assert!(closer > base, "0.1m ({}) 应高于 1m ({})", closer, base);
        // 迎面（depth_lead > 0）高于身后（< 0）
        let front = score_tackle(&DefensiveFeatures { depth_lead_m: 5.0, ..feat() });
        let behind = score_tackle(&DefensiveFeatures { depth_lead_m: -5.0, ..feat() });
        assert!(front > base && base > behind, "正面({}) > 基准({}) > 身后({})", front, base, behind);
        // 距离超过抢断阈值 → 无资格
        assert_eq!(score_tackle(&DefensiveFeatures { dist_m: 13.0, ..feat() }), f64::NEG_INFINITY,
            "超过抢断阈值应无资格（NEG_INFINITY）");
    }

    /// P30 D1：defender 级 / pair 级冷却**各自**压低 `score_tackle`（两通道独立、线性可加）。
    #[test]
    fn p30_tackle_cooldowns_lower_score() {
        let hot = score_tackle(&feat());
        // defender 级冷却满 → 压低
        let def_cd = score_tackle(&DefensiveFeatures { tackle_cd_ratio: 1.0, ..feat() });
        assert!(def_cd < hot, "defender 级冷却应压低 score（{} < {}）", def_cd, hot);
        // pair 级冷却满 → 压低（独立通道）
        let pair_cd = score_tackle(&DefensiveFeatures { pair_cd_ratio: 1.0, ..feat() });
        assert!(pair_cd < hot, "pair 级冷却应压低 score（{} < {}）", pair_cd, hot);
        // 冷却衰减到 0 → 恢复（到期前后）
        let expired = score_tackle(&DefensiveFeatures { tackle_cd_ratio: 0.0, pair_cd_ratio: 0.0, ..feat() });
        assert_eq!(expired, hot, "两层冷却都到期后 score 应恢复到无冷却值");
        // 两层独立可加：同时满冷却的压低 ≈ 各自压低之和
        let both = score_tackle(&DefensiveFeatures { tackle_cd_ratio: 1.0, pair_cd_ratio: 1.0, ..feat() });
        assert!(both < def_cd && both < pair_cd, "两层都冷却应压得更低（{}）", both);
    }

    /// P30 D1（pair 级**方向 + 到期恢复**，实状态绑定）：`pair_cooldown_ratio` 走真实
    /// `MatchState` 的 `last_contact_pair`/`contact_age_ticks`——接触当刻最接近 1（最该避免
    /// 立刻再接触），随年龄增长衰减，到期（≥ `CONTACT_PAIR_COOLDOWN_TICKS`）归 0。
    ///
    /// 这条测试是为「pair 冷却方向写反」的缺陷专门加的守卫（把 ratio 写成 `age/cooldown`
    /// 会让接触当刻为 0、到期后恒 1 → 本测试红）。**必须走 `pair_cooldown_ratio` 而非直接
    /// 喂 `pair_cd_ratio`**——后者是纯函数输入，测不到「实状态 → 比例」这层。
    #[test]
    fn p30_pair_cooldown_direction_and_expiry() {
        let mut st = window_state(&[(11, 0.44, 0.5)]);
        st.carrier = 9;
        st.pos[9] = (0.40, 0.5);
        st.pos[11] = (0.44, 0.5);
        crate::sync_pos_m_from_pos(&mut st);
        let vp = st.pos[9];
        // 不是接触对 → 无 pair 冷却
        st.last_contact_pair = None;
        assert_eq!(pair_cooldown_ratio(&st, 11), 0.0, "非接触对应无 pair 冷却");
        st.last_contact_pair = Some((12, 9)); // 别的对
        assert_eq!(pair_cooldown_ratio(&st, 11), 0.0, "别的 pair 不应锁死本防守者");
        // 恰为本对：接触当刻（age=0）→ 剩余比例 = 1（最满）
        st.last_contact_pair = Some((11, 9));
        st.contact_age_ticks = 0;
        let at_contact = pair_cooldown_ratio(&st, 11);
        assert!((at_contact - 1.0).abs() < 1e-9, "接触当刻 pair 剩余冷却应为 1（实得 {}）", at_contact);
        // 衰减：age 越大剩余越小（单调不增）
        let mut prev = at_contact;
        for age in 1..=CONTACT_PAIR_COOLDOWN_TICKS {
            st.contact_age_ticks = age;
            let r = pair_cooldown_ratio(&st, 11);
            assert!(r <= prev + 1e-9, "age {} 的剩余冷却 {} 应不增（prev {}）", age, r, prev);
            prev = r;
        }
        // 到期（age == 窗口）→ 归 0（恢复）
        st.contact_age_ticks = CONTACT_PAIR_COOLDOWN_TICKS;
        assert_eq!(pair_cooldown_ratio(&st, 11), 0.0, "pair 冷却到期应恢复（归 0）");
        st.contact_age_ticks = CONTACT_PAIR_COOLDOWN_TICKS + 50;
        assert_eq!(pair_cooldown_ratio(&st, 11), 0.0, "远超窗口仍应恒 0（不反向增长）");
        // 闭环：接触当刻 score_tackle 被压低 < 到期后 score_tackle（D1 语义）
        st.contact_age_ticks = 0;
        let f_hot = defensive_features(&st, 11, vp);
        st.contact_age_ticks = CONTACT_PAIR_COOLDOWN_TICKS;
        let f_cold = defensive_features(&st, 11, vp);
        assert!(score_tackle(&f_hot) < score_tackle(&f_cold),
            "接触当刻 score({}) 应低于到期后 score({})——pair 冷却方向反了",
            score_tackle(&f_hot), score_tackle(&f_cold));
    }

    /// 反证：tackle 那一拍，被分离推动的队友会与 `beat_movers` 产的 mover 撞 id。
    /// 修复前（`extend` 不去重）此测试**必红**；修复后（按 id 去重）**必绿**。
    /// （独立审阅构造；`pristine` FAILED `id=8` / `HEAD` ok。）
    #[test]
    fn beat_movers_id_unique_on_tackle_push() {
        use std::collections::HashSet;
        let mut st = window_state(&[(11, 0.60, 0.50)]); // 防守者 11 贴防被抢者 9（默认 0.9333,0.5）
        st.pos[8] = (0.97, 0.48); // 同队队友 8 摆在此处：既在跑、又会被分离推动
        crate::sync_pos_m_from_pos(&mut st);
        let mut rng = SeededRng::new(1);
        let mut events = Vec::new();
        emit_tackle_highlight_impl(
            &mut st, &mut rng, &mut events, 1.0, DECISION_DT, 11,
            &mut observation::BehaviorObservationRecorder::disabled(),
        );
        // S3a：emit 只写 pending_beat；flush 后再检查（否则本测试会空转成「无 beat 可查」）。
        emit_segment(&mut st, &mut events, 1.0, None);
        let mut beats = events.iter().filter(|e| e.type_ == EventType::Beat);
        let beat = beats.next().expect("tackle 拍应有 beat（pending_beat 未 flush？）");
        assert!(beats.next().is_none(), "tackle 拍不应有第二条 beat");
        let ms = beat.movers.as_ref().expect("tackle 拍应有 movers");
        let mut seen = HashSet::new();
        for m in ms {
            assert!(seen.insert(m.id), "beat.movers 同 id 重复：id={}（viewer 会抛 beat mover id duplicate）", m.id);
        }
    }

    /// P30 D1（cooldown **写—读闭环**，直接绑定执行路径）：不经 tally 间接证明，而是
    /// **真执行**一次抢断 / 一次犯规，断言三个 cooldown 字段被写、再经 `defensive_features`
    /// → `score_tackle` 读到惩罚、并随 tick 衰减恢复。覆盖「删掉写入点仍能过测试」的空洞
    /// （审阅第二轮 P2）。
    #[test]
    fn p30_cooldown_write_read_closed_loop() {
        // ---------- 抢断写路径 ----------
        let mut st = window_state(&[(11, 0.60, 0.5)]);
        st.carrier = 9;
        st.pos[9] = (0.62, 0.5);
        st.pos[11] = (0.60, 0.5);
        crate::sync_pos_m_from_pos(&mut st);
        let vp = st.pos[9];
        // 前置：无冷却 → 无惩罚
        let s_before = score_tackle(&defensive_features(&st, 11, vp));
        let mut rng = SeededRng::new(5);
        let mut events = Vec::new();
        emit_tackle_highlight_impl(&mut st, &mut rng, &mut events, 1.0, DECISION_DT, 11, &mut observation::BehaviorObservationRecorder::disabled());
        // 写：defender 级 + pair 级都被置位
        assert_eq!(st.tackle_cooldown[11], TACKLE_COOLDOWN_TICKS, "抢断后 defender 冷却应被置满");
        assert_eq!(st.last_contact_pair, Some((11, 9)), "抢断后应记接触对");
        assert_eq!(st.contact_age_ticks, 0, "接触当刻年龄应为 0");
        // 读：score 被压低（defender 冷却 + pair 冷却）
        let s_after = score_tackle(&defensive_features(&st, 11, vp));
        assert!(s_after < s_before, "抢断后 score_tackle 应被压低（{} < {}）", s_after, s_before);
        // 到期恢复：**只推进冷却字段的衰减**（不跑整场 tick——那会移动球员/换持球者，
        // 破坏几何与状态不变量）。`tick()` 顶部的衰减逻辑等价于此处的 `saturating_sub`，
        // 已在 `p30_foul_cooldown_decays_every_tick` 里对真实 tick 路径单独钉死。
        let decay = |st: &mut MatchState| {
            for c in st.tackle_cooldown.iter_mut() { *c = c.saturating_sub(1); }
            if st.last_contact_pair.is_some() { st.contact_age_ticks = st.contact_age_ticks.saturating_add(1); }
        };
        // 接触后的几何（emit 已把两人对账到结算终点）——取作「冷却归零后」的对照基准。
        // 注意不能用接触**前**的 `s_before`：emit 改变了位置，几何不同。对照应解耦几何：
        // 同一（接触后）几何下，冷却项为 0 的 score 即是「到期恢复」的目标值。
        // `emit_tackle_highlight_impl` 会把 carrier 置 -1（success）或保留（fail）→ 钉回 9
        // （defensive_features 经 opportunity_geometry 读 st.carrier，须为合法 id）。
        st.carrier = 9;
        st.pos[9] = (0.62, 0.5);
        st.pos[11] = (0.60, 0.5);
        crate::sync_pos_m_from_pos(&mut st);
        let f_now = defensive_features(&st, 11, st.pos[9]);
        let f_no_cd = DefensiveFeatures { tackle_cd_ratio: 0.0, pair_cd_ratio: 0.0, ..f_now };
        let target = score_tackle(&f_no_cd);
        while st.tackle_cooldown[11] > 0 || pair_cooldown_ratio(&st, 11) > 0.0 {
            decay(&mut st);
        }
        let f_expired = defensive_features(&st, 11, vp);
        assert_eq!(f_expired.tackle_cd_ratio, 0.0, "defender 冷却应到期归零");
        assert_eq!(f_expired.pair_cd_ratio, 0.0, "pair 冷却应到期归零");
        assert!((score_tackle(&f_expired) - target).abs() < 1e-9,
            "两层冷却都到期后 score 应恢复到「无冷却同几何」（{} vs {}）", score_tackle(&f_expired), target);

        // ---------- 犯规写路径 ----------
        let mut st2 = window_state(&[(11, 0.60, 0.5)]);
        st2.carrier = 9;
        st2.pos[9] = (0.62, 0.5);
        st2.pos[11] = (0.60, 0.5);
        crate::sync_pos_m_from_pos(&mut st2);
        st2.foul_cooldown_ticks = 0;
        let mut rng2 = SeededRng::new(5);
        let mut events2 = Vec::new();
        emit_foul_and_free_kick(
            &mut st2,
            &mut rng2,
            &mut events2,
            1.0,
            9,
            (0.62, 0.5),
            11,
            &mut observation::BehaviorObservationRecorder::disabled(),
        );
        assert_eq!(
            st2.foul_cooldown_ticks, FOUL_MIN_GAP_TICKS,
            "犯规后全局冷却应被置满"
        );
        assert_eq!(
            st2.tackle_cooldown[11], TACKLE_COOLDOWN_TICKS,
            "犯规者也应进 defender 冷却（共用数组）"
        );
        assert_eq!(st2.last_contact_pair, Some((11, 9)), "犯规后应记接触对");
        // `emit_foul_and_free_kick` 把 carrier 置 -1（死球）→ 读 feature 前钉回 9
        st2.carrier = 9;
        st2.pos[9] = (0.62, 0.5);
        st2.pos[11] = (0.60, 0.5);
        crate::sync_pos_m_from_pos(&mut st2);
        // 读：犯规资格被全局冷却挡住（score_foul = NEG_INFINITY）
        assert_eq!(
            score_foul(&defensive_features(&st2, 11, (0.62, 0.5))),
            f64::NEG_INFINITY,
            "犯规后全局冷却未过 → 犯规应无资格"
        );
        // 到期恢复：只推进 foul 冷却衰减 → 恢复资格（同理由，不跑整场 tick）
        let _ = (rng2, events2);
        while st2.foul_cooldown_ticks > 0 {
            st2.foul_cooldown_ticks -= 1;
        }
        st2.carrier = 9;
        st2.pos[9] = (0.62, 0.5);
        st2.pos[11] = (0.60, 0.5);
        crate::sync_pos_m_from_pos(&mut st2);
        assert!(score_foul(&defensive_features(&st2, 11, st2.pos[9])).is_finite(),
            "全局犯规冷却到期后应恢复犯规资格");
    }

    /// P30 D1（全局 foul 冷却**每 tick 无条件衰减**，实 tick 绑定）：犯规冷却在
    /// `tick()` 顶部推进，而非只在开放比赛分支——犯规后下一 tick 通常进入任意球
    /// `restart_prep`（提前 return），若只在该分支递减则冷却永不推进。
    #[test]
    fn p30_foul_cooldown_decays_every_tick() {
        // 构造：一个犯规刚发生（foul_cooldown = FOUL_MIN_GAP_TICKS）、处于 restart_prep 的局
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.foul_cooldown_ticks = FOUL_MIN_GAP_TICKS;
        st.restart_prep = Some(RestartPrep {
            player: 9, target: (0.5, 0.5), stand: (0.5, 0.5), kind: RestartKind::FreeKick, ticks: 0,
        });
        let mut rng = SeededRng::new(1);
        let mut events = Vec::new();
        tick(&mut st, &mut rng, &mut events, 1.0, &mut observation::BehaviorObservationRecorder::disabled());
        assert_eq!(st.foul_cooldown_ticks, FOUL_MIN_GAP_TICKS - 1,
            "任意球重开 tick 里 foul 冷却也应推进（否则冷永不衰减）");
        // 连续推进任意状态（重开 → 发球 → 高亮 …）→ 必须**每个 tick 都递减**、最终到 0
        // （而非停在某值）。这钉死「衰减放在 tick 顶部、无条件」——若只在开放比赛分支递减，
        // 一旦进入重开/高亮就停住，本循环立刻红。
        let mut prev = st.foul_cooldown_ticks;
        for k in 0..FOUL_MIN_GAP_TICKS {
            tick(&mut st, &mut rng, &mut events, 2.0 + k as f64, &mut observation::BehaviorObservationRecorder::disabled());
            let want = prev.saturating_sub(1);
            assert_eq!(st.foul_cooldown_ticks, want,
                "第 {} 个 tick 后 foul 冷却应从 {} 递减到 {}（实得 {}）——未按 tick 推进？",
                k, prev, want, st.foul_cooldown_ticks);
            prev = st.foul_cooldown_ticks;
        }
        assert_eq!(st.foul_cooldown_ticks, 0,
            "连续 tick 后 foul 冷却应衰减到 0（实得 {}）", st.foul_cooldown_ticks);
    }

    /// P30 D4：吃黄球员的犯规分打折（`FOUL_YELLOW_PENALTY`），且**不改**其它动作的分。
    #[test]
    fn p30_foul_yellow_deterrence() {
        let clean = score_foul(&feat());
        let booked = score_foul(&DefensiveFeatures { yellowed: true, ..feat() });
        assert!(booked < clean, "吃黄球员犯规分应打折（{} < {}）", booked, clean);
        assert!((clean - booked - FOUL_YELLOW_PENALTY).abs() < 1e-9,
            "打折幅度应为 FOUL_YELLOW_PENALTY");
        // 不影响抢断分
        assert_eq!(score_tackle(&DefensiveFeatures { yellowed: true, ..feat() }), score_tackle(&feat()),
            "吃黄不应改变抢断分");
    }

    /// P30 D4：犯规资格——禁区内不产犯规（点球语义不做）+ 全局犯规冷却未过则无资格。
    #[test]
    fn p30_foul_qualifications() {
        assert_eq!(score_foul(&DefensiveFeatures { foul_allowed: false, ..feat() }), f64::NEG_INFINITY,
            "禁区内应无犯规资格");
        assert_eq!(score_foul(&DefensiveFeatures { foul_cd_ratio: 0.5, ..feat() }), f64::NEG_INFINITY,
            "全局犯规冷却未过应无犯规资格");
        assert_eq!(score_foul(&DefensiveFeatures { dist_m: 9.0, ..feat() }), f64::NEG_INFINITY,
            "超过犯规贴身阈值（8m）应无犯规资格");
    }

    /// P30 D2（核心）：**打分选一**——`select_defensive_action` 对每个机会点返回**恰好一个**
    /// 防守动作，绝不「既抢又犯」。这是「同一 tick 只选一个防守动作」的机器守卫。
    #[test]
    fn p30_select_is_exclusive() {
        // 极贴身且正面（0.3m，领先 5m）→ 抢断胜出
        let t = select_defensive_action(&DefensiveFeatures { dist_m: 0.3, depth_lead_m: 5.0, ..feat() });
        assert_eq!(t.0, DefensiveAction::Tackle, "贴身正面应选抢断，实得 {:?}", t.0);
        // 中距（6m）→ 无事件防守（contain/jockey）
        let m = select_defensive_action(&DefensiveFeatures { dist_m: 6.0, ..feat() });
        assert!(matches!(m.0, DefensiveAction::Contain | DefensiveAction::Jockey),
            "中距应选无事件防守，实得 {:?}", m.0);
        // 超阈值（13m）→ None
        let n = select_defensive_action(&DefensiveFeatures { dist_m: 13.0, ..feat() });
        assert_eq!(n.0, DefensiveAction::None, "超阈值应选 None");
        // 分数最高的动作与返回值一致（选一自洽——动作与 argmax 对应，不只是 enum 类型互斥）
        let f = DefensiveFeatures { dist_m: 2.0, danger: 0.9, depth_lead_m: -3.0, ..feat() };
        let (a, sc) = select_defensive_action(&f);
        let all = [
            (DefensiveAction::Tackle, score_tackle(&f)),
            (DefensiveAction::Foul, score_foul(&f)),
            (DefensiveAction::Contain, score_contain(&f)),
            (DefensiveAction::Jockey, score_jockey(&f)),
        ];
        let (argmax_action, max) = all.iter().cloned().fold(
            (DefensiveAction::None, f64::NEG_INFINITY),
            |acc, (act, sc)| if sc > acc.1 { (act, sc) } else { acc },
        );
        assert_eq!(a, argmax_action, "返回动作应为 argmax（实得 {:?}）", a);
        assert_eq!(sc, max, "返回的 score 应为四者最高");
    }

    /// P30 D2/D4（关键否定断言）：**同一几何下不会既抢又犯**——`select_defensive_action`
    /// 的返回是单一枚举，`resolve_action_opportunity` 对 Tackle/Foul 走互斥分支。
    #[test]
    fn p30_never_both_tackle_and_foul() {
        // **事件层**守卫（这是审查指出的原测试空洞之处）：跑真实比赛，逐场断言**同一 tick**
        // 绝不既产 tackle 又产 foul。同一机会点只选一个防守动作 → 执行层只产一个防守中断事件；
        // 若打分/执行脱节（例如 resolve 或执行层另追加事件），本断言立刻红。
        let mut saw_tackle_tick = 0u64;
        let mut saw_foul_tick = 0u64;
        for seed in 1..=60u64 {
            let (_, events) = run_match(seed, 5400.0);
            // 按 t 归并：同一 t 的防守中断事件（tackle / foul）至多一条
            let mut last_t: Option<f64> = None;
            let mut n_break = 0u32;
            for e in &events {
                let is_break = matches!(e.type_, EventType::Tackle | EventType::Foul);
                if !is_break { continue; }
                if e.type_ == EventType::Tackle { saw_tackle_tick += 1; }
                if e.type_ == EventType::Foul { saw_foul_tick += 1; }
                if last_t == Some(e.t) {
                    n_break += 1;
                } else {
                    assert_eq!(n_break, 0, "seed {} t={} 同一 tick 出现多个防守中断事件（既抢又犯？）", seed, e.t);
                    last_t = Some(e.t);
                }
            }
            assert_eq!(n_break, 0, "seed {} 存在同一 tick 多个防守中断事件", seed);
        }
        // 两类事件都真实出现（非空跑）
        assert!(saw_tackle_tick > 0 && saw_foul_tick > 0,
            "tackle/foul 事件未同时出现（tackle {} / foul {}）", saw_tackle_tick, saw_foul_tick);

        // **纯函数层**（保留）：几何网格上 select 恒返回单一动作、结算与之互斥一致。
        for dist in [0.2f64, 0.5, 1.0, 2.0, 3.0, 5.0, 7.0, 9.0, 11.0] {
            for lead in [-5.0f64, -2.0, 0.0, 2.0, 5.0] {
                for danger in [0.0f64, 0.5, 1.0] {
                    let f = DefensiveFeatures { dist_m: dist, depth_lead_m: lead, danger, ..feat() };
                    let (a, sc) = select_defensive_action(&f);
                    // 返回单一动作 + 分数应为四者最高（选一自洽，非仅 enum 类型互斥）
                    let scores = [score_tackle(&f), score_foul(&f), score_contain(&f), score_jockey(&f)];
                    let max = scores.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                    if a != DefensiveAction::None {
                        assert_eq!(sc, max, "dist={} lead={} danger={} 返回分非最高", dist, lead, danger);
                    }
                    let carrier = CarrierPlan { action: None, exec: CarrierExecution::ContinueDribble };
                    let r = resolve_action_opportunity(&carrier, a);
                    let exclusive = match a {
                        DefensiveAction::Tackle => r == ActionResolution::InterruptedByTackle,
                        DefensiveAction::Foul => r == ActionResolution::InterruptedByFoul,
                        _ => true,
                    };
                    assert!(exclusive, "结算 ({:?}) 应与所选动作 ({:?}) 互斥一致", r, a);
                }
            }
        }
    }

    /// P30 D1（三层 cooldown **行为**测试）：跑满多场，断言三层冷却各自真实生效——
    /// - defender 级：同一防守者抢断后 `tackle_cooldown[id] > 0`；
    /// - pair 级：每次接触后 `last_contact_pair`/`contact_age_ticks` 被置位；
    /// - 全局 foul：犯规后 `foul_cooldown_ticks` 被置位，且**冷却期内**不能再选集犯规。
    /// 并且冷却**会到期**（不是恒置位不衰减）。
    #[test]
    fn p30_three_layer_cooldown_live() {
        // 三层 cooldown 的**行为**测试：跑真实比赛，逐 tick 采样三个字段，断言每层都被**写过**
        // （出现过非零值）、`defender` 级按球员记录、pair 年龄会增长、三层都**到期归零**。
        // 直接读字段（不再从 tally 间接推断）——覆盖审阅第二轮 P2 指出的覆盖缺口。
        let mut saw_def_cd: [bool; 22] = [false; 22];
        let mut saw_pair = false;
        let mut saw_foul = false;
        let mut saw_age_growth = false;
        let mut def_cd_expired = false;
        let mut pair_cd_expired = false;
        let mut foul_cd_expired = false;
        for seed in 1..=40u64 {
            let lineup = default_lineup();
            let mut rng = SeededRng::new(seed);
            let mut events = Vec::new();
            let mut st = MatchState::new(&lineup);
            let mut t = DECISION_DT;
            let mut prev_age = st.contact_age_ticks;
            while t < 5400.0 {
                tick(&mut st, &mut rng, &mut events, t, &mut observation::BehaviorObservationRecorder::disabled());
                // defender 级：**逐球员**记录是否曾被置位
                for (id, &c) in st.tackle_cooldown.iter().enumerate() {
                    if c > 0 { saw_def_cd[id] = true; }
                }
                if st.last_contact_pair.is_some() {
                    saw_pair = true;
                    if st.contact_age_ticks > prev_age { saw_age_growth = true; }
                    if st.contact_age_ticks >= CONTACT_PAIR_COOLDOWN_TICKS { pair_cd_expired = true; }
                }
                if st.foul_cooldown_ticks > 0 { saw_foul = true; }
                // 到期归零：冷却曾 >0、现在 ==0（且不是被新接触重置）→ 观察到一次「到期」
                if st.tackle_cooldown.iter().all(|&c| c == 0) && saw_def_cd.iter().any(|&b| b) {
                    def_cd_expired = true;
                }
                if st.foul_cooldown_ticks == 0 && saw_foul { foul_cd_expired = true; }
                prev_age = st.contact_age_ticks;
                t += DECISION_DT;
            }
        }
        assert!(saw_def_cd.iter().any(|&b| b), "40 场里从未有任何球员进入 defender 级冷却");
        let n_def = saw_def_cd.iter().filter(|&&b| b).count();
        assert!(n_def >= 2, "defender 级冷却应记录到多个球员（实得 {}）", n_def);
        assert!(saw_pair, "40 场里从未记录接触对（pair 冷却层未生效？）");
        assert!(saw_foul, "40 场里从未进入全局犯规冷却（全局 foul 冷却层未生效？）");
        assert!(saw_age_growth, "contact_age_ticks 从未增长（pair 衰减未接线）");
        assert!(pair_cd_expired, "pair 冷却从未到期（恒不衰减？）");
        assert!(def_cd_expired, "defender 冷却从未到期归零");
        assert!(foul_cd_expired, "全局犯规冷却从未到期归零");
    }

    /// P30 D1（纯函数级，三层各自独立）：冷却**只**改变打分，不禁止事件——到期即恢复（对照 `p30_tackle_cooldowns_lower_score`）。
    /// 这里补「全局 foul 冷却」的独立通道 + 冷却对『资格』无影响（冷却满时 foul 仍**有资格**但分低，
    /// 而非 `NEG_INFINITY`——后者只由禁区/距离决定）。
    #[test]
    fn p30_cooldown_is_score_only_not_eligibility() {
        // foul：冷却未过（ratio > 0）→ 资格层直接 NEG_INFINITY（D4 明确要求「冷却过」才可犯）
        assert_eq!(score_foul(&DefensiveFeatures { foul_cd_ratio: 0.01, ..feat() }), f64::NEG_INFINITY,
            "foul 冷却未过应无资格（D4）");
        // 冷却刚过（ratio == 0）→ 有资格、有有限分
        let ok = score_foul(&DefensiveFeatures { foul_cd_ratio: 0.0, ..feat() });
        assert!(ok.is_finite(), "foul 冷却过后应恢复资格");
        // tackle：冷却满时仍有资格（有限分），只是被压低——不直接禁止（D1）
        let cd = score_tackle(&DefensiveFeatures { tackle_cd_ratio: 1.0, ..feat() });
        assert!(cd.is_finite(), "tackle 冷却满时仍应有资格（冷却只改打分，不禁止事件）");
    }

    /// P30 D3：删 `same_pair`/`far` 后 tackle 结果只有 success/fail **两态**（结构上无第三态）。
    /// 跑满多场，断言事件流里每个 tackle 的 result ∈ {success,fail}，且两种都出现。
    #[test]
    fn p30_tackle_result_only_two_states() {
        let mut success = 0u64;
        let mut fail = 0u64;
        for seed in 1..=30u64 {
            let (_, events) = run_match(seed, 5400.0);
            for e in &events {
                if e.type_ != EventType::Tackle { continue; }
                match e.result.as_deref() {
                    Some("success") => success += 1,
                    Some("fail") => fail += 1,
                    other => panic!("tackle result 只应 success/fail 两态，实得 {:?}", other),
                }
            }
        }
        assert!(success > 0 && fail > 0, "两态都应出现（success {} / fail {}）", success, fail);
        let r = success as f64 / (success + fail) as f64;
        assert!((0.35..=0.65).contains(&r), "success 占比 {:.3} 应 ≈ TACKLE_SUCCESS_RATE(0.5)", r);
    }

    /// P30 D5：contain/jockey 结算**不产事件**，只把 `pressure_state_ticks` 置满。
    /// 直接构造「中距无事件防守」几何，跑一次评估+执行，断言无事件产出、状态被置位。
    #[test]
    fn p30_contain_jockey_state_only() {
        // 中距（5m）几无接触 → 打分应选 contain/jockey；执行层不产事件、置压力状态
        let mut st = window_state(&[(11, 0.90, 0.5)]); // 防守者离 carrier ~2m? 需调
        st.carrier = 9;
        st.pos[9] = (0.40, 0.5);
        st.pos[11] = (0.44, 0.5); // 距 ~4.2m → jockey 带
        crate::sync_pos_m_from_pos(&mut st);
        let victim_pos = st.pos[9];
        let f = defensive_features(&st, 11, victim_pos);
        let (a, _) = select_defensive_action(&f);
        assert!(matches!(a, DefensiveAction::Contain | DefensiveAction::Jockey),
            "4.2m 应选无事件防守，实得 {:?}（d={:.2}）", a, f.dist_m);
        // 状态置位路径：执行 contain/jockey 结算（结算由 action 推出，保自洽）
        st.pressure_state_ticks = 0;
        let carrier = CarrierPlan { action: None,
            exec: CarrierExecution::ContinueDribble };
        let plan = ActionPlan {
            carrier,
            defensive: a,
            defensive_exec: DefensiveExecution::None,
            resolution: resolve_action_opportunity(&carrier, a),
        };
        let mut rng = SeededRng::new(1);
        let mut events = Vec::new();
        execute_action_resolution(&mut st, &mut rng, &mut events, 1.0, Some(plan), &mut observation::BehaviorObservationRecorder::disabled());
        assert_eq!(st.pressure_state_ticks, PRESSURE_STATE_HOLD_TICKS, "contain/jockey 应置压力状态");
        assert!(!events.iter().any(|e| matches!(e.type_,
            EventType::Tackle | EventType::Foul | EventType::Shot | EventType::Pass)),
            "contain/jockey 不应产高亮事件");
    }

    #[test]
    fn p29_window_commit_rate_falls_with_pressure() {
        let mut agg = OpportunityTally::default();
        for seed in 401..=700u64 {
            let (st, _events) = run_match(seed, 5400.0);
            let t = st.opportunity_tally;
            agg.shot_window_entries += t.shot_window_entries;
            agg.shot_window_commits += t.shot_window_commits;
            agg.shot_window_tackles += t.shot_window_tackles;
            agg.shot_window_fouls += t.shot_window_fouls;
            agg.shot_window_holds += t.shot_window_holds;
            agg.shot_window_expiries += t.shot_window_expiries;
            // 覆盖口径诚实性（防空转守卫的窗口版）：每个窗口恰以一个终局结束——提交 /
            // 被抢断 / 转。等待是中间态，不构成终局。该等式把「窗口决策 tick 总数」与
            // 「窗口数」绑死：若有窗口 tick 产事件却未记账（绕回旧路径），此式立刻不等。
            //
            // 终场残留：仅当比赛结束时**确有未终结的窗口**（`shot_setup` 存活且 `in_window`）才
            // 允许差 1——推进相的 `shot_setup` 尚未进窗口、不计 entries，故不算残留。
            // 把容差绑到这个可观测条件（而非无条件 ±1）：否则「每场恰好丢 1 个终局」的 bug
            // 会一直落在容差里不被发现（审阅 P2-3）。
            let ends = t.shot_window_commits
                + t.shot_window_tackles
                + t.shot_window_fouls
                + t.shot_window_expiries;
            let dangling = st.shot_setup.as_ref().map_or(false, |s| s.in_window) as u64;
            assert_eq!(
                ends,
                t.shot_window_entries - dangling,
                "seed {}：窗口终局数({}) 应等于进入数({}) 减去终场残留({})——有窗口丢失或重复终局",
                seed, ends, t.shot_window_entries, dangling
            );
            for b in 0..3 {
                agg.shot_window_entries_by_pressure[b] += t.shot_window_entries_by_pressure[b];
                agg.shot_window_commits_by_pressure[b] += t.shot_window_commits_by_pressure[b];
            }
        }
        // 覆盖：贴身 / 无压两桶都要有进入（否则「方向」无样本）
        for (b, name) in [(0usize, "贴身"), (1, "无压")] {
            assert!(agg.shot_window_entries_by_pressure[b] >= 20,
                "{}桶 窗口进入样本不足（{}）——方向断言会空跑", name, agg.shot_window_entries_by_pressure[b]);
        }
        assert!(agg.shot_window_commits > 0, "窗口从未提交（hazard 塌缩到 0？）");
        // P30：窗口内打断分支（抢断/犯规）在广窗（300 seed）里必须可达——否则 2B 的「起脚
        // 窗口可被打断」机制在涌现比赛里空跑。实测 300 seed 有犯规打断（抢断打断更稀有，
        // 由构造几何测试单独钉死）。
        assert!(
            agg.shot_window_tackles + agg.shot_window_fouls > 0,
            "300 seed 内窗口从未被打断（抢断/犯规分支在真实比赛里空跑）"
        );
        // 「等待」是窗口内的真实中间态（首 tick 未提交/未被抢 → 推进到下一决策 tick）。
        // 断言其可达，避免它退化为只写不读的死计数器（P28 审阅同类问题）。
        assert!(agg.shot_window_holds > 0,
            "窗口从未出现「等待」中间态（窗口长度或 hazard 使中间 tick 不可达？）");
        let rate = |b: usize| {
            agg.shot_window_commits_by_pressure[b] as f64
                / agg.shot_window_entries_by_pressure[b].max(1) as f64
        };
        // 方向 + **margin**：无压窗口提交率应显著高于贴身窗口（D2 `defensive_pressure` 因子
        // 在真实数据上的落点）。margin 让这条断言**自身**绑定该因子：删掉 pressure 因子会让
        // 贴身窗口提交率升向 1.0、gap 收敛到 0 → 断言红（实测 gap ≈ 0.30；阈值 0.10 留余量）。
        let gap = rate(1) - rate(0);
        assert!(
            gap > 0.10,
            "无压窗口提交率({:.3}) 应显著高于贴身窗口提交率({:.3})（gap {:.3} ≤ 0.10）——hazard 未体现压迫方向（D2/D4）",
            rate(1), rate(0), gap
        );
        // 数量级 sanity：整体提交率不应饱和（否则「到射程即射」回潮，hazard 只是装饰）
        let overall = agg.shot_window_commits as f64 / agg.shot_window_entries.max(1) as f64;
        assert!(
            overall < 0.995,
            "窗口提交率 {:.4} 接近饱和——hazard 未真正门控（射门退化为槽强制）", overall
        );
    }

    /// P29 防空转守卫（#25 阶段 2B）：起脚窗口真承重——射门**只**由窗口提交产生，
    /// 且窗口的每个分支都被真实命中。若把 2B 退回「到射程即射」（绕过窗口），
    /// `shot_window_commits` 会与事件流 shot 数脱钩 → 红。
    #[test]
    fn p29_shot_window_is_live_and_only_shot_path() {
        let mut agg = OpportunityTally::default();
        let mut bound_shots = 0u64;
        for seed in 1..=20u64 {
            let (st, events) = tests::run_match(seed, 5400.0);
            let t = st.opportunity_tally;
            let ev_shots = count_bound_events(&events)[0]; // shot（detail 非 header）
            // 1. 执行绑定：窗口提交数 == 事件流射门数（射门的唯一来源是窗口提交）。
            //    退回「到射程即射」→ commits 归零而 shot 事件仍在 → 红。
            assert_eq!(
                t.shot_window_commits, ev_shots,
                "seed {}：窗口提交数({}) 应等于事件流射门数({})——射门不是唯一由起脚窗口产生（2B 被绕过？）",
                seed, t.shot_window_commits, ev_shots
            );
            assert_eq!(t.exec_shoot, ev_shots, "seed {}：射门执行绑定计数与事件流不符", seed);
            assert_eq!(t.shots_unattributed, 0, "seed {}：有射门绕过了模块归因", seed);
            agg.shot_window_entries += t.shot_window_entries;
            agg.shot_window_commits += t.shot_window_commits;
            agg.shot_window_tackles += t.shot_window_tackles;
            agg.shot_window_fouls += t.shot_window_fouls;
            agg.shot_window_expiries += t.shot_window_expiries;
            agg.exec_enter_shot_window += t.exec_enter_shot_window;
            for b in 0..3 {
                agg.shot_window_entries_by_bucket[b] += t.shot_window_entries_by_bucket[b];
            }
            bound_shots += ev_shots;
        }
        // 2. 窗口进入 / 提交 / 打断三条分支都真实命中（不空跑）。
        assert!(agg.shot_window_entries > 0, "起脚窗口从未进入（2B 未接线？）");
        assert!(agg.shot_window_commits > 0, "窗口从未提交射门");
        // P30：窗口内打断（抢断/犯规）在**涌现**比赛里稀有——统一打分要求 ≤2m 才能抢，而能
        // 推进到起脚窗口的持球者通常已摆脱贴身（「能起脚说明没被贴死」）。打断分支的**可达性**
        // 由构造几何测试 `p29_window_tackle_cancels_without_shot`（抢断）/ `p29_window_foul_*`
        // （犯规）单独钉死；广窗（300 seed）可达性由 `p29_window_commit_rate_falls_with_pressure`
        // 补断言。本 20-seed 测试只守 D1 唯一生产者与终局计数自洽。
        // `exec_enter_shot_window`（「fallback 情境直达射程 → 直接进窗口」的执行绑定）也必须
        // 真实命中，否则是只写不读的死计数器（P28 审阅同类问题）。
        assert!(agg.exec_enter_shot_window > 0,
            "「到射程直接进窗口」的执行绑定从未生效（计数 0——该分支不可达或未接线）");
        // 3. 起脚距离三桶都应有进入样本（「Shot 由几何涌现，不是桶配额」的前提是各位置都会到射程）。
        for b in 0..3 {
            assert!(agg.shot_window_entries_by_bucket[b] > 0,
                "起脚距离桶 {} 从未进入窗口（窗口未覆盖该位置）", b);
        }
        // 4. 窗口提交是射门的唯一生产者：两处计数应一致。
        assert_eq!(bound_shots, agg.shot_window_commits, "射门数 ≠ 窗口提交数（存在绕过窗口的射门）");
    }

    // ==== P32（#36）：开放比赛拦截概率自洽硬门 ====
    //
    // 把 issue #36 的「detector 逐事件假阳性」换成**引擎侧分布级自洽**：记账点
    // `OpportunityTally::note_interception_roll` 精确覆盖「进入开放比赛拦截 roll 的 pass」，
    // 断言实际拦截数落在预期（整数 roll 量化）的统计区间内。原有逐事件 detector 已删（P2）。

    /// 95% 置信区间半宽（Poisson-binomial 的正态近似），**单位 = 拦截次数**。
    ///
    /// 每个样本是独立的伯努利试验，但**概率逐样本不同**（p_i = ceil(interception_p_i)/100，
    /// 取值 8/100、5/100、2/100、15/100、…），故实际分布是 Poisson-binomial 而非二项。
    ///
    /// 方差用的是**保守上界** `E·(1−p̄)`（E = 期望拦截次数 Σp_i，p̄ = E/n 为平均概率）：
    /// 精确方差是 `Σ p_i(1−p_i) = E − Σp_i²`，由 Cauchy–Schwarz `Σp_i² ≥ E²/n` 得
    /// `Σ p_i(1−p_i) ≤ E(1−p̄)`。二者**仅当所有 p_i 相等时取等**，否则本式偏大 ⇒ 区间偏宽
    /// ⇒ 只会「漏杀」不会「误杀」（保守方向）。本 change 的 p 分布下偏差极小（贴防桶实测
    /// 精确 1961 vs 上界 1977，约 0.8%）。
    ///
    /// 样本足够（每桶 N 数百~上万）时正态近似可靠；`insufficient_sample` 的桶不参与断言
    /// （见 `assert_interception_self_consistent`），避免了小样本区近似失真的区间。
    ///
    /// 入参 `expected` 是**roll 宽度单位**（Σ ceil(interception_p)），入参 `samples` 是样本数。
    fn poisson_binomial_ci95_halfwidth(expected: u64, samples: u64) -> f64 {
        if samples == 0 {
            return 0.0;
        }
        let expected_count = expected as f64 / 100.0; // Σceil(p) / 100 = 期望拦截次数
        let p_bar = expected_count / samples as f64;
        let variance = expected_count * (1.0 - p_bar); // 保守上界，见上
        1.96 * variance.max(0.0).sqrt()
    }

    /// 每桶最小样本量：低于此不判定（记 insufficient_sample，不失败）。取 200 与 grill Q9 的
    /// N≥200 口径一致。
    const P32_MIN_BUCKET_SAMPLES: u64 = 200;

    /// 断言「实际拦截次数落在期望拦截次数的 95% 区间内」；样本不足时**显式记 `insufficient_sample`**
    /// 且不失败（spec 的「逐桶自洽」scenario 要求「记 insufficient_sample 而非失败」——此处用
    /// 返回值承载该状态：`Err("insufficient_sample")` 由调用方 eprintln 落盘到测试输出，
    /// 使「样本不足」不是静默跳过而是可观测事实）。
    ///
    /// 期望拦截次数 = Σceil(interception_p)/100 = `expected/100`；实际拦截次数 = `actual`。
    /// 两边都以**拦截次数**为单位比较（换算只此一处，避免前次的 100× 量纲错）。
    fn assert_interception_self_consistent(
        label: &str,
        samples: u64,
        expected: u64,
        actual: u64,
    ) -> Result<(), &'static str> {
        if samples < P32_MIN_BUCKET_SAMPLES {
            return Err("insufficient_sample");
        }
        let expected_count = expected as f64 / 100.0;
        let half = poisson_binomial_ci95_halfwidth(expected, samples);
        let lo = expected_count - half;
        let hi = expected_count + half;
        assert!(
            (actual as f64) >= lo && (actual as f64) <= hi,
            "{}：实际拦截 {} 次落在期望 [{:.1}, {:.1}]（期望 {:.2} 次，样本 {}）的 95% 区间外——\
             拦截概率接线/RNG 漂移，或记账的期望量化口径错（应为 ceil(interception_p) 累加）",
            label, actual, lo, hi, expected_count, samples
        );
        Ok(())
    }

    /// P32（P1 Phase 0 / 2.2 重写）：**构造**拦截概率场景 + 接线守卫。
    ///
    /// 旧夹具聚合 400 场全量样本做二项自洽。判据本身是恒等式，但「抽签波动」曾让远距桶落出
    /// 95% CI，只能靠**加倍样本**（200→400）复绿——RNG 流一改就可能重演，且成本高。现拆两层：
    ///   1) 确定性恒等（`p32_interception_roll_contract_constructed`）：完整枚举
    ///      `fail_roll 0..99`，走生产记账 `note_interception_roll`，断言期望 = Σceil(p)、
    ///      实现率 = ceil(p)/100——条件恒等，与样本量/seed 无关；LONG / VERY_LONG 加成
    ///      各档的精确宽度也在这里钉死（不再靠分层样本均值）。
    ///   2) 接线守卫（本测试，8 seed 小样本）：记账点与三桶字段必须被真实命中；自洽只在
    ///      样本 ≥ `P32_MIN_BUCKET_SAMPLES` 时断言，样本不足时必须显式返回
    ///      `insufficient_sample`（不静默绿）。
    #[test]
    fn p32_interception_roll_contract_constructed() {
        // 场景矩阵：3 个落点距离档 × 3 个传球长度层。fwd=1.0 = 加成全额（方向缩放上界）。
        // 期望宽度由生产常量算出（7.5/4.5/2.0 的 ceil + LONG 7 / VERY_LONG 8）。
        let cases = [
            (INTERCEPT_D_TIGHT_M, LONG_PASS_M, 8u64),               // 7.5
            (INTERCEPT_D_TIGHT_M, LONG_PASS_M + 1.0, 15),           // 7.5 + 7
            (INTERCEPT_D_TIGHT_M, VERY_LONG_PASS_M + 1.0, 23),      // 7.5 + 7 + 8
            (INTERCEPT_D_MID_M, LONG_PASS_M, 5),                    // 4.5
            (INTERCEPT_D_MID_M, LONG_PASS_M + 1.0, 12),             // 4.5 + 7
            (INTERCEPT_D_MID_M, VERY_LONG_PASS_M + 1.0, 20),        // 4.5 + 7 + 8
            (INTERCEPT_D_MID_M + 1.0, LONG_PASS_M, 2),              // 2.0
            (INTERCEPT_D_MID_M + 1.0, LONG_PASS_M + 1.0, 9),        // 2.0 + 7
            (INTERCEPT_D_MID_M + 1.0, VERY_LONG_PASS_M + 1.0, 17),  // 2.0 + 7 + 8
        ];
        for (d, meters, want_w) in cases {
            let p = open_play_interception_p_dir(d, meters, 1.0);
            let width = interception_roll_width(p);
            assert_eq!(
                width, want_w,
                "d={}m meters={}m：ceil(p) 期望宽度应为 {}（实 {}，p={:.1}）",
                d, meters, want_w, width, p
            );
            let mut t = OpportunityTally::default();
            for roll in 0..100u64 {
                t.note_interception_roll(d, meters, p, roll);
            }
            let b = interception_distance_bucket(d);
            assert_eq!(t.intercept_roll_samples, 100, "每格应记 100 个 roll 样本");
            assert_eq!(t.intercept_bucket_samples[b], 100, "样本应记到正确的距离桶 {}", b);
            // 完整 roll 域 ⇒ 期望与实现都是确定量（不是抽样估计）。
            assert_eq!(t.intercept_roll_expected, want_w * 100, "期望拦截数应为 Σceil(p)");
            assert_eq!(t.intercept_bucket_expected[b], want_w * 100);
            assert_eq!(t.intercept_roll_actual, want_w, "枚举 0..99 时命中数应恰为 ceil(p)");
            assert_eq!(t.intercept_bucket_actual[b], want_w);
            // 分层判据：long = meters > 22；very_long = meters > 35（very ⊆ long）。
            let is_long = meters > LONG_PASS_M;
            let is_very = meters > VERY_LONG_PASS_M;
            assert_eq!(t.intercept_long_samples, if is_long { 100 } else { 0 });
            assert_eq!(t.intercept_very_long_samples, if is_very { 100 } else { 0 });
            assert!(
                t.intercept_very_long_actual <= t.intercept_long_actual,
                "very-long 必须是 long 的子集"
            );
            // 条件自洽：把同一比例放大到充足样本量后，actual 与期望同率 ⇒ 必须 Ok。
            let n = P32_MIN_BUCKET_SAMPLES * 10;
            assert!(
                assert_interception_self_consistent(
                    "构造", n, want_w * n, want_w * n / 100
                )
                .is_ok(),
                "d={}m meters={}m：与期望同率的实现率应落在 95% CI 内",
                d, meters
            );
            assert_eq!(
                assert_interception_self_consistent("构造", P32_MIN_BUCKET_SAMPLES - 1, want_w, 0),
                Err("insufficient_sample"),
                "样本不足必须显式返回 insufficient_sample（不得静默通过）"
            );
        }
    }

    /// P32 决策分支 ↔ 记账一致性（P0B-M3 补强）：直接调用生产决策路径
    /// `emit_pass_highlight_inner`（`allow_out=false` 绕过出界通道），用**同一次传球**的
    /// 记账结果核对事件分支：`intercept_roll_actual == 1` ⇔ `pass.result == "intercepted"`。
    ///
    /// 为什么必须有这一条：`note_interception_roll` 的恒等/自洽只能证明**记账器**对，
    /// 不能发现「记账对了、但实际拦截分支断开（恒假/恒真）」——那是两处独立接线。
    /// 这里让每个 seed 都产一次真实传球，64 seed 同时覆盖命中与未命中。
    #[test]
    fn p32_interception_branch_matches_bookkeeping() {
        let mut hits = 0u32;
        let mut misses = 0u32;
        for seed in 1..=64u64 {
            let lineup = default_lineup();
            let mut st = MatchState::new(&lineup);
            st.possession = 0;
            st.carrier = 9;
            st.pos[9] = (0.50, 0.50);
            st.pos[10] = (0.60, 0.50); // 接球者
            for id in 11..=20usize {
                st.pos[id] = (0.60, 0.55); // 落点附近有防守者 → 贴防档（p=7.5）
            }
            st.ball_pos = st.pos[9];
            let mut rng = SeededRng::new(seed);
            let mut events = Vec::new();
            emit_pass_highlight_inner(
                &mut st,
                &mut rng,
                &mut events,
                1.0,
                false,
                Some(10),
                &mut observation::BehaviorObservationRecorder::disabled(),
            );
            let tally = st.opportunity_tally;
            assert_eq!(
                tally.intercept_roll_samples, 1,
                "seed {}：每次开放比赛传球应恰记 1 个拦截 roll 样本（实 {}）",
                seed, tally.intercept_roll_samples
            );
            let pass = events
                .iter()
                .find(|e| e.type_ == EventType::Pass)
                .unwrap_or_else(|| panic!("seed {}：应产出一条 pass 事件", seed));
            let intercepted = pass.result.as_deref() == Some("intercepted");
            assert_eq!(
                intercepted,
                tally.intercept_roll_actual == 1,
                "seed {}：事件分支（intercepted={}）与记账（actual={}）不一致——\
                 拦截分支与记账接线错位（记账对但分支断开/反接）",
                seed,
                intercepted,
                tally.intercept_roll_actual
            );
            if intercepted { hits += 1 } else { misses += 1 }
        }
        assert!(
            hits > 0 && misses > 0,
            "64 seed 应同时覆盖命中/未命中，实得 hits={} misses={}——覆盖不足则变异会漏网",
            hits, misses
        );
    }

    /// P32 接线守卫（多 seed 小样本）：真实比赛的记账点必须被命中，桶/分层字段必须活着，
    /// 统计自洽只在样本充足时判（不足走 `insufficient_sample`，不静默绿）。
    ///
    /// **S5a 行为窗口（2026-12-06，owner 裁决）**：S5a 改写事件顺序后 8-seed 合计
    /// 实际拦截 **309** 次，期望 270.78、95% CI [239.9, 301.7]（z≈2.4）。定向诊断见
    /// `notes/c1a-implementation-plan.md` §S5a 审阅修订：偏差 +38.2 分散在 8 seed，
    /// 全部落在贴防桶（1961 vs 精确期望 1961.9，CI 内为中距/远距桶），期望概率与桶边界
    /// 未变 ⇒ 是确定性 RNG 尾事件，不是接线/桶偏移。按 owner 裁决保留判据与桶边界，
    /// 本测试暂不默认跑；**S8b 用 C1a 最终流重采样/重锚**后恢复。
    #[test]
    #[ignore = "S5a RNG 尾事件：309 vs 期望 270.78、CI 上界 301.7（z≈2.4）；S8b 重采样/重锚"]
    fn p32_interception_self_consistency() {
        let mut samples = [0u64; 3];
        let mut expected = [0u64; 3];
        let mut actual = [0u64; 3];
        let mut total_samples = 0u64;
        let mut total_expected = 0u64;
        let mut total_actual = 0u64;
        let mut long_samples = 0u64;
        let mut long_actual = 0u64;
        let mut very_long_samples = 0u64;
        let mut very_long_actual = 0u64;
        for seed in 1..=8u64 {
            let (st, _events) = run_match(seed, 5400.0);
            let t = st.opportunity_tally;
            for b in 0..3 {
                samples[b] += t.intercept_bucket_samples[b];
                expected[b] += t.intercept_bucket_expected[b];
                actual[b] += t.intercept_bucket_actual[b];
            }
            total_samples += t.intercept_roll_samples;
            total_expected += t.intercept_roll_expected;
            total_actual += t.intercept_roll_actual;
            long_samples += t.intercept_long_samples;
            long_actual += t.intercept_long_actual;
            very_long_samples += t.intercept_very_long_samples;
            very_long_actual += t.intercept_very_long_actual;
        }

        // 1. 接线：记账点必须真实命中；三桶都要有样本（否则桶边界/判定边界漂移）。
        assert!(total_samples > 0, "拦截 roll 记账样本为 0——记账点未接线（#36 硬门空跑）");
        assert!(total_actual > 0, "拦截 roll 实际命中为 0——拦截分支不可达或未记账");
        for (b, name) in [(0usize, "贴防(≤6m)"), (1, "中距(6-12m)"), (2, "远距(>12m)")] {
            assert!(samples[b] > 0, "{}桶 记账样本为 0——桶边界与判定边界漂移？", name);
        }
        // 记账恒等式：分桶样本/预期之和 == 总数（防「只记总数不记桶」的漏记）。
        assert_eq!(
            samples[0] + samples[1] + samples[2], total_samples,
            "分桶样本之和({}) ≠ 拦截 roll 总数({})——分桶漏记",
            samples[0] + samples[1] + samples[2], total_samples
        );
        assert_eq!(
            expected[0] + expected[1] + expected[2], total_expected,
            "分桶预期之和 ≠ 总预期——分桶量化口径不一致"
        );
        // 2. 条件自洽：样本 ≥ 下限必须 Ok；不足必须显式 insufficient_sample（不静默绿）。
        let mut checked_any = false;
        for (name, s, e, a) in [
            ("全局", total_samples, total_expected, total_actual),
            ("贴防(≤6m)", samples[0], expected[0], actual[0]),
            ("中距(6-12m)", samples[1], expected[1], actual[1]),
            ("远距(>12m)", samples[2], expected[2], actual[2]),
        ] {
            match assert_interception_self_consistent(name, s, e, a) {
                Ok(()) => {
                    assert!(
                        s >= P32_MIN_BUCKET_SAMPLES,
                        "{}：样本 {} 低于下限却返回 Ok（口径不一致）", name, s
                    );
                    checked_any = true;
                }
                Err("insufficient_sample") => {
                    assert!(
                        s < P32_MIN_BUCKET_SAMPLES,
                        "{}：样本 {} 已充足却报 insufficient_sample（静默降级）", name, s
                    );
                }
                Err(other) => panic!("{}：意外错误 {:?}", name, other),
            }
        }
        assert!(checked_any, "8 seed 里至少全局/主桶应达到样本下限并完成自洽检查");
        // 3. 分层字段活性（精确宽度由构造用例钉死；这里只守嵌套/上界，不依赖稀有样本数）。
        assert!(long_samples > 0, "8 场里长传(>22m)样本为 0——长传分层未接线或场景失效");
        assert!(long_actual <= long_samples, "长传层 actual({}) 超过长传样本数({})——记账串层", long_actual, long_samples);
        assert!(very_long_samples <= long_samples, "very-long 样本({}) 不是 long 样本({}) 的子集", very_long_samples, long_samples);
        assert!(very_long_actual <= long_actual, "超长层 actual({}) > 长传层 actual({})——very-long 不是 long 的子集", very_long_actual, long_actual);
    }

    /// P32：整数 roll 量化的纯函数钉死（不依赖模拟样本）——`ceil` 语义在全部档位 + cap 边界
    /// 上的取值，含「7.5→8、4.5→5、2.0→2、cap 60.0→60」这一组设计点名的期望。
    #[test]
    fn p32_interception_roll_width_quantizes_by_ceil() {
        assert_eq!(interception_roll_width(INTERCEPT_P_TIGHT), 8, "贴防 7.5 → 8（命中 fail_roll 0..7）");
        assert_eq!(interception_roll_width(INTERCEPT_P_MID), 5, "中距 4.5 → 5");
        assert_eq!(interception_roll_width(INTERCEPT_P_FAR), 2, "远距 2.0 → 2");
        // 档位边界（与 open_play_interception_p 的分档常量同源）：
        // ≤6m 贴防 + 长传 7 + 超长 8 = 22.5 → 23；恰等于边界仍属内档。
        assert_eq!(open_play_interception_p(INTERCEPT_D_TIGHT_M, LONG_PASS_M), INTERCEPT_P_TIGHT,
            "落点距离恰等于贴防边界仍属贴防档");
        assert_eq!(open_play_interception_p(INTERCEPT_D_MID_M, LONG_PASS_M), INTERCEPT_P_MID,
            "落点距离恰等于中距边界仍属中距档");
        assert_eq!(open_play_interception_p(INTERCEPT_D_TIGHT_M + 0.1, LONG_PASS_M), INTERCEPT_P_MID,
            "刚过贴防边界 → 中距档");
        // 长传加成：> 22m 加 7、> 35m 再加 8（判据是严格 >，恰等于不加）。
        assert_eq!(open_play_interception_p(INTERCEPT_D_TIGHT_M, LONG_PASS_M + 0.1),
            INTERCEPT_P_TIGHT + LONG_PASS_INTERCEPT_BONUS, ">22m 加长传档");
        assert_eq!(open_play_interception_p(INTERCEPT_D_TIGHT_M, VERY_LONG_PASS_M + 0.1),
            INTERCEPT_P_TIGHT + LONG_PASS_INTERCEPT_BONUS + VERY_LONG_PASS_INTERCEPT_BONUS,
            ">35m 叠超长档");
        // cap 边界（**构造**使之触顶）：本场景 base(7.5)+长传 7+超长 8 = 22.5 < 60，故真实
        // 开放比赛传球够不到 cap——cap 是**防御性封顶**，不是可标定档位。用合成概率输入直接
        // 钉 `ceil` 语义与 cap 语义：`min(60)` 之上必然记 60（无浮点漂移）。
        assert_eq!(interception_roll_width(INTERCEPT_P_CAP), 60, "cap 60.0 → 60（整数 roll 量化）");
        assert_eq!(interception_roll_width(60.0_f64.min(INTERCEPT_P_CAP)), 60, "恰好 60 → 60");
        assert_eq!(interception_roll_width(59.999), 60, "59.999 向上取整仍为 60（不丢 roll 值）");
        // cap 的语义由 `.min(INTERCEPT_P_CAP)` 保证：把超过 cap 的合成输入喂进 min 后必为 60。
        assert_eq!((100.0_f64).min(INTERCEPT_P_CAP), INTERCEPT_P_CAP, "超过 cap 的输入被钳到 60");
        // 贴防 + 超长传的真实封顶档是 22.5（不是 60）——钉住这个真实值，防止有人误以为
        // 「贴防 + 长传会触顶」而把 cap 当可标定档（issue #36 的 60.0 cap 表述指防御性上限）。
        assert_eq!(open_play_interception_p(INTERCEPT_D_TIGHT_M, VERY_LONG_PASS_M + 0.1), 22.5,
            "真实可达的最高档 = 贴防 7.5 + 长传 7 + 超长 8 = 22.5");
    }

    /// 跑一场比赛（与 `simulate` 同构：tick 循环 + 终场前高亮排空），返回状态与事件流。
    pub(crate) fn run_match(seed: u64, dur: f64) -> (MatchState, Vec<Event>) {
        let lineup = default_lineup();
        let mut rng = SeededRng::new(seed);
        let mut events = Vec::new();
        let mut st = MatchState::new(&lineup);
        let mut t = DECISION_DT;
        while t < dur {
            tick(&mut st, &mut rng, &mut events, t, &mut observation::BehaviorObservationRecorder::disabled());
            t += DECISION_DT;
        }
        while st.highlight.is_some() {
            finalize_highlight(&mut st, &mut rng, &mut events, dur, &mut observation::BehaviorObservationRecorder::disabled());
            // S3a：finalize 只写 pending_beat，测试排空需与生产排空一样 flush。
            emit_segment(&mut st, &mut events, dur, None);
        }
        (st, events)
    }

    /// 从事件流里数出与「执行绑定」一一对应的事件（生产者唯一）：
    /// - `shot`（detail 非 "header"）：唯一生产者 `emit_shot_highlight`（头球走 emit_header_shot，带 detail=header）
    /// - `tackle`：唯一生产者 `emit_tackle_highlight_impl`
    /// - 出界 pass（P31：`result=out` 且带 `lead`）：唯一生产者 = `emit_pass_highlight_inner` 的
    ///   落点误差分支，按 detail 分「底线侧」（out_goal_line）/「边线侧」（out_sideline）。
    ///   注：`detial=out_*` 且**无** lead 的形态（头球解围出界，`PassOutSource::Clearance`）
    ///   不在此计数内——它不是落点误差的产物，其重开在 finalize 里按 `out_restart_for` 落地。
    fn count_bound_events(events: &[Event]) -> [u64; 4] {
        let mut shot = 0;
        let mut tackle = 0;
        let mut out_corner = 0;
        let mut out_throw_in = 0;
        for e in events {
            match e.type_ {
                EventType::Shot if e.detail.is_none() => shot += 1,
                EventType::Tackle => tackle += 1,
                EventType::Pass
                    if e.result.as_deref() == Some("out") && e.lead.is_some() =>
                {
                    match e.detail.as_deref() {
                        Some("out_goal_line") => out_corner += 1,
                        Some("out_sideline") => out_throw_in += 1,
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        [shot, tackle, out_corner, out_throw_in]
    }

    /// 防空转守卫（P27 model_version 教训的机器门）：跑满多场比赛，断言
    /// 1. 新模块的每个触发 / 候选 / 结算分支都被真实命中（tally 各桶 > 0）；
    /// 2. **执行绑定计数与事件流中对应事件数逐条相等**——计数只在统一执行层记账，
    ///    若把 fallback 执行路径换回旧 `roll_highlight`（绕过新模块），计数恒为 0 而事件照产 → 红。
    #[test]
    fn p28_action_opportunity_is_live() {
        let mut agg = OpportunityTally::default();
        let mut bound = [0u64; 4];
        let seeds = 1..=20u64;
        for seed in seeds {
            let (st, events) = tests::run_match(seed, 5400.0);
            let t = st.opportunity_tally;
            // 逐场先守「计数 vs 事件流」
            let b = count_bound_events(&events);
            assert_eq!(t.exec_shoot, b[0], "seed {}: 射门执行绑定计数与 shot 事件数不符", seed);
            assert_eq!(t.exec_tackle, b[1], "seed {}: 抢断执行绑定计数与 tackle 事件数不符", seed);
            assert_eq!(t.exec_pass_out_corner, b[2], "seed {}: 角球出界执行绑定计数与事件数不符", seed);
            assert_eq!(t.exec_pass_out_throw_in, b[3], "seed {}: 界外球执行绑定计数与事件数不符", seed);
            assert_eq!(t.shots_unattributed, 0, "seed {}: 有射门绕过了模块归因", seed);
            agg.natural_deadline += t.natural_deadline;
            agg.natural_deadline_due += t.natural_deadline_due;
            agg.invalidated += t.invalidated;
            agg.invalidated_foul += t.invalidated_foul;
            agg.invalidated_play_broken += t.invalidated_play_broken;
            agg.opportunity_leaks += t.opportunity_leaks;
            agg.carrier_pass += t.carrier_pass;
            agg.carrier_shoot += t.carrier_shoot;
            agg.defensive_tackle += t.defensive_tackle;
            agg.defensive_foul += t.defensive_foul;
            agg.defensive_contain += t.defensive_contain;
            agg.defensive_jockey += t.defensive_jockey;
            agg.defensive_none += t.defensive_none;
            agg.res_carrier_shoot += t.res_carrier_shoot;
            agg.res_carrier_pass += t.res_carrier_pass;
            agg.res_interrupted_tackle += t.res_interrupted_tackle;
            agg.res_interrupted_foul += t.res_interrupted_foul;
            agg.res_containment += t.res_containment;
            agg.res_jockey += t.res_jockey;
            agg.res_no_action += t.res_no_action;
            agg.plans_executed += t.plans_executed;
            agg.exec_tackle += t.exec_tackle;
            agg.exec_foul += t.exec_foul;
            agg.pressure_state_sets += t.pressure_state_sets;
            agg.shot_window_fouls += t.shot_window_fouls;
            agg.exec_shoot += t.exec_shoot;
            agg.exec_pass += t.exec_pass;
            agg.exec_forward_pass += t.exec_forward_pass;
            agg.exec_drive_then_shoot += t.exec_drive_then_shoot;
            agg.exec_pass_out_corner += t.exec_pass_out_corner;
            agg.exec_pass_out_throw_in += t.exec_pass_out_throw_in;
            agg.exec_continue += t.exec_continue;
            agg.shots_unattributed += t.shots_unattributed;
            for i in 0..4 {
                bound[i] += b[i];
            }
        }

        // 1. 触发源全覆盖
        assert!(agg.natural_deadline > 0, "自然 deadline 从未开启");
        // 2. D1 生命周期：deadline 真正到期被评估 + 失效路径覆盖
        assert!(agg.natural_deadline_due > 0, "自然 deadline 从未真正到期");
        assert!(agg.invalidated > 0, "机会从未失效");
        assert!(agg.invalidated_foul > 0, "犯规失效未覆盖");
        assert!(agg.invalidated_play_broken > 0, "持球段打断失效未覆盖");
        // D1 不漏：死球/重开/球权改变时都不应存在跨越持球段的存活机会
        assert_eq!(
            agg.opportunity_leaks, 0,
            "存在跨越持球段边界的存活机会（D1 失效契约被违反）"
        );
        // 3. 持球候选动作全覆盖（Dribble 来自 fallback 的被逼抢情境）
        assert!(agg.carrier_shoot > 0, "候选动作 Shoot 从未产生");
        assert!(agg.carrier_pass > 0, "候选动作 Pass 从未产生");
        // 4. 防守候选动作与结算分支（含无事件防守两类）
        assert!(agg.defensive_tackle > 0, "防守候选 Tackle 从未产生");
        assert!(agg.defensive_foul > 0, "防守候选 Foul 从未产生");
        assert!(agg.defensive_contain > 0, "防守候选 Contain 从未产生");
        assert!(agg.defensive_jockey > 0, "防守候选 Jockey 从未产生");
        // 「无防守动作」是占优桶（自然 deadline 多数 tick 无贴身防守者），必须真实命中；
        // 它与三个防守动作桶共同构成全分区，故取「四桶之和 = 全部评估次数」作覆盖口径。
        assert!(agg.defensive_none > 0, "防守候选 None 从未产生");
        assert!(agg.res_carrier_shoot > 0, "持球终结（射门）结算未覆盖");
        assert!(agg.res_carrier_pass > 0, "持球普通（传球）结算未覆盖");
        assert!(agg.res_interrupted_tackle > 0, "抢断中断结算从未发生");
        assert!(agg.res_interrupted_foul > 0, "犯规中断结算从未发生");
        // P31：无事件防守结算的**可达性口径**——两个动作的距离带与 carrier 决策的交互：
        //   - contain（中距带 4-12m 峰 9m）：与 carrier「带球档未承诺」的区间（dist > 8m）**相交**，
        //     故结算可达（实测 20 场 ~3276 次）。这是 D5 压力状态的承重路径。
        //   - jockey（贴身带 3-6.5m）：其胜出区间**完全落在** carrier「被逼抢 → 出球」的区间
        //     （dist ≤ `OPEN_PLAY_PASS_PRESSURE_M`=8m）内 → carrier 已承诺传球，按 D3 结算优先级
        //     压过无事件防守。故 `DefensiveJockey` 结算在当前 carrier 决策下**结构性不可达**。
        //     这是两个各自自洽的设计（防守打分距离带 × carrier 接触威胁阈值）交互后的**推论**，
        //     不是遗漏；断言其恰为 0，一旦将来可达（改了阈值/距离带）立即红，促使人**有意**更新。
        assert!(
            agg.res_containment > 0,
            "contain 结算不可达（{}）——D5 压力状态机制失效",
            agg.res_containment
        );
        // p143r-v4：`OPEN_PLAY_PASS_PRESSURE_M` 8→4 → carrier 只在 ≤4m 才「被逼抢出球」，而
        // jockey 的胜出带（3–6.5m）大部分落在 4m 之外 → jockey 结算**从结构性不可达变为可达**
        // （正是上方注释预设的触发条件：改了阈值就有意更新本断言）。这是改进而非回归：
        // D5「contain/jockey 只调压力状态」的两条腿现在都真实命中。
        assert!(
            agg.res_jockey > 0,
            "jockey 结算不可达（{}）——OPEN_PLAY_PASS_PRESSURE_M 收到 4m 后 jockey 应可达（D5 两腿都活）",
            agg.res_jockey
        );
        // 5. 执行绑定：计数 > 0（换回旧路径 → 归零 → 红）
        assert!(agg.exec_shoot > 0, "射门执行绑定从未生效（模块可能被绕过）");
        assert!(agg.exec_tackle > 0, "抢断执行绑定从未生效");
        // P30（D4）：犯规的执行绑定——犯规并入竞争后由执行层产事件，与事件流 foul 数绑死。
        assert!(agg.exec_foul > 0, "犯规执行绑定从未生效（犯规并入竞争后未接线？）");
        // P30（D5）：contain/jockey 只调状态的落点——必须真实命中（非空转）。
        assert!(agg.pressure_state_sets > 0, "contain/jockey 从未设置压力状态（D5 未接线）");
        assert!(agg.exec_pass > 0 && agg.exec_continue > 0);
        assert!(agg.exec_forward_pass > 0, "远段向前推进执行绑定未覆盖");
        assert!(agg.exec_drive_then_shoot > 0, "带球推进射门执行绑定未覆盖");
        assert!(agg.exec_pass_out_corner > 0 && agg.exec_pass_out_throw_in > 0);
        // 6. 聚合口径的绑定必须与聚合事件数一致（跨 20 场累计，防逐场巧合）
        assert_eq!(agg.exec_shoot, bound[0], "聚合射门绑定计数 ≠ 事件流 shot 数");
        assert_eq!(agg.exec_tackle, bound[1], "聚合抢断绑定计数 ≠ 事件流 tackle 数");
        assert_eq!(agg.exec_pass_out_corner, bound[2], "聚合角球出界绑定计数 ≠ 事件数");
        assert_eq!(agg.exec_pass_out_throw_in, bound[3], "聚合界外球出界绑定计数 ≠ 事件数");
        assert_eq!(agg.shots_unattributed, 0, "存在未经模块发起即落地的射门");
        // 7. P30（D2 全分区）：每次「评估并执行」恰落地**一个**结算。触发源与结算桶一一对应：
        //    - 自然 deadline 到期 / fallback / 持球超时：各执行一次 plan → 各记一个 res_*；
        //    - 起脚窗口：只有提交射门 / 抢断 / 犯规三种结算走 `execute_action_resolution`
        //      （各记一个 res_*）；「等待 / 转」两态直接 emit beat、不经执行层 → 不记 res_*。
        //    故：全部 res_* 之和 == 自然到期 + fallback + 持球超时 + 窗口三种终局计数。
        //    任一结算未记账、或某触发源绕过模块直接产事件 → 该等式立刻不等。
        //    2A 时这条等式是「自然 deadline 恒为无事件类」的特例；2C 后自然 deadline 可选
        //    抢断/犯规，故改为**全局**分区（跨全部触发源）。
        let total_res = agg.res_carrier_shoot + agg.res_carrier_pass
            + agg.res_interrupted_tackle + agg.res_interrupted_foul
            + agg.res_containment + agg.res_jockey + agg.res_no_action;
        assert_eq!(
            total_res, agg.plans_executed,
            "结算桶计数之和({}) 应等于执行层实际执行的机会数({})——有结算未记账或绕过模块",
            total_res, agg.plans_executed
        );
        // 继续带球（未承诺行动）+ 无事件防守的结算**必须可达**：P30（D5）的
        // `pressure_state_sets` 依赖无事件防守结算真实发生（射门 hazard 的
        // `defensive_pressure` 因子输入）。若 carrier 在带球档承诺了持球动作，结算优先级会把
        // contain/jockey 全部压掉 → 本断言红。两个动作各自的距离带不同（contain 中距 ~7-12m /
        // jockey 贴身 ~3.5-6m），真实机会点的距离分布决定孰多孰少——只要求**至少一类**可达，
        // 且 `pressure_state_sets` 与之一致（下面第 5 组已断言其 > 0）。
        assert!(
            agg.res_containment > 0 || agg.res_jockey > 0,
            "无事件防守结算不可达（contain={} jockey={}）——carrier 带球档不应承诺持球动作",
            agg.res_containment, agg.res_jockey
        );
    }

    // ==== P31 删槽位 + 出界涌现 + liveness guard（#25 阶段 3）====

    /// P1 删槽位层：槽位时代的符号在**生产代码**里必须全部不存在。
    /// 这是「删干净、无残留隐性配额」的机器守卫——只扫 `#[cfg(test)]` 之前的源段，
    /// 因为测试自己会引用这些名字（负向断言）。扫描前先反证定位正确（必存在的符号）。
    #[test]
    fn p31_slot_layer_is_gone() {
        let src = include_str!("lib.rs");
        let prod = src.split("#[cfg(test)]").next().expect("源文件应有测试段");
        assert!(prod.contains("fn tick("), "源扫描定位错误（生产段里找不到 fn tick）");
        for sym in [
            "HIGHLIGHTS_PER_MATCH",
            "SLOT_HOLD_MIN_TICKS",
            "SLOT_AVG_EVENT_TICKS",
            "slot_hold_max",
            "slot_clock",
            "slot_interval",
            "roll_fallback_situation",
            "FallbackSituation",
            "FallbackDeadline",
            "SlotFallback",
            "emit_pass_out_play_slot",
            "CornerDirect",
            "PASS_BREAK_TICKS",
        ] {
            assert!(
                !prod.contains(sym),
                "槽位层符号 `{}` 仍在生产代码里（删干净失败：隐性配额残留）",
                sym
            );
        }
    }

    /// P1：删槽位后，开放比赛不得存在任何「固定评估节拍」——`deadline` 只由几何量决定。
    /// 结构性断言：跑满一场，`deadline` 的取值集合应覆盖多个不同值（几何驱动的证据），
    /// 而不是恒定槽位间距。
    #[test]
    fn p31_no_fixed_evaluation_beat() {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        let mut rng = SeededRng::new(3);
        let mut events = Vec::new();
        let mut t = DECISION_DT;
        while t < 5400.0 {
            tick(&mut st, &mut rng, &mut events, t, &mut observation::BehaviorObservationRecorder::disabled());
            t += DECISION_DT;
        }
        let tally = st.opportunity_tally;
        assert!(tally.natural_deadline > 0, "自然 deadline 从未开启");
        assert!(
            tally.deadline_max > tally.deadline_min,
            "全场比赛 deadline 恒为 {}（无几何驱动，疑似固定节拍）",
            tally.deadline_min
        );
    }

    // ---- P2 出界涌现（落点误差）----

    /// P2：落点误差方向——传球风险越高、传球越长，raw 落点偏离越大（纯函数、零状态）。
    /// 对照组：同一 RNG 种子上只改 `pass_risk`。
    #[test]
    fn p31_landing_error_grows_with_risk_and_length() {
        let from = (0.5, 0.5);
        let intended = (0.6, 0.5);
        let dev = |risk: f64, meters_seed: u64| -> f64 {
            let mut rng = SeededRng::new(7);
            let l = sample_pass_landing(from, intended, risk, &mut rng);
            let _ = meters_seed;
            dist_norm(l.raw, intended)
        };
        // 风险越高偏离越大（三角形分布同 seed → 同一单位偏离，只看 sigma 差异）
        assert!(dev(0.0, 0) < dev(1.0, 0), "高风险的落点偏离应大于低风险");
        // 长传偏离大于短传（误差按传球距离比例缩放）
        let mut rng = SeededRng::new(7);
        let short = sample_pass_landing(from, (0.52, 0.5), 0.3, &mut rng);
        let mut rng = SeededRng::new(7);
        let long = sample_pass_landing(from, (0.90, 0.5), 0.3, &mut rng);
        assert!(
            dist_norm(long.raw, (0.90, 0.5)) > dist_norm(short.raw, (0.52, 0.5)),
            "长传的落点偏离应大于短传"
        );
    }

    /// P2：raw 越界判定 + 投影（`projected` 恒在 [0,1]²，`raw` 保留真实越界值）。
    #[test]
    fn p31_landing_out_side_classification() {
        // 目标点故意贴近边界 + 大风险 → 必然越界。三个方向分别钉死。
        let mut seen_goal_line = 0;
        let mut seen_sideline = 0;
        let mut seen_in = 0;
        for seed in 1..=200u64 {
            let mut rng = SeededRng::new(seed);
            // x 方向：目标已贴右底线
            let l = sample_pass_landing((0.8, 0.5), (0.998, 0.5), 1.0, &mut rng);
            if let Some(s) = l.out_side {
                assert_eq!(s, OutSide::GoalLine, "x 越界应判 goal_line");
                assert!(l.raw.0 > 1.0, "goal_line 越界应体现为 raw.x > 1");
                seen_goal_line += 1;
            } else {
                seen_in += 1;
            }
            assert!((0.0..=1.0).contains(&l.projected.0), "projected.x 应钳回场内");
            assert!((0.0..=1.0).contains(&l.projected.1), "projected.y 应钳回场内");

            let mut rng = SeededRng::new(seed);
            // y 方向：目标已贴边线
            let l = sample_pass_landing((0.5, 0.8), (0.5, 0.998), 1.0, &mut rng);
            if let Some(s) = l.out_side {
                assert_eq!(s, OutSide::Sideline, "y 越界应判 sideline");
                seen_sideline += 1;
            }
        }
        assert!(seen_goal_line > 0, "200 seed 里 x 越界从未发生（goal_line 分支不可达）");
        assert!(seen_sideline > 0, "200 seed 里 y 越界从未发生（sideline 分支不可达）");
        assert!(seen_in > 0, "应存在未越界的样本（否则「误差」退化为「必出界」）");
    }

    /// P2：确定性——同 seed 同落点（引擎可复现性的地基）。
    #[test]
    fn p31_landing_is_deterministic() {
        for seed in 1..=20u64 {
            let mut a = SeededRng::new(seed);
            let mut b = SeededRng::new(seed);
            let la = sample_pass_landing((0.3, 0.4), (0.7, 0.6), 0.5, &mut a);
            let lb = sample_pass_landing((0.3, 0.4), (0.7, 0.6), 0.5, &mut b);
            assert_eq!(la.raw, lb.raw, "seed {} 落点不确定", seed);
            assert_eq!(la.projected, lb.projected);
            assert_eq!(la.out_side, lb.out_side);
        }
    }

    /// P2：重开映射——按 `out_side` + 最后触球方（`PassOutSource`）判角球/界外球/门球。
    /// 纯函数级钉死四种组合；发球重开（角球/界外球/任意球/门球）**不允许**走出界误差。
    #[test]
    fn p31_out_restart_mapping() {
        use OutRestart::*;
        use OutSide::*;
        use PassOutSource::*;
        // 普通传球：对方底线 → 门球；己方底线 → 角球；任一边线 → 界外球
        assert_eq!(out_restart_for(NormalPass, GoalLine, false), GoalKick);
        assert_eq!(out_restart_for(NormalPass, GoalLine, true), Corner);
        assert_eq!(out_restart_for(NormalPass, Sideline, false), ThrowIn);
        assert_eq!(out_restart_for(NormalPass, Sideline, true), ThrowIn);
        // 防方解围：自家底线 → 角球；边线 → 界外球
        assert_eq!(out_restart_for(Clearance, GoalLine, true), Corner);
        assert_eq!(out_restart_for(Clearance, Sideline, true), ThrowIn);
    }

    /// P2：出界方向函数的**方向性**——贴对方底线的落点更可能出「对方底线」（→ 门球），
    /// 贴己方底线的落点更可能出「己方底线」（→ 角球），贴边线的更可能出边线。
    #[test]
    fn p31_out_side_direction_is_geometric() {
        let tally = |intended: (f64, f64), home: bool| {
            let (mut goal, mut side, mut own) = (0, 0, 0);
            for seed in 1..=400u64 {
                let mut rng = SeededRng::new(seed);
                match out_side_for_intended(home, intended, &mut rng) {
                    (OutSide::GoalLine, o) => {
                        goal += 1;
                        if o { own += 1; }
                    }
                    (OutSide::Sideline, _) => side += 1,
                }
            }
            (goal, side, own)
        };
        // home 攻右：贴对方底线（x→1）且中路 → 多数出对方底线（own=false）
        let (g, s, own) = tally((0.98, 0.5), true);
        assert!(g > s, "贴对方底线应多数出底线（得 goal={} sideline={}）", g, s);
        assert!(own * 2 < g, "对方底线出界不应多数记为「己方底线」");
        // home 攻右：贴己方底线（x→0）且中路 → 多数出己方底线（own=true → 角球）
        let (g2, s2, own2) = tally((0.02, 0.5), true);
        assert!(g2 > s2, "贴己方底线应多数出底线");
        assert!(own2 * 2 > g2, "己方底线出界应多数记为 own（→ 角球）");
        // 贴边线 → 多数出边线
        let (g3, s3, _) = tally((0.5, 0.97), true);
        assert!(s3 > g3, "贴边线应多数出边线（得 goal={} sideline={}）", g3, s3);
    }

    /// P2：出界由 **`pass_risk` 调制通道**涌现——跑真实比赛断言（**通道**是生产路径；
    /// `sample_pass_landing` 的「误差自然越界」分支实测基本不可达，见 design D2 修订理由）：
    /// 1. 每条 `result="out"` 的开放比赛传球都带 `lead`（唯一生产者 = `emit_pass_highlight_inner`
    ///    的出界通道分支）且 `out_pos` 为真实越界值、`x2/y2` 为场内投影；
    /// 2. 出界确实发生（可达）；
    /// 3. 发球重开（角球/界外球/任意球/门球）**从不**出界（它们的落点不经过出界通道）。
    #[test]
    fn p31_out_of_play_emerges_from_pass_risk_channel() {
        let mut out_goal_line = 0;
        let mut out_sideline = 0;
        let mut restart_out = 0;
        // 头球解围出界（`PassOutSource::Clearance`，lead=None）：另一条合法出界路径，
        // 不是开放比赛传球的出界通道产物——**断言它至少出现过**（否则下面的
        // 「通道产物 vs 解围产物」互斥口径是空跑），同时与通道产物分开计数。
        let mut clearance_out = 0;
        for seed in 1..=20u64 {
            let (_, events) = run_match(seed, 5400.0);
            for e in &events {
                if e.type_ != EventType::Pass {
                    continue;
                }
                let detail = e.detail.as_deref();
                let is_restart = matches!(detail, Some("corner") | Some("throw_in") | Some("free_kick"));
                let is_goal_kick = e.to.is_none()
                    && e.h.is_some()
                    && e.result.as_deref() == Some("contested");
                if e.result.as_deref() == Some("out") {
                    if is_restart || is_goal_kick {
                        restart_out += 1;
                    } else if e.lead.is_none() {
                        // Clearance 出界是 battle 派生（防方头球解围出底线 → 角球），
                        // 不走出界通道（唯一调用点守卫已钉死 `sample_pass_landing`）。
                        clearance_out += 1;
                    } else {
                        match detail {
                            Some("out_goal_line") => out_goal_line += 1,
                            Some("out_sideline") => out_sideline += 1,
                            _ => {}
                        }
                    }
                    // out_pos 必须是真实越界值（不 clamp）——落点误差的直接证据
                    let (ox, oy) = e.out_pos.expect("out pass 应带 out_pos");
                    assert!(
                        ox < 0.0 || ox > 1.0 || oy < 0.0 || oy > 1.0,
                        "out_pos 应在场外（真实越界值），实得 ({:.4}, {:.4})",
                        ox, oy
                    );
                    // 投影落点必须在场内（viewer 渲染用）
                    if let (Some(x2), Some(y2)) = (e.x2, e.y2) {
                        assert!(
                            (0.0..=1.0).contains(&x2) && (0.0..=1.0).contains(&y2),
                            "出界 pass 的 x2/y2 应钳回场内"
                        );
                    }
                }
            }
        }
        assert!(
            out_goal_line + out_sideline > 0,
            "20 场里开放比赛传球从未因落点误差出界（出界涌现未接线）"
        );
        assert_eq!(
            restart_out, 0,
            "发球重开（角球/界外球/任意球/门球）走出了界——D2 要求重开不走出界通道"
        );
        // Clearance 出界（头球解围）是独立合法路径，与通道产物互斥计数。断言其**可达**——
        // 否则「两者互斥」的分支从未被验证（20 场窗口下头球解围出界可能为 0，故只作
        // 存在性声明而不设下限：角球 battle 出底线的概率本就低）。
        assert!(
            clearance_out > 0,
            "20 场里解围出界从未发生——「通道产物 vs 解围产物」的分离口径无样本支撑"
        );
    }

    /// P2：普通传球的落点误差**按概率**出界，不是「必出界」——出界率必须落在合理量级
    /// （0 < 出界率 < 15%），否则要么机制死亡、要么比赛退化为「传球即出界」。
    #[test]
    fn p31_out_rate_is_sane() {
        let (mut out, mut directed) = (0usize, 0usize);
        for seed in 1..=20u64 {
            let (_, events) = run_match(seed, 5400.0);
            for e in &events {
                if e.type_ != EventType::Pass {
                    continue;
                }
                // 分母 = 全部**开放比赛普通传球**（含落点误差致出界的那些，它们 `to=None`）：
                // 判据是带 `lead`（只有 `emit_pass_highlight_inner` 产 lead；发球重开不带）。
                let is_open_play_pass = e.lead.is_some();
                if is_open_play_pass {
                    directed += 1;
                    if e.result.as_deref() == Some("out") {
                        out += 1;
                    }
                }
            }
        }
        assert!(directed > 0, "无有向传球样本");
        let rate = out as f64 / directed as f64;
        assert!(
            rate > 0.0 && rate < 0.15,
            "有向传球出界率 {:.4} ∉ (0, 0.15)——机制死亡或比赛退化为传球即出界",
            rate
        );
    }

    /// P2：发球重开（角球/界外球/任意球/门球/头球 battle）**不经过**落点误差采样——
    /// 结构性守卫：`sample_pass_landing` 在**代码行**（非注释行）里恰有 1 处定义 + 1 处调用，
    /// 且调用点的所属函数是 `emit_pass_highlight_inner`（唯一带误差的生产者）。
    #[test]
    fn p31_landing_error_only_in_open_play_passes() {
        let src = include_str!("lib.rs");
        let prod = src.split("#[cfg(test)]").next().expect("源文件应有测试段");
        // 只扫代码行（注释/文档里提到函数名不算调用），并记录每行的所属函数。
        let mut current_fn = "";
        let mut code_hits: Vec<(usize, &str)> = Vec::new();
        for (i, line) in prod.lines().enumerate() {
            let t = line.trim_start();
            if t.starts_with("//") {
                continue;
            }
            if t.starts_with("fn ") || t.starts_with("pub fn ") {
                current_fn = line;
            }
            if line.contains("sample_pass_landing(") {
                code_hits.push((i + 1, current_fn));
            }
        }
        assert_eq!(
            code_hits.len(),
            2,
            "`sample_pass_landing` 应恰有 1 处定义 + 1 处调用（都在代码行里），实得 {:?}",
            code_hits
        );
        let callers: Vec<&str> = code_hits
            .iter()
            .filter(|(_, f)| !f.contains("fn sample_pass_landing("))
            .map(|(_, f)| *f)
            .collect();
        assert_eq!(callers.len(), 1, "应恰有 1 个调用者，实得 {:?}", callers);
        assert!(
            callers[0].contains("fn emit_pass_highlight_inner("),
            "落点误差的唯一调用点应是 emit_pass_highlight_inner，实得 `{}`",
            callers[0]
        );
    }

    // ---- P3 liveness guard ----

    /// P3：三层递进——停滞 2/4/7s 逐档加强，档内阶跃恒定、全域单调不减。
    /// （p143r-v4 重标定：阈值 8/12/16 → 2/4/7，与 deadline 基线 7→2 同尺度——见常量注释。）
    #[test]
    fn p31_liveness_profile_three_stages_monotone() {
        // 档位是**秒语义**（2/4/7 s）。v11 起拍长 0.5s ⇒ tick 常量是秒数 / DECISION_DT；
        // 断言按秒换算，拍频再变时这里自动跟随（写死 tick 数会在换拍频时误红）。
        let ticks_per_sec = (1.0 / DECISION_DT) as u32;
        assert_eq!(LIVENESS_STAGE_1_TICKS, 2 * ticks_per_sec, "一档阈值应为 2s");
        assert_eq!(LIVENESS_STAGE_2_TICKS, 4 * ticks_per_sec, "二档阈值应为 4s");
        assert_eq!(LIVENESS_STAGE_3_TICKS, 7 * ticks_per_sec, "三档阈值应为 7s");

        // 未达一档：全零（护栏不介入）
        for t in 0..LIVENESS_STAGE_1_TICKS {
            let p = liveness_profile(t);
            assert_eq!(
                (p.forward_intent_bonus, p.pass_risk_bonus, p.deadline_pressure_ticks),
                (0.0, 0.0, 0),
                "停滞 {}s 未达一档，护栏不应介入",
                t
            );
        }
        let s1 = liveness_profile(LIVENESS_STAGE_1_TICKS);
        let s2 = liveness_profile(LIVENESS_STAGE_2_TICKS);
        let s3 = liveness_profile(LIVENESS_STAGE_3_TICKS);
        assert!(
            s1.forward_intent_bonus > 0.0
                && s1.pass_risk_bonus > 0.0
                && s1.deadline_pressure_ticks > 0,
            "一档应开始生效：{:?}",
            s1
        );
        for (lo, hi, name) in [(s1, s2, "二档"), (s2, s3, "三档")] {
            assert!(
                hi.forward_intent_bonus > lo.forward_intent_bonus,
                "{}前插加成应强于上一档（{:?} → {:?}）",
                name,
                lo,
                hi
            );
            assert!(
                hi.pass_risk_bonus > lo.pass_risk_bonus,
                "{}传球风险加成应高于上一档",
                name
            );
            assert!(
                hi.deadline_pressure_ticks > lo.deadline_pressure_ticks,
                "{}deadline 压迫应大于上一档",
                name
            );
        }
        // 档内恒定（阶跃语义，非连续渐变）。用**档界**取点（不写死偏移量）——
        // p143r-v4 把档宽从 8/12/16（各 4 宽）压到 2/4/7，旧的 `+3`/`+2` 偏移会跨档；
        // 按档界取点则与档宽无关。
        assert_eq!(liveness_profile(LIVENESS_STAGE_1_TICKS), s1);
        assert_eq!(liveness_profile(LIVENESS_STAGE_2_TICKS - 1), s1, "档二界前一 tick 仍属档一");
        assert_eq!(liveness_profile(LIVENESS_STAGE_2_TICKS), s2);
        assert_eq!(liveness_profile(LIVENESS_STAGE_3_TICKS - 1), s2, "档三界前一 tick 仍属档二");
        assert_eq!(liveness_profile(LIVENESS_STAGE_3_TICKS), s3);
        assert_eq!(liveness_profile(10_000), s3);
        // 全域单调不减
        let mut prev = liveness_profile(0);
        for t in 0..=40u32 {
            let p = liveness_profile(t);
            assert!(p.forward_intent_bonus >= prev.forward_intent_bonus, "t={} 前插加成回退", t);
            assert!(p.pass_risk_bonus >= prev.pass_risk_bonus, "t={} 传球风险回退", t);
            assert!(p.deadline_pressure_ticks >= prev.deadline_pressure_ticks, "t={} deadline 压迫回退", t);
            prev = p;
        }
    }

    /// P3：护栏**只改行为状态、不直接造事件**——机器守卫（源码区段扫描）。
    /// liveness 区段里出现 `events.push` / `emit_*` / `Vec<Event>` 即为违规。
    #[test]
    fn p31_liveness_section_never_emits_events() {
        let src = include_str!("lib.rs");
        let prod = src.split("#[cfg(test)]").next().expect("源文件应有测试段");
        let start = prod.find("==== P31 liveness guard").expect("liveness 区段标记缺失");
        let rest = &prod[start..];
        let end = rest[1..].find("\n// ====").map(|i| i + 1).unwrap_or(rest.len());
        let section = &rest[..end];
        assert!(section.contains("fn liveness_profile"), "liveness 区段定位错误");
        for forbidden in ["events.push", "emit_", "Vec<Event>", "Event {"] {
            assert!(
                !section.contains(forbidden),
                "liveness guard 区段出现 `{}`——护栏只应改行为状态，不得直接生成事件（D3）",
                forbidden
            );
        }
        // **覆盖补强（审阅指出）**：上面的区段扫描只能覆盖**纯函数定义**，覆盖不到「接入点
        // 是否偷偷直接产事件」。逐个抽取护栏的**状态写入 + 四个消费点**的函数体（按函数边界
        // 截取），断言它们内部无 `events.push` / `emit_*`——保证「护栏只改状态、事件由既有
        // 生产者产」在**接线层**也被机器守着，而不是只活在纯函数区段的局部扫描里。
        // 注：`carrier_move` 返回 `MainAction`（写 `st.pos`/产 main 由调用方 `beat_event`），
        // 其函数体不含 `events.push`，故可纳入。
        for fname in [
            "fn liveness_profile(",
            "fn forward_intent_pp(",
            "fn note_meaningful_action(",
            "fn resolution_is_meaningful(",
            "fn action_deadline_for(",
            "fn carrier_move(",
        ] {
            let i = prod.find(fname).unwrap_or_else(|| panic!("找不到 {}（接入点改名？）", fname));
            let body = &prod[i..];
            // 函数体到下一个顶层 `fn ` 或文件末尾
            let next = body[1..].find("\nfn ").map(|k| k + 1).unwrap_or(body.len());
            let body = &body[..next];
            for forbidden in ["events.push", "emit_"] {
                assert!(
                    !body.contains(forbidden),
                    "`{}` 函数体内出现 `{}`——护栏接入点应只改状态/返回动作，不得直接产事件（D3）",
                    fname, forbidden
                );
            }
        }
    }

    /// P3（审阅发现的时序 bug 的回归守卫）：**四个接入点都必须真的被命中**——
    /// 不是「纯函数对」，而是「接线后运行时确实读到了非零的档位参数」。
    /// 背景：接入点③（`pass_risk_bonus` → 出界通道风险）曾因 `note_meaningful_action`
    /// 在 emit **之前**归零而恒读 0（de facto 死代码），纯函数测试全绿却毫无效果。
    /// 本测试跑真实比赛，读**执行层绑定计数**（生产代码在真实调用点写的），断言各自非零：
    ///   - `liveness_deadline_pressure_max`（接入点①，`open_action_opportunity` 写）
    ///   - `liveness_pass_risk_bonus_permille_max`（接入点③，`emit_pass_highlight_inner` 写）
    ///   - `liveness_stage_hits`（接入点④的前置：停滞达档的机会开启次数）
    #[test]
    fn p31_all_four_liveness_hooks_are_live() {
        let mut deadline_pressure_max = 0u32;
        let mut pass_risk_bonus_max = 0u64;
        let mut stage_hits = [0u64; 3];
        let mut channel_hits = 0u64;
        let mut forward_intent_pp_max = 0u64;
        let mut risk_min_permille = u64::MAX;
        let mut risk_max_permille = 0u64;
        for seed in 1..=8u64 {
            let (st, _) = run_match(seed, 5400.0);
            let t = st.opportunity_tally;
            deadline_pressure_max = deadline_pressure_max.max(t.liveness_deadline_pressure_max);
            pass_risk_bonus_max = pass_risk_bonus_max.max(t.liveness_pass_risk_bonus_permille_max);
            risk_min_permille = risk_min_permille.min(t.out_channel_prob_permille_min);
            risk_max_permille = risk_max_permille.max(t.out_channel_prob_permille_max);
            channel_hits += t.out_channel_hits;
            forward_intent_pp_max = forward_intent_pp_max.max(t.liveness_forward_intent_pp_max);
            for i in 0..3 {
                stage_hits[i] += t.liveness_stage_hits[i];
            }
        }
        let risk_span_permille = risk_max_permille.saturating_sub(risk_min_permille);
        assert!(deadline_pressure_max > 0, "接入点①（deadline 压缩）在执行层从未被应用（恒 0）");
        assert!(
            pass_risk_bonus_max > 0,
            "接入点③（出界通道 pass_risk 加成）在执行层从未被读到（恒 0）——\
             检查 `note_meaningful_action` 是否早于 emit 归零（历史 bug 回归）"
        );
        assert!(
            stage_hits[0] + stage_hits[1] + stage_hits[2] > 0,
            "接入点④的前置（停滞达一档的机会开启）从未发生"
        );
        assert!(stage_hits[1] + stage_hits[2] > 0, "停滞从未达二档（接入点④无触发机会）");
        assert!(
            forward_intent_pp_max > 0,
            "接入点②（carrier_move 前插倾向）在执行层从未被应用（恒 0）"
        );

        // **D2 的 pass_risk 调制守卫**（审阅指出：`OUT_CHANNEL_RISK_GAIN = 0` 时全部测试
        // 仍绿——通道退化成与风险无关的固定掷骰，正是 D2 声称已抛弃的「两张皮」形态）。
        // 断言出界通道实际读到的 `pass_risk` **有实质跨度**（距离 + 压迫分量真的在起作用），
        // 且通道真的命中过。`risk` 是纯函数输出，跨度塌缩只可能是距离/压迫/GAIN 失效。
        // 概率必须有实质跨度：`OUT_CHANNEL_RISK_GAIN = 0` 时恒为 base（12‰）→ 跨度 0 → 红。
        assert!(
            risk_span_permille >= 20,
            "出界通道概率跨度仅 {}‰（min={} max={}）——`OUT_CHANNEL_RISK_GAIN` 或 pass_risk \
             分量疑似失效（通道退化为与风险无关的固定掷骰）",
            risk_span_permille, risk_min_permille, risk_max_permille
        );
        // 概率必须落在设计区间（base 12‰ + gain 62‰ × risk ∈ [0,1]）
        assert!(risk_min_permille >= 10, "出界概率下界 {}‰ 低于 base 1.2%", risk_min_permille);
        assert!(risk_max_permille <= 200, "出界概率上界 {}‰ 越界（应 ≤20%）", risk_max_permille);
        assert!(channel_hits > 0, "出界通道 8 场里从未命中（通道失效）");
    }

    /// P3：**接入点③必须在 emit 之前读、之后归零**——顺序反了它就恒读 0（死代码）。
    /// 断言方式用**执行层绑定**（而不是「执行后计数为 0」，后者在 bug 形态下同样为 0，
    /// 是空转——审阅指出上一版正是如此）。这里构造一次停滞三档的出球，断言
    /// `emit_pass_highlight_inner` 实际读到的 liveness 加成 > 0；再断言执行后计时归零。
    #[test]
    fn p31_pass_risk_bonus_reads_pre_reset_ticks() {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.carrier = 9;
        st.possession = 0;
        for id in 0..22usize { st.pos[id] = (0.5, 0.5); }
        st.pos[9] = (0.5, 0.5);
        for id in 11..=20usize { st.pos[id] = (0.05, 0.5); }
        st.pos[11] = (0.45, 0.5); // 无压（距 ~5.3m？不——离 carrier 0.5 有 0.05×68m 边距）
        // S2c：决策几何读 pos_m；直接夹具改 st.pos 后刷新桥。
        crate::sync_pos_m_from_pos(&mut st);
        st.ticks_since_meaningful_action = LIVENESS_STAGE_3_TICKS; // 停滞三档 → 强制出球档
        let mut rng = SeededRng::new(1);
        let plan = build_action_plan(&mut st, &mut rng, OpportunityTrigger::NaturalDeadline);
        assert!(matches!(plan.carrier.action, Some(CarrierAction::Pass { .. })), "应为出球档");
        let mut events = Vec::new();
        execute_action_resolution(&mut st, &mut rng, &mut events, 1.0, Some(plan), &mut observation::BehaviorObservationRecorder::disabled());
        // 核心断言：emit 内**真的读到了**非零 liveness 加成（时序 bug 形态下恒 0 → 红）
        assert!(
            st.opportunity_tally.liveness_pass_risk_bonus_permille_max > 0,
            "emit 未读到 liveness 的 pass_risk_bonus（恒 0）——归零时序回退？"
        );
        // 执行后归零（传球是 meaningful action）
        assert_eq!(st.ticks_since_meaningful_action, 0, "传球执行后应归零停滞计时");
    }

    /// P3：三处接入的方向——deadline 缩短 / 传球风险抬高 / 前插倾向抬高。
    #[test]
    fn p31_liveness_consumed_in_three_places() {
        // ① deadline：同一几何下，停滞越久 deadline 越短（且仍受下界钳制）
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.carrier = 9;
        st.pos[9] = (0.5, 0.5);
        for id in 11..=20usize {
            st.pos[id] = (0.95, 0.5);
        }
        // S2c：决策几何读 A1 桥后的 pos_m；直接单测改 st.pos 后必须刷新桥。
        crate::sync_pos_m_from_pos(&mut st);
        st.ticks_since_meaningful_action = 0;
        let d0 = action_deadline_for(&st, 9);
        st.ticks_since_meaningful_action = LIVENESS_STAGE_1_TICKS;
        let d1 = action_deadline_for(&st, 9);
        st.ticks_since_meaningful_action = LIVENESS_STAGE_3_TICKS;
        let d3 = action_deadline_for(&st, 9);
        assert!(d1 < d0, "一档停滞应缩短 deadline（{} → {}）", d0, d1);
        assert!(d3 <= d1, "三档 deadline 不应长于二档");
        assert!(d3 >= MIN_ACTION_DEADLINE_TICKS, "deadline 仍应受下界钳制");
        // 档位只由 ticks 决定：同几何 + 同档 → 同值
        st.ticks_since_meaningful_action = LIVENESS_STAGE_3_TICKS;
        assert_eq!(action_deadline_for(&st, 9), d3);

        // ② 传球风险：liveness 加成抬高风险分（纯函数）
        let base = open_play_pass_risk(20.0, 20.0, 0.0);
        let boosted = open_play_pass_risk(
            20.0,
            20.0,
            liveness_profile(LIVENESS_STAGE_3_TICKS).pass_risk_bonus,
        );
        assert!(boosted > base, "liveness 的 pass_risk_bonus 应抬高传球风险（{} → {}）", base, boosted);
        // 风险分与「距离越远风险越高」「压迫越近风险越高」同向
        assert!(open_play_pass_risk(40.0, 20.0, 0.0) > open_play_pass_risk(10.0, 20.0, 0.0));
        assert!(open_play_pass_risk(20.0, 1.0, 0.0) > open_play_pass_risk(20.0, 20.0, 0.0));

        // ③ 前插倾向：停滞越久，前插档的掷定阈值越高（更高概率选择前插而非原地控球）
        let f0 = forward_intent_pp(&liveness_profile(0));
        let f1 = forward_intent_pp(&liveness_profile(LIVENESS_STAGE_1_TICKS));
        let f3 = forward_intent_pp(&liveness_profile(LIVENESS_STAGE_3_TICKS));
        assert!(f0 == 0, "未停滞时不应有前插加成（基线由 carrier_move 自己的概率决定）");
        assert!(f1 > f0 && f3 > f1, "前插倾向应逐档加强（{} → {} → {}）", f0, f1, f3);

        // ④ 无压久持 → 出球档（D3 接入点④，用户二次拍板）：停滞达二档且无压 → 持球决策选出球。
        //    对照组：同几何、停滞 0 vs 二档，后者必须出球；把持球者设为无压后场。
        let mut st = setup_for_tier(0.35, 0.05);
        st.ticks_since_meaningful_action = 0;
        let mut rng = SeededRng::new(5);
        let quiet = evaluate_open_play_carrier_action(&mut st, &mut rng);
        // 停滞 0 且无压：射门推进 hazard 可能命中（带球推进）也可能不命中（带球档），但不该恒为出球
        let _ = quiet;
        st.ticks_since_meaningful_action = LIVENESS_STAGE_2_TICKS;
        let mut rng = SeededRng::new(5);
        let stalled = evaluate_open_play_carrier_action(&mut st, &mut rng);
        assert!(
            matches!(stalled.action, Some(CarrierAction::Pass { .. })),
            "停滞达二档且无压应强制出球，实得 {:?}",
            stalled.action
        );
        assert_eq!(stalled.exec, CarrierExecution::Pass { allow_out: true });
    }

    /// 「无压久持 → 出球」档的测试状态：持球者在中后场、最近防守者很远（无压）。
    fn setup_for_tier(carrier_x: f64, nearest_x: f64) -> MatchState {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.possession = 0;
        st.carrier = 9;
        for id in 0..22usize {
            st.pos[id] = (0.5, 0.5);
        }
        st.pos[9] = (carrier_x, 0.5);
        for id in 11..=20usize {
            st.pos[id] = (0.05, 0.5);
        }
        st.pos[11] = (nearest_x, 0.5);
        st
    }

    /// P3：meaningful action 重置计时——跑真实比赛逐 tick 采样。
    /// 断言：
    ///  1. 本 tick 产了 meaningful 事件（射门/传球/抢断/犯规/重开）→ 计时归零；
    ///  2. 纯带球 beat tick（无高亮/松散球/死球/重开，球权未变）→ 计时 +1；
    ///  3. 计时**有界**（护栏真的把比赛拉回来，不会无限停滞）。
    /// P31 D3 测试辅助：一条事件是否代表 meaningful action（与生产代码的
    /// `resolution_is_meaningful` 同口径的**事件层**读法）：射门 / 传球（含发球重开、拦截、
    /// 传失）/ 抢断 / 犯规。beat 与纯跑位 movers 不算（带 main 的普通带球 beat 是典型的非
    /// meaningful tick）。
    fn meaningful_event_of(e: &Event) -> bool {
        matches!(e.type_, EventType::Shot | EventType::Pass | EventType::Tackle | EventType::Foul)
    }

    #[test]
    fn p31_meaningful_action_resets_counter() {
        let mut reset_on_event = 0u64;
        let mut grew_on_plain_beat = 0u64;
        // 门测的是**护栏有作用对象**的窗口（控球在脚、无高亮/松散球/死球/重开准备）
        // 的停滞上限。C1a S3c 全状态连续积分后，非控球段（连续追逐 + 硬 2.2m 分离
        // 可能被占位队友阻挡）可以显著长于旧的 12s 余量，而护栏在这些段没有任何
        // 持球者可施压——把这段真实时间算进上限，会把「无持球段较长」误判成
        // 「护栏未拉回比赛」。全局墙钟 `max_seen` 仍逐 tick 采样，仅作读数输出。
        let mut max_open = 0u32;
        let mut max_seen = 0u32;
        for seed in 1..=6u64 {
            let lineup = default_lineup();
            let mut rng = SeededRng::new(seed);
            let mut events = Vec::new();
            let mut st = MatchState::new(&lineup);
            let mut t = DECISION_DT;
            while t < 5400.0 {
                let pre = (
                    st.highlight.is_some(),
                    st.loose.is_some(),
                    st.dead_ball.is_some(),
                    st.restart_prep.is_some(),
                );
                let prev_ticks = st.ticks_since_meaningful_action;
                let prev_carrier = st.carrier;
                let start = events.len();
                tick(&mut st, &mut rng, &mut events, t, &mut observation::BehaviorObservationRecorder::disabled());
                let batch = &events[start..];
                if batch.iter().any(meaningful_event_of) {
                    assert_eq!(
                        st.ticks_since_meaningful_action, 0,
                        "seed {} t={} 产了 meaningful 事件但停滞计时未重置",
                        seed, t
                    );
                    reset_on_event += 1;
                } else if !pre.0
                    && !pre.1
                    && !pre.2
                    && !pre.3
                    && st.carrier == prev_carrier
                    && st.highlight.is_none()
                    && st.loose.is_none()
                    && st.dead_ball.is_none()
                    && st.restart_prep.is_none()
                    && batch.len() == 1
                    && batch[0].type_ == EventType::Beat
                    && batch[0].main.is_some()
                {
                    // 纯带球 beat：没有 meaningful action → 计时必须增长
                    assert_eq!(
                        st.ticks_since_meaningful_action,
                        prev_ticks + 1,
                        "seed {} t={} 纯带球 tick 未推进停滞计时",
                        seed,
                        t
                    );
                    grew_on_plain_beat += 1;
                }
                if st.carrier >= 0
                    && st.highlight.is_none()
                    && st.loose.is_none()
                    && st.dead_ball.is_none()
                    && st.restart_prep.is_none()
                {
                    max_open = max_open.max(st.ticks_since_meaningful_action);
                }
                max_seen = max_seen.max(st.ticks_since_meaningful_action);
                t += DECISION_DT;
            }
        }
        eprintln!(
            "[p31] max_open(护栏有作用对象)={max_open} max_seen(全局墙钟，仅报告)={max_seen}"
        );
        assert!(reset_on_event > 0, "6 场里没有任何 meaningful 事件（样本异常）");
        assert!(grew_on_plain_beat > 0, "没有任何纯带球 tick（样本异常）");
        // 护栏把停滞拉回来：控球段的停滞上限应落在三档量级附近（不是无限增长）
        assert!(
            max_open >= LIVENESS_STAGE_1_TICKS,
            "6 场里控球段停滞从未达到一档（{}）——护栏无触发机会",
            max_open
        );
        // 余量是**秒语义**（1 Hz 时代写死 +12 tick = 12 s）；按拍频换算，避免 2 Hz 下
        // 门槛被意外收紧 2 倍。
        let margin_ticks = (12.0 / DECISION_DT) as u32;
        assert!(
            max_open <= LIVENESS_STAGE_3_TICKS + margin_ticks,
            "控球段停滞上限 {} 远超三档({})+{}s——护栏未真正拉回比赛",
            max_open,
            LIVENESS_STAGE_3_TICKS,
            12
        );
    }

    /// P31 D3 定向回归（C1a S3c D2.2 阶段顺序 A→B→C→D）：
    /// finalize 与 decision 落在**同一边界**时，停滞计时的「本窗口 +1」必须先于 A 阶段
    /// （finalize）执行；否则 meaningful finalize 的归零会被 decision 顶部的 +1 覆盖。
    ///
    /// 构造：高亮 `t_end` 恰在 decision 边界 2.0，结算为边线出界（`PassOutOfPlay` →
    /// 重开准备；decision 只推进准备走位，不产 meaningful 动作）。修复前窗口结束于
    /// 1（finalize 归零 → `tick_inner` 顶部 +1），修复后 meaningful decision 结束于 0。
    #[test]
    fn p31_finalize_on_decision_boundary_keeps_counter_zero() {
        let mut st = s3c_match_state();
        st.possession = 0;
        st.carrier = 10;
        st.carrier_from = (0.55, 0.5);
        set_ball_pos_norm(&mut st, (0.55, 0.5));
        st.highlight = Some(s4_test_highlight(
            1.0,
            2.0,
            vec![(10, (0.62, 0.5))],
            HighlightOutcome::PassOutOfPlay {
                detail: "out_sideline".to_string(),
                out_pos: (0.55, 0.0),
                source: PassOutSource::NormalPass,
                own_goal_line: false,
                goal_kick: None,
            },
        ));
        // 非零初值：修复前的「finalize 归零 → decision 顶部 +1」会留下 1。
        st.ticks_since_meaningful_action = LIVENESS_STAGE_2_TICKS;
        let mut rng = SeededRng::new(7);
        let mut events = vec![Event {
            t: 1.0,
            type_: EventType::Pass,
            subject: 10,
            x: 0.55,
            y: 0.5,
            ..Event::default()
        }];
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        let mut last_rng = None;
        let s = scheduler_advance(
            &mut st,
            &mut rng,
            &mut events,
            2.0,
            30.0,
            &mut obs,
            &mut last_rng,
        );
        assert!(s > 2.0, "段未推进");
        assert!(st.highlight.is_none(), "decision 边界上的高亮未 finalize");
        assert!(
            st.restart_prep.is_some(),
            "前置条件失败：出界结算应进入重开准备（decision 阶段不产 meaningful 动作）"
        );
        assert_eq!(
            st.ticks_since_meaningful_action, 0,
            "同边界 finalize 的 meaningful 归零被 decision 阶段 +1 覆盖——\
             D2.2 的计数更新必须在 A（finalize）之前"
        );
    }

    /// P3（P1 Phase 0 / 2.2 重写）：护栏**有效**的证据。
    ///
    /// 旧夹具跑 40 场，断言「停滞恰好达到一档/二档」。那是**事件抽样依赖**：运动层一改善
    /// （停滞变少）就会假红，即使护栏本身完好。改为**显式构造**：
    /// 1) 三档可达：把停滞计时置于各档界，走生产接入点 `open_action_opportunity`
    ///    （真实调用点也走它），断言档位命中与实际应用的 deadline 压缩；
    /// 2) 拉回：构造「无压久持」状态，二档时自然 deadline 到期必须选出出球，执行后计时归零；
    /// 3) 多 seed 只保留**有界性**（停滞上限）断言，不再用「是否恰好停滞」作门。
    #[test]
    fn p31_liveness_stages_reachable_and_pulls_back() {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.possession = 0;
        st.carrier = 9;
        for id in 0..22usize { st.pos[id] = (0.5, 0.5); }
        // carrier 在本方半场（离球门远 → 射门推进 hazard 极低）；防守者全在另一端（无压）；
        // 队友在远端角落（出球空间大 → deadline 放宽，给三档压缩留可观测余量）。
        st.pos[9] = (0.2, 0.5);
        for id in 1..=8usize { st.pos[id] = (0.05, 0.10); }
        st.pos[10] = (0.10, 0.10);
        for id in 11..=20usize { st.pos[id] = (0.95, 0.50); }
        st.ball_pos = st.pos[9];
        // S2c：直接单测改 st.pos/st.ball_pos 后刷新 A1 桥（生产路径在 decision 边界做）。
        crate::sync_pos_m_from_pos(&mut st);
        st.action_opportunity = None;

        // (1) 三档可达 + deadline 实际压缩。基线 deadline 必须 > MIN，否则压缩不可观测。
        let base_deadline = action_deadline_for(&st, 9);
        assert!(
            base_deadline > MIN_ACTION_DEADLINE_TICKS,
            "构造场景的基线 deadline {} 应 > 下界 {}（否则压缩不可观测）",
            base_deadline, MIN_ACTION_DEADLINE_TICKS
        );
        let mut last_deadline = base_deadline;
        for (i, ticks) in [
            LIVENESS_STAGE_1_TICKS,
            LIVENESS_STAGE_2_TICKS,
            LIVENESS_STAGE_3_TICKS,
        ]
        .into_iter()
        .enumerate()
        {
            st.ticks_since_meaningful_action = ticks;
            open_action_opportunity(&mut st, OpportunityTrigger::NaturalDeadline);
            let tally = st.opportunity_tally;
            assert_eq!(
                tally.liveness_stage_hits[i], 1,
                "第 {} 档（ticks={}）应由生产接入点记录一次，实得 {:?}",
                i + 1, ticks, tally.liveness_stage_hits
            );
            let deadline = st.action_opportunity.as_ref().unwrap().deadline_ticks;
            assert!(
                deadline < last_deadline,
                "第 {} 档应压缩 deadline（{} → {}）",
                i + 1, last_deadline, deadline
            );
            assert!(tally.liveness_deadline_pressure_max > 0, "第 {} 档的实际压缩量应 > 0", i + 1);
            last_deadline = deadline;
            assert!(tally.liveness_max_ticks >= ticks, "观测上限应记录到第 {} 档", i + 1);
        }
        assert!(
            last_deadline >= MIN_ACTION_DEADLINE_TICKS,
            "三档压缩后 deadline {} 仍应受 MIN={} 钳制",
            last_deadline, MIN_ACTION_DEADLINE_TICKS
        );

        // (2) 拉回：二档停滞 + 自然 deadline 到期 → 出球；执行后计时归零。
        st.ticks_since_meaningful_action = LIVENESS_STAGE_2_TICKS;
        st.action_opportunity = None;
        let mut rng = SeededRng::new(5);
        let mut plan = None;
        let mut ticks_waited = 0u32;
        for _ in 0..(LIVENESS_STAGE_3_TICKS + 16) {
            ticks_waited += 1;
            if let Some(p) = advance_action_opportunity(&mut st, &mut rng) {
                plan = Some(p);
                break;
            }
        }
        let plan = plan.unwrap_or_else(|| {
            panic!("停滞二档后 {} 拍内应出现一次自然 deadline 评估", ticks_waited)
        });
        assert!(
            matches!(plan.carrier.action, Some(CarrierAction::Pass { .. })),
            "停滞二档且无压应选出出球（把比赛拉回），实得 {:?}",
            plan.carrier.action
        );
        let mut events = Vec::new();
        execute_action_resolution(
            &mut st,
            &mut rng,
            &mut events,
            1.0,
            Some(plan),
            &mut observation::BehaviorObservationRecorder::disabled(),
        );
        assert_eq!(st.ticks_since_meaningful_action, 0, "出球执行后停滞计时应归零（护栏完成拉回）");

        // (3) 多 seed 置信范围：只守**有界性**（停滞上限不得无限增长）；可达性已由构造证明。
        let margin_ticks = (8.0 / DECISION_DT) as u32;
        let mut observed_max = 0u32;
        let mut observed_hits = [0u64; 3];
        for seed in 1..=8u64 {
            let (m, _) = run_match(seed, 5400.0);
            observed_max = observed_max.max(m.opportunity_tally.liveness_max_ticks);
            for i in 0..3 {
                observed_hits[i] += m.opportunity_tally.liveness_stage_hits[i];
            }
        }
        assert!(
            observed_max <= LIVENESS_STAGE_3_TICKS + margin_ticks,
            "多 seed 停滞上限 {} 远超三档({})+{}s——出球档未把比赛拉回",
            observed_max,
            LIVENESS_STAGE_3_TICKS,
            8
        );
        println!(
            "[liveness constructed] 8-seed 观测（仅报告，不作可达性门）：max={} hits={:?}",
            observed_max, observed_hits
        );
    }

    /// P3：deadline 实测范围仍落在 [MIN, MAX]（接入 liveness 后不变量不破）。
    #[test]
    fn p31_deadline_bounds_with_liveness() {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        let mut rng = SeededRng::new(3);
        let mut events = Vec::new();
        let mut t = DECISION_DT;
        while t < 5400.0 {
            tick(&mut st, &mut rng, &mut events, t, &mut observation::BehaviorObservationRecorder::disabled());
            t += DECISION_DT;
        }
        let tally = st.opportunity_tally;
        assert!(
            (MIN_ACTION_DEADLINE_TICKS..=MAX_ACTION_DEADLINE_TICKS).contains(&tally.deadline_min),
            "实测 deadline 下界 {} 越界",
            tally.deadline_min
        );
        assert!(
            (MIN_ACTION_DEADLINE_TICKS..=MAX_ACTION_DEADLINE_TICKS).contains(&tally.deadline_max),
            "实测 deadline 上界 {} 越界",
            tally.deadline_max
        );
        assert!(
            tally.liveness_max_ticks >= tally.deadline_max,
            "停滞采样上限 {} 应 ≥ deadline 上界（采样在机会开启时进行）",
            tally.liveness_max_ticks
        );
    }

    // ==== C1a S3a：scheduler 骨架 + pending_beat 单一发射点 ====

    fn fnv1a64(mut h: u64, bytes: &[u8]) -> u64 {
        for b in bytes {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }

    /// S3a 切片多重集指纹：对每个事件的 `to_json()` 原始串**排序**后做 FNV-1a 64。
    ///
    /// 排序只抹掉**同 t 事件顺序**（S3a 唯一预期变序：tackle 由 beat 先改为事件先），
    /// 重复项保留 → 是**多重集**判据，不是全流字节哈希、也不是去重集合。
    /// `notes/c1a-slice-streams.json` 的 Node 测量用同一算法（UTF-8 字节 + `0x1f` 分隔）。
    pub(crate) fn event_multiset_digest(events: &[Event]) -> u64 {
        let mut sigs: Vec<String> = events.iter().map(|e| e.to_json()).collect();
        sigs.sort();
        let mut h = 0xcbf29ce484222325u64;
        for s in &sigs {
            h = fnv1a64(h, s.as_bytes());
            h ^= 0x1f;
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }

    /// S2a 基线（dur=5400，seed 1..=8）的事件/beat 多重集指纹与计数。
    ///
    /// 出处：S3a 改动前 HEAD（S2a）构建的 wasm（sha256 `96914d…`，事件流与 S1 逐位相同）
    /// 用 `openspec/changes/p1-motion-integration/notes/c1a-slice-streams.json` 记录的
    /// Node 命令实测。元组 = `(seed, multiset_fnv1a64, event_count, beat_count)`。
    pub(crate) const S2A_MULTISET: [(u64, u64, usize, usize); 8] = [
        (1, 0xa6d5be834b47a0d7, 11715, 10741),
        (2, 0x4d89fe582b1e39c1, 11724, 10749),
        (3, 0xde551160aee2707a, 11705, 10740),
        (4, 0x0ed84c772fca34d9, 11713, 10735),
        (5, 0xb86f1913af0f33d7, 11734, 10743),
        (6, 0x5d61d47bbc1367b6, 11732, 10742),
        (7, 0x33d0889466d44e05, 11691, 10727),
        (8, 0xe00b11278dd361ca, 11729, 10739),
    ];

    /// S3a 切片的全流 sha256（`slice=s3a`，8 seed，dur=5400）。
    ///
    /// 出处：`openspec/changes/p1-motion-integration/notes/c1a-slice-streams.json` 的
    /// `slice=s3a` 落盘值（Node 对 wasm `simulate` 原始 UTF-8 JSON 串取 sha256，不 parse/
    /// re-stringify）。S2b 的行为零变化判据 = 当前 `events_to_json` 流与这 8 个哈希逐位相同。
    pub(crate) const S3A_STREAM_SHA256: [(u64, &str); 8] = [
        (1, "badd5747728f4b73be62749ea7631ed61eea19695241127567a56099b0fb012c"),
        (2, "cc89d18139d13e5df4d6fd9e81ee53efe54fcbd14c474b0e624eb23a4d35aaf4"),
        (3, "64dccaab41a2ea9dbf057b86247538f60445bfe8d6657692207a2e09da004ed8"),
        (4, "45ed56f841944d788fdf40e65388fd4cd6d9a99202d899a651182d47953200f0"),
        (5, "9204c0690a63f35fa36e538cfaf30a9efa1821993e35b8f39891119cfcfa8fd2"),
        (6, "9d488198557982d846157cc79ff8229f6796066fdccbb654046be023e1cbef73"),
        (7, "bd0116b01a95e1a7d290d19b253cf023012ec9f4f17daeb42573a5ef9b40de79"),
        (8, "5a43360360c05a1383ee8182af5bcae1bd00f4b57857365bd7c9527a87e86e68"),
    ];

    /// S3a 切片的事件/beat 计数（`notes/c1a-slice-streams.json` 的 `s3a.seeds`），
    /// 供 S2c 记录 `d_events`/`d_beats` 变化清单。
    pub(crate) const S3A_STREAM_COUNTS: [(u64, usize, usize); 8] = [
        (1, 11715, 10741),
        (2, 11724, 10749),
        (3, 11705, 10740),
        (4, 11713, 10735),
        (5, 11734, 10743),
        (6, 11732, 10742),
        (7, 11691, 10727),
        (8, 11729, 10739),
    ];

    /// **S2c 最终流指纹（修复后，供 S3b 对照）**。
    ///
    /// 出处：`notes/c1a-slice-streams.json` 的 `s2c.seeds`（8 seed，dur=5400，Node/Rust
    /// `events_to_json` 同口径 sha256）。这是 S2c 行为窗口结束时的切片基准；S3b 只允许
    /// 因 cadence/积分改变流，**不得静默漂移**——漂移时先记录新清单再改基线。
    pub(crate) const S2C_STREAM_SHA256: [(u64, &str); 8] = [
        (1, "d3ba886a49dab19be8c1aaf5b5e618aa532a339bb8084a395e851cfdbab8a19d"),
        (2, "2c6800eaaafe44a05d91ca081aef92fbf1f87ecc7b157f13d440e34612d0eb5d"),
        (3, "2f1f8859e6f20fff1a6b479f05aa1c08d6138629943f4077a3cf6ff3aff7ce9b"),
        (4, "d326abf3d5f78880d1c7cb7ca17aca3b48e32339bfbf92589992de350d3e86ec"),
        (5, "b5535b047b26f2f2a01dee867b0c4fdaa225a9783d759d17f706dd9398546396"),
        (6, "88e7bc822e28db7b4566b12f827f6550f140ca95d2620c3a77251babb10f0e6c"),
        (7, "3e97ace4e0a3c35d6e141744b01ad18454da978cf18b3ad535553045cfcc244a"),
        (8, "a0d78fe82d7544699a06e230b3c37ebbe91873784303815be2eb157168c64088"),
    ];

    /// S2c 最终流的事件/beat 计数（与 `S2C_STREAM_SHA256` 同源）。
    pub(crate) const S2C_STREAM_COUNTS: [(u64, usize, usize); 8] = [
        (1, 11721, 10736),
        (2, 11732, 10752),
        (3, 11722, 10752),
        (4, 11738, 10739),
        (5, 11744, 10734),
        (6, 11727, 10745),
        (7, 11721, 10737),
        (8, 11708, 10738),
    ];

    /// **S5a 最终流指纹（分离硬预算行为窗口，供 S3b 对照）**。
    ///
    /// S5a 把分离修正限到 `A_MAX·dt²`，会改变分离几何 → 8/8 seed 全流 sha256 均变化
    /// （变化清单由 `motion::metric::tests::s5a_stream_fingerprint_recorded` 记录）。
    /// 这是 S5a 的行为窗口；S3b 只允许因 cadence/积分改变流，**不得静默漂移**——漂移时
    /// 先记录新清单再改基线。本切片不 accept golden。
    pub(crate) const S5A_STREAM_SHA256: [(u64, &str); 8] = [
        (1, "4284b689e428d192a29997aab974ec192ff021d6ac54c62e4b05874e0e8f27b7"),
        (2, "b61bac1aa5b3c46fbd53514f755a5a4df21f5b13df506841bbcf67fb5d6d6d0c"),
        (3, "fe5bb8c1a687e25366432dd515c31893ab2417f2a7181d41f31dea9ca4b5835c"),
        (4, "19898fbf3a30237b798fd561c2bdea4138c506e8f42f55b013c5fc1b5fc19b19"),
        (5, "64c9836644a5f9f5ed94eda4ac2e0fc694e29e1fbfb8f229f97bdceceb22d0d9"),
        (6, "5db44ea2903b6d6856641df177864d4f09ba3d5b385fb419b1e64fb38d1e5182"),
        (7, "f610ea20e18b93127a8bf8837883fa53b725611feb8f60bd69bb8b39da01bdc6"),
        (8, "de68af5f2a893c345dca0c87b1ba0ccbd420273027d07e5c4237b919b678ac1d"),
    ];

    /// S5a 最终流的事件/beat 计数（与 `S5A_STREAM_SHA256` 同源）。
    pub(crate) const S5A_STREAM_COUNTS: [(u64, usize, usize); 8] = [
        (1, 11748, 10744),
        (2, 11686, 10730),
        (3, 11718, 10740),
        (4, 11714, 10723),
        (5, 11712, 10754),
        (6, 11706, 10736),
        (7, 11729, 10758),
        (8, 11724, 10742),
    ];

    /// **S3b 行为窗口**的 8 seed 全流 sha256（开放比赛 5Hz beat + 10Hz 积分后）。
    /// 由当前树 `s2a_slice_under_test()` 实测（`motion::metric::tests::s5a_stream_fingerprint_recorded`
    /// 的 `[s5a stream]` 行）；S3b 报告记录本清单，S8b 再用最终流重基线 golden。
    /// **2026-12-08 接触标定 + A 冻结（W=0.60/line always/extra6）后重录**；
    /// 见 `notes/s3b-contact-calibration.md` §5.6–§5.7。
    pub(crate) const S3B_STREAM_SHA256: [(u64, &str); 8] = [
        (1, "7a84ebe2a14eff8f62d12bea5419801d999293eec779b889396cef03ee762e1a"),
        (2, "42e4abf7e06ed43d648df6310aa55d65d94ffdf9a093331c03bf867c9fc19f23"),
        (3, "b8ea2cf0645687662ca4cbb0cdf67f6c1223ae318491fce91d2674774c77aa64"),
        (4, "134814ec2fc5581176531b5ebb65087a4ba5f7923e6b2df9b5632e0e47daf526"),
        (5, "fb56af79847146da5baed608999f17ff6268e844f78fb5d9887f61fbb09d3f3e"),
        (6, "74e5f3f17bf0df4301be2ef7893f506eec526f90e1421607348af2b5173e024f"),
        (7, "2ec4c29f6af3850820ca118a911d3718daca687183a6889514d8bf08882b142a"),
        (8, "ebcee96bd750ce3e878d441390fcfb2eeb3cccea60b3c7b9f6d5844a2600ca94"),
    ];

    /// S3b 最终流的事件/beat 计数（与 `S3B_STREAM_SHA256` 同源；接触标定后重录）。
    pub(crate) const S3B_STREAM_COUNTS: [(u64, usize, usize); 8] = [
        (1, 24475, 23486),
        (2, 23450, 22484),
        (3, 24290, 23301),
        (4, 24135, 23125),
        (5, 23833, 22831),
        (6, 23940, 22966),
        (7, 23887, 22929),
        (8, 23846, 22872),
    ];

    /// **S3c 行为窗口**的 8 seed 全流 sha256（highlight/loose/restart_prep/dead_ball 10Hz
    /// 连续积分 + finalize 网格 + 门球参数 decision 预掷后）。由当前树
    /// `s5a_stream_fingerprint_recorded` 的 `[s5a stream]` 行实测；S8b 用最终流重基线 golden。
    ///
    /// **Stage-2 重录（2026-12-08）**：D2.2 停滞计时边界修正（`scheduler_advance` 的 A 阶段
    /// 之前 +1）+ kickoff `deterministic_flight_end` 的「≥ 事实时刻第一条事件」绑定，
    /// 改变全流 ⇒ 8/8 seed 重新实测（第一版日志 `/tmp/s3c_stream_record3.log`）。
    /// 随后官方 601–800 窗出现一次墙边投影不可行（seed 670），按「wall 失败 state」
    /// 把贴边预测提前量 0.75→0.85（见 `motion.rs` 同名常量注释）⇒ **再次重录**
    /// （`/tmp/s3c_stream_record4.log`，本仓内不可自证）。同步落盘
    /// `notes/c1a-slice-streams.json` 的 `s3c` 条目（含 Stage-1/Stage-2a/最终三列）。
    /// S3c 流指纹（S4 最终重录：高亮锚点/参与者 movers + pass 速度带修复；golden 仍待 S8b）。
pub(crate) const S3C_STREAM_SHA256: [(u64, &str); 8] = [
        (1, "f7cbba9950fde6c879618d14720efdfbc34e10cbb35e1c0af2c8a877d1b846d5"),
        (2, "1ebf56f87be3ba2ad28541600fc368afff6f6bacffb509e24e8eff6cc75ec7e5"),
        (3, "0612fa9df1d2edb4b8c017561b353599137c91ea13848a5e603ef05448d43704"),
        (4, "c2e676d190c18e495ebe871c009514727facc77bfe449464666574f3b62b65d2"),
        (5, "c9f48c4ea19d3bc3260f5cbd28329cfc662b7b1cfac95055af9047f68f8f8941"),
        (6, "952fe41b163b0ebcbebf965a2b0374db9b37153f07c73906b05ceb1866948f7d"),
        (7, "f7f87f2ae76492a16bae6648e9d72df18fb2a4adbaf17082b2315107a5f3868a"),
        (8, "d27a897a9216416cfdabb2bb7575850fa36053ae5243ae91e3dafc8b2291c82a"),
    ];

    /// S3c 流的事件/beat 计数（S4 最终重录：高亮锚点/参与者 movers + 传中速度带修复）。
    pub(crate) const S3C_STREAM_COUNTS: [(u64, usize, usize); 8] = [
        (1, 33498, 32417),
        (2, 33548, 32479),
        (3, 33457, 32398),
        (4, 33611, 32526),
        (5, 33548, 32477),
        (6, 33478, 32411),
        (7, 33406, 32357),
        (8, 33492, 32429),
    ];

    /// 零依赖 SHA-256（手写；仅测试用，作全流字节对照）。标准 FIPS 180-4。
    fn sha256_hex(data: &[u8]) -> String {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1,
            0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
            0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
            0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
            0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147,
            0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
            0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
            0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
            0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
            0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
        ];
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
            0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
        ];
        let bit_len = (data.len() as u64).wrapping_mul(8);
        let mut msg = data.to_vec();
        msg.push(0x80);
        while msg.len() % 64 != 56 {
            msg.push(0);
        }
        msg.extend_from_slice(&bit_len.to_be_bytes());
        for chunk in msg.chunks_exact(64) {
            let mut w = [0u32; 64];
            for i in 0..16 {
                w[i] = u32::from_be_bytes([
                    chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3],
                ]);
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ ((!e) & g);
                let t1 = hh
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let t2 = s0.wrapping_add(maj);
                hh = g;
                g = f;
                f = e;
                e = d.wrapping_add(t1);
                d = c;
                c = b;
                b = a;
                a = t1.wrapping_add(t2);
            }
            h[0] = h[0].wrapping_add(a);
            h[1] = h[1].wrapping_add(b);
            h[2] = h[2].wrapping_add(c);
            h[3] = h[3].wrapping_add(d);
            h[4] = h[4].wrapping_add(e);
            h[5] = h[5].wrapping_add(f);
            h[6] = h[6].wrapping_add(g);
            h[7] = h[7].wrapping_add(hh);
        }
        let mut out = String::with_capacity(64);
        for v in h {
            out.push_str(&format!("{v:08x}"));
        }
        out
    }

    /// 共用断言：当前 8 seed 的**全流原始 JSON** sha256 与 S3a 落盘值逐位相同。
    pub(crate) fn assert_s3a_stream_matches() {
        let got = s2a_slice_under_test();
        assert_eq!(got.len(), S3A_STREAM_SHA256.len(), "切片 seed 数不一致");
        for (g, &(seed, want)) in got.iter().zip(S3A_STREAM_SHA256.iter()) {
            assert_eq!(g.seed, seed);
            assert_eq!(
                g.stream_sha256, want,
                "seed {seed}: 全流 sha256 与 S3a 不同（S2b 必须行为零变化）——\
                 实得 {}，期望 {want}",
                g.stream_sha256
            );
        }
    }

    pub(crate) struct SliceMultiset {
        pub seed: u64,
        pub digest: u64,
        pub events: usize,
        pub beats: usize,
        pub type_counts: Vec<(&'static str, usize)>,
        /// 全流原始 JSON（`events_to_json`，与 wasm `simulate` 的返回串同源）的 sha256。
        pub stream_sha256: String,
    }

    /// 当前代码的 8 seed 切片多重集 + 全流 sha256（`OnceLock` 缓存：lib 的 S3a/S2b 测试
    /// 共用一次 8 场全场比赛，避免重复跑；debug 下耗时随机器负载变化，不在此写死数字）。
    pub(crate) fn s2a_slice_under_test() -> &'static [SliceMultiset] {
        static CACHE: std::sync::OnceLock<Vec<SliceMultiset>> = std::sync::OnceLock::new();
        CACHE.get_or_init(|| {
            let cfg = MatchConfig {
                match_duration_seconds: 5400.0,
                demo_mode: false,
                model_version: MODEL_VERSION,
            };
            S2A_MULTISET
                .iter()
                .map(|&(seed, ..)| {
                    let events = match_events(
                        seed,
                        cfg,
                        &mut observation::BehaviorObservationRecorder::disabled(),
                    );
                    let mut type_counts: Vec<(&'static str, usize)> = Vec::new();
                    for e in &events {
                        let name = e.type_.as_str();
                        match type_counts.iter_mut().find(|(n, _)| *n == name) {
                            Some((_, c)) => *c += 1,
                            None => type_counts.push((name, 1)),
                        }
                    }
                    type_counts.sort_by_key(|(n, _)| *n);
                    let raw = events_to_json(&events);
                    SliceMultiset {
                        seed,
                        digest: event_multiset_digest(&events),
                        events: events.len(),
                        beats: events.iter().filter(|e| e.type_ == EventType::Beat).count(),
                        type_counts,
                        stream_sha256: sha256_hex(raw.as_bytes()),
                    }
                })
                .collect()
        })
        .as_slice()
    }

    /// 共用断言：当前 8 seed 流与 S2a 的**事件/beat 多重集**逐 seed 相同。
    ///
    /// 取代 S2a 的「全流字节哈希与 S1 相同」判据（S3a 有意把 tackle 的 beat 从事件前
    /// 移到事件后 → 全流字节必变；多重集不变才是「只改序、没改内容」的证据）。
    pub(crate) fn assert_s2a_multiset_matches() {
        let got = s2a_slice_under_test();
        assert_eq!(got.len(), S2A_MULTISET.len(), "切片 seed 数不一致");
        for (g, &(seed, digest, n_events, n_beats)) in got.iter().zip(S2A_MULTISET.iter()) {
            assert_eq!(g.seed, seed);
            assert_eq!(
                g.events, n_events,
                "seed {seed}: 事件数 {} != S2a {n_events}",
                g.events
            );
            assert_eq!(
                g.beats, n_beats,
                "seed {seed}: beat 数 {} != S2a {n_beats}",
                g.beats
            );
            assert_eq!(
                g.digest, digest,
                "seed {seed}: 事件/beat 多重集与 S2a 不同（顺序无关指纹）——\
                 除 tackle 同 t 变序外，内容/时间戳不得漂移"
            );
        }
    }

    #[test]
    #[ignore = "S2c 行为窗口后失效；S3a 证据见 notes/c1a-slice-streams.json"]
    fn scheduler_preserves_event_beat_multiset() {
        assert_s2a_multiset_matches();
        for s in s2a_slice_under_test() {
            println!(
                "[s3a multiset] seed={} events={} beats={} digest={:016x} types={:?}",
                s.seed, s.events, s.beats, s.digest, s.type_counts
            );
        }
    }

    // ==== C1a S2b：分离插桩（只计数/报告，行为零变化） ====

    /// 自证 `sha256_hex` 实现正确（否则全流对照可能“绿”得没有判别力）。
    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        // NIST 多块向量（56 B ⇒ 补长后跨 2 个 64B 块；防止单块实现蒙混过关）。
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    #[ignore = "S2c 行为窗口后失效；S3a 证据见 notes/c1a-slice-streams.json"]
    fn stream_fingerprint_equals_s3a() {
        assert_s3a_stream_matches();
        for s in s2a_slice_under_test() {
            println!(
                "[s3a stream] seed={} sha256={} events={} beats={}",
                s.seed, s.stream_sha256, s.events, s.beats
            );
        }
    }

    #[test]
    #[ignore = "S2c 行为窗口后失效；S3a 证据见 notes/c1a-slice-streams.json"]
    fn separation_instrumentation_does_not_change_stream() {
        // 同 seed 与**前一切片 S3a** 的 8 个全流 sha256 逐位相同（原始 JSON 串，不 parse/
        // re-stringify）。插桩若改变任何位置/事件，这里必红。
        assert_s3a_stream_matches();
    }

    /// S2b：22 人基线场景——沿 y=0.05 排开、相邻同队 2.625m（≥2.2m，互不干扰）。
    /// 调用方覆盖指定 id 的起点/终点；其余球员静止在基线。
    fn separation_scene(
        overrides: &[(usize, (f64, f64), (f64, f64))],
    ) -> ([(f64, f64); 22], [(f64, f64); 22]) {
        let mut starts = [(0.5, 0.5); 22];
        let mut pos = [(0.5, 0.5); 22];
        for i in 0..22usize {
            let p = (0.03 + 0.025 * i as f64, 0.05);
            starts[i] = p;
            pos[i] = p;
        }
        for &(i, s, p) in overrides {
            starts[i] = s;
            pos[i] = p;
        }
        (starts, pos)
    }

    /// 以球场中心为原点的米制偏移 → 归一化坐标。
    fn meter_point(dx_m: f64, dy_m: f64) -> (f64, f64) {
        (0.5 + dx_m / PITCH_LENGTH_M, 0.5 + dy_m / PITCH_WIDTH_M)
    }

    #[test]
    fn separation_instrumentation_counts() {
        let sent_off = [false; 22];
        let frozen = [false; 22];
        let swept = [false; 22];

        // 1) 端点分离：同队 1/2 终点相距 1.36m < 2.2m。
        let (starts, mut pos) = separation_scene(&[
            (1, (0.5, 0.40), (0.5, 0.40)),
            (2, (0.5, 0.42), (0.5, 0.42)),
        ]);
        let mut t = SeparationTally::default();
        separate_same_team_m_tallied(
            &starts, &mut pos, &sent_off, &frozen, &swept, &mut t, DECISION_DT,
        );
        // pair 双侧都被推动 ⇒ 精确记 2（不是「至少一次」）。
        assert_eq!(t.projection_count, 2, "端点分离 pair 双侧应精确计 2（{t:?}）");
        assert!(t.correction_max_m > 0.0, "端点分离应记录修正量（{t:?}）");
        let endpoint = t;

        // 2) 拍内扫掠：两条轨迹对穿（端点合规、路径中点重合）。
        let (starts, mut pos) = separation_scene(&[
            (1, (0.25, 0.5), (0.75, 0.5)),
            (2, (0.75, 0.5), (0.25, 0.5)),
        ]);
        let mut t = SeparationTally::default();
        separate_same_team_m_tallied(
            &starts, &mut pos, &sent_off, &frozen, &swept, &mut t, DECISION_DT,
        );
        // pair 双侧都被侧推 ⇒ 精确记 2。
        assert_eq!(t.sweep_count, 2, "拍内扫掠 pair 双侧应精确计 2（{t:?}）");
        assert_eq!(t.projection_count, 0, "端点合规不应触发端点分离（{t:?}）");
        assert!(t.correction_max_m > 0.0, "扫掠应记录修正量（{t:?}）");
        let sweep = t;

        // 3) 兜底 rescue：id1 被 4 名冻结队友夹击，主循环预算耗尽后仍残留违规。
        let (starts, mut pos) = separation_scene(&[
            (1, meter_point(0.0, 0.0), meter_point(0.0, 0.0)),
            (2, meter_point(0.5, 0.0), meter_point(0.5, 0.0)),
            (3, meter_point(-2.0, 0.0), meter_point(-2.0, 0.0)),
            (4, meter_point(-4.0, 0.0), meter_point(-4.0, 0.0)),
            (5, meter_point(-6.0, 0.0), meter_point(-6.0, 0.0)),
        ]);
        let mut frozen_rescue = [false; 22];
        for id in 2..=5 {
            frozen_rescue[id] = true;
        }
        let mut t = SeparationTally::default();
        separate_same_team_m_tallied(
            &starts, &mut pos, &sent_off, &frozen_rescue, &swept, &mut t, DECISION_DT,
        );
        assert!(t.rescue_count > 0, "兜底 rescue 触发应计数（{t:?}）");
        let rescue = t;

        // 4) 反例：全员合规且静止 ⇒ 三类计数、超预算与修正量均为 0。
        let (starts, mut pos) = separation_scene(&[]);
        let mut t = SeparationTally::default();
        separate_same_team_m_tallied(
            &starts, &mut pos, &sent_off, &frozen, &swept, &mut t, DECISION_DT,
        );
        assert_eq!(t.projection_count, 0, "反例不应有端点分离（{t:?}）");
        assert_eq!(t.sweep_count, 0, "反例不应有扫掠（{t:?}）");
        assert_eq!(t.rescue_count, 0, "反例不应有 rescue（{t:?}）");
        assert_eq!(t.over_amax_count, 0, "反例不应有超预算（{t:?}）");
        assert_eq!(t.correction_max_m, 0.0, "反例修正量应为 0（{t:?}）");
        assert_eq!(t.push_candidates, 0, "反例不应有 B 候选（{t:?}）");

        println!(
            "[separation counts] endpoint={endpoint:?} sweep={sweep:?} rescue={rescue:?}"
        );
    }

    #[test]
    fn separation_over_budget_reported_not_enforced() {
        // 名称保留（S2b 遗产），S5a 起语义迁移为「**硬预算生效**，观测口径只报告」：
        // - solver 端点/sweep/rescue 三路径的分离修正经
        //   `motion::apply_separation_correction` 限到 `A_MAX·dt²`（2Hz dt=0.5 ⇒ 2m/人/调用）；
        // - 旧 6.6m/拍无预算路径删除：本 fixture 原始几何需要 10.619m 净位移，现只能推
        //   预算内份额，剩余置 `constraint_infeasible`（S5a 2Hz 只报告/计数）。
        // - `observe_call` 的决策拍观测口径仍只记录，不参与判门（下方 0.2m/0.1s 反证）。
        let sent_off = [false; 22];
        let swept = [false; 22];
        let mut frozen = [false; 22];
        frozen[2] = true; // id2 冻结，只让 id1 承担扫掠修正
        // id1 从 id2 左侧 2.2m 出发、终点在右侧 4.4m（轨迹从 id2 身上穿过）。
        // 旧实现净扫掠位移 10.619m；S5a 预算 2m/人/调用。
        let (starts, pos0) = separation_scene(&[
            (1, meter_point(-2.2, 0.0), meter_point(4.4, 0.0)),
            (2, meter_point(0.0, 0.0), meter_point(0.0, 0.0)),
        ]);

        // 未插桩版本（包装器用丢弃 tally）与插桩版本必须逐位相同。
        let mut pos_plain = pos0;
        separate_same_team_m(&starts, &mut pos_plain, &sent_off, &frozen, &swept);
        let mut pos_tallied = pos0;
        let mut t = SeparationTally::default();
        separate_same_team_m_tallied(
            &starts, &mut pos_tallied, &sent_off, &frozen, &swept, &mut t, DECISION_DT,
        );
        // 逐位比较（`==` 对 -0.0/NaN 语义宽松；这里要求 bit-identical）。
        let bits = |p: &[(f64, f64); 22]| -> Vec<u64> {
            p.iter().flat_map(|&(x, y)| [x.to_bits(), y.to_bits()]).collect()
        };
        assert_eq!(
            bits(&pos_plain),
            bits(&pos_tallied),
            "插桩不得改变任何位置（only-read after-before，逐位相同）"
        );

        let disp = same_team_dist_m(pos0[1], pos_tallied[1]);
        let budget_m = A_MAX * DECISION_DT * DECISION_DT; // 8×0.25 = 2m
        assert!(
            disp <= budget_m + 1e-9,
            "S5a 硬预算失效：|Δpos_sep|={disp:.6}m > A_MAX·dt²={budget_m}m"
        );
        assert!(disp > 0.0, "预算内仍应应用可得份额（不是静默丢弃）");
        assert!(
            t.constraint_infeasible_count > 0,
            "旧 10.6m 修正被预算截断后必须记 constraint_infeasible（{t:?}）"
        );
        // D4.4 硬口径（0.08m）作为定位量仍报：2m > 0.08m。
        assert!(
            t.over_budget_substep_count > 0,
            "硬口径定位计数应 >0（{t:?}）"
        );
        // 2m/0.5s = 4m/s **不超**决策拍观测口径（阈值 A_MAX·dt=4m），证明未混用。
        assert_eq!(
            t.over_amax_count, 0,
            "2m/0.5s = 4m/s 不应被决策拍观测口径计为超预算（{t:?}）"
        );
        assert_eq!(
            t.push_candidates, 0,
            "预算内修正远低于 B 的 22 m/s 候选（{t:?}）"
        );

        // plan S3b 例：同一 0.2m/0.1s fixture 两口径分开断言——
        // 硬口径（0.2 > A_MAX·SIM_DT²=0.08m）报；决策拍观测口径（0.2 < 0.8m）不报。
        let entry = [(0.5, 0.5); 22];
        let mut exit = entry;
        exit[1] = (0.5 + 0.2 / PITCH_LENGTH_M, 0.5);
        let mut t2 = SeparationTally::default();
        t2.observe_call(&entry, &exit, &sent_off, SIM_DT);
        assert_eq!(
            t2.over_budget_substep_count, 1,
            "0.2m/0.1s 应被硬口径报告（0.2 > 0.08m；{t2:?}）"
        );
        assert_eq!(
            t2.over_amax_count, 0,
            "0.2m/0.1s 不应被决策拍观测口径报告（0.2 < 0.8m；{t2:?}）"
        );

        // 反证：决策拍观测口径（A_MAX·DECISION_DT=4m）会漏掉 0.2m/1.0m 的**子步**超预算；
        // 硬门只认 `apply_separation_correction`（0.08m）。
        for requested_m in [0.2_f64, 1.0] {
            let out = motion::apply_separation_correction(
                (0.0, 0.0),
                (0.0, 0.0),
                (requested_m / SIM_DT, 0.0),
                SIM_DT,
            );
            assert!(out.feasible, "{requested_m}m/0.1s 的运动阶段本身未超预算");
            assert!(
                out.clipped,
                "{requested_m}m/0.1s 必须被硬预算裁剪（> {:.3}m）",
                A_MAX * SIM_DT * SIM_DT
            );
            let applied_m = (out.applied_delta_v.0 * SIM_DT).abs();
            assert!(
                (applied_m - A_MAX * SIM_DT * SIM_DT).abs() < 1e-12,
                "{requested_m}m/0.1s 应恰好裁到 0.08m（实 {applied_m:.6}m）"
            );
            assert!(
                requested_m <= A_MAX * DECISION_DT,
                "反证前提：{requested_m}m 低于决策拍观测阈值 4m — 只有硬口径能抓"
            );
        }

        println!(
            "[separation over-budget] S5a budget |Δpos|={disp:.3}m \
             budget={budget_m:.1}m infeasible={} shrink={} hard_count={} \
             observation_count={} tally={t:?}",
            t.constraint_infeasible_count,
            t.shrink_count,
            t.over_budget_substep_count,
            t.over_amax_count
        );
    }

    #[test]
    fn separation_push_candidate_b_scope() {
        // B 应急预算 = `SAME_TEAM_MIN_DIST_M / SIM_DT` = 22 m/s；候选按当前 dt 换算。
        let entry = [(0.5, 0.5); 22];
        let sent_off = [false; 22];

        let moved = |m: f64| {
            let mut exit = entry;
            exit[1] = (0.5 + m / PITCH_LENGTH_M, 0.5);
            exit
        };

        // 12m / 0.5s = 24 m/s > 22 ⇒ B 候选；同时 12m > A_MAX·dt=4m ⇒ 超预算。
        let mut t = SeparationTally::default();
        t.observe_call(&entry, &moved(12.0), &sent_off, DECISION_DT);
        assert_eq!(t.push_candidates, 1, "24 m/s 应记 B 候选（{t:?}）");
        assert_eq!(t.over_amax_count, 1, "12m > 4m 应记超预算（{t:?}）");

        // 10.6m / 0.5s = 21.2 m/s < 22 ⇒ 非 B 候选（仍是 A_MAX 超预算）。
        let mut t = SeparationTally::default();
        t.observe_call(&entry, &moved(10.6), &sent_off, DECISION_DT);
        assert_eq!(t.push_candidates, 0, "21.2 m/s 低于 B 预算（{t:?}）");
        assert_eq!(t.over_amax_count, 1, "10.6m > 4m 应记超预算（{t:?}）");

        // 0.1s 子步：2.3m/0.1s = 23 m/s ⇒ 候选；2.1m/0.1s = 21 m/s ⇒ 非候选。
        let mut t = SeparationTally::default();
        t.observe_call(&entry, &moved(2.3), &sent_off, SIM_DT);
        assert_eq!(t.push_candidates, 1, "23 m/s 应记 B 候选（{t:?}）");
        let mut t = SeparationTally::default();
        t.observe_call(&entry, &moved(2.1), &sent_off, SIM_DT);
        assert_eq!(t.push_candidates, 0, "21 m/s 低于 B 预算（{t:?}）");
    }

    #[test]
    fn separation_instrumentation_hard_budget_substep() {
        // plan S3b 例：0.2m / 0.1s ⇒ Δv=2 m/s。两套口径必须分开：
        // - D4.4 硬口径：|Δpos| ≤ A_MAX·SIM_DT² = 0.08m ⇒ 超 0.12m，必报；
        // - 决策拍观测口径：|Δpos| > A_MAX·dt（dt=0.1 ⇒ 0.8m）⇒ 不报。
        // 若用观测口径当硬门，会漏掉这个 2 m/s 的子步超预算。
        let entry = [(0.5, 0.5); 22];
        let sent_off = [false; 22];
        let mut exit = entry;
        exit[1] = (0.5 + 0.2 / PITCH_LENGTH_M, 0.5);

        let mut t = SeparationTally::default();
        t.observe_call(&entry, &exit, &sent_off, SIM_DT);
        assert_eq!(
            t.over_budget_substep_count, 1,
            "硬口径应报告 0.2m > 0.08m（{t:?}）"
        );
        assert!(
            (t.over_budget_substep_m - 0.12).abs() < 1e-12,
            "硬口径超出量应为 0.2−0.08=0.12m（{t:?}）"
        );
        assert_eq!(
            t.over_amax_count, 0,
            "观测口径在 dt=0.1 的阈值是 A_MAX·dt=0.8m，0.2m 不应报（{t:?}）"
        );
        assert_eq!(t.over_amax_m, 0.0);

        // 同一 0.2m 位移按 2Hz 观测拍传入：硬口径仍报，观测口径（阈值 4m）仍不报。
        let mut t2 = SeparationTally::default();
        t2.observe_call(&entry, &exit, &sent_off, DECISION_DT);
        assert_eq!(t2.over_budget_substep_count, 1);
        assert_eq!(t2.over_amax_count, 0, "观测口径在 dt=0.5 的阈值是 4m（{t2:?}）");
        println!(
            "[separation hard-substep] 0.2m/0.1s: hard_count={} hard_excess={:.3}m \
             observation_count={} observation_excess={:.3}m",
            t.over_budget_substep_count, t.over_budget_substep_m,
            t.over_amax_count, t.over_amax_m
        );
    }

    #[test]
    fn separation_budget_all_paths() {
        // S5a：端点 / sweep / rescue 三路径的分离修正都只能 ≤ A_MAX·dt²
        // （SIM_DT=0.1 ⇒ 0.08m/人/调用）。旧 6.6m/拍预算若残留，三条断言必红。
        let dt = SIM_DT;
        let budget_m = A_MAX * dt * dt; // 0.08
        let sent_off = [false; 22];
        let frozen = [false; 22];
        let swept = [false; 22];
        let max_disp = |entry: &[(f64, f64); 22], exit: &[(f64, f64); 22]| {
            (0..22usize)
                .map(|id| same_team_dist_m(entry[id], exit[id]))
                .fold(0.0f64, f64::max)
        };

        // 1) 端点：1.36m pair（需 0.42m/人）在 0.08m 预算内只能推一小份。
        let (starts, mut pos) = separation_scene(&[
            (1, (0.5, 0.40), (0.5, 0.40)),
            (2, (0.5, 0.42), (0.5, 0.42)),
        ]);
        let entry = pos;
        let mut endpoint = SeparationTally::default();
        separate_same_team_m_tallied(
            &starts, &mut pos, &sent_off, &frozen, &swept, &mut endpoint, dt,
        );
        let endpoint_disp = max_disp(&entry, &pos);
        assert!(
            endpoint_disp <= budget_m + 1e-9,
            "端点路径超 A_MAX·dt²：{endpoint_disp:.6}m > {budget_m}m（{endpoint:?}）"
        );
        assert!(endpoint.projection_count > 0, "端点路径应触发（{endpoint:?}）");
        assert!(
            endpoint.constraint_infeasible_count > 0,
            "0.42m 需求在 0.08m 预算内不可行，必须记 constraint_infeasible（{endpoint:?}）"
        );

        // 2) sweep：两条拍内轨迹对穿（端点合规），侧推同样受 0.08m 预算。
        let (starts, mut pos) = separation_scene(&[
            (1, (0.25, 0.5), (0.75, 0.5)),
            (2, (0.75, 0.5), (0.25, 0.5)),
        ]);
        let entry = pos;
        let mut sweep = SeparationTally::default();
        separate_same_team_m_tallied(
            &starts, &mut pos, &sent_off, &frozen, &swept, &mut sweep, dt,
        );
        let sweep_disp = max_disp(&entry, &pos);
        assert!(
            sweep_disp <= budget_m + 1e-9,
            "sweep 路径超 A_MAX·dt²：{sweep_disp:.6}m > {budget_m}m（{sweep:?}）"
        );
        assert!(sweep.sweep_count > 0, "sweep 路径应触发（{sweep:?}）");
        assert!(
            sweep.constraint_infeasible_count > 0,
            "对穿轨迹在 0.08m 预算内不可收敛，必须记 constraint_infeasible（{sweep:?}）"
        );

        // 3) rescue：4 名冻结队友夹击；兜底也只能在预算内推。
        let (starts, mut pos) = separation_scene(&[
            (1, meter_point(0.0, 0.0), meter_point(0.0, 0.0)),
            (2, meter_point(0.5, 0.0), meter_point(0.5, 0.0)),
            (3, meter_point(-2.0, 0.0), meter_point(-2.0, 0.0)),
            (4, meter_point(-4.0, 0.0), meter_point(-4.0, 0.0)),
            (5, meter_point(-6.0, 0.0), meter_point(-6.0, 0.0)),
        ]);
        let mut frozen_rescue = [false; 22];
        for id in 2..=5 {
            frozen_rescue[id] = true;
        }
        let entry = pos;
        let mut rescue = SeparationTally::default();
        separate_same_team_m_tallied(
            &starts, &mut pos, &sent_off, &frozen_rescue, &swept, &mut rescue, dt,
        );
        let rescue_disp = max_disp(&entry, &pos);
        assert!(
            rescue_disp <= budget_m + 1e-9,
            "rescue 路径超 A_MAX·dt²：{rescue_disp:.6}m > {budget_m}m（{rescue:?}）"
        );
        assert!(rescue.rescue_count > 0, "rescue 路径应触发（{rescue:?}）");
        assert!(
            rescue.constraint_infeasible_count > 0,
            "预算耗尽后仍违规，必须记 constraint_infeasible（{rescue:?}）"
        );

        println!(
            "[separation budget all paths] budget={budget_m:.3}m endpoint={endpoint_disp:.4}m \
             sweep={sweep_disp:.4}m rescue={rescue_disp:.4}m \
             infeasible(e/s/r)={}/{}/{} shrink={}/{}/{}",
            endpoint.constraint_infeasible_count,
            sweep.constraint_infeasible_count,
            rescue.constraint_infeasible_count,
            endpoint.shrink_count, sweep.shrink_count, rescue.shrink_count
        );
    }

    #[test]
    fn projection_budget_enforced_hard() {
        // S5a 硬门**只认** `motion::apply_separation_correction` 的
        // `|Δv| ≤ A_MAX·dt`（等价 `|Δpos| ≤ A_MAX·dt²`，SIM_DT=0.1 ⇒ 0.08m）。
        // 0.2m/0.1s 与 1.0m/0.1s 都必须判超；S2b 的决策拍观测阈值（4m@2Hz / 0.8m@0.1s）
        // 对两者都不报——不得用观测口径替代硬门。
        let dt = SIM_DT;
        let budget_m = A_MAX * dt * dt;
        for requested_m in [0.2_f64, 1.0] {
            let out = motion::apply_separation_correction(
                (0.0, 0.0),
                (0.0, 0.0),
                (requested_m / dt, 0.0),
                dt,
            );
            assert!(out.feasible);
            assert!(
                out.clipped,
                "{requested_m}m/0.1s（Δv={:.1} m/s）必须被硬预算裁剪",
                requested_m / dt
            );
            let applied_pos = (out.applied_delta_v.0 * dt).abs();
            assert!(
                (applied_pos - budget_m).abs() < 1e-12,
                "{requested_m}m 应恰裁到 {budget_m:.3}m（实 {applied_pos:.6}m）"
            );
            // 反证：**决策拍**观测口径（A_MAX·DECISION_DT=4m）对 0.2m/1.0m 都不报，
            // 只有硬门口径能抓；0.2m 在 dt=0.1 的观测口径（0.8m）下也不报。
            assert!(requested_m <= A_MAX * DECISION_DT);
            let entry = [(0.5, 0.5); 22];
            let mut exit = entry;
            exit[1] = (0.5 + requested_m / PITCH_LENGTH_M, 0.5);
            let mut obs_decision = SeparationTally::default();
            obs_decision.observe_call(&entry, &exit, &[false; 22], DECISION_DT);
            assert_eq!(
                obs_decision.over_amax_count, 0,
                "{requested_m}m 在决策拍观测口径 {:.1}m 下不应计数（{obs_decision:?}）",
                A_MAX * DECISION_DT
            );
            if requested_m < A_MAX * dt {
                let mut obs_sub = SeparationTally::default();
                obs_sub.observe_call(&entry, &exit, &[false; 22], dt);
                assert_eq!(
                    obs_sub.over_amax_count, 0,
                    "{requested_m}m 在 dt=0.1 观测口径 {:.1}m 下不应计数（{obs_sub:?}）",
                    A_MAX * dt
                );
            }
        }

        // 真实 solver 路径：2.0m pair（缺 0.2m）在 0.1s 预算下只能推到 2.08m 量级，
        // 且记不可行——证明不是只在纯函数上做样子。
        let sent_off = [false; 22];
        let frozen = [false; 22];
        let swept = [false; 22];
        let (starts, mut pos) = separation_scene(&[
            (1, meter_point(0.0, 0.0), meter_point(0.0, 0.0)),
            (2, meter_point(2.0, 0.0), meter_point(2.0, 0.0)),
        ]);
        let entry = pos;
        let mut t = SeparationTally::default();
        separate_same_team_m_tallied(
            &starts, &mut pos, &sent_off, &frozen, &swept, &mut t, dt,
        );
        let d0 = same_team_dist_m(entry[1], entry[2]);
        let d1 = same_team_dist_m(pos[1], pos[2]);
        let disp1 = same_team_dist_m(entry[1], pos[1]);
        let disp2 = same_team_dist_m(entry[2], pos[2]);
        assert!((d0 - 2.0).abs() < 1e-9, "构造应先违规 2.0m（实 {d0:.6}）");
        assert!(
            disp1 <= budget_m + 1e-9 && disp2 <= budget_m + 1e-9,
            "单人分离位移超预算：{disp1:.6}/{disp2:.6}m > {budget_m:.6}m"
        );
        assert!(d1 < SAME_TEAM_MIN_DIST_M, "0.2m 缺口不应被一次性补齐（实 {d1:.4}m）");
        assert!(t.constraint_infeasible_count > 0, "必须记 constraint_infeasible（{t:?}）");
        println!(
            "[projection hard budget] 0.2m/0.1s & 1.0m/0.1s clipped to {budget_m:.3}m; \
             solver 2.0m pair -> {d1:.4}m, infeasible={}",
            t.constraint_infeasible_count
        );
    }

    #[test]
    fn over_budget_marks_infeasible_not_push() {
        // 超预算时**不得静默推端点**：1.0m pair（缺 1.2m）在 0.1s 预算内每侧只推
        // ≤0.08m，终态仍 <2.2m，并记录 pair/量。
        let dt = SIM_DT;
        let budget_m = A_MAX * dt * dt;
        let sent_off = [false; 22];
        let frozen = [false; 22];
        let swept = [false; 22];
        let (starts, mut pos) = separation_scene(&[
            (1, meter_point(0.0, 0.0), meter_point(0.0, 0.0)),
            (2, meter_point(1.0, 0.0), meter_point(1.0, 0.0)),
        ]);
        let entry = pos;
        let mut t = SeparationTally::default();
        separate_same_team_m_tallied(
            &starts, &mut pos, &sent_off, &frozen, &swept, &mut t, dt,
        );
        let d1 = same_team_dist_m(entry[1], pos[1]);
        let d2 = same_team_dist_m(entry[2], pos[2]);
        assert!(
            d1 <= budget_m + 1e-9 && d2 <= budget_m + 1e-9,
            "超预算时仍推了 |Δpos|>0.08m：{d1:.6}/{d2:.6}"
        );
        let final_d = same_team_dist_m(pos[1], pos[2]);
        assert!(
            final_d > 1.0 && final_d < SAME_TEAM_MIN_DIST_M,
            "终态应只改善预算内份额、仍 <2.2m（实 {final_d:.4}m）"
        );
        assert!(
            t.constraint_infeasible_count > 0,
            "超预算残留必须记 constraint_infeasible（{t:?}）"
        );
        assert_eq!(
            t.constraint_infeasible_pair,
            Some((1, 2)),
            "不可行 pair 应带 (小 id, 大 id)（{t:?}）"
        );
        assert!(
            t.constraint_infeasible_m > 1.0,
            "不可行量应是残留缺口（{t:?}）"
        );
        println!(
            "[over budget] 1.0m pair -> {final_d:.4}m (Δ {:.4}/{:.4}m, budget {budget_m:.3}m) \
             infeasible_pair={:?} gap={:.3}m",
            d1, d2, t.constraint_infeasible_pair, t.constraint_infeasible_m
        );
    }

    #[test]
    fn separation_target_point_tally_wired() {
        // 生产单点终点路径（separate_target_points）必须把 tally 写回 MatchState，
        // 而不是写进被丢弃的局部 tally（commit 路径非零不能替代这一条）。
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.pos[1] = (0.4, 0.5);
        st.pos[2] = (0.4, 0.5); // 同队重叠
        let before = st.separation_tally.projection_count;
        let (x, y) = separate_target_point(&mut st, 1, (0.4, 0.5));
        assert!(
            st.separation_tally.projection_count > before,
            "目标点分离的 tally 未写回 MatchState（before={before}, after={}）",
            st.separation_tally.projection_count
        );
        let d = same_team_dist_m((x, y), st.pos[2]);
        assert!(
            d >= SAME_TEAM_MIN_DIST_M - SAME_TEAM_EPS,
            "目标点分离几何应保持 ≥ {SAME_TEAM_MIN_DIST_M}m（实 {d:.4}m）"
        );
    }

    #[test]
    fn tackle_settle_teammate_push_respects_budget() {
        // S5a High 修复：tackle 结算点的“推同队队友”路径曾直接 `st.pos=np`（一次可推
        // 2.2m），绕过预算。现在必须经 `SeparationPushBudget`；0.1s 子步预算 0.08m。
        let mut pos = [(0.5, 0.5); 22];
        for i in 0..22usize {
            pos[i] = (0.03 + 0.025 * i as f64, 0.85); // 其余人远离结算点
        }
        let pushed_from = meter_point(0.0, 0.0);
        pos[1] = pushed_from; // victim（被 skip）
        pos[2] = meter_point(0.5, 0.0); // 同队队友距结算点 0.5m（缺 1.7m）
        let entry = pos;
        let mut last_emitted = pos;
        let sent_off = [false; 22];
        let mut tally = SeparationTally::default();
        let pushed = push_settle_teammates_within_budget(
            &mut pos,
            &mut last_emitted,
            &sent_off,
            pushed_from,
            1,  // victim（home）
            12, // def（away）
            SIM_DT,
            &mut tally,
        );
        let budget_m = A_MAX * SIM_DT * SIM_DT;
        let d = same_team_dist_m(entry[2], pos[2]);
        assert!(
            d <= budget_m + 1e-9,
            "tackle 结算点推队友超预算：|Δpos|={d:.6}m > {budget_m:.3}m"
        );
        assert_eq!(pushed.len(), 1, "应恰好补一条被推开的队友 mover（{pushed:?}）");
        assert_eq!(pushed[0].id, 2);
        assert_eq!(pushed[0].to_x, pos[2].0);
        assert_eq!(pushed[0].to_y, pos[2].1);
        assert!(tally.projection_count > 0, "预算化推送应计数（{tally:?}）");
        assert!(
            tally.constraint_infeasible_count > 0,
            "0.5m→2.2m 在 0.08m 子步预算内不可行，必须记 constraint_infeasible（{tally:?}）"
        );
        assert!(
            same_team_dist_m(pushed_from, pos[2]) < SAME_TEAM_MIN_DIST_M,
            "预算内不得假装已推满 2.2m（实 {:.4}m）",
            same_team_dist_m(pushed_from, pos[2])
        );
        println!(
            "[tackle settle budget] |Δpos|={d:.4}m budget={budget_m:.3}m \
             infeasible={} pushed={pushed:?}",
            tally.constraint_infeasible_count
        );
    }

    #[test]
    fn separation_commit_beat_positions_tally_wired() {
        // `commit_beat_positions`（mover/extras 统一提交路径）必须把 tally 写回 MatchState；
        // 整场只断言 projection>0 可能被目标点路径满足，故这里隔离 commit 路径。
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.pos[1] = (0.4, 0.5);
        st.pos[2] = (0.4, 0.5); // 同队重叠
        let mut movers = vec![Mover {
            id: 1,
            from_x: 0.4,
            from_y: 0.5,
            to_x: 0.4,
            to_y: 0.5,
            speed: RUN_SPEED_MS,
            action: "run".to_string(),
        }];
        let before = st.separation_tally.projection_count;
        commit_beat_positions(&mut st, &mut movers, &[], &[]);
        assert!(
            st.separation_tally.projection_count > before,
            "commit 路径的 tally 未写回 MatchState（before={before}, after={}）",
            st.separation_tally.projection_count
        );
        let d = same_team_dist_m(st.pos[1], st.pos[2]);
        assert!(
            d >= SAME_TEAM_MIN_DIST_M - SAME_TEAM_EPS,
            "commit 路径分离几何应保持 ≥ {SAME_TEAM_MIN_DIST_M}m（实 {d:.4}m）"
        );
    }

    #[test]
    fn full_match_same_team_spacing_ge_2m() {
        // C1a S3c：全状态 10Hz 后本测试成为**硬门**（`at_or_below_2.0 == 0` 且
        // `worst >= 2.0m`）。走生产 scheduler（`match_events_with_probe`），不再用
        // legacy `tick` 2Hz 路径；同时断言投影硬门为 0（非空转证据）。
        let seed = 1u64;
        let dur = 5400.0;
        let (events, probe) = probe_run(seed, dur, false);
        assert!(
            probe.substeps > 10_000,
            "整场 10Hz 子步样本不足（{}）——测试空转",
            probe.substeps
        );
        assert_eq!(
            probe.projection_triggers, 0,
            "整场出现投影触发（first_t={:?} pair={:?} amt={:.4}m）",
            probe.first_projection_t, probe.first_projection_pair, probe.first_projection_amount_m
        );
        assert_eq!(
            probe.constraint_infeasible_count, 0,
            "整场出现分离不可行（first_t={:?} pair={:?} amt={:.4}m）",
            probe.first_infeasible_t, probe.first_infeasible_pair, probe.first_infeasible_amount_m
        );

        let s = events_to_json(&events);
        let pts = emission_points(&s);
        let mut by_t: std::collections::BTreeMap<i64, Vec<(i32, f64, f64)>> =
            std::collections::BTreeMap::new();
        for (tt, id, x, y) in pts {
            by_t.entry((tt * 1000.0).round() as i64).or_default().push((id, x, y));
        }
        let mut checked = 0usize;
        let mut worst = f64::MAX;
        let mut worst_at = String::new();
        let mut below_2_0 = 0usize;
        let mut below_2_2 = 0usize;
        for (tick_key, list) in &by_t {
            for i in 0..list.len() {
                for j in i + 1..list.len() {
                    let (ia, xa, ya) = list[i];
                    let (ib, xb, yb) = list[j];
                    if ia < 0 || ib < 0 || (ia <= 10) != (ib <= 10) {
                        continue;
                    }
                    let d = distance_meters((xa, ya), (xb, yb));
                    checked += 1;
                    if d < SAME_TEAM_MIN_DIST_M {
                        below_2_2 += 1;
                    }
                    if d <= SAME_TEAM_OVERLAP_MIN_M {
                        below_2_0 += 1;
                    }
                    if d < worst {
                        worst = d;
                        worst_at = format!(
                            "t={:.3}s id{}/{}",
                            *tick_key as f64 / 1000.0,
                            ia,
                            ib
                        );
                    }
                }
            }
        }
        assert!(checked > 10_000, "整场应检查足够多同队发射 pair（{checked}）");
        println!(
            "[full match spacing][S3c hard] seed={seed} worst={worst:.4}m ({worst_at}) \
             checked={checked} below_2.2={below_2_2} at_or_below_2.0={below_2_0} \
             substeps={} boundary_infeasible={}",
            probe.substeps, probe.boundary_infeasible_count
        );
        assert_eq!(
            below_2_0, 0,
            "整场出现 ≤{SAME_TEAM_OVERLAP_MIN_M}m 的同队发射 pair（worst={worst:.4}m {worst_at}）"
        );
        assert!(
            worst >= SAME_TEAM_OVERLAP_MIN_M,
            "整场同队发射 worst={worst:.4}m < {SAME_TEAM_OVERLAP_MIN_M}m（{worst_at}）"
        );
    }

    /// S5a：10Hz 预演 harness —— 用 production tick 的每拍决策目标，在 `SIM_DT` 子步上
    /// 跑 `motion::integrate_substeps_masked`（层 2 预测 + 层 3 投影硬预算），统计
    /// `projection_triggers`。**这是 S5a 的 20-seed 门**；S3b 用实际 scheduler 复跑。
    ///
    /// - 只预演 S3b 会切换的状态（`carrier>=0` 且无 highlight/loose/dead_ball/restart_prep），
    ///   排除罚下球员；carrier 用本拍 main 的终点作为目标参与（层 3 要求 carrier 可被推）。
    /// - **连续积分**：开放比赛内 shadow 位置/速度跨 decision 窗口保留；进入
    ///   highlight/loose/dead/restart 时失效，下一次开放比赛从 production 拍前位置重置。
    /// - **入场清理**：2Hz 切片的发射位置恰在 2.2m，10Hz 第一个子步从零速度起步会被起步
    ///   加速度吃掉大部分预算；重置时用同一层 3 硬预算推到 `2.2 + 0.05m` 缓冲。
    ///   该清理的 pair/不可行单独记 `entry_*`，**不计入** `projection_triggers`。
    /// - 20 seed 全为 0 才通过；首个触发即停止并报告 seed/t/pair/量。
    #[test]
    #[ignore = "S5a 2Hz 预演门（用 legacy tick 的 production 目标）；S3b 起由实际 10Hz scheduler 的 s3b_actual_10hz_projection_zero_over_20_seeds 复跑"]
    fn projection_trigger_zero_over_20_seeds_harness() {
        const SEEDS: u64 = 20;
        const DUR: f64 = 5400.0;
        let mut lines: Vec<String> = Vec::new();
        let mut first_failure: Option<String> = None;
        let mut total_pred_pairs = 0u64;
        let mut total_pred_corrections = 0u64;
        let mut total_entry_pairs = 0u64;
        for seed in 1..=SEEDS {
            let (mut st, mut rng, mut events) = fresh_match(seed);
            let mut t = DECISION_DT;
            let mut triggers = 0u64;
            let mut pred_pairs = 0u64;
            let mut pred_corrections = 0u64;
            let mut harness_infeasible = 0u64;
            let mut entry_pairs = 0u64;
            let mut entry_infeasible = 0u64;
            let mut entry_max_m = 0.0f64;
            let mut failure_detail = String::new();
            // S3b 是**连续积分**：子步位置/速度跨 decision 窗口保留，不能每拍把位置锚回
            // production 再用零速度重启（那会把第一个子步的加速度预算全花在起步上）。
            // harness 因此维护一份 shadow motion：开放比赛内连续积分；一旦进入
            // highlight/loose/dead/restart，用 production 位置重置（与 S3b 的状态切换对齐）。
            let mut shadow: [motion::MotionState; 22] = std::array::from_fn(|i| {
                motion::MotionState {
                    pos_m: motion::metric::norm_to_m(st.pos[i].0, st.pos[i].1),
                    vel_mps: (0.0, 0.0),
                    heading: 0.0,
                    mode: st.target_mode[i],
                }
            });
            let mut shadow_valid = false;
            while t < DUR {
                let pre_pos = st.pos;
                let open_before = st.carrier >= 0
                    && st.highlight.is_none()
                    && st.loose.is_none()
                    && st.dead_ball.is_none()
                    && st.restart_prep.is_none();
                tick(
                    &mut st,
                    &mut rng,
                    &mut events,
                    t,
                    &mut observation::BehaviorObservationRecorder::disabled(),
                );
                let open_after = st.carrier >= 0
                    && st.highlight.is_none()
                    && st.loose.is_none()
                    && st.dead_ball.is_none()
                    && st.restart_prep.is_none();
                if open_before && open_after {
                    let mut harness_targets = st.targets;
                    let carrier = st.carrier as usize;
                    if carrier < 22 && harness_targets[carrier].is_none() {
                        // main 终点（carrier 由 main 驱动；S3b 中它参与分离）。
                        harness_targets[carrier] = Some(Target {
                            pos_m: motion::metric::norm_to_m(st.pos[carrier].0, st.pos[carrier].1),
                        });
                    }
                    if !shadow_valid {
                        // 从上一个非开放状态重置：位置用拍前位置（与 planner 目标同源），
                        // 零速度起积分（事件锚点位置不携带可继承的连续速度）。
                        shadow = std::array::from_fn(|i| {
                            let pos_m = motion::metric::norm_to_m(pre_pos[i].0, pre_pos[i].1);
                            let heading = match harness_targets[i] {
                                Some(tt) => (tt.pos_m.1 - pos_m.1).atan2(tt.pos_m.0 - pos_m.0),
                                None => 0.0,
                            };
                            motion::MotionState {
                                pos_m,
                                vel_mps: (0.0, 0.0),
                                heading,
                                mode: st.target_mode[i],
                            }
                        });
                        // S5a：清掉从 2Hz 切片继承的 <2.2m 残留（单独统计，不计入门）。
                        let entry = motion::project_entry_separation(
                            &mut shadow,
                            &harness_targets,
                            &std::array::from_fn(|i| !st.sent_off[i]),
                            DECISION_DT,
                        );
                        entry_pairs += entry.projection_triggers;
                        total_entry_pairs += entry.projection_triggers;
                        entry_infeasible += entry.constraint_infeasible_count;
                        entry_max_m = entry_max_m.max(entry.max_projection_correction_m);
                        shadow_valid = true;
                    } else {
                        for i in 0..22usize {
                            shadow[i].mode = st.target_mode[i];
                            if st.sent_off[i] {
                                shadow[i].vel_mps = (0.0, 0.0);
                            }
                        }
                    }
                    let active: [bool; 22] = std::array::from_fn(|i| !st.sent_off[i]);
                    let rep = motion::integrate_substeps_masked(
                        &mut shadow,
                        DECISION_DT,
                        &harness_targets,
                        &active,
                    );
                    triggers += rep.projection_triggers;
                    pred_pairs += rep.prediction_pairs;
                    pred_corrections += rep.prediction_corrections;
                    total_pred_pairs += rep.prediction_pairs;
                    total_pred_corrections += rep.prediction_corrections;
                    harness_infeasible += rep.constraint_infeasible_count;
                    if rep.projection_triggers > 0 && failure_detail.is_empty() {
                        failure_detail = format!(
                            "seed={seed} t={t:.1} triggers={} first_trigger={:?} \
                             first_infeasible={:?}",
                            rep.projection_triggers,
                            rep.projection_trigger_examples.first(),
                            rep.infeasible.first()
                        );
                    }
                } else {
                    // 非开放状态（highlight/loose/dead/restart）：S3b 的段边界会重置几何，
                    // 下一次进入开放比赛时从 production 位置重新起积分。
                    shadow_valid = false;
                }
                t += DECISION_DT;
            }
            let tally = &st.separation_tally;
            lines.push(format!(
                "[s5a harness] seed={seed} proj_triggers={triggers} pred_pairs={pred_pairs} \
                 pred_corrections={pred_corrections} harness_infeasible={harness_infeasible} \
                 entry_pairs={entry_pairs} entry_infeasible={entry_infeasible} \
                 entry_max={entry_max_m:.3}m \
                 2hz_infeasible={} 2hz_worst={:.3}m 2hz_shrink={} 2hz_projection={}",
                tally.constraint_infeasible_count,
                tally.constraint_infeasible_m,
                tally.shrink_count,
                tally.projection_count
            ));
            if !failure_detail.is_empty() && first_failure.is_none() {
                first_failure = Some(failure_detail);
            }
            // 失败即停（plan §S5a）：报告 pair/seed/量，不再跑后续 seed。
            if first_failure.is_some() {
                break;
            }
        }
        for line in &lines {
            println!("{line}");
        }
        if let Some(failure) = first_failure {
            panic!("S5a 20-seed 投影门失败（projection_triggers 必须为 0）：{failure}");
        }
        assert!(
            total_pred_pairs > 1_000,
            "harness 预测层从未进入收敛区（pred_pairs={total_pred_pairs}）——只读测试空转"
        );
        assert!(
            total_pred_corrections > 0,
            "harness 预测层只检测不修正（prediction_corrections=0）——预测层空转"
        );
        assert!(
            total_entry_pairs > 0,
            "harness 入场清理从未触发（entry_pairs=0）——状态切换覆盖空转"
        );
    }

    /// **seed6 贴边 pair 回归**：t=71.5 pair(2,3) 在 y=68 边线处曾被边界钳制压缩到
    /// 2.2m 内，预测层漏拦 → 8 次投影/3 次 infeasible。修复（D4.4#8 wall 路径：
    /// 预测输入使用清零后的可执行轨迹，分离预算基线取清零后速度）后，该窗口必须
    /// 既不产生投影触发也不产生分离不可行。
    ///
    /// 用 dur=72s（只覆盖到该窗口）保持回归快速；断言非空转：子步/beat 样本数 + t≥71.5
    /// 的 beat 存在。若移除 wall 路径，本测试应红。
    #[test]
    fn s3b_seed6_boundary_separation_no_projection() {
        let (events, probe) = probe_run(6, 72.0, false);
        println!(
            "[s3b seed6 regress] substeps={} beats={} proj_triggers={} entry_proj={} \
             sep_infeasible={} boundary_infeasible={} first_proj_t={:?} first_inf_t={:?}",
            probe.substeps,
            probe.open_play_beats,
            probe.projection_triggers,
            probe.entry_projection_triggers,
            probe.constraint_infeasible_count,
            probe.boundary_infeasible_count,
            probe.first_projection_t,
            probe.first_infeasible_t
        );
        assert!(probe.substeps > 100, "子步样本不足（{}）——测试空转", probe.substeps);
        assert!(
            probe.open_play_beats > 50,
            "开放比赛 beat 样本不足（{}）——测试空转",
            probe.open_play_beats
        );
        assert!(
            events
                .iter()
                .any(|e| e.type_ == EventType::Beat && e.t >= 71.5 - 1e-9),
            "回归窗口 t=71.5 未被覆盖——测试空转"
        );
        assert_eq!(
            probe.projection_triggers, 0,
            "seed6 交接点之外的 10Hz 投影触发必须为 0（first_proj_t={:?}）",
            probe.first_projection_t
        );
        assert_eq!(
            probe.constraint_infeasible_count, 0,
            "seed6 交接点之外的分离不可行必须为 0（first_inf_t={:?}）",
            probe.first_infeasible_t
        );
        // 入场清理（S5a harness 语义）按设计会产 `entry_projection_triggers`，单独计数、
        // 不是硬门；本测试只钉交接点之外的投影/分离不可行为 0。
        assert!(probe.first_projection_t.is_none(), "仍有投影触发定位");
        assert!(probe.first_infeasible_t.is_none(), "仍有分离不可行定位");
    }

    /// **S3b 的 20-seed 投影硬门（实际 10Hz scheduler）**：开放比赛段逐子步走
    /// `integrate_substeps`（S5a 预测/投影预算），`projection_triggers` 必须为 0；
    /// 分离 `constraint_infeasible` 必须为 0。边界 `constraint_infeasible`（D4.4#8）
    /// 单独计数/报告（不冒充分离投影门）。
    #[test]
    fn s3b_actual_10hz_projection_zero_over_20_seeds() {
        let mut total_substeps = 0u64;
        let mut total_beats = 0u64;
        let mut total_boundary_infeasible = 0u64;
        let mut total_extra_rounds = 0u64;
        let mut total_wall_trig = 0u64;
        let mut total_line_dir = 0u64;
        let mut total_extra_scans = 0u64;
        let mut min_margin_m = f64::INFINITY;
        let mut min_margin_seed = 0u64;
        let mut min_margin_pair: Option<(i32, i32)> = None;
        let mut failure: Option<String> = None;
        for seed in 1..=20u64 {
            let (_, probe) = probe_run(seed, 5400.0, false);
            total_substeps += probe.substeps;
            total_beats += probe.open_play_beats;
            total_boundary_infeasible += probe.boundary_infeasible_count;
            total_extra_rounds += probe.prediction_extra_rounds;
            total_wall_trig += probe.prediction_wall_margin_triggers;
            total_line_dir += probe.prediction_line_directions;
            total_extra_scans += probe.prediction_extra_pair_scans;
            if probe.min_separation_margin_m < min_margin_m {
                min_margin_m = probe.min_separation_margin_m;
                min_margin_seed = seed;
                min_margin_pair = probe.min_separation_margin_pair;
            }
            println!(
                "[s3b 20seed] seed={seed} proj_triggers={} entry_proj={} sep_infeasible={} \
                 entry_infeasible={} boundary_infeasible={} min_margin_m={:.4} margin_pair={:?} \
                 substeps={} beats={} extra_rounds={} wall_trig={} line_dir={} extra_scans={}",
                probe.projection_triggers,
                probe.entry_projection_triggers,
                probe.constraint_infeasible_count,
                probe.entry_infeasible_count,
                probe.boundary_infeasible_count,
                probe.min_separation_margin_m,
                probe.min_separation_margin_pair,
                probe.substeps,
                probe.open_play_beats,
                probe.prediction_extra_rounds,
                probe.prediction_wall_margin_triggers,
                probe.prediction_line_directions,
                probe.prediction_extra_pair_scans
            );
            if probe.projection_triggers > 0 || probe.constraint_infeasible_count > 0 {
                failure = Some(format!(
                    "seed={seed} proj_triggers={} entry_proj={} sep_infeasible={} \
                     entry_infeasible={} first_proj_t={:?} pair={:?} amount={:.4}m state={} \
                     first_inf_t={:?} inf_pair={:?} inf_amount={:.4}m",
                    probe.projection_triggers,
                    probe.entry_projection_triggers,
                    probe.constraint_infeasible_count,
                    probe.entry_infeasible_count,
                    probe.first_projection_t,
                    probe.first_projection_pair,
                    probe.first_projection_amount_m,
                    probe.first_projection_state,
                    probe.first_infeasible_t,
                    probe.first_infeasible_pair,
                    probe.first_infeasible_amount_m
                ));
                break; // 失败即停（plan §S5a/§S3b）
            }
        }
        assert!(total_substeps > 10_000, "子步样本不足（{total_substeps}）——测试空转");
        assert!(total_beats > 10_000, "开放比赛 beat 样本不足（{total_beats}）——测试空转");
        if let Some(f) = failure {
            panic!("S3b 实际 10Hz scheduler 投影/分离硬门失败：{f}");
        }
        println!(
            "[s3b 20seed] TOTAL substeps={total_substeps} beats={total_beats} \
             boundary_infeasible={total_boundary_infeasible} min_margin_m={min_margin_m:.4} \
             min_margin_seed={min_margin_seed} min_margin_pair={min_margin_pair:?} \
             extra_rounds={total_extra_rounds} wall_trig={total_wall_trig} \
             line_dir={total_line_dir} extra_scans={total_extra_scans} \
             (D4.4#8 separate)"
        );
    }

    /// 复刻 `match_events` 的初始状态/事件（用于与 scheduler 逐拍 lockstep 对账）。
    fn fresh_match(seed: u64) -> (MatchState, SeededRng, Vec<Event>) {
        let lineup = default_lineup();
        let mut events = Vec::new();
        events.push(lineup_event(0.0, &lineup));
        events.push(Event {
            t: 0.0, type_: EventType::Kickoff, subject: 9,
            from: Some(9), to: Some(10),
            x: 0.5, y: 0.5, x2: Some(0.55), y2: Some(0.5),
            result: Some("success".to_string()), speed: Some(14.0), lead: Some(0.1),
            receiver_x: Some(0.62), receiver_y: Some(0.65),
            ..Event::default()
        });
        let mut st = MatchState::new(&lineup);
        set_player_pos_norm(&mut st, 9, (0.5, 0.5));
        set_player_pos_norm(&mut st, 10, (0.55, 0.5));
        set_ball_pos_norm(&mut st, (0.55, 0.5));
        st.carrier_from = (0.55, 0.5);
        (st, SeededRng::new(seed), events)
    }

    /// C1a S3b：decision cadence 仍 2Hz——快照 t 序列 = `D = {0.5 + 0.5m}`，每拍恰一个，
    /// 不从开放比赛 5Hz beat 网格采样。`expected_ticks = ceil(dur/DECISION_DT) - 1`（D2.4）。
    #[test]
    fn scheduler_calls_tick_once_per_decision() {
        let dur = 30.0;
        let seed = 7;
        let cfg = MatchConfig {
            match_duration_seconds: dur,
            demo_mode: false,
            model_version: MODEL_VERSION,
        };
        let dm = simulate_with_behavior_observations(seed, cfg);
        let expected = (dur / DECISION_DT).ceil() as usize - 1;
        assert_eq!(
            dm.state_snapshots.len(),
            expected,
            "快照数 != decision 拍数（decision cadence 被改？）"
        );
        for (i, snap) in dm.state_snapshots.iter().enumerate() {
            let want = DECISION_DT + i as f64 * DECISION_DT;
            assert!(
                decision_due(snap.t.value),
                "第 {i} 拍快照 t={} 不是 decision 边界",
                snap.t.value
            );
            assert_eq!(
                snap.t.value.to_bits(),
                want.to_bits(),
                "第 {i} 拍快照 t={} != 期望 decision t={want}",
                snap.t.value
            );
        }
        // 快照 = 段边界状态：任意两个相邻快照之间至少发生一次位置提交（除非全场静止）。
        let moved = dm
            .state_snapshots
            .windows(2)
            .any(|w| w[0].pos != w[1].pos);
        assert!(moved, "30s 内快照位置从未变化——测试空转");
    }

    /// C1a S3b 的观测语义（D2.4）：快照 = **段边界状态**（= 上段 to = 下段 from）。
    ///
    /// - 开放比赛 beat（带 `dt`）：同一 t 的快照 == `main.x/y` / `movers.from`（**不是** to）；
    /// - legacy beat（无 dt，S3c 前非开放状态）：仍 == to（旧 2Hz 语义）。
    #[test]
    fn scheduler_snapshot_still_after_tick() {
        let dur = 60.0;
        let cfg = MatchConfig {
            match_duration_seconds: dur,
            demo_mode: false,
            model_version: MODEL_VERSION,
        };
        let dm = simulate_with_behavior_observations(1, cfg);
        let by_t: std::collections::BTreeMap<u64, &[(f64, f64); 22]> = dm
            .state_snapshots
            .iter()
            .map(|s| (s.t.value.to_bits(), &s.pos))
            .collect();
        let mut checked_open = 0usize;
        let mut checked_legacy = 0usize;
        for e in dm.events.iter().filter(|e| e.type_ == EventType::Beat) {
            let Some(snap) = by_t.get(&e.t.to_bits()) else {
                continue; // 非 decision 的 beat 边界（开放比赛 5Hz）没有快照
            };
            let open_play = e.dt.is_some();
            if let Some(main) = &e.main {
                let want = if open_play {
                    (main.x, main.y)
                } else {
                    (main.x2, main.y2)
                };
                if want != (main.x, main.y) || open_play {
                    assert_eq!(
                        snap[main.subject as usize],
                        want,
                        "t={} main.subject={}：快照 != 段边界(from={:?}, to={:?})",
                        e.t,
                        main.subject,
                        (main.x, main.y),
                        (main.x2, main.y2)
                    );
                    if open_play {
                        checked_open += 1;
                    } else if main.x != main.x2 || main.y != main.y2 {
                        checked_legacy += 1;
                    }
                }
            }
            if let Some(ms) = &e.movers {
                for m in ms {
                    let want = if open_play {
                        (m.from_x, m.from_y)
                    } else {
                        (m.to_x, m.to_y)
                    };
                    if m.from_x != m.to_x || m.from_y != m.to_y {
                        assert_eq!(
                            snap[m.id as usize],
                            want,
                            "t={} mover id={}：快照 != 段边界（open={open_play}）",
                            e.t,
                            m.id
                        );
                        if open_play {
                            checked_open += 1;
                        } else {
                            checked_legacy += 1;
                        }
                    }
                }
            }
        }
        assert!(
            checked_open > 100,
            "连续状态段边界投影检查样本不足（{checked_open}）——测试空转"
        );
        // C1a S3c：非开放状态也走 dt 段；legacy 只剩 shot_setup（S7 迁），60s 窗口内
        // 可能为 0。存在时仍按旧 `to` 语义校验，这里只报告不设覆盖门。
        println!("[s3c snapshot] checked_open={checked_open} checked_legacy={checked_legacy}");
    }

    /// 每个段边界至多一条 beat；pass/shot/tackle 边界恰有一条（emit 内部不得再 push）。
    #[test]
    fn scheduler_beat_emitted_exactly_once_per_boundary() {
        let dur = 300.0;
        let cfg = MatchConfig {
            match_duration_seconds: dur,
            demo_mode: false,
            model_version: MODEL_VERSION,
        };
        let boundaries = (dur / DECISION_DT).ceil() as usize - 1;
        let mut acted = 0usize;
        for seed in 1..=8u64 {
            let events = match_events(
                seed,
                cfg,
                &mut observation::BehaviorObservationRecorder::disabled(),
            );
            let mut beat_at: std::collections::BTreeMap<u64, usize> =
                std::collections::BTreeMap::new();
            for e in events.iter().filter(|e| e.type_ == EventType::Beat) {
                *beat_at.entry(e.t.to_bits()).or_insert(0) += 1;
            }
            for (&t_bits, &n) in &beat_at {
                let t = f64::from_bits(t_bits);
                assert_eq!(
                    n, 1,
                    "seed {seed} t={t}: 同一边界出现 {n} 条 beat（应恰 1 条）——\
                     有 emit 内部绕过 pending_beat 直接 push？"
                );
                // S3c：全状态段边界 S = B ∪ D ∪ E（E 为 finalize 网格等，均在 0.1s
                // 网格上）；终场允许 t == dur。
                let ds = deciseconds(t);
                assert!(
                    t == dur || ds >= 5,
                    "seed {seed}: beat t={t} 不在 0.1s 网格且非终场排空"
                );
            }
            assert!(!beat_at.is_empty(), "seed {seed}: 没有任何 beat");
            // 事件密集上界 10 段/s（D2.3），不再按 decision 数封顶。
            let max_boundaries = boundaries * 10 + 1;
            assert!(
                beat_at.len() <= max_boundaries,
                "seed {seed}: beat 边界数 {} > 开放比赛上界 {max_boundaries}",
                beat_at.len()
            );
            for e in &events {
                if matches!(
                    e.type_,
                    EventType::Pass | EventType::Shot | EventType::Tackle
                ) {
                    assert!(
                        beat_at.contains_key(&e.t.to_bits()),
                        "seed {seed}: t={} 的 {} 边界没有 beat（emit 漏写 pending_beat？）",
                        e.t,
                        e.type_.as_str()
                    );
                    acted += 1;
                }
            }
        }
        assert!(
            acted > 100,
            "pass/shot/tackle 边界样本不足（{acted}）——测试空转"
        );
    }

    /// 同 t 顺序合同（D2.3）：非 beat 事件先、beat 后。tackle 由旧「beat 先」改为
    /// 「事件先」；pass/shot 保持「事件先」。
    #[test]
    fn scheduler_same_t_order_events_before_beat() {
        let dur = 1200.0;
        let cfg = MatchConfig {
            match_duration_seconds: dur,
            demo_mode: false,
            model_version: MODEL_VERSION,
        };
        let mut checked = 0usize;
        let mut checked_tackle = 0usize;
        let mut checked_pass_shot = 0usize;
        for seed in 1..=8u64 {
            let events = match_events(
                seed,
                cfg,
                &mut observation::BehaviorObservationRecorder::disabled(),
            );
            let beat_at: std::collections::BTreeMap<u64, usize> = events
                .iter()
                .enumerate()
                .filter(|(_, e)| e.type_ == EventType::Beat)
                .map(|(i, e)| (e.t.to_bits(), i))
                .collect();
            for (i, e) in events.iter().enumerate() {
                if e.type_ == EventType::Beat || e.t >= dur {
                    continue;
                }
                if let Some(&beat_i) = beat_at.get(&e.t.to_bits()) {
                    assert!(
                        i < beat_i,
                        "seed {seed} t={}: 非 beat 事件 {} 出现在 beat 之后（D2.3 要求事件先/beat 后）",
                        e.t,
                        e.type_.as_str()
                    );
                    checked += 1;
                }
                if e.type_ == EventType::Tackle {
                    let beat_i = events
                        .iter()
                        .position(|b| b.type_ == EventType::Beat && b.t == e.t)
                        .unwrap_or_else(|| panic!("seed {seed} t={}: tackle 边界没有 beat", e.t));
                    assert!(
                        i < beat_i,
                        "seed {seed} t={}: tackle 事件在 beat 之后（beat 索引 {beat_i}）",
                        e.t
                    );
                    checked_tackle += 1;
                }
                if matches!(e.type_, EventType::Pass | EventType::Shot) {
                    let beat_i = events
                        .iter()
                        .position(|b| b.type_ == EventType::Beat && b.t == e.t)
                        .unwrap_or_else(|| {
                            panic!(
                                "seed {seed} t={}: {} 边界没有 beat",
                                e.t,
                                e.type_.as_str()
                            )
                        });
                    assert!(
                        i < beat_i,
                        "seed {seed} t={}: {} 顺序改变（应事件先/beat 后）",
                        e.t,
                        e.type_.as_str()
                    );
                    checked_pass_shot += 1;
                }
            }
        }
        assert!(checked > 1_000, "同 t 事件样本不足（{checked}）——测试空转");
        assert!(checked_tackle > 10, "tackle 样本不足（{checked_tackle}）——测试空转");
        assert!(
            checked_pass_shot > 300,
            "pass/shot 样本不足（{checked_pass_shot}）——测试空转"
        );
    }

    /// 生产段只允许 `emit_segment`/定义出现 `beat_event(`：所有 emit/finalize/advance
    /// 必须写 `pending_beat`。
    #[test]
    fn scheduler_no_internal_beat_event_calls() {
        let src = include_str!("lib.rs");
        let prod = src.split("#[cfg(test)]").next().expect("源文件应有测试段");
        assert!(
            prod.contains("fn emit_segment("),
            "源扫描定位错误（生产段里找不到 emit_segment）"
        );
        let mut current = "";
        let mut hits: Vec<(String, String)> = Vec::new();
        for line in prod.lines() {
            if line.starts_with("fn ") {
                current = line[3..].split(['(', ' ']).next().unwrap_or("");
            }
            if line.trim_start().starts_with("//") {
                continue;
            }
            if line.contains("beat_event(") {
                hits.push((current.to_string(), line.trim().to_string()));
            }
        }
        assert!(!hits.is_empty(), "生产段没有 beat_event( 调用——扫描空转？");
        for (fname, line) in &hits {
            assert!(
                fname == "beat_event" || fname == "emit_segment",
                "`beat_event(` 出现在 `{fname}`——生产段只允许 emit_segment（定义除外）：`{line}`"
            );
        }
        // 反向覆盖：定义与发射点都必须真的存在。
        assert!(
            hits.iter().any(|(f, _)| f == "beat_event"),
            "找不到 beat_event 定义"
        );
        assert!(
            hits.iter().any(|(f, _)| f == "emit_segment"),
            "找不到 emit_segment 里的唯一 push"
        );
    }

    /// finalize 与 decision 同边界（t_end == decision）：按字段合并成**一条** beat；
    /// main/ball 取后写者（decision 后状态），movers 按 id 后写覆盖且不重复，事件先于 beat。
    #[test]
    fn scheduler_pending_beat_merge_finalize_decision() {
        // 构造高亮 t_end == decision 边界 2.0（PassCaught → finalize 写一条 main beat）。
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.carrier = 10;
        st.carrier_from = (0.55, 0.5);
        st.pos[10] = (0.55, 0.5);
        st.ball_pos = (0.55, 0.5);
        st.highlight = Some(s4_test_highlight(
            1.0,
            2.0,
            vec![(10, (0.62, 0.5))],
            HighlightOutcome::PassCaught {
                receiver: 10,
                catch_pos: (0.62, 0.5),
            },
        ));
        let mut rng = SeededRng::new(11);
        let mut events = Vec::new();
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        finalize_highlight(&mut st, &mut rng, &mut events, 2.0, &mut obs);

        // 记录 finalize 侧 payload（main 主体 + mover ids），随后让 decision 侧覆盖。
        let (finalize_main_subject, finalize_ids) = {
            let p = st
                .pending_beat
                .as_ref()
                .expect("finalize 应写 pending_beat（t_end==decision）");
            (
                p.main.as_ref().map(|m| m.subject),
                p.movers.iter().map(|m| m.id).collect::<Vec<i32>>(),
            )
        };
        assert!(
            !finalize_ids.is_empty(),
            "finalize 的 beat 应有 movers（否则合并测试空转）"
        );
        let overwrite_id = finalize_ids[0];

        let decision_main = MainAction {
            subject: 10,
            x: 0.62,
            y: 0.5,
            x2: 0.64,
            y2: 0.51,
            speed: 5.0,
            touch_freq: 1.5,
        };
        let decision_ball = BallState {
            x: 0.62,
            y: 0.5,
            x2: 0.64,
            y2: 0.51,
            speed: 0.1,
            loose: true,
        };
        st.set_pending_beat(
            Some(decision_main.clone()),
            Some(decision_ball.clone()),
            vec![
                Mover {
                    id: overwrite_id,
                    from_x: 0.0,
                    from_y: 0.0,
                    to_x: 0.99,
                    to_y: 0.99,
                    speed: 9.0,
                    action: "run".to_string(),
                },
                Mover {
                    id: 3,
                    from_x: 0.1,
                    from_y: 0.1,
                    to_x: 0.2,
                    to_y: 0.2,
                    speed: 7.0,
                    action: "run".to_string(),
                },
            ],
        );
        // 边界上先落一条非 beat 事件（如 decision 产生的 whistle），flush 必须在其后。
        let marker_index = events.len();
        events.push(Event {
            t: 2.0,
            type_: EventType::Whistle,
            ..Event::default()
        });
        emit_segment(&mut st, &mut events, 2.0, None);
        assert!(st.pending_beat.is_none(), "flush 后 pending_beat 应清空");

        let beats: Vec<(usize, &Event)> = events
            .iter()
            .enumerate()
            .filter(|(_, e)| e.type_ == EventType::Beat && e.t == 2.0)
            .collect();
        assert_eq!(beats.len(), 1, "同一边界只应 flush 一条 beat");
        let (beat_index, beat) = beats[0];
        assert!(
            marker_index < beat_index,
            "非 beat 事件必须在 beat 之前（D2.3）"
        );

        let main = beat
            .main
            .as_ref()
            .expect("合并后 main 应取后写者（decision）");
        assert_eq!(main.subject, decision_main.subject);
        assert_eq!((main.x2, main.y2), (0.64, 0.51));
        if let Some(fs) = finalize_main_subject {
            assert_eq!(
                fs, decision_main.subject,
                "本测试构造下两侧 main 主体相同（覆盖由坐标断言证明）"
            );
        }
        let ball = beat
            .ball
            .as_ref()
            .expect("合并后 ball 应取后写者（decision；finalize 侧为 None）");
        assert_eq!(
            (ball.x, ball.y, ball.x2, ball.y2, ball.speed, ball.loose),
            (
                decision_ball.x,
                decision_ball.y,
                decision_ball.x2,
                decision_ball.y2,
                decision_ball.speed,
                decision_ball.loose
            )
        );
        let movers = beat.movers.as_ref().expect("merged movers");
        let ids: Vec<i32> = movers.iter().map(|m| m.id).collect();
        let mut uniq = ids.clone();
        uniq.sort_unstable();
        uniq.dedup();
        assert_eq!(uniq.len(), ids.len(), "movers 出现重复 id：{ids:?}");
        for id in &finalize_ids {
            assert!(ids.contains(id), "finalize-only mover id={id} 被丢弃");
        }
        assert!(ids.contains(&3), "后写的新 mover id=3 未保留");
        let overwritten = movers.iter().find(|m| m.id == overwrite_id).unwrap();
        assert_eq!(
            (overwritten.to_x, overwritten.to_y),
            (0.99, 0.99),
            "同 id mover 应后写覆盖"
        );
    }









    /// S2c（提交 07e6b9e）seed=1 前 10 个 decision 后的 RNG 状态。
    /// 由 S2c 建树的 `SeededRng::state()` 实测生成（t=0.5..5.0，`tick` 驱动）。
    /// 第 11 个 decision 起 S3b 的 10Hz 位置几何会改变事件分支（行为变化窗口），
    /// 不能要求全流逐位相同；前 10 个 decision 是「决策 cadence/RNG 消费未变」的证据。
    const S2C_DECISION_RNG_PREFIX_SEED1: [(f64, u64); 10] = [
        (0.5, 8425892206814367734),
        (1.0, 4542174915917040976),
        (1.5, 13477404266289442085),
        (2.0, 5586640149793008858),
        (2.5, 10653369526683724611),
        (3.0, 12294295604473452770),
        (3.5, 16610512366814951206),
        (4.0, 5343831383709949430),
        (4.5, 2017197920513298031),
        (5.0, 10836921614326401402),
    ];

    // ===== C1a S3c 验收测试（全状态 10Hz 连续积分） =====

    fn s3c_match_state() -> MatchState {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        st.segment_mode = true;
        st
    }

    /// 从 `s` 起按 scheduler 段推进到 `until`（不跨过 `until`）；返回最终 `s`。
    #[allow(clippy::too_many_arguments)]
    fn s3c_drive_until(
        st: &mut MatchState,
        rng: &mut SeededRng,
        events: &mut Vec<Event>,
        mut s: f64,
        until: f64,
        dur: f64,
        obs: &mut observation::BehaviorObservationRecorder,
        last_rng: &mut Option<u64>,
    ) -> f64 {
        while s < until - 1e-12 {
            s = scheduler_advance(st, rng, events, s, dur, obs, last_rng);
        }
        s
    }

    fn s3c_beats(events: &[Event]) -> Vec<&Event> {
        events.iter().filter(|e| e.type_ == EventType::Beat).collect()
    }

    /// C1a S4：构造测试高亮（规划目标 = 参与者锚点初值；v_end=0 视作 settle）。
    fn s4_test_highlight(
        t_start: f64,
        t_end: f64,
        participants: Vec<(i32, (f64, f64))>,
        outcome: HighlightOutcome,
    ) -> Highlight {
        let ball_end = outcome_ball_end(&outcome);
        let plan_targets = participants.clone();
        let plan_modes = vec![(MotionMode::Chase, ArriveMode::Impact); plan_targets.len()];
        let plan_v_end = vec![0.0; plan_targets.len()];
        Highlight {
            obs_event: None,
            t_start,
            t_end,
            participants,
            plan_targets,
            plan_modes,
            plan_v_end,
            ball_end,
            outcome,
        }
    }

    /// C1a S4：构造可指定模式/到达语义/末速的测试高亮（H3 两档用）。
    fn s4_test_highlight_ex(
        t_start: f64,
        t_end: f64,
        participants: Vec<(i32, (f64, f64))>,
        plan_targets: Vec<(i32, (f64, f64))>,
        plan_modes: Vec<(MotionMode, ArriveMode)>,
        plan_v_end: Vec<f64>,
        outcome: HighlightOutcome,
    ) -> Highlight {
        let ball_end = outcome_ball_end(&outcome);
        Highlight {
            obs_event: None,
            t_start,
            t_end,
            participants,
            plan_targets,
            plan_modes,
            plan_v_end,
            ball_end,
            outcome,
        }
    }

    /// C1a S3c：全状态连续积分后，「RNG 只在 decision 边界消费」的整场守卫。
    ///
    /// 高亮 finalize 落在任意 0.1s 网格，故所有 finalize 侧的事件构造 RNG（门球参数）
    /// 与射门槽的 `sample_shot_target` 都必须在**发射 decision** 预掷/延迟到下一个
    /// decision；本测试钉住 `inter_decision_rng_changes == 0`（5400s 全场比赛）。
    #[test]
    fn s3c_inter_decision_rng_zero_over_full_match() {
        let (events, probe) = probe_run(1, 5400.0, false);
        assert!(
            probe.decision_rng_after.len() > 1000,
            "decision 样本不足（{}）——测试空转",
            probe.decision_rng_after.len()
        );
        assert!(events.len() > 1000, "事件样本不足（{}）", events.len());
        assert_eq!(
            probe.inter_decision_rng_changes, 0,
            "相邻 decision 之间 RNG 状态发生变化（finalize/子步/beat 消费了 RNG？）"
        );
    }

    /// C1a S3c：高亮参与者不再冻结——飞行期间按同一积分器连续移动，且 finalize 不瞬移
    /// （本切片只断言位置连续，不要求参与者进 movers，S4 再做）。
    #[test]
    fn s3c_highlight_participants_not_frozen() {
        let mut st = s3c_match_state();
        st.carrier = 10;
        set_ball_pos_norm(&mut st, (0.55, 0.5));
        st.highlight = Some(s4_test_highlight(
            0.5,
            3.0,
            vec![(7, (0.9, 0.1))],
            HighlightOutcome::PassCaught {
                receiver: 7,
                catch_pos: (0.9, 0.1),
            },
        ));
        let mut rng = SeededRng::new(1);
        let mut events = Vec::new();
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        let mut last_rng = None;
        let mut s = 0.5;
        let mut prev = st.pos[7];
        let mut total_m = 0.0f64;
        let mut steps = 0usize;
        while s < 3.6 {
            let s0 = s;
            s = scheduler_advance(&mut st, &mut rng, &mut events, s, 30.0, &mut obs, &mut last_rng);
            let dt = s - s0;
            let d = distance_meters(prev, st.pos[7]);
            // 参与者单段位移 ≤ 最快模式 8 m/s × dt + 分离/入口缓冲余量；静态锚点瞬移会
            // 远超该上界（构造的 catch_pos 与队形目标相差数十米）。
            assert!(
                d <= 8.0 * dt + 1.0,
                "高亮参与者单段位移 {d:.3}m 超出连续积分上界（dt={dt}）——疑似 finalize 瞬移"
            );
            total_m += d;
            prev = st.pos[7];
            steps += 1;
            if st.highlight.is_none() {
                break;
            }
        }
        assert!(steps > 5, "高亮段样本不足（{steps}）——测试空转");
        assert!(
            total_m > 0.5,
            "高亮参与者在飞行期累计位移只有 {total_m:.3}m——仍被冻结"
        );
        // 高亮期禁 main/ball（design D5.1）：finalize（3.0）之后的新状态首段才允许 main。
        for b in s3c_beats(&events) {
            if b.t < 3.0 - 1e-9 {
                assert!(
                    b.main.is_none() && b.ball.is_none(),
                    "高亮期 beat t={} 携带了 main/ball",
                    b.t
                );
            }
        }
    }

    /// C1a S3c：松散球拾取只在 0.1s 网格（decision）确认；球滚动/追逐连续积分，
    /// 非 decision 的 0.1/0.2s 段不产生短 dt。
    #[test]
    fn s3c_loose_state_transition_on_grid() {
        let mut st = s3c_match_state();
        st.carrier = -1;
        let ball = motion::metric::m_to_norm((52.5, 34.0));
        let chaser = motion::metric::m_to_norm((52.5, 34.6)); // 距球 0.6m > 拾取半径 0.5m
        set_player_pos_norm(&mut st, 7, chaser);
        set_ball_pos_norm(&mut st, ball);
        st.loose = Some(LooseBall {
            pos: ball,
            dir: (1.0, 0.0),
            speed: 0.0,
            chaser: 7,
            ticks: 0,
            battle: None,
        });
        let mut rng = SeededRng::new(2);
        let mut events = Vec::new();
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        let mut last_rng = None;
        let mut s = 0.5;
        let mut pickup_t = None;
        let mut non_decision_grid_hits = 0usize;
        while s < 1.5 {
            let s0 = s;
            s = scheduler_advance(&mut st, &mut rng, &mut events, s, 30.0, &mut obs, &mut last_rng);
            assert!(s > s0, "段推进未前进");
            if st.loose.is_none() {
                pickup_t = Some(s0);
                break;
            }
            if !decision_due(s0) {
                non_decision_grid_hits += 1;
                assert!(
                    st.loose.is_some(),
                    "松散球在非 decision 网格 {} 被拾取（应只在 0.1s 网格的 decision 确认）",
                    s0
                );
            }
        }
        let pickup_t = pickup_t.expect("1.5s 内应发生拾取");
        assert!(
            decision_due(pickup_t),
            "拾取转移发生在非 decision 网格 {pickup_t}"
        );
        assert_eq!(st.carrier, 7, "拾取者应为追逐者 7");
        assert!(non_decision_grid_hits > 0, "没有覆盖非 decision 段——测试空转");
        // 段长规则：非终场 beat.dt ∈ {0.1,0.2}；无短 dt。
        for b in s3c_beats(&events) {
            let dt = b.dt.expect("连续状态 beat 必须携带 dt");
            assert!(
                (dt - SIM_DT).abs() <= 1e-9 || (dt - BEAT_DT).abs() <= 1e-9,
                "t={} 出现非终场短 dt={dt}",
                b.t
            );
        }
    }

    /// C1a S3c：重开准备的判定段（从 finalize 进入 prep 的边界）不产 beat；首准备段
    /// 发静止 ball 锚点。
    #[test]
    fn s3c_restart_prep_decision_segment_has_no_beat() {
        let mut st = s3c_match_state();
        st.carrier = 9;
        set_ball_pos_norm(&mut st, (0.55, 0.5));
        st.highlight = Some(s4_test_highlight(
            0.5,
            1.03,
            vec![(9, (0.55, 0.5))],
            HighlightOutcome::PassOutOfPlay {
                detail: "out_sideline".to_string(),
                out_pos: (0.4, 1.02),
                source: PassOutSource::NormalPass,
                own_goal_line: false,
                goal_kick: None,
            },
        ));
        let mut rng = SeededRng::new(3);
        let mut events = Vec::new();
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        let mut last_rng = None;
        let mut s = 0.5;
        while s < 1.4 {
            s = scheduler_advance(&mut st, &mut rng, &mut events, s, 30.0, &mut obs, &mut last_rng);
        }
        let beats = s3c_beats(&events);
        assert!(
            !beats.iter().any(|b| (b.t - 1.1).abs() <= 1e-9),
            "重开准备判定段 t=1.1 不应产 beat：{:?}",
            beats.iter().map(|b| b.t).collect::<Vec<_>>()
        );
        let first_prep = beats
            .iter()
            .find(|b| b.t > 1.1 + 1e-9)
            .expect("判定段之后应有首个准备段 beat");
        let ball = first_prep.ball.as_ref().expect("首准备段应发静止 ball");
        assert!(
            (ball.x - ball.x2).abs() <= 1e-12 && (ball.y - ball.y2).abs() <= 1e-12,
            "首准备段球应静止（x==x2, y==y2）：{ball:?}"
        );
        assert!(ball.loose, "准备期 ball 应 loose=true");
    }

    /// C1a S3c：3s 死球窗口内相邻已发 beat gap ≤2.0s；死球期不产 main/ball。
    #[test]
    fn s3c_dead_ball_static_anchor_gap_le_2s() {
        let mut st = s3c_match_state();
        st.carrier = -1;
        st.dead_ball = Some(DeadBall {
            goal: true,
            remaining: 6, // 6 个 decision 拍 = 3.0s 庆祝
            preparing: false,
            kickoff_id: 10,
            kicked: false,
            receiver: 9,
            kickoff_end: 0.0,
        });
        let mut rng = SeededRng::new(4);
        let mut events = Vec::new();
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        let mut last_rng = None;
        let s_end = s3c_drive_until(&mut st, &mut rng, &mut events, 0.5, 3.6, 30.0, &mut obs, &mut last_rng);
        assert!(s_end >= 3.5, "3s 死球窗口未走完（s={s_end}）");
        let beats = s3c_beats(&events);
        assert!(beats.len() >= 10, "死球 beat 样本不足（{}）", beats.len());
        let mut prev: Option<f64> = None;
        let mut max_gap = 0.0f64;
        for b in &beats {
            if let Some(p) = prev {
                max_gap = max_gap.max(b.t - p);
            }
            prev = Some(b.t);
            assert!(
                b.main.is_none() && b.ball.is_none(),
                "死球庆祝/走位期 beat 不应携带 main/ball（t={}）",
                b.t
            );
        }
        assert!(
            max_gap <= motion::MAX_BEAT_GAP_S + 1e-9,
            "死球窗口相邻已发 beat 最大 gap {max_gap:.3}s > {}s", motion::MAX_BEAT_GAP_S
        );
        let span = beats.last().unwrap().t - beats.first().unwrap().t;
        assert!(span >= 2.0, "死球窗口覆盖不足（span={span:.2}s）——测试空转");
    }

    /// C1a S3c：同 t 排序——非 beat 事件先，beat 后。
    #[test]
    fn s3c_beat_order_events_before_beat_same_t() {
        let dur = 300.0;
        let cfg = MatchConfig {
            match_duration_seconds: dur,
            demo_mode: false,
            model_version: MODEL_VERSION,
        };
        let mut checked = 0usize;
        for seed in 1..=2u64 {
            let events = match_events(
                seed,
                cfg,
                &mut observation::BehaviorObservationRecorder::disabled(),
            );
            let beat_at: std::collections::BTreeMap<u64, usize> = events
                .iter()
                .enumerate()
                .filter(|(_, e)| e.type_ == EventType::Beat)
                .map(|(i, e)| (e.t.to_bits(), i))
                .collect();
            for (i, e) in events.iter().enumerate() {
                if e.type_ == EventType::Beat || e.t >= dur {
                    continue;
                }
                if let Some(&beat_i) = beat_at.get(&e.t.to_bits()) {
                    assert!(
                        i < beat_i,
                        "seed {seed} t={}: 非 beat 事件 {} 出现在 beat 之后",
                        e.t,
                        e.type_.as_str()
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 100, "同 t 事件样本不足（{checked}）——测试空转");
    }

    /// C1a S3c：finalize 在**第一个 ≥ t_end 的 0.1s 网格**（t_end=1.03 ⇒ 1.1；
    /// t_end=1.0 ⇒ 1.0）。
    #[test]
    fn s3c_finalize_first_grid_ge_t_end() {
        for (t_end, finalize_at) in [(1.03f64, 1.1f64), (1.0, 1.0)] {
            assert_eq!(motion::grid_ceil(t_end), finalize_at);
            let mut st = s3c_match_state();
            st.carrier = 10;
            set_ball_pos_norm(&mut st, (0.55, 0.5));
            st.highlight = Some(s4_test_highlight(
                0.5,
                t_end,
                vec![(7, (0.6, 0.5))],
                HighlightOutcome::PassCaught {
                    receiver: 7,
                    catch_pos: (0.6, 0.5),
                },
            ));
            let mut rng = SeededRng::new(5);
            let mut events = Vec::new();
            let mut obs = observation::BehaviorObservationRecorder::disabled();
            let mut last_rng = None;
            let mut s = s3c_drive_until(
                &mut st,
                &mut rng,
                &mut events,
                0.5,
                finalize_at,
                30.0,
                &mut obs,
                &mut last_rng,
            );
            assert!(
                (s - finalize_at).abs() <= 1e-9,
                "t_end={t_end}: 段边界未落在 finalize 网格（s={s}）"
            );
            assert!(
                st.highlight.is_some(),
                "t_end={t_end}: finalize 网格之前高亮已结束（过早 finalize）"
            );
            s = scheduler_advance(&mut st, &mut rng, &mut events, s, 30.0, &mut obs, &mut last_rng);
            assert!(s > finalize_at, "段未推进");
            assert!(
                st.highlight.is_none(),
                "t_end={t_end}: 第一个 ≥t_end 的 0.1s 网格 {finalize_at} 上高亮未 finalize"
            );
        }
    }

    /// C1a S3c：终场后不产 beat；末段是 `dt = dur − s_last` 的短段（`0<dt≤0.2`，非
    /// 0.1/0.2 名义值）。
    #[test]
    fn s3c_terminal_no_beats_after_dur_and_last_short_dt() {
        let dur = 30.07f64;
        let cfg = MatchConfig {
            match_duration_seconds: dur,
            demo_mode: false,
            model_version: MODEL_VERSION,
        };
        let events = match_events(
            1,
            cfg,
            &mut observation::BehaviorObservationRecorder::disabled(),
        );
        let beats = s3c_beats(&events);
        assert!(beats.len() > 100, "beat 样本不足（{}）——测试空转", beats.len());
        assert!(
            beats.iter().all(|b| b.t <= dur + 1e-9),
            "t > dur 仍产 beat：{:?}",
            beats.iter().filter(|b| b.t > dur + 1e-9).map(|b| b.t).collect::<Vec<_>>()
        );
        let last = beats
            .iter()
            .filter(|b| b.t < dur - 1e-9)
            .max_by(|a, b| a.t.partial_cmp(&b.t).unwrap())
            .expect("应有 t<dur 的 beat");
        let dt = last.dt.expect("连续状态 beat 必须携带 dt");
        assert!(
            (last.t + dt - dur).abs() <= 1e-9,
            "末段 beat t={} dt={dt} 未以 dur={dur} 结束",
            last.t
        );
        assert!(
            dt > 0.0 && dt <= BEAT_DT + 1e-9,
            "终场短 dt={dt} 越界（0, BEAT_DT]"
        );
        assert!(
            (dt - SIM_DT).abs() > 1e-9 && (dt - BEAT_DT).abs() > 1e-9,
            "dur={dur} 下末段应是非名义短 dt（实测 {dt}）——测试空转"
        );
    }

    /// **Stage-1 入口预算守卫**：生产段的 `project_entry_separation` 只在交接点、
    /// 且预算必须是 `A_MAX·SIM_DT²`（0.08m/人）。把任一处改回 `DECISION_DT`
    /// （2m/人）或加回 RestartPrep 的逐 decision 重放 → 本测试红。
    #[test]
    fn s3c_entry_projection_is_handoff_only_sim_dt() {
        let src = include_str!("lib.rs");
        let prod = src.split("#[cfg(test)]").next().expect("源文件应有生产段");
        // 生产段入口投影调用点必须全部是 `A_MAX·SIM_DT²` 预算；允许 scheduler 的 2 个
        // 交接点 + `anchor_motion_for_open_play` 1 个 + S4 前视 1 个
        // （`live_lookahead_impl`）+ S4.1G 高亮 spill 预演 1 个
        // （`integrate_highlight_spill_shadow`）。RestartPrep 逐 decision 重放会把
        // `scheduler_advance` 的调用数推到 >2 → 本测试红。
        let mut by_fn: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        let needle = "project_entry_separation(";
        let mut start = 0usize;
        while let Some(rel) = prod[start..].find(needle) {
            let pos = start + rel;
            let chunk = &prod[pos + needle.len()..];
            let args = chunk.split(')').next().unwrap_or("");
            assert!(
                !args.contains("DECISION_DT"),
                "入口投影用了 DECISION_DT（A_MAX·DECISION_DT²=2m/人）：{args}"
            );
            assert!(
                args.contains("SIM_DT"),
                "入口投影预算必须是 motion::SIM_DT（A_MAX·SIM_DT²）：{args}"
            );
            let before = &prod[..pos];
            let fn_name = before
                .rfind("\nfn ")
                .and_then(|i| {
                    let tail = &before[i + 4..];
                    tail.split('(').next()
                })
                .unwrap_or("<unknown>");
            *by_fn.entry(fn_name).or_insert(0) += 1;
            start = pos + needle.len();
        }
        assert_eq!(
            by_fn.get("scheduler_advance").copied().unwrap_or(0),
            2,
            "scheduler 入口投影应为 2 个交接点（OpenPlay / 连续状态）；实际调用表：{by_fn:?}"
        );
        assert_eq!(
            by_fn.get("anchor_motion_for_open_play").copied().unwrap_or(0),
            1,
            "开放比赛重锚入口投影应为 1 处；实际调用表：{by_fn:?}"
        );
        assert_eq!(
            by_fn.get("live_lookahead_impl").copied().unwrap_or(0),
            1,
            "S4 前视入口投影应为 1 处；实际调用表：{by_fn:?}"
        );
        assert_eq!(
            by_fn
                .get("integrate_highlight_spill_shadow")
                .copied()
                .unwrap_or(0),
            1,
            "S4.1G 高亮 spill 预演的入口投影应为 1 处；实际调用表：{by_fn:?}"
        );
        let total: usize = by_fn.values().sum();
        assert_eq!(
            total, 5,
            "生产段入口投影调用点总数应为 5（4 个生产提交点 + 1 个 S4.1G shadow 预演）；\
             实际调用表：{by_fn:?}"
        );
    }

    /// **Stage-1 ShotSetup 到期连续性**：expiry 边界上 legacy 2Hz beat 必须原样
    /// flush（dt=None），不得被 OpenPlay 段 beat 覆盖；下一段 open beat 的 carrier
    /// `from` 必须等于该 legacy beat 的 `to`。
    #[test]
    fn s3c_shot_expiry_flushes_legacy_beat_not_overwritten() {
        let mut st = s3c_match_state();
        st.carrier = 9;
        let p = st.pos[9];
        set_ball_pos_norm(&mut st, p);
        // 模拟 expiry 的 legacy beat：main 静止在 p，mover 已 commit 到 q。
        let q = (p.0 + 0.02, p.1);
        st.set_pending_beat(
            Some(MainAction {
                subject: 9,
                x: p.0,
                y: p.1,
                x2: p.0,
                y2: p.1,
                speed: 0.0,
                touch_freq: 1.5,
            }),
            None,
            vec![Mover {
                id: 7,
                from_x: p.0,
                from_y: p.1,
                to_x: q.0,
                to_y: q.1,
                speed: 4.0,
                action: "Run".to_string(),
            }],
        );
        st.pos[7] = q;
        st.motion[7].pos_m = motion::metric::norm_to_m(q.0, q.1);
        st.shot_expiry_flush = true;
        let mut rng = SeededRng::new(7);
        let mut events = Vec::new();
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        let mut last_rng = None;
        // 非 decision 边界：只验证 scheduler 的 flush/覆盖行为，不跑新 decision。
        let s0 = 1.1f64;
        let s1 = scheduler_advance(&mut st, &mut rng, &mut events, s0, 30.0, &mut obs, &mut last_rng);
        let b0 = events
            .iter()
            .find(|e| e.type_ == EventType::Beat && (e.t - s0).abs() <= 1e-9)
            .expect("expiry 边界的 legacy beat 必须被 flush（不得被覆盖）");
        let b0_dt = b0.dt;
        let b0_main = b0.main.as_ref().map(|m| (m.subject, m.x2, m.y2));
        let b0_m7 = b0
            .movers
            .as_ref()
            .and_then(|ms| ms.iter().find(|mv| mv.id == 7))
            .map(|mv| (mv.to_x, mv.to_y));
        assert!(
            b0_dt.is_none(),
            "expiry legacy beat 应保持 dt=None（2Hz 语义），实测 {b0_dt:?}"
        );
        assert!(s1 > s0, "expiry 边界后段时钟必须前进");
        // 下一段：open beat 的 carrier from 必须续接 legacy beat 的 to。
        let s2 = scheduler_advance(&mut st, &mut rng, &mut events, s1, 30.0, &mut obs, &mut last_rng);
        assert!(s2 > s1);
        let b1 = events
            .iter()
            .find(|e| e.type_ == EventType::Beat && (e.t - s1).abs() <= 1e-9 && e.dt.is_some())
            .expect("下一段应有带 dt 的 open beat");
        let m = b1.main.as_ref().expect("open 首段应发 main");
        let (lm_subject, lm_x2, lm_y2) = b0_main.expect("legacy beat 应有 main");
        assert_eq!(m.subject, lm_subject);
        assert!(
            (m.x - lm_x2).abs() <= 1e-9 && (m.y - lm_y2).abs() <= 1e-9,
            "open main from=({:.9},{:.9}) != legacy to=({lm_x2:.9},{lm_y2:.9})",
            m.x,
            m.y
        );
        if let (Some(mv), Some((lx, ly))) = (
            b1.movers
                .as_ref()
                .and_then(|ms| ms.iter().find(|mv| mv.id == 7)),
            b0_m7,
        ) {
            assert!(
                (mv.from_x - lx).abs() <= 1e-9 && (mv.from_y - ly).abs() <= 1e-9,
                "open mover 7 from=({:.9},{:.9}) != legacy to=({lx:.9},{ly:.9})",
                mv.from_x,
                mv.from_y
            );
        }
    }

    /// **Stage-1 loose 拾取连续性**：拾取不瞬移球员——上一段 loose beat 的 mover.to
    /// 必须等于拾取后第一段 open beat 的 main.from。变异回 `set_player_pos_norm(snap)`
    /// 时两者相差拾取距离（≥0.1m）→ 红。
    #[test]
    fn s3c_loose_pickup_has_no_unrepresented_teleport() {
        let mut st = s3c_match_state();
        st.carrier = -1;
        let ball = motion::metric::m_to_norm((52.5, 34.0));
        // 0.6m：> 拾取半径 0.5m，保证先有 loose 段/beat，再在下一次 decision 拾取。
        let chaser = motion::metric::m_to_norm((52.5, 34.6));
        set_player_pos_norm(&mut st, 7, chaser);
        set_ball_pos_norm(&mut st, ball);
        st.loose = Some(LooseBall {
            pos: ball,
            dir: (1.0, 0.0),
            speed: 0.0,
            chaser: 7,
            ticks: 0,
            battle: None,
        });
        let mut rng = SeededRng::new(2);
        let mut events = Vec::new();
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        let mut last_rng = None;
        let mut s = 0.5f64;
        while s < 1.5 && !(st.loose.is_none() && st.carrier == 7) {
            s = scheduler_advance(&mut st, &mut rng, &mut events, s, 30.0, &mut obs, &mut last_rng);
        }
        assert!(st.loose.is_none() && st.carrier == 7, "1.5s 内应完成拾取");
        let beats: Vec<&Event> = s3c_beats(&events);
        let open_i = beats
            .iter()
            .position(|b| b.main.as_ref().map(|m| m.subject) == Some(7))
            .expect("拾取后应有 carrier=7 的 open main beat");
        let open = beats[open_i];
        let prev = beats[..open_i]
            .iter()
            .rev()
            .find(|b| {
                b.movers
                    .as_ref()
                    .map_or(false, |ms| ms.iter().any(|m| m.id == 7))
            })
            .expect("拾取前的 loose beat 应携带 chaser=7 的 mover（测试空转）");
        let lv = prev
            .movers
            .as_ref()
            .unwrap()
            .iter()
            .find(|m| m.id == 7)
            .unwrap();
        let m = open.main.as_ref().unwrap();
        assert!(
            (m.x - lv.to_x).abs() <= 1e-9 && (m.y - lv.to_y).abs() <= 1e-9,
            "open main from=({:.9},{:.9}) != loose mover.to=({:.9},{:.9})——拾取瞬移未续接",
            m.x,
            m.y,
            lv.to_x,
            lv.to_y
        );
    }


    // ===== C1a S4 验收测试（高亮前视锚点 + 参与者 movers） =====

    /// 构造 pass 意图（传球者 settle、接球者 impact 到 target）。
    fn s4_pass_intent(
        t_start: f64,
        from: i32,
        from_pos: (f64, f64),
        to: i32,
        target: (f64, f64),
    ) -> HighlightIntent {
        HighlightIntent {
            t_start,
            plans: vec![
                ParticipantPlan {
                    id: from,
                    target: from_pos,
                    mode: MotionMode::Run,
                    arrive: ArriveMode::Settle,
                },
                ParticipantPlan {
                    id: to,
                    target,
                    mode: MotionMode::Chase,
                    arrive: ArriveMode::Impact,
                },
            ],
            ball_end: target,
            outcome: HighlightOutcome::PassCaught {
                receiver: to,
                catch_pos: target,
            },
        }
    }

    fn s4_drive(
        st: &mut MatchState,
        rng: &mut SeededRng,
        events: &mut Vec<Event>,
        obs: &mut observation::BehaviorObservationRecorder,
        mut s: f64,
        until: f64,
    ) -> f64 {
        let mut last_rng = None;
        while s < until - 1e-12 {
            s = scheduler_advance(st, rng, events, s, 60.0, obs, &mut last_rng);
        }
        s
    }

    /// S4 测试：复刻 scheduler 在 decision 边界的 preamble（零 RNG）——在直调 emit/构造
    /// 高亮前执行，使 lookahead 看到与生产 decision 相同的状态。
    fn s4_decision_preamble(st: &mut MatchState) {
        st.ticks_since_meaningful_action = st.ticks_since_meaningful_action.saturating_add(1);
        st.shot_cooldown_ticks = st.shot_cooldown_ticks.saturating_sub(1);
        for c in st.tackle_cooldown.iter_mut() {
            *c = c.saturating_sub(1);
        }
        if st.last_contact_pair.is_some() {
            st.contact_age_ticks = st.contact_age_ticks.saturating_add(1);
        }
        st.foul_cooldown_ticks = st.foul_cooldown_ticks.saturating_sub(1);
        st.pressure_state_ticks = st.pressure_state_ticks.saturating_sub(1);
        if let Some(tr) = &mut st.transition {
            if tr.ticks_left <= 1 {
                st.transition = None;
            } else {
                tr.ticks_left -= 1;
            }
        }
        st.action_opportunity = None;
        reset_targets(st);
    }

    /// S4 测试：复刻 scheduler 的高亮入口交接（refresh → `A_MAX·SIM_DT` 入场清理 → 零速）。
    fn s4_apply_highlight_entry(st: &mut MatchState) {
        refresh_highlight_targets_at_decision(st);
        let active: [bool; 22] = std::array::from_fn(|i| !st.sent_off[i]);
        for id in 0..22usize {
            if active[id] {
                st.motion[id].vel_mps = (0.0, 0.0);
            }
        }
        let _ = motion::project_entry_separation(
            &mut st.motion,
            &st.targets,
            &active,
            motion::SIM_DT,
        );
        for id in 0..22usize {
            if active[id] {
                st.motion[id].vel_mps = (0.0, 0.0);
                st.pos_m[id] = st.motion[id].pos_m;
                st.pos[id] = motion::metric::m_to_norm(st.motion[id].pos_m);
            }
        }
    }

    /// S4 测试：从高亮创建边界推进**第一段**（入口交接 + 积分 + beat），返回下一个 s。
    /// 之后可交给 `scheduler_advance`（其 decision preamble/refresh 与 lookahead 一致）。
    fn s4_first_highlight_segment(
        st: &mut MatchState,
        events: &mut Vec<Event>,
        s: f64,
    ) -> f64 {
        s4_apply_highlight_entry(st);
        let dt = continuous_segment_dt(st, s, 60.0);
        integrate_continuous_segment(st, events, s, dt, SegmentState::Highlight, false);
        st.motion_valid = true;
        advance_segment_clock(s + dt, 60.0)
    }

    fn s4_mover_to(beat: &Event, id: i32) -> Option<(f64, f64)> {
        beat.movers
            .as_ref()
            .and_then(|ms| ms.iter().find(|m| m.id == id).map(|m| (m.to_x, m.to_y)))
    }

    fn s4_beat_at<'a>(events: &'a [Event], t: f64) -> Option<&'a Event> {
        events
            .iter()
            .find(|e| e.type_ == EventType::Beat && (e.t - t).abs() <= 1e-9)
    }

    /// S4：pass/tackle/shot 三类高亮的**运行到 finalize 网格**的位置 == 前视锚点。
    #[test]
    fn s4_highlight_endpoint_equals_lookahead_anchor() {
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        // ---- pass ----
        {
            let mut st = s3c_match_state();
            st.carrier = 10;
            set_player_pos_norm(&mut st, 10, (0.55, 0.5));
            set_player_pos_norm(&mut st, 7, (0.62, 0.48));
            s4_decision_preamble(&mut st);
            let intent = s4_pass_intent(0.5, 10, (0.55, 0.5), 7, (0.70, 0.45));
            let ends = live_lookahead(&st, &intent, 1.5);
            let anchor = ends.anchor(7).expect("pass anchor");
            st.highlight =
                Some(Highlight::from_ends(&intent, &ends, intent.outcome.clone(), None));
            let mut rng = SeededRng::new(101);
            let mut events = Vec::new();
            let s0 = s4_first_highlight_segment(&mut st, &mut events, 0.5);
            s4_drive(&mut st, &mut rng, &mut events, &mut obs, s0, 1.5);
            assert!(st.highlight.is_some(), "1.5 之前不应 finalize");
            let grid_pos = st.pos[7];
            assert!(
                distance_meters(grid_pos, anchor) <= 1e-6,
                "pass 运行网格端点 {:?} != 前视锚点 {:?}",
                grid_pos,
                anchor
            );
            // 1.3 → 1.5 的 beat mover 端点 = 网格端点。
            let b = s4_beat_at(&events, 1.3).expect("应有 t=1.3 的高亮 beat");
            let m7 = s4_mover_to(b, 7).expect("接球者应有 highlight mover");
            assert!(distance_meters(m7, grid_pos) <= 1e-9, "mover.to != st.pos_s");
            let s2 = scheduler_advance(
                &mut st,
                &mut rng,
                &mut events,
                1.5,
                60.0,
                &mut obs,
                &mut None,
            );
            assert!(s2 > 1.5 && st.highlight.is_none(), "1.5 应 finalize");
        }
        // ---- tackle ----
        {
            let mut st = s3c_match_state();
            st.carrier = 9;
            set_player_pos_norm(&mut st, 9, (0.55, 0.5));
            set_player_pos_norm(&mut st, 12, (0.57, 0.5));
            let intent = HighlightIntent {
                t_start: 0.5,
                plans: vec![
                    ParticipantPlan {
                        id: 9,
                        target: (0.52, 0.5),
                        mode: MotionMode::Chase,
                        arrive: ArriveMode::Impact,
                    },
                    ParticipantPlan {
                        id: 12,
                        target: (0.60, 0.5),
                        mode: MotionMode::Chase,
                        arrive: ArriveMode::Impact,
                    },
                ],
                ball_end: (0.55, 0.5),
                outcome: HighlightOutcome::TackleFail {
                    victim: 9,
                    contact: (0.55, 0.5),
                },
            };
            s4_decision_preamble(&mut st);
            let ends = live_lookahead(&st, &intent, 1.0);
            let a9 = ends.anchor(9).unwrap();
            let a12 = ends.anchor(12).unwrap();
            st.highlight =
                Some(Highlight::from_ends(&intent, &ends, intent.outcome.clone(), None));
            let mut rng = SeededRng::new(102);
            let mut events = Vec::new();
            let s0 = s4_first_highlight_segment(&mut st, &mut events, 0.5);
            s4_drive(&mut st, &mut rng, &mut events, &mut obs, s0, 1.0);
            assert!(distance_meters(st.pos[9], a9) <= 1e-6, "tackle victim 端点 != 锚点");
            assert!(distance_meters(st.pos[12], a12) <= 1e-6, "tackle defender 端点 != 锚点");
            let b = s4_beat_at(&events, 0.9).expect("应有 t=0.9 的高亮 beat");
            assert!(distance_meters(s4_mover_to(b, 9).unwrap(), a9) <= 1e-9);
            assert!(distance_meters(s4_mover_to(b, 12).unwrap(), a12) <= 1e-9);
        }
        // ---- shot ----
        {
            let mut st = s3c_match_state();
            st.carrier = 10;
            set_player_pos_norm(&mut st, 10, (0.80, 0.5));
            set_player_pos_norm(&mut st, 21, (0.96, 0.5));
            let intent = HighlightIntent {
                t_start: 0.5,
                plans: vec![
                    ParticipantPlan {
                        id: 10,
                        target: (0.80, 0.5),
                        mode: MotionMode::Run,
                        arrive: ArriveMode::Settle,
                    },
                    ParticipantPlan {
                        id: 21,
                        target: (0.98, 0.5),
                        mode: MotionMode::Keeper,
                        arrive: ArriveMode::Impact,
                    },
                ],
                ball_end: (0.98, 0.5),
                outcome: HighlightOutcome::ShotSavedCaught {
                    gk: 21,
                    save_pos: (0.98, 0.5),
                },
            };
            s4_decision_preamble(&mut st);
            let ends = live_lookahead(&st, &intent, 1.5);
            let a21 = ends.anchor(21).unwrap();
            st.highlight =
                Some(Highlight::from_ends(&intent, &ends, intent.outcome.clone(), None));
            let mut rng = SeededRng::new(103);
            let mut events = Vec::new();
            let s0 = s4_first_highlight_segment(&mut st, &mut events, 0.5);
            s4_drive(&mut st, &mut rng, &mut events, &mut obs, s0, 1.5);
            assert!(distance_meters(st.pos[21], a21) <= 1e-6, "shot keeper 端点 != 锚点");
            let b = s4_beat_at(&events, 1.3).expect("应有 t=1.3 的高亮 beat");
            assert!(distance_meters(s4_mover_to(b, 21).unwrap(), a21) <= 1e-9);
        }
    }

    /// S4：pass 事件 `x2/y2` = 前视积分锚点；`speed = dist/(t_end−t)` 且守 [10,25)。
    #[test]
    fn s4_pass_x2_equals_planner_endpoint_and_speed_band() {
        let mut st = s3c_match_state();
        st.carrier = 10;
        st.possession = 0;
        set_player_pos_norm(&mut st, 10, (0.55, 0.5));
        set_player_pos_norm(&mut st, 7, (0.62, 0.48));
        let mut rng = SeededRng::new(201);
        let mut events = Vec::new();
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        let from_pos = st.pos[10];
        let to_pos = st.pos[7];
        normal_pass_highlight(
            &mut st,
            &mut rng,
            &mut events,
            0.5,
            10,
            from_pos,
            true,
            7,
            to_pos,
            to_pos.0,
            to_pos.1,
            0.2,
            0.70,
            0.45,
            &mut obs,
        );
        let ev = events.last().expect("应有 pass 事件");
        assert_eq!(ev.type_, EventType::Pass);
        let (x2, y2) = (ev.x2.unwrap(), ev.y2.unwrap());
        let h = st.highlight.as_ref().expect("pass 应建高亮");
        let anchor = h
            .participants
            .iter()
            .find(|(id, _)| *id == 7)
            .map(|(_, p)| *p)
            .unwrap();
        assert!(
            (x2 - anchor.0).abs() <= 1e-12 && (y2 - anchor.1).abs() <= 1e-12,
            "pass x2/y2 ({x2},{y2}) != 前视锚点 {anchor:?}"
        );
        let d = distance_meters((ev.x, ev.y), (x2, y2));
        let tau = h.t_end - h.t_start;
        assert!(tau > 0.0);
        let speed = ev.speed.unwrap();
        assert!((speed - d / tau).abs() <= 1e-9, "speed {speed} != dist/tau {}", d / tau);
        assert!(
            speed >= 10.0 - 1e-9 && speed < 25.0 - 1e-9,
            "pass speed {speed} 越出 [10,25)"
        );
        // 独立重算（同一 plan/closure）→ 同一锚点（端点来自 lookahead，不是静态目标）。
        let intent = HighlightIntent {
            t_start: h.t_start,
            plans: h
                .plan_targets
                .iter()
                .zip(h.plan_modes.iter())
                .map(|(&(id, target), &(mode, arrive))| ParticipantPlan {
                    id,
                    target,
                    mode,
                    arrive,
                })
                .collect(),
            ball_end: h.ball_end,
            outcome: h.outcome.clone(),
        };
        let ends2 = live_lookahead(&st, &intent, h.t_end);
        let a2 = ends2.anchor(7).unwrap();
        assert!((a2.0 - x2).abs() <= 1e-9 && (a2.1 - y2).abs() <= 1e-9);
    }

    /// S4：tackle 事件 `subject_end/carrier_end` = 双方连续积分（含分离）结果。
    #[test]
    fn s4_tackle_subject_end_carrier_end_continuous() {
        let mut st = s3c_match_state();
        st.carrier = 9;
        st.possession = 0;
        set_player_pos_norm(&mut st, 9, (0.55, 0.5));
        set_player_pos_norm(&mut st, 12, (0.57, 0.5));
        let mut rng = SeededRng::new(202);
        let mut events = Vec::new();
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        s4_decision_preamble(&mut st);
        emit_tackle_highlight_impl(&mut st, &mut rng, &mut events, 0.5, DECISION_DT, 12, &mut obs);
        let ev = events
            .iter()
            .find(|e| e.type_ == EventType::Tackle)
            .expect("应有 tackle 事件");
        let h = st.highlight.as_ref().expect("tackle 应建高亮");
        let victim_anchor = h
            .participants
            .iter()
            .find(|(id, _)| *id == 9)
            .map(|(_, p)| *p)
            .unwrap();
        let def_anchor = h
            .participants
            .iter()
            .find(|(id, _)| *id == 12)
            .map(|(_, p)| *p)
            .unwrap();
        assert!(
            (ev.carrier_end_x.unwrap() - victim_anchor.0).abs() <= 1e-12
                && (ev.carrier_end_y.unwrap() - victim_anchor.1).abs() <= 1e-12,
            "carrier_end != 前视锚点"
        );
        assert!(
            (ev.subject_end_x.unwrap() - def_anchor.0).abs() <= 1e-12
                && (ev.subject_end_y.unwrap() - def_anchor.1).abs() <= 1e-12,
            "subject_end != 前视锚点"
        );
        let mut events2 = Vec::new();
        let mut obs2 = observation::BehaviorObservationRecorder::disabled();
        let s0 = s4_first_highlight_segment(&mut st, &mut events2, 0.5);
        s4_drive(&mut st, &mut rng, &mut events2, &mut obs2, s0, 1.0);
        assert!(distance_meters(st.pos[9], victim_anchor) <= 1e-6);
        assert!(distance_meters(st.pos[12], def_anchor) <= 1e-6);
    }

    /// S4：前视只复制声明的纯输入闭包；改变 `action_opportunity` / 非闭包计数不影响输出，
    /// 改变闭包字段（possession）会改变输出。
    #[test]
    fn s4_refresh_input_closure_is_pure() {
        let mut st = s3c_match_state();
        st.carrier = 10;
        set_player_pos_norm(&mut st, 10, (0.55, 0.5));
        set_player_pos_norm(&mut st, 7, (0.62, 0.48));
        let intent = s4_pass_intent(0.5, 10, (0.55, 0.5), 7, (0.70, 0.45));
        let e1 = live_lookahead(&st, &intent, 1.5);
        // 非闭包字段：action_opportunity / 计数 / 比分 / 标志。
        st.action_opportunity = Some(ActionOpportunity {
            carrier: 3,
            age_ticks: 7,
            deadline_ticks: 1,
            reason: OpportunityReason::PlayBroken,
        });
        st.opportunity_tally.exec_shoot += 9;
        st.module_shot_pending = true;
        st.last_pass_pair = Some((1, 2));
        st.home_score += 3;
        st.shot_pending_after_pass = true;
        st.open_play_target_only = true;
        st.motion_valid = true;
        let mut rng = SeededRng::new(999);
        let _ = rng.next_u64();
        let e2 = live_lookahead(&st, &intent, 1.5);
        assert_eq!(e1.anchors, e2.anchors, "非闭包字段影响了前视锚点");
        assert_eq!(e1.pos, e2.pos, "非闭包字段影响了前视全员端点");
        // 闭包字段：possession 改变 → 队形目标/分离不同 → 全员端点变化。
        st.possession ^= 1;
        let e3 = live_lookahead(&st, &intent, 1.5);
        assert_ne!(e1.pos, e3.pos, "possession 是闭包字段，改变后输出应变化");
    }

    /// S4：高亮期 refresh 零 RNG、无事件决策；从首个 decision 到 finalize 前 RNG 状态不变。
    #[test]
    fn s4_highlight_refresh_is_zero_rng_and_decisionless() {
        let mut st = s3c_match_state();
        st.carrier = 10;
        st.possession = 0;
        set_player_pos_norm(&mut st, 10, (0.55, 0.5));
        set_player_pos_norm(&mut st, 7, (0.62, 0.48));
        s4_decision_preamble(&mut st);
        let intent = s4_pass_intent(0.5, 10, (0.55, 0.5), 7, (0.70, 0.45));
        let ends = live_lookahead(&st, &intent, 2.53);
        st.highlight = Some(Highlight::from_ends(&intent, &ends, intent.outcome.clone(), None));
        let mut rng = SeededRng::new(203);
        let before = rng.state();
        let mut events = Vec::new();
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        let mut s = s4_first_highlight_segment(&mut st, &mut events, 0.5);
        st.action_opportunity = Some(ActionOpportunity {
            carrier: 10,
            age_ticks: 0,
            deadline_ticks: 5,
            reason: OpportunityReason::PlayBroken,
        });
        s = s4_drive(&mut st, &mut rng, &mut events, &mut obs, s, 2.6);
        // 非网格 t_end=2.53 → finalize 网格 2.6；边界在下一轮 A 阶段 finalize。
        assert!(st.highlight.is_some(), "2.6 边界应在下一轮才 finalize");
        let _ = scheduler_advance(
            &mut st,
            &mut rng,
            &mut events,
            2.6,
            60.0,
            &mut obs,
            &mut None,
        );
        assert!(st.highlight.is_none(), "2.6 应 finalize");
        assert_eq!(rng.state(), before, "高亮期/ finalize 消费了 RNG");
        assert!(st.action_opportunity.is_none(), "高亮 decision 应只失效机会（不评估）");
        // 除 beat 外无任何事件（高亮期没有事件决策）。
        assert!(
            events.iter().all(|e| e.type_ == EventType::Beat),
            "高亮期出现了非 beat 事件"
        );
        assert!(events.len() >= 8, "高亮 beat 样本不足（{}）", events.len());
    }

    /// S4 / H3：impact 末速上限 `v_end ≤ REACH_TOL_M/dt_rem` 与锚点差 ≤0.25m；
    /// 违例只计数，不改 `st.pos`。
    #[test]
    fn s4_impact_end_speed_cap_and_anchor_bound() {
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        // dt_rem = 1.1 − 1.03 = 0.07 → cap = 0.25/0.07 ≈ 3.571。
        let mk = |v_end: f64, anchor: (f64, f64)| {
            s4_test_highlight_ex(
                0.5,
                1.03,
                vec![(7, anchor)],
                vec![(7, anchor)],
                vec![(MotionMode::Chase, ArriveMode::Impact)],
                vec![v_end],
                HighlightOutcome::PassCaught {
                    receiver: 7,
                    catch_pos: anchor,
                },
            )
        };
        // 违例：v_end=5.0 > cap，且锚点差 0.3 > 0.25。
        let mut st = s3c_match_state();
        // 锚点—网格差 0.3m（归一化 x 偏移 0.3/105）。
        set_player_pos_norm(&mut st, 7, (0.5 + 0.3 / PITCH_LENGTH_M, 0.5));
        st.carrier = 10;
        st.highlight = Some(mk(5.0, (0.5, 0.5)));
        let mut rng = SeededRng::new(204);
        let mut events = Vec::new();
        let pos_before = st.pos[7];
        finalize_highlight(&mut st, &mut rng, &mut events, 1.1, &mut obs);
        assert_eq!(st.motion_probe.highlight_infeasible_count, 1, "应记一次 highlight_infeasible");
        assert_eq!(st.pos[7], pos_before, "finalize 不得把锚点写进 st.pos");
        // 合规：v_end=1.0 < cap，锚点差 0.1 ≤ 0.25。
        let mut st = s3c_match_state();
        // 锚点—网格差 0.1m（归一化 x 偏移 0.1/105）。
        set_player_pos_norm(&mut st, 7, (0.5 + 0.1 / PITCH_LENGTH_M, 0.5));
        st.carrier = 10;
        st.highlight = Some(mk(1.0, (0.5, 0.5)));
        finalize_highlight(&mut st, &mut rng, &mut events, 1.1, &mut obs);
        assert_eq!(
            st.motion_probe.highlight_infeasible_count, 0,
            "合规样本不应计数（first={:?} id={:?} amt={} pos={:?}）",
            st.motion_probe.first_highlight_infeasible_t,
            st.motion_probe.first_highlight_infeasible_id,
            st.motion_probe.first_highlight_infeasible_amount_m,
            st.pos[7]
        );
    }

    /// S4 / H3：`st.pos` 只按整 `SIM_DT` 步推进；改变锚点不得改变网格端点
    /// （把实现改成 `advance(anchor)` 写 pos 时本测试必红）。
    #[test]
    fn s4_finalize_full_steps_only_no_partial_pos() {
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        let run = |anchor: (f64, f64), t_end: f64| -> (f64, f64) {
            let mut st = s3c_match_state();
            st.carrier = 10;
            set_player_pos_norm(&mut st, 10, (0.55, 0.5));
            set_player_pos_norm(&mut st, 7, (0.62, 0.48));
            s4_decision_preamble(&mut st);
            st.highlight = Some(s4_test_highlight_ex(
                0.5,
                t_end,
                vec![(7, anchor)],
                vec![(7, (0.66, 0.46))],
                vec![(MotionMode::Chase, ArriveMode::Impact)],
                vec![0.0],
                HighlightOutcome::PassCaught {
                    receiver: 7,
                    catch_pos: anchor,
                },
            ));
            let mut rng = SeededRng::new(205);
            let mut events = Vec::new();
            let mut obs2 = observation::BehaviorObservationRecorder::disabled();
            let s0 = s4_first_highlight_segment(&mut st, &mut events, 0.5);
            s4_drive(&mut st, &mut rng, &mut events, &mut obs2, s0, 1.1);
            (st.pos[7].0, st.pos[7].1)
        };
        // 控制：同一 plan、t_end 很远（1.1 前不 finalize）→ 1.1 的整步积分端点。
        let control = run((0.66, 0.46), 99.0);
        let a = run((0.66, 0.46), 1.03);
        let b = run((0.95, 0.10), 1.03);
        assert!(
            distance_meters(a, b) <= 1e-9,
            "finalize 网格端点随锚点变化（疑似用部分步/锚点写 st.pos）: {a:?} vs {b:?}"
        );
        assert!(
            distance_meters(a, control) <= 1e-9,
            "finalize 网格端点 != 整步积分控制值: {a:?} vs {control:?}"
        );
        // 直接调 `finalize_highlight`：不同锚点不得改写 `st.pos`（把实现改成
        // `advance(anchor)` / 先写锚点再推时这里必红）。
        let direct = |anchor: (f64, f64)| -> ((f64, f64), (f64, f64)) {
            let mut st = s3c_match_state();
            st.carrier = 10;
            set_player_pos_norm(&mut st, 7, (0.5, 0.5));
            s4_decision_preamble(&mut st);
            st.highlight = Some(s4_test_highlight_ex(
                0.5,
                1.03,
                vec![(7, anchor)],
                vec![(7, (0.5, 0.5))],
                vec![(MotionMode::Chase, ArriveMode::Impact)],
                vec![0.0],
                HighlightOutcome::PassCaught {
                    receiver: 7,
                    catch_pos: anchor,
                },
            ));
            let before = st.pos[7];
            let mut rng = SeededRng::new(205);
            let mut events = Vec::new();
            let mut obs2 = observation::BehaviorObservationRecorder::disabled();
            finalize_highlight(&mut st, &mut rng, &mut events, 1.1, &mut obs2);
            (before, st.pos[7])
        };
        let (b1, a1) = direct((0.5, 0.5));
        let (b2, a2) = direct((0.95, 0.10));
        assert!(
            distance_meters(b1, b2) <= 1e-12,
            "构造前置网格应相同: {b1:?} vs {b2:?}"
        );
        assert!(
            distance_meters(a1, a2) <= 1e-12,
            "finalize 把锚点写进了 st.pos: {a1:?} vs {a2:?}"
        );
        assert!(
            distance_meters(a1, b1) <= 1e-12,
            "finalize 改变了网格端点: {:?} → {a1:?}",
            b1
        );
    }

    /// S4 / H3：settle（v_end≤0.5）锚点—网格差 ≤0.05m 且 ≤REACH_TOL_M；不误报。
    #[test]
    fn s4_settle_finalize_within_005_and_reach_tol() {
        let mut st = s3c_match_state();
        st.carrier = -1;
        set_player_pos_norm(&mut st, 7, (0.5, 0.1));
        s4_decision_preamble(&mut st);
        let intent = HighlightIntent {
            t_start: 0.5,
            plans: vec![ParticipantPlan {
                id: 7,
                target: (0.5, 0.1),
                mode: MotionMode::Run,
                arrive: ArriveMode::Settle,
            }],
            ball_end: (0.8, 0.5),
            outcome: HighlightOutcome::PassLost {
                land: (0.8, 0.5),
                dir: (1.0, 0.0),
            },
        };
        let ends = live_lookahead(&st, &intent, 1.03);
        let anchor = ends.anchor(7).unwrap();
        let v_end = ends.v_end[0];
        assert!(v_end <= motion::REACH_SPEED_TOL + 1e-9, "settle v_end={v_end} 超限");
        st.highlight = Some(Highlight::from_ends(&intent, &ends, intent.outcome.clone(), None));
        let mut rng = SeededRng::new(206);
        let mut events = Vec::new();
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        let s0 = s4_first_highlight_segment(&mut st, &mut events, 0.5);
        s4_drive(&mut st, &mut rng, &mut events, &mut obs, s0, 1.1);
        let grid_pos = st.pos[7];
        let _ = scheduler_advance(&mut st, &mut rng, &mut events, 1.1, 60.0, &mut obs, &mut None);
        let diff = distance_meters(anchor, grid_pos);
        assert!(diff <= 0.05 + 1e-9, "settle 锚点差 {diff:.4}m > 0.05m");
        assert!(diff <= motion::REACH_TOL_M + 1e-9);
        assert_eq!(st.motion_probe.highlight_infeasible_count, 0, "settle 合规样本不应计数");
    }

    /// S4：高亮参与者每段位移 >ε_move 时进 movers(action=highlight)；零位移段不出现在 movers。
    #[test]
    fn s4_participants_in_movers_action_highlight() {
        let mut st = s3c_match_state();
        st.carrier = -1;
        set_player_pos_norm(&mut st, 7, (0.30, 0.50));
        set_player_pos_norm(&mut st, 8, (0.80, 0.20));
        s4_decision_preamble(&mut st);
        st.highlight = Some(s4_test_highlight_ex(
            0.5,
            1.5,
            vec![(7, (0.30, 0.5)), (8, (0.80, 0.2))],
            vec![(7, (0.60, 0.50)), (8, (0.80, 0.20))],
            vec![
                (MotionMode::Chase, ArriveMode::Impact),
                (MotionMode::Run, ArriveMode::Settle),
            ],
            vec![0.0, 0.0],
            HighlightOutcome::PassLost {
                land: (0.60, 0.50),
                dir: (1.0, 0.0),
            },
        ));
        let mut rng = SeededRng::new(207);
        let mut events = Vec::new();
        let _ = s4_first_highlight_segment(&mut st, &mut events, 0.5);
        let beat = events
            .iter()
            .find(|e| e.type_ == EventType::Beat && (e.t - 0.5).abs() <= 1e-9)
            .expect("应有 t=0.5 高亮 beat");
        let movers = beat.movers.as_ref().expect("高亮 beat 应有 movers");
        let m7 = movers.iter().find(|m| m.id == 7).expect("移动参与者应有 mover");
        assert_eq!(m7.action, "highlight");
        assert!(distance_meters((m7.from_x, m7.from_y), (m7.to_x, m7.to_y)) > 1e-3);
        assert!(
            movers.iter().all(|m| m.id != 8),
            "零位移参与者不应出现在 movers: {movers:?}"
        );
    }

    /// S4：高亮期禁 main/ball（参与者/旧 carrier 只由 movers 表达）。
    #[test]
    fn s4_no_main_ball_during_highlight() {
        let mut st = s3c_match_state();
        st.carrier = 10;
        set_player_pos_norm(&mut st, 10, (0.55, 0.5));
        set_player_pos_norm(&mut st, 7, (0.62, 0.48));
        s4_decision_preamble(&mut st);
        let intent = s4_pass_intent(0.5, 10, (0.55, 0.5), 7, (0.70, 0.45));
        let ends = live_lookahead(&st, &intent, 2.5);
        st.highlight = Some(Highlight::from_ends(&intent, &ends, intent.outcome.clone(), None));
        let mut rng = SeededRng::new(208);
        let mut events = Vec::new();
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        let mut s = s4_first_highlight_segment(&mut st, &mut events, 0.5);
        s4_drive(&mut st, &mut rng, &mut events, &mut obs, s, 2.5);
        let hl_beats: Vec<&Event> = events
            .iter()
            .filter(|e| e.type_ == EventType::Beat && e.t < 2.5 - 1e-9)
            .collect();
        assert!(hl_beats.len() >= 8, "高亮 beat 样本不足（{}）", hl_beats.len());
        for b in hl_beats {
            assert!(b.main.is_none(), "高亮期 beat t={} 携带 main", b.t);
            assert!(b.ball.is_none(), "高亮期 beat t={} 携带 ball", b.t);
        }
    }

    /// S4：t_end=1.03 → finalize 网格 1.1；finalize 不做位置投影（与同 plan 的控制轨迹一致）。
    #[test]
    fn s4_finalize_grid_continuous_no_projection() {
        let run = |t_end: f64| -> ((f64, f64), bool) {
            let mut st = s3c_match_state();
            st.carrier = 10;
            set_player_pos_norm(&mut st, 10, (0.55, 0.5));
            set_player_pos_norm(&mut st, 7, (0.62, 0.48));
            s4_decision_preamble(&mut st);
            st.highlight = Some(s4_test_highlight_ex(
                0.5,
                t_end,
                vec![(7, (0.66, 0.46))],
                vec![(7, (0.66, 0.46))],
                vec![(MotionMode::Chase, ArriveMode::Impact)],
                vec![0.0],
                HighlightOutcome::PassCaught {
                    receiver: 7,
                    catch_pos: (0.66, 0.46),
                },
            ));
            let mut rng = SeededRng::new(209);
            let mut events = Vec::new();
            let mut obs = observation::BehaviorObservationRecorder::disabled();
            let s0 = s4_first_highlight_segment(&mut st, &mut events, 0.5);
            s4_drive(&mut st, &mut rng, &mut events, &mut obs, s0, 1.1);
            let grid_pos = st.pos[7];
            // t_end=1.03 的 finalize 在 1.1 边界（下一轮 A）执行；控制跑保持高亮。
            if t_end < 50.0 {
                let _ = scheduler_advance(
                    &mut st,
                    &mut rng,
                    &mut events,
                    1.1,
                    60.0,
                    &mut obs,
                    &mut None,
                );
            }
            (grid_pos, st.highlight.is_some())
        };
        assert_eq!(motion::grid_ceil(1.03), 1.1);
        let (finalized_pos, hl_left) = run(1.03);
        assert!(!hl_left, "t_end=1.03 应在 1.1 finalize");
        // 同一 plan、t_end 很远（1.1 前不 finalize）的整步控制端点必须一致。
        let (control_pos, hl_control_left) = run(99.0);
        assert!(hl_control_left, "控制跑在 1.1 应仍处高亮");
        assert!(
            distance_meters(finalized_pos, control_pos) <= 1e-9,
            "finalize 改变了网格端点（疑似投影）: {finalized_pos:?} vs {control_pos:?}"
        );
    }

    /// S4：长高亮（t_end≥2.0s，跨≥2 个 D）前视与实跑一致；冻结/省略 D 刷新必分叉。
    #[test]
    fn s4_long_highlight_lookahead_matches_runtime() {
        // 接球者目标远离，旁边放一名队友（分离耦合），让 D 刷新的队形相位差异可观测。
        let build = || {
            let mut st = s3c_match_state();
            st.carrier = 10;
            st.possession = 0;
            set_player_pos_norm(&mut st, 10, (0.30, 0.50));
            set_player_pos_norm(&mut st, 7, (0.45, 0.50));
            set_player_pos_norm(&mut st, 8, (0.45, 0.54));
            st
        };
        let intent = s4_pass_intent(0.5, 10, (0.30, 0.50), 7, (0.75, 0.45));
        let mut st = build();
        s4_decision_preamble(&mut st);
        let refresh_ends = live_lookahead(&st, &intent, 3.0);
        let frozen_ends = live_lookahead_frozen_targets(&st, &intent, 3.0);
        let a_ref = refresh_ends.anchor(7).unwrap();
        // 敏感性：省略 D 刷新会让**某一球员**在 t_end 的位置分叉 >REACH_TOL_M。
        let max_frozen_diff = (0..22usize)
            .map(|i| distance_meters(refresh_ends.pos[i], frozen_ends.pos[i]))
            .fold(0.0f64, f64::max);
        assert!(
            max_frozen_diff > motion::REACH_TOL_M,
            "构造场景对刷新不敏感（max diff={max_frozen_diff:.4}m）——测试会空转"
        );
        let mut st2 = build();
        s4_decision_preamble(&mut st2);
        st2.highlight = Some(Highlight::from_ends(
            &intent,
            &refresh_ends,
            intent.outcome.clone(),
            None,
        ));
        let mut rng = SeededRng::new(210);
        let mut events = Vec::new();
        let mut obs = observation::BehaviorObservationRecorder::disabled();
        let s0 = s4_first_highlight_segment(&mut st2, &mut events, 0.5);
        s4_drive(&mut st2, &mut rng, &mut events, &mut obs, s0, 3.0);
        assert!(st2.highlight.is_some(), "3.0 前不应 finalize");
        // 实跑（全部 22 人）必须与带 D 刷新的前视逐位一致；若运行端口径省略/冻结刷新，
        // 非参与者会走 frozen 轨迹（max_frozen_diff > REACH_TOL_M）→ 本断言必红。
        let mut max_runtime_diff = 0.0f64;
        for i in 0..22usize {
            max_runtime_diff =
                max_runtime_diff.max(distance_meters(st2.pos[i], refresh_ends.pos[i]));
        }
        assert!(
            max_runtime_diff <= 1e-6,
            "长高亮实跑与刷新前视分叉（max={max_runtime_diff:.4}m；参与者锚点 {a_ref:?} vs {:?}）",
            st2.pos[7]
        );
    }

    /// S4：`frozen_segs` 显示线机制退役；观察层 frozen 标签保留。
    #[test]
    fn s4_frozen_display_line_retired() {
        let src = include_str!("lib.rs");
        let prod = src.split("#[cfg(test)]").next().expect("源文件应有生产段");
        assert!(
            !prod.contains("highlight_frozen_segs"),
            "生产段仍保留 highlight_frozen_segs 显示线机制"
        );
        assert!(
            !prod.contains("frozen_segs"),
            "生产段仍出现 frozen_segs"
        );
        // 观察层 frozen 标签保留（只作标签，不参与运动/分离）。
        assert!(
            prod.contains("obs.observe_state(") && prod.contains("frozen"),
            "观察层 frozen 标签被一并删掉了（应保留）"
        );
        // 参与者由 movers 表达（不是第二个合成直线源）。
        assert!(prod.contains("\"highlight\".to_string()"), "缺少参与者 highlight mover");
    }

    /// S5b：`shot_keeper_reachable_point` 的返回顺序是 `(point_at(u), u)`（点在前、参数在后）。
    ///
    /// 顺序在代码里容易写反（注释曾写成 `(u, 交点)`）；本条只钉接口顺序，
    /// 不测扫描/二分精度（长飞行时间下首段即可达）。
    #[test]
    fn s5b_shot_keeper_reachable_point_returns_point_then_u() {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        let shooter = (0.2, 0.5);
        let aim = (0.9, 0.5);
        st.pos_m[0] = motion::metric::norm_to_m(shooter.0, shooter.1);
        let flight = 100.0;
        let (point, u) = shot_keeper_reachable_point(&st, 0, shooter, aim, flight)
            .expect("长飞行时间下门将必可达");
        let expected = (
            shooter.0 + (aim.0 - shooter.0) * u,
            shooter.1 + (aim.1 - shooter.1) * u,
        );
        assert_eq!(point, expected, "返回顺序必须是 (point_at(u), u)");
        assert!(u > 0.0 && u < 1.0, "u 应在 (0,1)：{u}");
    }

    /// S5b：`tackle_scheme_targets` 的 scheme 0–3 必须逐项符合函数注释表。
    ///
    /// 用受控几何（subject 朝 +x、carrier 朝 −x、def→contact 沿 +x）逐 scheme 断言
    /// `(subject_target, carrier_target)`；不测完整前视/修复循环。
    #[test]
    fn s5b_tackle_scheme_targets_match_documented_table() {
        let lineup = default_lineup();
        let mut st = MatchState::new(&lineup);
        let subject_id = 1;
        let carrier_id = 2;
        let subject_pos_m = (21.0, 34.0);
        let carrier_pos_m = (84.0, 34.0);
        st.motion[subject_id as usize].pos_m = subject_pos_m;
        st.motion[subject_id as usize].heading = 0.0;
        st.motion[carrier_id as usize].pos_m = carrier_pos_m;
        st.motion[carrier_id as usize].heading = std::f64::consts::PI;

        let contact_norm = (0.35, 0.5);
        let def_start_norm = (0.30, 0.5);
        let dist_m = 3.4;
        let to_norm = motion::metric::m_to_norm;
        let heading_target = |pos_m: (f64, f64), heading: f64| {
            to_norm(offset_in_pitch_m(pos_m, (heading.cos(), heading.sin()), dist_m))
        };
        let subject_heading = heading_target(subject_pos_m, 0.0);
        let carrier_heading = heading_target(carrier_pos_m, std::f64::consts::PI);

        let contact_m = motion::metric::norm_to_m(contact_norm.0, contact_norm.1);
        let def_start_m = motion::metric::norm_to_m(def_start_norm.0, def_start_norm.1);
        let (dx, dy) = (contact_m.0 - def_start_m.0, contact_m.1 - def_start_m.1);
        let len = dx.hypot(dy);
        let dir = if len < 1e-9 { (1.0, 0.0) } else { (dx / len, dy / len) };
        let scheme0_subject = to_norm(offset_in_pitch_m(contact_m, dir, dist_m));
        let scheme0_carrier = to_norm(offset_in_pitch_m(contact_m, (-dir.0, -dir.1), dist_m));

        let cases = [
            (0u8, scheme0_subject, scheme0_carrier, "0 = 沿接触轴反向"),
            (1, subject_heading, carrier_heading, "1 = 双方各自朝向前推"),
            (2, subject_heading, contact_norm, "2 = 仅防守者前推、被抢者=接触点"),
            (3, def_start_norm, carrier_heading, "3 = 仅被抢者前推、防守者=起点"),
        ];
        for (scheme, want_subject, want_carrier, label) in cases {
            let got = tackle_scheme_targets(
                &st,
                subject_id,
                carrier_id,
                contact_norm,
                def_start_norm,
                dist_m,
                scheme,
            );
            assert_eq!(got.0, want_subject, "scheme {scheme}（{label}）subject 目标不符");
            assert_eq!(got.1, want_carrier, "scheme {scheme}（{label}）carrier 目标不符");
        }
    }

    // ===== C1a S3b 验收测试（开放比赛 5Hz beat + 10Hz 积分） =====

    /// 跑一场带 [`MotionProbe`] 读数的比赛（测试构建）。
    fn probe_run(seed: u64, dur: f64, suppress_open_play_beats: bool) -> (Vec<Event>, MotionProbe) {
        let cfg = MatchConfig {
            match_duration_seconds: dur,
            demo_mode: false,
            model_version: MODEL_VERSION,
        };
        match_events_with_probe(
            seed,
            cfg,
            &mut observation::BehaviorObservationRecorder::disabled(),
            suppress_open_play_beats,
        )
    }

    /// **实际 scheduler 的 0–1s 段表**（design D2.3）：
    /// t=0.5,0.7,0.9,1.0,1.1,1.3；dt=0.2,0.2,0.1,0.1,0.2,0.2。
    ///
    /// 与 `motion::tests::scheduler_boundary_table_0_1s`（纯 `next_boundary` 表）互补：
    /// 本条证明**引擎真的按 S=B∪D 发 beat**，且每条 beat 带 `dt`。
    #[test]
    fn scheduler_boundary_table_0_1s() {
        let (events, probe) = probe_run(1, 2.0, false);
        let beats: Vec<&Event> = events.iter().filter(|e| e.type_ == EventType::Beat).collect();
        let want: [(f64, f64); 6] = [
            (0.5, 0.2),
            (0.7, 0.2),
            (0.9, 0.1),
            (1.0, 0.1),
            (1.1, 0.2),
            (1.3, 0.2),
        ];
        for (i, (wt, wdt)) in want.iter().enumerate() {
            let b = beats
                .get(i)
                .unwrap_or_else(|| panic!("0–1s 段表缺第 {i} 条 beat"));
            assert!(
                (b.t - *wt).abs() <= 1e-9,
                "第 {i} 条 beat t={} != {wt}",
                b.t
            );
            assert_eq!(
                b.dt.map(|d| (d * 1e9).round() / 1e9),
                Some((wdt * 1e9).round() / 1e9),
                "第 {i} 条 beat t={} dt={:?} != {wdt}",
                b.t,
                b.dt
            );
        }
        for b in beats.iter().take(6) {
            println!("[s3b table] t={:.1} dt={:?}", b.t, b.dt);
        }
        // 前 6 段全部是开放比赛（首 1.5s 无事件切段），beat 必然带 dt。
        assert!(probe.open_play_beats >= 6);
        assert_eq!(probe.inter_decision_rng_changes, 0);
    }

    /// 每条开放比赛 beat 的 `t+dt` == 下一条 beat/切段事件 t（终场末段 == dur）。
    #[test]
    fn beat_dt_matches_next_segment() {
        let dur = 120.0;
        let (events, probe) = probe_run(1, dur, false);
        let mut checked = 0usize;
        let mut judgement_gaps = 0usize;
        for (i, e) in events.iter().enumerate() {
            if e.type_ != EventType::Beat {
                continue;
            }
            let Some(dt) = e.dt else { continue };
            let end = e.t + dt;
            if (end - dur).abs() <= 1e-9 {
                checked += 1;
                continue;
            }
            // beat 后下一条事件（任何类型）必须恰在 t+dt：开放比赛续段的 beat 本身，
            // 或切段边界上的 pass/shot/tackle/foul 等非 beat 事件。
            let next = events[i + 1..]
                .iter()
                .find(|n| n.t > e.t + 1e-9)
                .unwrap_or_else(|| panic!("t={} 的 beat 之后没有任何事件", e.t));
            if (next.t - end).abs() > 1e-9 {
                // C1a S3c 显式例外（design D2.3）：重开准备判定段（从 finalize 进入
                // prep 的边界）不产 beat。该边界上没有引擎事件，故下一条事件落在其后
                // 0.1/0.2s 的首个准备段 beat；其余任何偏差仍是错误。
                assert!(
                    next.t > end && next.t - end <= 0.2 + 1e-9,
                    "t={} dt={dt}: t+dt={end} != 下一条事件 t={} ({:?})，且不是重开判定段例外",
                    e.t,
                    next.t,
                    next.type_
                );
                judgement_gaps += 1;
            }
            checked += 1;
        }
        println!("[beat dt] judgement-segment gaps = {judgement_gaps}");
        let dt_beats = events
            .iter()
            .filter(|e| e.type_ == EventType::Beat && e.dt.is_some())
            .count();
        let legacy_beats = events
            .iter()
            .filter(|e| e.type_ == EventType::Beat && e.dt.is_none())
            .count();
        assert_eq!(
            checked, dt_beats,
            "带 dt 的 beat 检查数 {checked} != 带 dt beat 总数 {dt_beats}"
        );
        // C1a S3c：全状态连续段都带 dt；legacy 只剩 shot_setup（S7 迁）。
        assert!(
            dt_beats > legacy_beats,
            "带 dt beat ({dt_beats}) 不多于 legacy beat ({legacy_beats})——全状态 10Hz 未生效"
        );
        assert!(checked > 20, "连续状态 beat 样本不足（{checked}）——测试空转");
    }

    /// 相邻开放比赛段的实体连续性：`from(N+1) == to(N)`（EPS 1e-9）。
    #[test]
    fn open_play_mover_continuity() {
        let (events, _) = probe_run(1, 120.0, false);
        let beats: Vec<&Event> = events
            .iter()
            .filter(|e| e.type_ == EventType::Beat && e.dt.is_some())
            .collect();
        let mut checks = 0usize;
        for w in beats.windows(2) {
            let (a, b) = (w[0], w[1]);
            if (a.t + a.dt.unwrap() - b.t).abs() > 1e-9 {
                continue; // 非相邻开放段（中间夹了非开放/切段）
            }
            let mut prev: Vec<(i32, f64, f64)> = Vec::new();
            if let Some(m) = &a.main {
                prev.push((m.subject, m.x2, m.y2));
            }
            if let Some(ms) = &a.movers {
                for m in ms {
                    prev.push((m.id, m.to_x, m.to_y));
                }
            }
            let mut cur: Vec<(i32, f64, f64)> = Vec::new();
            if let Some(m) = &b.main {
                cur.push((m.subject, m.x, m.y));
            }
            if let Some(ms) = &b.movers {
                for m in ms {
                    cur.push((m.id, m.from_x, m.from_y));
                }
            }
            for (id, x, y) in cur {
                if let Some((_, px, py)) = prev.iter().find(|(pid, _, _)| *pid == id) {
                    assert!(
                        (x - px).abs() <= 1e-9 && (y - py).abs() <= 1e-9,
                        "t={} -> {}: id {id} from=({x:.9},{y:.9}) != 上段 to=({px:.9},{py:.9})",
                        a.t, b.t
                    );
                    checks += 1;
                }
            }
        }
        assert!(checks > 500, "连续性样本不足（{checks}）——测试空转");
    }

    /// D4.4 硬预算：实际 10Hz scheduler 逐子步 `|Δv_total| ≤ A_MAX·SIM_DT`
    /// （等价分离分量 `|Δpos_sep| ≤ A_MAX·SIM_DT²`），并附两口径 fixture + infeasible 读数。
    #[test]
    fn substep_budget_never_exceeds_amax() {
        let a_max = motion::A_MAX;
        let sim_dt = motion::SIM_DT;
        let hard_pos_budget = a_max * sim_dt * sim_dt; // 0.08m
        let observation_2hz_budget = a_max * DECISION_DT; // 4m（S2b 决策拍口径）

        // fixture 1：0.2m / 0.1s —— 观测口径不超（0.2 < 4m），硬口径超（0.2 > 0.08m）。
        let req_02 = 0.2f64;
        assert!(req_02 <= observation_2hz_budget + 1e-12);
        assert!(req_02 > hard_pos_budget + 1e-12);
        let from = (0.5, 0.5);
        let to_02 = (
            from.0 + req_02 / PITCH_LENGTH_M,
            from.1,
        );
        let mut b = SeparationPushBudget::new(sim_dt);
        let applied_02 = b.push(5, from, to_02);
        let applied_02_m = motion::metric::distance_m(
            motion::metric::norm_to_m(from.0, from.1),
            motion::metric::norm_to_m(applied_02.0, applied_02.1),
        );
        assert!(
            (applied_02_m - hard_pos_budget).abs() <= 1e-9,
            "0.2m/0.1s 应被硬预算裁到 {hard_pos_budget}m，实际 {applied_02_m}"
        );
        assert_eq!(b.clipped, 1, "0.2m/0.1s 未被标记 clipped");

        // fixture 2：5m / 0.5s —— 观测口径（5 > 4m）与硬口径（Δv=10 > A_MAX）均超。
        let req_5 = 5.0f64;
        assert!(req_5 > observation_2hz_budget + 1e-12);
        assert!(req_5 / DECISION_DT > a_max + 1e-12);
        let to_5 = (from.0 + req_5 / PITCH_LENGTH_M, from.1);
        let mut b = SeparationPushBudget::new(DECISION_DT);
        let applied_5 = b.push(6, from, to_5);
        let applied_5_m = motion::metric::distance_m(
            motion::metric::norm_to_m(from.0, from.1),
            motion::metric::norm_to_m(applied_5.0, applied_5.1),
        );
        assert!(
            (applied_5_m - a_max * DECISION_DT * DECISION_DT).abs() <= 1e-9,
            "5m/0.5s 应被硬预算裁到 {}m，实际 {applied_5_m}",
            a_max * DECISION_DT * DECISION_DT
        );
        assert_eq!(b.clipped, 1, "5m/0.5s 未被标记 clipped");

        // 实际 scheduler：逐子步读数（5 seed × 300s，含 boundary-wall 覆盖）。
        let mut total_substeps = 0u64;
        let mut max_dv = 0.0f64;
        let mut max_dv_clean = 0.0f64;
        let mut max_dpos = 0.0f64;
        let mut max_proj = 0.0f64;
        let mut infeasible = 0u64;
        let mut boundary_infeasible = 0u64;
        let mut triggers = 0u64;
        let mut beats = 0u64;
        // 3 个基线 seed + seed6/17：后两者在 300s 窗口内覆盖 boundary-wall 路径
        // （anti-vacuity 需要 wall 样本；不能靠放宽断言掩盖）。
        for seed in [1u64, 2, 3, 6, 17] {
            let (_, probe) = probe_run(seed, 300.0, false);
            total_substeps += probe.substeps;
            max_dv = max_dv.max(probe.max_substep_dv);
            max_dv_clean = max_dv_clean.max(probe.max_substep_dv_clean);
            max_dpos = max_dpos.max(probe.max_substep_dpos_m);
            max_proj = max_proj.max(probe.max_projection_correction_m);
            infeasible += probe.constraint_infeasible_count;
            boundary_infeasible += probe.boundary_infeasible_count;
            triggers += probe.projection_triggers;
            beats += probe.open_play_beats;
            println!(
                "[s3b budget] seed={seed} substeps={} max_dv={:.6} (id={}) clean_dv={:.6} \
                 max_dpos={:.6}m max_proj_corr={:.6}m proj_triggers={} infeasible={} \
                 boundary_infeasible={} open_beats={} checks={} mismatches={}",
                probe.substeps,
                probe.max_substep_dv,
                probe.max_substep_dv_id,
                probe.max_substep_dv_clean,
                probe.max_substep_dpos_m,
                probe.max_projection_correction_m,
                probe.projection_triggers,
                probe.constraint_infeasible_count,
                probe.boundary_infeasible_count,
                probe.open_play_beats,
                probe.projection_checks,
                probe.projection_mismatches
            );
        }
        println!(
            "[s3b budget] TOTAL substeps={total_substeps} max_dv={max_dv:.6} \
             max_dv_clean={max_dv_clean:.6} max_dpos={max_dpos:.6}m \
             max_proj_corr={max_proj:.6}m proj_triggers={triggers} \
             separation_infeasible={infeasible} boundary_infeasible={boundary_infeasible} \
             open_beats={beats}"
        );
        assert!(total_substeps > 1_000, "子步样本不足（{total_substeps}）——测试空转");
        assert!(beats > 100, "开放比赛 beat 样本不足（{beats}）——测试空转");
        // 所有子步（**包括** D4.4#8 边界-wall 路径）都必须满足总向量预算。墙清零法向
        // 速度是外部约束脉冲，但提交速度已在 `integrate_substeps_masked` 里按
        // `|Δv| ≤ A_MAX·dt` 限回；不得再留「已标记 infeasible 就允许超预算 mover」的路径。
        assert!(
            max_dv_clean <= a_max * sim_dt + 1e-9,
            "无边界不可行子步的 |Δv|={max_dv_clean} 超 A_MAX·SIM_DT={}",
            a_max * sim_dt
        );
        assert!(
            max_dv <= a_max * sim_dt + 1e-9,
            "出现超预算子步（max_dv={max_dv}）——wall 路径也须把提交速度限回 \
             A_MAX·SIM_DT={}（boundary_infeasible={boundary_infeasible}）",
            a_max * sim_dt
        );
        // 防空转：5 seed × 300s 必须真的覆盖边界-wall 路径，否则上面「限回」断言
        // 可以靠「wall 从不发生」通过。
        assert!(
            boundary_infeasible > 0,
            "本样本未覆盖 boundary-wall 路径（boundary_infeasible=0）——限回断言空转"
        );
        assert!(
            max_proj <= hard_pos_budget + 1e-9,
            "分离投影修正 {max_proj}m 超 A_MAX·SIM_DT²={hard_pos_budget}m"
        );
        assert!(
            max_dpos <= motion::V_MAX * sim_dt + hard_pos_budget + 1e-9,
            "单子步总 |Δpos|={max_dpos}m 超速度上界+分离预算 ({})m",
            motion::V_MAX * sim_dt + hard_pos_budget
        );
        // S3b 只判开放比赛 10Hz：投影触发目标 0（S5a 预注册；全状态 p53 硬门在 S3c）。
        assert_eq!(triggers, 0, "开放比赛 10Hz projection_triggers 必须为 0");
        assert_eq!(
            infeasible, 0,
            "开放比赛 10Hz 分离/投影 constraint_infeasible 必须为 0（量见 probe 打印）"
        );
    }

    /// 目标在 1.5m 外时仍减速到点（不整拍冻结）；进入 1m 到达半径后速度归零。
    #[test]
    fn arrival_no_dead_zone_stall() {
        let dt = DECISION_DT;
        let d = 1.5;
        assert!(
            d < 2.0,
            "夹具必须落在旧 dead-zone（2m）内，否则测不出冻结"
        );
        let step = mover_arrival_step_m(d, RUN_SPEED_MS, dt);
        assert!(step > 0.0, "1.5m 外目标被整拍冻结（step=0）");
        assert!(step <= d, "步长过冲：{step} > {d}");
        let remaining = d - step;
        assert!(
            remaining <= motion::ARRIVE_RADIUS_M + 1e-9,
            "制动曲线一步后剩余 {remaining}m > 到达半径 {}m",
            motion::ARRIVE_RADIUS_M
        );
        assert_eq!(
            mover_arrival_step_m(0.5, RUN_SPEED_MS, dt),
            0.0,
            "到达半径内必须停（速度归零），不得继续抖动"
        );
        // 2m 边界外也不得出现「到 2m 整拍冻结」：1.9m 仍需前进。
        assert!(mover_arrival_step_m(1.9, RUN_SPEED_MS, dt) > 0.0);
    }

    /// 五类走 `compute_mover_candidates` 的状态（开放/门将/重开走位/松球/死球）：
    /// 目标 1.5m（旧 dead-zone 内）时都产 mover，而不是整拍冻结；到 1m 内后稳定。
    #[test]
    fn no_dead_zone_freeze_in_any_state() {
        #[derive(Clone, Copy)]
        enum Scene {
            Open,
            Keeper,
            Restart,
            Loose,
            Dead,
        }
        fn scene(kind: Scene) -> (MatchState, i32) {
            let mut st = MatchState::new(&default_lineup());
            st.possession = 0;
            st.carrier = 9;
            set_player_pos_norm(&mut st, 9, (0.5, 0.5));
            set_ball_pos_norm(&mut st, (0.5, 0.5));
            let id = match kind {
                Scene::Open => 5,
                Scene::Keeper => 0,
                Scene::Restart => {
                    st.carrier = -1;
                    st.restart_prep = Some(RestartPrep {
                        player: 8,
                        target: (0.1, 0.5),
                        stand: (0.1, 0.5),
                        kind: RestartKind::ThrowIn,
                        ticks: 0,
                    });
                    set_ball_pos_norm(&mut st, (0.1, 0.5));
                    5
                }
                Scene::Loose => {
                    st.carrier = -1;
                    st.loose = Some(LooseBall {
                        pos: (0.5, 0.5),
                        dir: (1.0, 0.0),
                        speed: 3.0,
                        chaser: 9,
                        ticks: 0,
                        battle: None,
                    });
                    set_ball_pos_norm(&mut st, (0.5, 0.5));
                    5
                }
                Scene::Dead => {
                    st.carrier = -1;
                    st.dead_ball = Some(DeadBall {
                        goal: false,
                        remaining: 1,
                        preparing: false,
                        kickoff_id: 9,
                        kicked: false,
                        receiver: 10,
                        kickoff_end: 0.0,
                    });
                    set_ball_pos_norm(&mut st, (0.5, 0.5));
                    5
                }
            };
            (st, id)
        }

        for (kind, label) in [
            (Scene::Open, "open"),
            (Scene::Keeper, "keeper"),
            (Scene::Restart, "restart_prep"),
            (Scene::Loose, "loose"),
            (Scene::Dead, "dead_ball"),
        ] {
            let (mut st, id) = scene(kind);
            let mut rng = SeededRng::new(3);
            let planned = plan_mover_targets(&mut st, &mut rng, 0.0, &[]);
            let target = planned[id as usize]
                .unwrap_or_else(|| panic!("{label}: id {id} 没有目标（夹具无效）"))
                .pos_m;
            // 放到目标 1.5m 外（旧 dead-zone 内、新到达半径外）。
            let from_m = if target.0 >= 2.0 {
                (target.0 - 1.5, target.1)
            } else {
                (target.0 + 1.5, target.1)
            };
            set_player_pos_norm(&mut st, id as usize, motion::metric::m_to_norm(from_m));
            // 重新规划：target 由队形/球位决定，应与当前位置无关（除近球冲刺只改 mode）。
            let planned = plan_mover_targets(&mut st, &mut rng, 0.0, &[]);
            let target = planned[id as usize].unwrap().pos_m;
            let d = motion::metric::distance_m(
                st.pos_m[id as usize],
                target,
            );
            assert!(
                d > motion::ARRIVE_RADIUS_M && d < 2.0,
                "{label}: 夹具距离 {d}m 不在 (1m, 2m) 内，测不出 dead-zone 冻结"
            );
            let movers = compute_mover_candidates(&mut st, &mut rng, 0.0, &[]);
            let m = movers
                .iter()
                .find(|m| m.id == id)
                .unwrap_or_else(|| panic!("{label}: 目标 {d}m（旧 dead-zone 内）时 mover 被整拍冻结"));
            assert!(
                (m.to_x, m.to_y) != (m.from_x, m.from_y),
                "{label}: mover 端点无位移（冻结）"
            );
            // 走到 mover 终点后应进入 1m 到达半径 → 稳定，不再产 mover。
            set_player_pos_norm(&mut st, id as usize, (m.to_x, m.to_y));
            let movers2 = compute_mover_candidates(&mut st, &mut rng, 0.0, &[]);
            assert!(
                !movers2.iter().any(|m| m.id == id),
                "{label}: 到达半径内仍产 mover（未稳定/速度未归零）"
            );
        }
    }

    /// 填拍时长 = `0.95 × BEAT_DT = 0.19s`（design D5.3）。
    #[test]
    fn fill_flight_uses_beat_dt_019() {
        assert!((BEAT_DT - 0.2).abs() < 1e-12);
        assert!((0.95 * BEAT_DT - 0.19).abs() < 1e-12);
        // 3m / 30m/s：原飞行 0.1s < 0.19s；填拍速度 15.79 ∈ [10,25)。
        let (speed, flight) = tick_filling_flight(3.0, 30.0);
        assert!((flight - 0.19).abs() < 1e-12, "填拍飞行 {flight} != 0.19");
        assert!(
            (speed - 3.0 / 0.19).abs() < 1e-12,
            "填拍速度 {speed} != dist/0.19"
        );
    }

    /// 填拍速度带守卫：仅 `dist/0.19 ∈ [10,25)` 才填；否则保持原 speed/flight。
    #[test]
    fn fill_flight_speed_band_guard() {
        // 下边界：1.9m/0.19 = 10 m/s（含）；1.8m/0.19 = 9.47（不含）。
        let (s_lo, f_lo) = tick_filling_flight(1.9, 30.0);
        assert!((s_lo - 10.0).abs() < 1e-9, "10m/s 边界应填拍，实际 {s_lo}");
        assert!((f_lo - 0.19).abs() < 1e-12);
        let (s_below, f_below) = tick_filling_flight(1.8, 30.0);
        assert_eq!((s_below, f_below), (30.0, 1.8 / 30.0), "低于 10m/s 不得填拍");

        // 上边界：4.75m/0.19 = 25 m/s（不含）；4.7m/0.19 = 24.7（含）。
        let (s_hi, f_hi) = tick_filling_flight(4.75, 50.0);
        assert_eq!((s_hi, f_hi), (50.0, 4.75 / 50.0), "25m/s 边界不得填拍");
        let (s_in, f_in) = tick_filling_flight(4.7, 50.0);
        assert!((f_in - 0.19).abs() < 1e-12);
        assert!((s_in - 4.7 / 0.19).abs() < 1e-9);

        // 原飞行 ≥ 0.19s：即使填拍速度在带内也不改（只压缩短飞行）。
        let (s_keep, f_keep) = tick_filling_flight(3.0, 10.0);
        assert_eq!((s_keep, f_keep), (10.0, 0.3));
    }

    /// motion 权威投影：每段边界 `st.pos == m_to_norm(motion.pos_m)`、
    /// `st.ball_pos == m_to_norm(ball_motion.pos_m)`（EPS 1e-9）。
    #[test]
    fn motion_authoritative_pos_projection() {
        let (_, probe) = probe_run(1, 120.0, false);
        assert!(
            probe.projection_checks > 1_000,
            "投影检查样本不足（{}）——测试空转",
            probe.projection_checks
        );
        assert_eq!(
            probe.projection_mismatches, 0,
            "motion 权威投影不一致 {} 次（最大偏差 {:.3e}）",
            probe.projection_mismatches, probe.max_projection_mismatch
        );
    }

    /// 子步/beat 不消费 RNG：同 seed 下「发开放 beat」与「抑制开放 beat」的每 decision
    /// RNG 状态逐位相同；相邻 decision 之间 RNG 状态不变。
    ///
    /// S2c 对照（first-decision 值）：S2c 是最后一个 2Hz 行为切片；首个 decision 在
    /// t=0.5 的相同初始状态上执行同一决策路径，RNG 状态必须与 S2c 建树逐位相同。
    /// 后续 decision 的 RNG 会因 S3b 的 10Hz 位置几何改变事件分支，不能要求全流相同
    /// （S3b 是行为变化窗口）；本测试用「多发 beat 不改变 RNG」覆盖 S3b 自身的不变量。
    #[test]
    fn rng_unchanged_by_extra_beats() {
        let dur = 120.0;
        let (_, with_beats) = probe_run(1, dur, false);
        let (_, no_beats) = probe_run(1, dur, true);
        assert!(
            with_beats.decision_rng_after.len() > 100,
            "decision 样本不足（{}）——测试空转",
            with_beats.decision_rng_after.len()
        );
        assert_eq!(
            with_beats.decision_rng_after, no_beats.decision_rng_after,
            "多发开放 beat 改变了 decision RNG 状态（beat 发射不得消费 RNG）"
        );
        assert_eq!(
            with_beats.inter_decision_rng_changes, 0,
            "相邻 decision 之间 RNG 状态发生变化（子步/beat 消费了 RNG）"
        );
        assert_eq!(no_beats.inter_decision_rng_changes, 0);
        // S2c 对照：前 10 个 decision 后的 RNG 状态必须与 S2c 建树逐位相同
        // （t=0.5..5.0 内尚未发生几何分支分歧；首次分歧在 S2c 的下一事件决策）。
        for (i, (want_t, want_state)) in S2C_DECISION_RNG_PREFIX_SEED1.iter().enumerate() {
            let got = with_beats
                .decision_rng_after
                .get(i)
                .unwrap_or_else(|| panic!("缺第 {i} 个 decision RNG 记录"));
            assert!(
                (got.0 - want_t).abs() < 1e-12,
                "第 {i} 个 decision 记录 t={} != {want_t}",
                got.0
            );
            assert_eq!(
                got.1, *want_state,
                "第 {i} 个 decision（t={want_t}）RNG 状态与 S2c 不同——                 决策 cadence/RNG 消费被改"
            );
        }
    }

    /// **S3b 分离预测边界盲区回归（seed29）**：开放比赛 10Hz 下，贴边同队 pair 从
    /// 2.2m 硬门附近进入；旧预测把一半预算分给被墙钳住的球员，层 2 仍 <2.2m，
    /// 层 3 投影触发。修复后边界感知份额让另一人承担全部修正，必须 0 投影/0 不可行。
    #[test]
    fn s3b_projection_blindspot_seed29() {
        let (_, probe) = probe_run(29, 5400.0, false);
        assert!(probe.substeps > 100, "子步样本不足（{}）——测试空转", probe.substeps);
        assert_eq!(
            probe.projection_triggers, 0,
            "seed29 交接点之外的 10Hz 投影必须为 0（first_proj_t={:?} pair={:?} amt={:.4}m）",
            probe.first_projection_t, probe.first_projection_pair, probe.first_projection_amount_m
        );
        assert_eq!(
            probe.constraint_infeasible_count, 0,
            "seed29 交接点之外的分离不可行必须为 0（first_inf_t={:?} pair={:?} amt={:.4}m）",
            probe.first_infeasible_t, probe.first_infeasible_pair, probe.first_infeasible_amount_m
        );
    }

    /// **S3c Stage-2 投影诊断（seed 670，官方 601–800 窗）**：p31 D2.2 计数边界修正
    /// 改变流后出现 1 次投影触发（pair 16/20，t=2821.4，缺口 9.5mm）。本测试是
    /// 失败 state 的定向复现（先红后绿），修复后保留为回归。
    #[test]
    fn s3b_projection_blindspot_seed670() {
        let (_, probe) = probe_run(670, 5400.0, false);
        assert!(probe.substeps > 100, "子步样本不足（{}）——测试空转", probe.substeps);
        assert_eq!(
            probe.projection_triggers, 0,
            "seed670 交接点之外的 10Hz 投影必须为 0（first_proj_t={:?} pair={:?} amt={:.4}m）",
            probe.first_projection_t, probe.first_projection_pair, probe.first_projection_amount_m
        );
        assert_eq!(
            probe.constraint_infeasible_count, 0,
            "seed670 交接点之外的分离不可行必须为 0（first_inf_t={:?} pair={:?} amt={:.4}m）",
            probe.first_infeasible_t, probe.first_infeasible_pair, probe.first_infeasible_amount_m
        );
    }

    /// **S3b 分离预测边界盲区回归（seed484，官方 401–600 窗）**：同上，pair 贴 y=0 边线。
    #[test]
    fn s3b_projection_blindspot_seed484() {
        let (_, probe) = probe_run(484, 5400.0, false);
        assert!(probe.substeps > 100, "子步样本不足（{}）——测试空转", probe.substeps);
        assert_eq!(
            probe.projection_triggers, 0,
            "seed484 交接点之外的 10Hz 投影必须为 0（first_proj_t={:?} pair={:?} amt={:.4}m）",
            probe.first_projection_t, probe.first_projection_pair, probe.first_projection_amount_m
        );
        assert_eq!(
            probe.constraint_infeasible_count, 0,
            "seed484 交接点之外的分离不可行必须为 0（first_inf_t={:?} pair={:?} amt={:.4}m）",
            probe.first_infeasible_t, probe.first_infeasible_pair, probe.first_infeasible_amount_m
        );
    }

    /// 交接前非开放状态类别的可读标签（与 `non_open_phase_kind` 对应；只用于测试输出）。
    fn handoff_phase_label(phase: u8) -> &'static str {
        match phase {
            1 => "highlight",
            2 => "loose",
            3 => "dead_ball",
            4 => "restart_prep",
            5 => "shot_setup",
            _ => "other",
        }
    }

    /// **S4.1 可行性门**：seed684 的失败子步 `[1475.1, 1475.2]` 风险必须在
    /// **decision 边界**的真实积分预演里提前可见。
    ///
    /// 预注册 §1 记录了实现前的两条读数：0.5s 短窗在 **t=1475.0** 可见
    /// `proj=3/inf=2/min=-0.0460m`；1.0s 长窗在 **t=1474.5**（风险子步前 0.6s）
    /// 即可见。修复启用后，1474.5 的 hold 调整会改变后续状态，故本测试断言
    /// **长窗门槛在 t=1474.5 打开**且确有调整；s41 短窗日志保留作对照。
    #[test]
    fn s41_feasibility_preview_sees_seed684_risk_at_decision_boundary() {
        let (_, probe) = probe_run(684, 1500.0, false);
        println!(
            "[s41 feasibility] preview_calls={} first_risk_t={:?} pair={:?} margin={:.4}m \
             preview_proj={} preview_inf={} motion_saturated={} preview_min={:.4}m@t={:?} \
             long_trigger_t={:?} long_pair={:?} long_margin={:.4}m accepted_t={:?}",
            probe.s41_preview_calls,
            probe.s41_first_risk_t,
            probe.s41_first_risk_pair,
            probe.s41_first_risk_margin_m,
            probe.s41_first_risk_projection_triggers,
            probe.s41_first_risk_infeasible,
            probe.s41_first_risk_motion_saturated,
            probe.s41_preview_min_margin_m,
            probe.s41_preview_min_t,
            probe.first_predictive_trigger_t,
            probe.first_predictive_trigger_pair,
            probe.first_predictive_trigger_margin_m,
            probe.first_predictive_accepted_t,
        );
        for (t, margin, pair, proj, inf) in &probe.s41_preview_log {
            if *t >= 1473.9 && *t <= 1475.6 {
                println!(
                    "[s41 feasibility] decision_t={t:.1} predicted_margin={margin:.4}m \
                     pair={pair:?} proj={proj} inf={inf}"
                );
            }
        }
        assert_eq!(
            probe.first_predictive_trigger_t,
            Some(1474.5),
            "1.0s 长窗首次看到风险必须在 decision t=1474.5（当前 {:?}）",
            probe.first_predictive_trigger_t
        );
        assert_eq!(probe.first_predictive_trigger_pair, Some((13, 14)));
        assert!(
            probe.first_predictive_trigger_margin_m < 0.0,
            "长窗预演应看到硬门风险（实测 {:.4}m）",
            probe.first_predictive_trigger_margin_m
        );
        assert_eq!(probe.first_predictive_accepted_t, Some(1474.5));
    }

    /// **S4.1 回归：seed684 贴墙 RestartPrep pair(13,14)**。
    ///
    /// base S4 红（`proj=3, sep_inf=2, min=-0.0460m`, t≈1475.1）；S4.1 的 1.0s 真实
    /// 积分预演在 t=1474.5 提前看到风险并 hold id13 目标（一次性），修复后必须
    /// `proj=0 && sep_inf=0 && min>0`，且确有前置调整。
    #[test]
    fn s4_1_restart_prep_predictive_separation_seed684() {
        let (_, probe) = probe_run(684, 5400.0, false);
        println!(
            "[s4.1 seed684] proj={} sep_inf={} boundary_inf={} min_margin={:.4}m pair={:?} t={:?} \
             previews={} triggers={} accepted={} failed={} first_trigger_t={:?} \
             first_trigger_pair={:?} first_trigger_margin={:.4}m first_accepted_t={:?} strategy={}",
            probe.projection_triggers,
            probe.constraint_infeasible_count,
            probe.boundary_infeasible_count,
            probe.min_separation_margin_m,
            probe.min_separation_margin_pair,
            probe.min_separation_margin_t,
            probe.predictive_previews,
            probe.predictive_triggers,
            probe.predictive_adjust_accepted,
            probe.predictive_adjust_failed,
            probe.first_predictive_trigger_t,
            probe.first_predictive_trigger_pair,
            probe.first_predictive_trigger_margin_m,
            probe.first_predictive_accepted_t,
            probe.first_predictive_strategy,
        );
        assert_eq!(
            probe.projection_triggers, 0,
            "seed684 修复后投影触发必须为 0（first_proj_t={:?} pair={:?} amt={:.4}m）",
            probe.first_projection_t, probe.first_projection_pair, probe.first_projection_amount_m
        );
        assert_eq!(
            probe.constraint_infeasible_count, 0,
            "seed684 修复后分离不可行必须为 0（first_inf_t={:?} pair={:?} amt={:.4}m）",
            probe.first_infeasible_t, probe.first_infeasible_pair, probe.first_infeasible_amount_m
        );
        assert!(
            probe.min_separation_margin_m > 0.0,
            "seed684 修复后子步实际余量必须 >0（实测 {:.4}m）",
            probe.min_separation_margin_m
        );
        assert!(
            probe.predictive_adjust_accepted > 0,
            "seed684 应由前置预测调整修复（accepted=0，机制未生效）"
        );
        assert_eq!(
            probe.first_predictive_accepted_t,
            Some(1474.5),
            "首次调整应发生在风险子步前 0.6s 的 decision t=1474.5"
        );
    }

    /// **S4.1：seed1780（新窗 1601–1800 的 RestartPrep offender）**。
    ///
    /// 首跑：phase1 风险触发（t=574.5, pair(12,16), wall_near），两段接受全部失败
    /// （failed=1）→ 生产 574.7 子步 `proj=8/sep_inf=5/min=-0.2873m`。修正为非 Corner
    /// 首轮全部失败时允许「仅段 1（精确）干净」+ 目标置 None 的最后手段。
    #[test]
    fn s4_1_seed1780_new_window_offender() {
        let (_, p) = probe_run(1780, 5400.0, false);
        println!(
            "[s4.1 seed1780] proj={} sep_inf={} min={:.4}m pair={:?} t={:?} triggers={} \
             accepted={} failed={} deferred={} corner={} phase1={} accepted_corner={} \
             first_t={:?} first_pair={:?} first_margin={:.4}m",
            p.projection_triggers,
            p.constraint_infeasible_count,
            p.min_separation_margin_m,
            p.min_separation_margin_pair,
            p.min_separation_margin_t,
            p.predictive_triggers,
            p.predictive_adjust_accepted,
            p.predictive_adjust_failed,
            p.predictive_deferred_next_window,
            p.predictive_triggers_corner,
            p.predictive_triggers_phase1_risk,
            p.predictive_adjust_accepted_corner,
            p.first_predictive_trigger_t,
            p.first_predictive_trigger_pair,
            p.first_predictive_trigger_margin_m,
        );
        assert_eq!(p.projection_triggers, 0, "seed1780 投影必须为 0");
        assert_eq!(p.constraint_infeasible_count, 0, "seed1780 分离不可行必须为 0");
        assert!(
            p.min_separation_margin_m > 0.0,
            "seed1780 子步实际余量必须 >0（实测 {:.4}m）",
            p.min_separation_margin_m
        );
    }

    /// **S4.1：两个绿窗「仅下一窗口」假风险 seed 必须零改流**。
    ///
    /// 801–1000 seed918 / 1001–1200 seed1064：全窗预演在仅下一窗口见风险，但
    /// phase1 干净、非 Corner；目标会在下一 decision 重算。必须 `accepted=0`（deferred）
    /// 且生产 0/0/min>0——否则绿窗 digest 红（首跑实测各 accepted=1 → digest 红）。
    #[test]
    fn s4_1_green_window_deferred_next_window_seeds() {
        for seed in [918u64, 1064] {
            let (_, p) = probe_run(seed, 5400.0, false);
            println!(
                "[s4.1 deferred seed{seed}] proj={} inf={} min={:.4}m triggers={} accepted={} \
                 failed={} deferred={} corner={} phase1={}",
                p.projection_triggers,
                p.constraint_infeasible_count,
                p.min_separation_margin_m,
                p.predictive_triggers,
                p.predictive_adjust_accepted,
                p.predictive_adjust_failed,
                p.predictive_deferred_next_window,
                p.predictive_triggers_corner,
                p.predictive_triggers_phase1_risk,
            );
            assert_eq!(p.projection_triggers, 0, "seed{seed} 投影必须为 0");
            assert_eq!(
                p.constraint_infeasible_count, 0,
                "seed{seed} 分离不可行必须为 0"
            );
            assert!(
                p.min_separation_margin_m > 0.0,
                "seed{seed} 子步实际余量必须 >0（{:.4}m）",
                p.min_separation_margin_m
            );
            assert_eq!(
                p.predictive_adjust_accepted, 0,
                "seed{seed} 是仅下一窗口假风险，必须 deferred/no-op"
            );
            assert!(
                p.predictive_deferred_next_window > 0,
                "seed{seed} 应有 deferred_next_window 计数"
            );
        }
    }

    /// **S4.1：seed493（401–600 base 绿，A′ 的旧红点）保持绿**。
    #[test]
    fn s4_1_seed493_stays_green() {
        let (_, probe) = probe_run(493, 5400.0, false);
        println!(
            "[s4.1 seed493] proj={} sep_inf={} min_margin={:.4}m pair={:?} t={:?} \
             previews={} triggers={} accepted={} failed={}",
            probe.projection_triggers,
            probe.constraint_infeasible_count,
            probe.min_separation_margin_m,
            probe.min_separation_margin_pair,
            probe.min_separation_margin_t,
            probe.predictive_previews,
            probe.predictive_triggers,
            probe.predictive_adjust_accepted,
            probe.predictive_adjust_failed,
        );
        assert_eq!(probe.projection_triggers, 0, "seed493 投影触发必须为 0");
        assert_eq!(
            probe.constraint_infeasible_count, 0,
            "seed493 分离不可行必须为 0"
        );
        assert!(
            probe.min_separation_margin_m > 0.0,
            "seed493 子步实际余量必须 >0（实测 {:.4}m）",
            probe.min_separation_margin_m
        );
    }

    /// **S4.1G Phase 1：4-seed 可行性门**（684/1780/2047/2236）。
    ///
    /// 预注册判据：四者均 `proj=0 / sep_inf=0 / min>0`；seed2047 必须
    /// `triggers>0 && accepted>0`（机制在 OpenPlay 真实生效，不能是 no-op）；
    /// 零 RNG（`inter_decision_rng_changes==0`，子步/预演期不得消费生产 RNG）。
    #[test]
    fn s4_1g_phase1_seeds_684_1780_2047_2236() {
        for seed in [684u64, 1780, 2047, 2236] {
            let (events, p) = probe_run(seed, 5400.0, false);
            let digest = sha256_hex(events_to_json(&events).as_bytes());
            println!(
                "[s4.1G phase1] seed={seed} proj={} sep_inf={} boundary_inf={} min={:.4}m \
                 pair={:?} t={:?} previews={} triggers={} accepted={} failed={} \
                 deferred={} trigger_state={:?} triggers_by_state={:?} \
                 accepted_by_state={:?} first_t={:?} first_pair={:?} first_margin={:.4}m \
                 first_accepted_t={:?} strategy={} rng_changes={} digest={digest}",
                p.projection_triggers,
                p.constraint_infeasible_count,
                p.boundary_infeasible_count,
                p.min_separation_margin_m,
                p.min_separation_margin_pair,
                p.min_separation_margin_t,
                p.predictive_previews,
                p.predictive_triggers,
                p.predictive_adjust_accepted,
                p.predictive_adjust_failed,
                p.predictive_deferred_next_window,
                p.first_predictive_trigger_state,
                p.predictive_triggers_by_state,
                p.predictive_accepted_by_state,
                p.first_predictive_trigger_t,
                p.first_predictive_trigger_pair,
                p.first_predictive_trigger_margin_m,
                p.first_predictive_accepted_t,
                p.first_predictive_strategy,
                p.inter_decision_rng_changes,
            );
            assert_eq!(
                p.projection_triggers, 0,
                "seed{seed} 投影触发必须为 0（first_proj_t={:?} pair={:?} amt={:.4}m）",
                p.first_projection_t, p.first_projection_pair, p.first_projection_amount_m
            );
            assert_eq!(
                p.constraint_infeasible_count, 0,
                "seed{seed} 分离不可行必须为 0（first_inf_t={:?} pair={:?} amt={:.4}m）",
                p.first_infeasible_t, p.first_infeasible_pair, p.first_infeasible_amount_m
            );
            assert!(
                p.min_separation_margin_m > 0.0,
                "seed{seed} 子步实际余量必须 >0（实测 {:.4}m）",
                p.min_separation_margin_m
            );
            assert_eq!(
                p.inter_decision_rng_changes, 0,
                "seed{seed} 预测预演消费了生产 RNG（{} 次）",
                p.inter_decision_rng_changes
            );
            if seed == 2047 {
                assert!(
                    p.predictive_triggers > 0,
                    "seed2047 必须由预测预演触发（triggers=0，作用域外）"
                );
                assert!(
                    p.predictive_adjust_accepted > 0,
                    "seed2047 必须发生预测调整（accepted=0，机制未生效）"
                );
                // seed2047 的 base 红在 OpenPlay（state 0）；推广必须覆盖该状态。
                assert!(
                    p.predictive_accepted_by_state[0] > 0,
                    "seed2047 的调整必须来自 OpenPlay 预测预演（accepted_by_state={:?}）",
                    p.predictive_accepted_by_state
                );
            } else {
                // 684/1780/2236 是 RestartPrep（state 4）既有修复；推广不得改变来源。
                assert!(
                    p.predictive_accepted_by_state[4] > 0,
                    "seed{seed} 的 RestartPrep 修复来源丢失（accepted_by_state={:?}）",
                    p.predictive_accepted_by_state
                );
            }
        }
    }

    /// **S4.1G Stage 2：全新窗 2601–3200 一次性确认**。
    ///
    /// Stage 1（base S4 在**同一窗**的扫描）得到的 base 红 seed 列表通过环境变量
    /// `S41G_BASE_RED`（逗号分隔）传入——列表不在冻结树里写死，树哈希在 Stage 1
    /// 之后冻结。判据（预注册 `notes/s4.1G-general-predictive-prereg.md`）：
    /// 每个 base 红→绿（全局 0/600 + min>0 已覆盖）、无 base 绿→红（同一全局门）、
    /// 无 base 绿误接受（接受只允许 base 红或**预测风险** seed：首次触发预演余量<0）、
    /// `accepted>0`、`predictive_adjust_failed==0`。
    ///
    /// 默认套件不跑（一次性确认窗）；确认命令带 `--ignored` 与 `S41G_BASE_RED`。
    #[test]
    #[ignore = "S4.1G Stage 2 一次性确认窗：需 S41G_BASE_RED=<Stage 1 base 红列表>，--ignored 运行"]
    fn s4_1g_stage2_general_holdout_2601_3200() {
        let raw = std::env::var("S41G_BASE_RED")
            .expect("Stage 2 需要 S41G_BASE_RED=<逗号分隔的 Stage 1 base 红 seed>");
        let base_red: Vec<u64> = raw
            .split(',')
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.trim().parse::<u64>().expect("S41G_BASE_RED 非数字"))
            .collect();
        assert!(
            !base_red.is_empty(),
            "Stage 1 base 红 seed 列表为空——无结论，不应运行 Stage 2"
        );
        for &seed in &base_red {
            assert!(
                (2601..=3200).contains(&seed),
                "Stage 1 base 红 seed {seed} 不在 2601–3200 窗内"
            );
        }
        let s = run_official_separation_window_impl(
            "s4.1G-stage2 official 2601-3200",
            2601,
            3200,
            None,
            true,
        );
        println!(
            "[s4.1G-stage2 official 2601-3200 SUMMARY] predictive_triggers={} \
             predictive_accepted={} predictive_failed={} min_margin_m={:.4} \
             min_margin_seed={} accepted_seeds={:?} base_red={:?}",
            s.predictive_triggers,
            s.predictive_accepted,
            s.predictive_failed,
            s.min_margin_m,
            s.min_margin_seed,
            s.accepted_seeds,
            base_red
        );
        assert!(
            s.predictive_accepted > 0,
            "2601–3200 没有发生任何预测调整（accepted=0）——Stage 2 失败"
        );
        assert_eq!(
            s.predictive_failed, 0,
            "2601–3200 出现 predictive_adjust_failed={}——Stage 2 失败",
            s.predictive_failed
        );
        for &(seed, trigger_margin_m) in &s.accepted_seeds {
            let is_base_red = base_red.contains(&seed);
            assert!(
                is_base_red || trigger_margin_m < 0.0,
                "base 绿 seed {seed} 发生误接受（首次预测触发余量 {trigger_margin_m:.4}m \
                 不为负，不构成预测风险）——Stage 2 失败"
            );
        }
    }

    /// **S4.1G Stage 2（A+）：3201–4000 一次性确认**（最后一次扩窗）。
    ///
    /// 与 2601–3200 的旧 harness 不同：本窗**无论 Stage 1 有无 base 红都在同窗跑一次**
    /// 冻结 S4.1G（base 红列表经 `S41G_BASE_RED` 传入，允许为空）。判据：
    /// - 0/800 硬门（proj/sep_inf=0、min>0，由 `run_official_separation_window_impl`
    ///   断言，任一 base 红未转绿也会在此失败）；
    /// - 无 base 绿→红（同一全局门）；
    /// - 无 base 绿误接受（接受只允许 base 红或首次触发预演余量<0 的预测风险 seed）；
    /// - `predictive_adjust_failed == 0`。
    ///
    /// **不要求 `accepted>0`**：`triggers=0` 只算安全/空转，不算效力确认（预注册
    /// `notes/s4.1G-stage2-3201-4000-prereg.md`）。
    #[test]
    #[ignore = "S4.1G Stage 2 A+ 一次性确认窗 3201-4000：S41G_BASE_RED=<Stage 1 红列表，可空>，--ignored 运行"]
    fn s4_1g_stage2_general_holdout_3201_4000() {
        let raw = std::env::var("S41G_BASE_RED").unwrap_or_default();
        let base_red: Vec<u64> = raw
            .split(',')
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.trim().parse::<u64>().expect("S41G_BASE_RED 非数字"))
            .collect();
        for &seed in &base_red {
            assert!(
                (3201..=4000).contains(&seed),
                "Stage 1 base 红 seed {seed} 不在 3201–4000 窗内"
            );
        }
        let s = run_official_separation_window_impl(
            "s4.1G-stage2 A+ official 3201-4000",
            3201,
            4000,
            None,
            true,
        );
        println!(
            "[s4.1G-stage2 A+ official 3201-4000 SUMMARY] predictive_triggers={} \
             predictive_accepted={} predictive_failed={} \
             predictive_triggers_by_state={:?} predictive_accepted_by_state={:?} \
             min_margin_m={:.4} min_margin_seed={} accepted_seeds={:?} base_red={:?}",
            s.predictive_triggers,
            s.predictive_accepted,
            s.predictive_failed,
            s.predictive_triggers_by_state,
            s.predictive_accepted_by_state,
            s.min_margin_m,
            s.min_margin_seed,
            s.accepted_seeds,
            base_red
        );
        // ---- 显式非空转/逐 seed 断言（对抗审阅 High：不靠日志人工核对）----
        assert!(
            s.predictive_accepted > 0,
            "3201–4000 accepted=0——机制未生效（triggers 只算安全/空转，不算效力确认）"
        );
        assert!(
            s.predictive_triggers > 0,
            "3201–4000 triggers=0——安全/空转，不构成效力确认"
        );
        assert_eq!(
            s.per_seed.len(),
            800,
            "逐 seed 读数不足（{}）",
            s.per_seed.len()
        );
        // Stage 1 冻结红列表（本窗一次性确认；env 必须与冻结值一致）。
        const EXPECTED_BASE_RED: &[u64] = &[3282];
        const EXPECTED_ACCEPTED: &[u64] = &[3282];
        // Stage 1 base digest：除 accepted seed 外的 799 行（升序 seed:digest）的 sha256。
        // 来源 `/tmp/s41g_stage1b_base_*.log`（本仓内不可自证）；base 红 seed 的 digest
        // 单列，用于断言 accepted seed 确实改流。
        const BASE_DIGEST_HASH_EXCL_ACCEPTED: &str =
            "a55c8a3a2d1a15939d7368ec6651edf72dc1f66b2bf2c0a6d43b879b9b44667d";
        const BASE_DIGEST_3282: &str =
            "bcec29dd1c78491cdfaa4ac1e552a31ab777c6d1f1941042e74752b16a96a739";
        assert_eq!(
            base_red,
            EXPECTED_BASE_RED.to_vec(),
            "S41G_BASE_RED 与冻结的 Stage 1 红列表不一致"
        );
        assert_eq!(
            s.predictive_failed, 0,
            "3201–4000 出现 predictive_adjust_failed={}——Stage 2 失败",
            s.predictive_failed
        );
        // 1) 每个 base 红→绿；2) 无 base 绿→红：从逐 seed 读数显式算红集合。
        let reds: Vec<u64> = s
            .per_seed
            .iter()
            .filter(|x| x.1 > 0 || x.2 > 0 || x.3 <= 0.0)
            .map(|x| x.0)
            .collect();
        assert!(
            reds.is_empty(),
            "窗口存在红 seed（无 base 绿→红失败）：{reds:?}"
        );
        for &seed in &base_red {
            assert!(
                !reds.contains(&seed),
                "base 红 seed {seed} 未转绿（reds={reds:?}）"
            );
        }
        // 3) 唯一 accepted = base 红（本窗观测结果；不接受 base 绿）。
        let accepted: Vec<u64> = s.accepted_seeds.iter().map(|(seed, _)| *seed).collect();
        assert_eq!(
            accepted,
            EXPECTED_ACCEPTED.to_vec(),
            "唯一 accepted seed 应等于 Stage 1 base 红列表（实际 {accepted:?}）"
        );
        assert!(
            accepted.iter().all(|seed| base_red.contains(seed)),
            "存在非 base 红的 accepted（误接受）：{accepted:?} base_red={base_red:?}"
        );
        // 4) 799/800 digest = Stage 1 base：非 accepted seed 的逐位 digest 哈希锁定。
        let mut digest_src = String::new();
        for (seed, _, _, _, _, _, _, digest) in &s.per_seed {
            if !EXPECTED_ACCEPTED.contains(seed) {
                digest_src.push_str(&format!("{seed}:{digest}\n"));
            }
        }
        assert_eq!(
            sha256_hex(digest_src.as_bytes()),
            BASE_DIGEST_HASH_EXCL_ACCEPTED,
            "非 accepted 的 799/800 seed digest 未与 Stage 1 base 逐位一致"
        );
        let acc_digest = s
            .per_seed
            .iter()
            .find(|x| x.0 == EXPECTED_ACCEPTED[0])
            .map(|x| x.7.as_str())
            .expect("逐 seed 读数缺 accepted seed");
        assert_ne!(
            acc_digest, BASE_DIGEST_3282,
            "accepted base 红 seed 的 digest 未变化（修复未改流？）"
        );
    }

    /// **S4.1G 构造对抗覆盖（test-only，不改生产机制）**：state 1–3 与 Highlight spill。
    ///
    /// 构造同一队 pair 相距 **2.21m（>2.2）**、以 1.5 m/s 相向运动且目标再向对方
    /// 各延伸 10m ⇒ 预演窗口内 pair 将 <2.2m，预测层预算饱和（投影/不可行）。
    /// 断言：
    /// - 预演在对应 state `triggers>0`；
    /// - 候选被接受（`accepted>0`）；若某状态当前无法接受，**测试必须失败并报告
    ///   缺口**（不放宽判据、不改机制；对抗审阅 High）；
    /// - 接受后**生产段**（`integrate_continuous_segment`，与 scheduler 同函数）
    ///   `proj/sep_inf` 增量为 0、`min margin>0`；
    /// - Highlight 段 beat 无 main/ball（规则与 `s4_no_main_ball_during_highlight` 同）；
    ///   Highlight 提前 finalize 的 spill 段（`integrate_highlight_spill_shadow`）干净。
    ///
    /// 本测试不持有/消费 RNG；零 RNG 证据见既有
    /// `s4_highlight_refresh_is_zero_rng_and_decisionless`、`zero_rng_integration`、
    /// `rng_unchanged_by_extra_beats`。
    #[test]
    fn s4_1g_constructed_adversarial_states_1_3_and_spill() {
        fn base_state(kind: SegmentState) -> MatchState {
            let mut st = MatchState::new(&default_lineup());
            st.segment_mode = true;
            st.sent_off = [true; 22];
            st.sent_off[3] = false;
            st.sent_off[4] = false;
            for (id, x, heading) in [
                (3usize, 50.0f64, 0.0f64),
                (4, 52.21, std::f64::consts::PI),
            ] {
                st.motion[id] = MotionState {
                    pos_m: (x, 30.0),
                    vel_mps: (if id == 3 { 1.5 } else { -1.5 }, 0.0),
                    heading,
                    mode: MotionMode::Run,
                };
                st.pos_m[id] = st.motion[id].pos_m;
                st.pos[id] = motion::metric::m_to_norm(st.motion[id].pos_m);
            }
            st.targets = [None; 22];
            st.target_action = [ActionKind::Run; 22];
            st.target_mode = [MotionMode::Run; 22];
            st.targets[3] = Some(Target {
                pos_m: (60.0, 30.0),
            });
            st.targets[4] = Some(Target {
                pos_m: (42.21, 30.0),
            });
            match kind {
                SegmentState::Loose => {
                    st.loose = Some(LooseBall {
                        pos: (0.5, 0.5),
                        dir: (0.0, 0.0),
                        speed: 0.0,
                        chaser: 5,
                        ticks: 0,
                        battle: None,
                    });
                }
                SegmentState::DeadBall => {
                    st.dead_ball = Some(DeadBall {
                        goal: false,
                        remaining: 10,
                        preparing: true,
                        kickoff_id: 6,
                        kicked: false,
                        receiver: -1,
                        kickoff_end: 0.0,
                    });
                }
                SegmentState::Highlight => {
                    st.highlight = Some(Highlight {
                        t_start: 0.5,
                        t_end: 1.2,
                        participants: vec![(7, (0.6, 0.5))],
                        plan_targets: vec![(7, (0.6, 0.5))],
                        plan_modes: vec![(MotionMode::Run, ArriveMode::Settle)],
                        plan_v_end: vec![0.0],
                        ball_end: (0.6, 0.5),
                        outcome: HighlightOutcome::PassCaught {
                            receiver: 7,
                            catch_pos: (0.6, 0.5),
                        },
                        obs_event: None,
                    });
                }
                _ => {}
            }
            st
        }
        for (kind, code, label) in [
            (SegmentState::Highlight, 1usize, "Highlight"),
            (SegmentState::Loose, 2usize, "Loose"),
            (SegmentState::DeadBall, 3usize, "DeadBall"),
        ] {
            let mut st = base_state(kind);
            let t = 1.0f64;
            let dur = 5.0f64;
            generic_predictive_adjust(&mut st, t, dur, kind);
            let trig = st.motion_probe.predictive_triggers_by_state[code];
            let acc = st.motion_probe.predictive_accepted_by_state[code];
            let fail = st.motion_probe.predictive_adjust_failed;
            let def = st.motion_probe.predictive_deferred_next_window;
            println!(
                "[s4.1G adversarial] state={label} triggers={trig} accepted={acc} \
                 failed={fail} deferred={def} strategy={}",
                st.motion_probe.first_predictive_strategy
            );
            assert!(
                trig > 0,
                "{label} 构造风险未被预演触发（triggers=0，state={code}）"
            );
            // 对抗审阅 High：accepted==0 不允许静默 continue；测试必须红并报告缺口。
            assert!(
                acc > 0,
                "{label} 未接受预测调整（triggers={trig} failed={fail} deferred={def}）\
                 ——构造对抗覆盖缺口，测试失败（不放宽判据、不改机制）"
            );
            assert_eq!(fail, 0, "{label} 接受后 failed 应保持 0");
            // 生产段（与 scheduler 同一 `integrate_continuous_segment`）：
            // proj/sep_inf 增量为 0、min margin>0。
            let proj0 = st.motion_probe.projection_triggers;
            let inf0 = st.motion_probe.constraint_infeasible_count;
            st.motion_probe.min_separation_margin_m = f64::INFINITY;
            let mut events = Vec::new();
            let next_d = next_decision_boundary_after(t);
            let dt = if kind == SegmentState::Highlight {
                highlight_finalize_grid(st.highlight.as_ref().expect("highlight")) - t
            } else {
                next_d - t
            };
            integrate_continuous_segment(&mut st, &mut events, t, dt, kind, false);
            assert_eq!(
                st.motion_probe.projection_triggers - proj0,
                0,
                "{label} 生产段仍有投影触发"
            );
            assert_eq!(
                st.motion_probe.constraint_infeasible_count - inf0,
                0,
                "{label} 生产段仍有分离不可行"
            );
            assert!(
                st.motion_probe.min_separation_margin_m > 0.0,
                "{label} 生产段 min margin 必须 >0（实测 {:.4}m）",
                st.motion_probe.min_separation_margin_m
            );
            if kind == SegmentState::Highlight {
                for e in &events {
                    if e.type_ == EventType::Beat {
                        assert!(e.main.is_none(), "高亮 beat t={} 携带 main", e.t);
                        assert!(e.ball.is_none(), "高亮 beat t={} 携带 ball", e.t);
                    }
                }
                let e = highlight_finalize_grid(st.highlight.as_ref().expect("highlight"));
                let spill_dt = next_d - e;
                assert!(
                    spill_dt > 1e-9,
                    "Highlight spill 路径未被覆盖（spill_dt={spill_dt}）"
                );
                let mut sh = st.motion;
                let rep = integrate_highlight_spill_shadow(&st, &mut sh, &st.targets, spill_dt);
                assert!(
                    predictive_report_clean(&rep),
                    "Highlight spill 段不干净：proj={} inf={} min={:.4}m",
                    rep.projection_triggers,
                    rep.constraint_infeasible_count,
                    rep.min_separation_margin_m
                );
                println!(
                    "[s4.1G adversarial] state=Highlight spill_dt={spill_dt:.1}s clean=true"
                );
            }
        }
    }

    /// **S4.1R 模型保真门**：`restart_prep_next_decision_state` 重算的下一 decision 目标
    /// 必须与生产 `plan_segment_targets` 在下一边界实际产出的目标**逐位一致**（≤1e-9）。
    /// 否则「下一 decision 模型」不可信，phase2 接受判据/best-effort 不成立。
    ///
    /// 样本：seed684（Corner 修复）、seed1666/1780（1601–1800 的模型段 2 接受）。
    /// 只在 predictive 触发的 decision 记录预测（热路径稀少），不改变生产状态。
    #[test]
    fn s41r_next_decision_model_matches_production_bit_for_bit() {
        for seed in [684u64, 1666, 1780] {
            let (_, p) = probe_run(seed, 5400.0, false);
            println!(
                "[s41r model fidelity] seed={seed} checks={} mismatches={} max_diff={:.3e}",
                p.s41_model_compare_checks,
                p.s41_model_compare_mismatches,
                p.s41_model_compare_max_diff
            );
            assert!(
                p.s41_model_compare_checks > 0,
                "seed{seed} 没有可比的模型预测（checks=0）——保真门空转，模型不可信"
            );
            assert_eq!(
                p.s41_model_compare_mismatches, 0,
                "seed{seed} 重算目标与生产下一 decision 不一致（{} 次，最大偏差 {:.3e} > 1e-9）",
                p.s41_model_compare_mismatches, p.s41_model_compare_max_diff
            );
            assert!(
                p.s41_model_compare_max_diff <= 1e-9,
                "seed{seed} 重算目标与生产最大偏差 {:.3e} > 1e-9",
                p.s41_model_compare_max_diff
            );
        }
    }

    /// 官方连续窗口的 10Hz 投影/分离硬门 + 子步实际余量分布（S3c 预注册共用）。
    ///
    /// 硬门：`projection_triggers` / `constraint_infeasible` 全 0；S3c 预注册还要求
    /// 子步实际最小余量 `min(d − 2.2m) > 0`（负值 = 实际同队间距 <2.2m，停止提交）。
    /// 窗口内每个 min margin ≤5cm 的 seed 逐条打印 t/pair/entry_first/交接上下文；
    /// `state=open_play` 是余量测量本身的阶段（余量只在开放比赛段积分后测）。
    /// 窗口读数摘要（供 S4.1R 的「不能全 no-op」判据使用）。
    #[derive(Default)]
    struct OfficialWindowSummary {
        min_margin_m: f64,
        min_margin_seed: u64,
        predictive_triggers: u64,
        predictive_accepted: u64,
        predictive_failed: u64,
        /// 按状态类别汇总（`segment_state_code` 索引：0=OpenPlay，1=Highlight，
        /// 2=Loose，3=DeadBall，4=RestartPrep，5=ShotSetup；只报告）。
        predictive_triggers_by_state: [u64; 6],
        predictive_accepted_by_state: [u64; 6],
        /// 有接受的 seed 及其**首次预测触发**的预演最小余量（米；RestartPrep 为
        /// 1.0s，其余状态为本 decision 窗口 ≤0.5s）。
        accepted_seeds: Vec<(u64, f64)>,
        /// 逐 seed 读数（seed, proj, sep_inf, min_margin, triggers, accepted, failed,
        /// digest）；供确认窗的显式非空转/逐 seed digest 断言（只报告）。
        per_seed: Vec<(u64, u64, u64, f64, u64, u64, u64, String)>,
    }

    fn run_official_separation_window(
        label: &str,
        start: u64,
        end: u64,
        expected_digest: Option<&str>,
    ) -> OfficialWindowSummary {
        run_official_separation_window_impl(label, start, end, expected_digest, false)
    }

    fn run_official_separation_window_impl(
        label: &str,
        start: u64,
        end: u64,
        expected_digest: Option<&str>,
        print_per_seed: bool,
    ) -> OfficialWindowSummary {
        let n = end - start + 1;
        let mut total_substeps = 0u64;
        let mut total_beats = 0u64;
        let mut total_boundary_infeasible = 0u64;
        let mut total_projection_triggers = 0u64;
        let mut total_constraint_infeasible = 0u64;
        let mut total_extra_rounds = 0u64;
        let mut total_wall_trig = 0u64;
        let mut total_line_dir = 0u64;
        let mut total_extra_scans = 0u64;
        let mut total_predictive_triggers = 0u64;
        let mut total_predictive_accepted = 0u64;
        let mut total_predictive_failed = 0u64;
        let mut total_triggers_by_state = [0u64; 6];
        let mut total_accepted_by_state = [0u64; 6];
        let mut accepted_seeds: Vec<(u64, f64)> = Vec::new();
        let mut per_seed: Vec<(u64, u64, u64, f64, u64, u64, u64, String)> =
            Vec::with_capacity(n as usize);
        let mut digest_src = String::new();
        let mut min_margin_m = f64::INFINITY;
        let mut min_margin_seed = 0u64;
        let mut min_margin_pair: Option<(i32, i32)> = None;
        let mut min_wall_margin_m = f64::INFINITY;
        let mut min_wall_margin_seed = 0u64;
        let mut wall_margins: Vec<(u64, f64)> = Vec::with_capacity(n as usize);
        let mut margins: Vec<(u64, f64)> = Vec::with_capacity(n as usize);
        let mut thin: Vec<String> = Vec::new();
        let mut failures: Vec<String> = Vec::new();
        for seed in start..=end {
            let (events, probe) = probe_run(seed, 5400.0, false);
            let sha = sha256_hex(events_to_json(&events).as_bytes());
            digest_src.push_str(&format!("{seed}:{sha}\n"));
            if print_per_seed {
                println!(
                    "[{label} SEED] seed={seed} proj={} sep_inf={} min_margin_m={:.6} \
                     predictive_triggers={} predictive_accepted={} predictive_failed={} digest={sha}",
                    probe.projection_triggers,
                    probe.constraint_infeasible_count,
                    probe.min_separation_margin_m,
                    probe.predictive_triggers,
                    probe.predictive_adjust_accepted,
                    probe.predictive_adjust_failed,
                );
            }
            total_substeps += probe.substeps;
            total_beats += probe.open_play_beats;
            total_boundary_infeasible += probe.boundary_infeasible_count;
            total_projection_triggers += probe.projection_triggers;
            total_constraint_infeasible += probe.constraint_infeasible_count;
            total_extra_rounds += probe.prediction_extra_rounds;
            total_wall_trig += probe.prediction_wall_margin_triggers;
            total_line_dir += probe.prediction_line_directions;
            total_extra_scans += probe.prediction_extra_pair_scans;
            total_predictive_triggers += probe.predictive_triggers;
            total_predictive_accepted += probe.predictive_adjust_accepted;
            total_predictive_failed += probe.predictive_adjust_failed;
            per_seed.push((
                seed,
                probe.projection_triggers,
                probe.constraint_infeasible_count,
                probe.min_separation_margin_m,
                probe.predictive_triggers,
                probe.predictive_adjust_accepted,
                probe.predictive_adjust_failed,
                sha.clone(),
            ));
            for i in 0..6usize {
                total_triggers_by_state[i] += probe.predictive_triggers_by_state[i];
                total_accepted_by_state[i] += probe.predictive_accepted_by_state[i];
            }
            if probe.predictive_adjust_accepted > 0 {
                accepted_seeds.push((seed, probe.first_predictive_trigger_margin_m));
            }
            if probe.predictive_triggers > 0
                || probe.predictive_adjust_accepted > 0
                || probe.predictive_adjust_failed > 0
            {
                println!(
                    "[{label} PRED] seed={seed} triggers={} accepted={} failed={} \
                     deferred_next_window={} triggers_corner={} triggers_phase1_risk={} \
                     accepted_corner={} first_t={:?} first_pair={:?} first_margin={:.4}m \
                     first_state={:?} triggers_by_state={:?} accepted_by_state={:?} \
                     proj={} sep_inf={} min_margin={:.4}m min_t={:?} min_pair={:?}",
                    probe.predictive_triggers,
                    probe.predictive_adjust_accepted,
                    probe.predictive_adjust_failed,
                    probe.predictive_deferred_next_window,
                    probe.predictive_triggers_corner,
                    probe.predictive_triggers_phase1_risk,
                    probe.predictive_adjust_accepted_corner,
                    probe.first_predictive_trigger_t,
                    probe.first_predictive_trigger_pair,
                    probe.first_predictive_trigger_margin_m,
                    probe.first_predictive_trigger_state,
                    probe.predictive_triggers_by_state,
                    probe.predictive_accepted_by_state,
                    probe.projection_triggers,
                    probe.constraint_infeasible_count,
                    probe.min_separation_margin_m,
                    probe.min_separation_margin_t,
                    probe.min_separation_margin_pair,
                );
            }
            margins.push((seed, probe.min_separation_margin_m));
            wall_margins.push((seed, probe.min_wall_separation_margin_m));
            if probe.min_wall_separation_margin_m < min_wall_margin_m {
                min_wall_margin_m = probe.min_wall_separation_margin_m;
                min_wall_margin_seed = seed;
            }
            if probe.min_separation_margin_m < min_margin_m {
                min_margin_m = probe.min_separation_margin_m;
                min_margin_seed = seed;
                min_margin_pair = probe.min_separation_margin_pair;
            }
            if probe.min_separation_margin_m <= 0.05 {
                let since_handoff = match (
                    probe.min_separation_margin_t,
                    probe.min_separation_margin_handoff_t,
                ) {
                    (Some(t), Some(h)) => Some(t - h),
                    _ => None,
                };
                thin.push(format!(
                    "seed={seed} margin={:.4}m t={:?} pair={:?} state=open_play \
                     entry_first={} handoff_t={:?} handoff_phase={} since_handoff={:?} \
                     wall_near={}",
                    probe.min_separation_margin_m,
                    probe.min_separation_margin_t,
                    probe.min_separation_margin_pair,
                    probe.min_separation_margin_entry_first,
                    probe.min_separation_margin_handoff_t,
                    handoff_phase_label(probe.min_separation_margin_handoff_phase),
                    since_handoff,
                    probe.min_separation_margin_wall_near,
                ));
            }
            if probe.projection_triggers > 0 || probe.constraint_infeasible_count > 0 {
                failures.push(format!(
                    "seed={seed} proj={} sep_inf={} first_proj_t={:?} pair={:?} amt={:.4} state={} \
                     first_inf_t={:?} inf_pair={:?} inf_amt={:.4}",
                    probe.projection_triggers,
                    probe.constraint_infeasible_count,
                    probe.first_projection_t,
                    probe.first_projection_pair,
                    probe.first_projection_amount_m,
                    probe.first_projection_state,
                    probe.first_infeasible_t,
                    probe.first_infeasible_pair,
                    probe.first_infeasible_amount_m
                ));
            }
        }
        assert!(
            total_substeps > 100_000 && total_beats > 60_000,
            "{label} 样本不足（substeps={total_substeps} beats={total_beats}）——测试空转"
        );
        assert!(
            min_margin_m.is_finite(),
            "{label} 无余量样本（min_margin=∞）——测试空转"
        );
        let mut sorted = margins.clone();
        sorted.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        let worst: Vec<String> = sorted
            .iter()
            .take(5)
            .map(|(seed, margin)| format!("seed={seed}:{margin:.4}m"))
            .collect();
        let below_5cm = margins.iter().filter(|(_, m)| *m <= 0.05).count();
        let wall_below_5cm = wall_margins.iter().filter(|(_, m)| *m <= 0.05).count();
        let stream_digest = sha256_hex(digest_src.as_bytes());
        println!(
            "[{label}] seeds={n} substeps={total_substeps} beats={total_beats} \
             boundary_infeasible={total_boundary_infeasible} \
             proj={total_projection_triggers} sep_infeasible={total_constraint_infeasible} \
             extra_rounds={total_extra_rounds} wall_trig={total_wall_trig} \
             line_dir={total_line_dir} extra_scans={total_extra_scans} \
             predictive_triggers={total_predictive_triggers} \
             predictive_accepted={total_predictive_accepted} \
             predictive_failed={total_predictive_failed} \
             predictive_triggers_by_state={total_triggers_by_state:?} \
             predictive_accepted_by_state={total_accepted_by_state:?} \
             min_margin_m={min_margin_m:.4} min_margin_seed={min_margin_seed} \
             min_margin_pair={min_margin_pair:?} below_5cm={below_5cm}/{n} \
             min_wall_margin_m={min_wall_margin_m:.4} min_wall_margin_seed={min_wall_margin_seed} \
             wall_below_5cm={wall_below_5cm}/{n} worst5=[{}] stream_digest={stream_digest}",
            worst.join(", ")
        );
        for line in &thin {
            println!("[{label} THIN] {line}");
        }
        if let Some(want) = expected_digest {
            assert_eq!(
                stream_digest, want,
                "{label} 绿窗流 digest 漂移（零 RNG 预演不应改流；accepted={total_predictive_accepted}）"
            );
            assert_eq!(
                total_predictive_accepted, 0,
                "{label} 绿窗不应有预测目标调整（accepted>0 会改流）"
            );
        }
        if !failures.is_empty() {
            panic!(
                "{label} 窗投影/分离硬门失败（{}/{n}）：{}",
                failures.len(),
                failures.join(" | ")
            );
        }
        assert!(
            min_margin_m > 0.0,
            "{label} S3c 预注册：子步实际最小余量必须 >0（实测 {min_margin_m:.4}m \
             seed={min_margin_seed} pair={min_margin_pair:?}）——实际同队间距 ≤2.2m，停止提交"
        );
        OfficialWindowSummary {
            min_margin_m,
            min_margin_seed,
            predictive_triggers: total_predictive_triggers,
            predictive_accepted: total_predictive_accepted,
            predictive_failed: total_predictive_failed,
            predictive_triggers_by_state: total_triggers_by_state,
            predictive_accepted_by_state: total_accepted_by_state,
            accepted_seeds,
            per_seed,
        }
    }

    /// **S3b 扩展硬门：官方 401–600 窗**（seed29/484 盲区所在的同窗）。20-seed 门不再
    /// 是唯一样本：交接点入场清理之外的**每个开放比赛段**（含交接后首段）的投影或分离
    /// 不可行即红。只打印失败 seed、薄余量明细与总量，避免 200 行噪声。
    #[test]
    fn s3b_actual_10hz_projection_zero_over_official_401_600() {
        run_official_separation_window(
            "s3b official 401-600",
            401,
            600,
            Some("cc3f5903bb7d83b76fe8ddc81120b4d78e0accd1e211b88c8a1e710c8b3c1529"),
        );
    }

    /// **S3c 前置独立窗（601–800）**：该窗口未参与 6.7 选参/盲区修复的读参，作为 S3c
    /// 预注册门（0 投影 + min margin>0）的独立证据；与 401–600 共用同一断言与薄余量输出。
    #[test]
    fn s3b_actual_10hz_projection_zero_over_official_601_800() {
        // 601–800 base 红（seed684）；修复后预期 0/200，digest 会变化（红→绿），不设期望。
        run_official_separation_window("s3b official 601-800", 601, 800, None);
    }

    /// **A 冻结后的新确认窗（801–1000）**：S3c 在新路径重验后的配置
    /// （Stage-2 按失败 state 收紧到 W=0.85；E=6/line always 不变）不再调参；
    /// 本窗作为 601–800 之后的独立确认，门仍为 0 投影且子步实际 min margin>0。
    #[test]
    fn s3b_actual_10hz_projection_zero_over_official_801_1000() {
        run_official_separation_window(
            "s3b official 801-1000",
            801,
            1000,
            Some("99fab0d2af73ad7afa515e8bd11cce6958a64e5f21530862c11d5e53bff7584d"),
        );
    }

    /// **S3c Stage-2 新独立确认窗（1001–1200）**：W=0.85 waiver 冻结后的**最后未用窗**。
    /// 只作确认，**不得**用于调参；若红，停止并报告（不再升 W）。判据与前三窗一致：
    /// 0 投影触发 + 子步实际 min margin>0。
    #[test]
    fn s3b_actual_10hz_projection_zero_over_official_1001_1200() {
        run_official_separation_window(
            "s3b official 1001-1200",
            1001,
            1200,
            Some("bf706b81c7cb20e05a0f5d97ca911d35b15f1eeb1d14ff0304e6a0de3f32b643"),
        );
    }

    /// **S4.1 新独立确认窗（1601–1800）**：此前未使用；0 投影 + 子步实际 min margin>0。
    /// ⚠️ S4.1R 起该窗**已用于开发调参**（target=None / best-effort / 下一 decision
    /// 模型），降为**开发窗**，不再是确认证据。
    #[test]
    fn s4_1_actual_10hz_projection_zero_over_official_1601_1800() {
        // 开发窗：不设 base digest 期望（只要求 0/200 + min>0）。
        run_official_separation_window("s4.1 official 1601-1800", 1601, 1800, None);
    }

    /// **S4.1R 一次性确认窗（1801–2000）——记录性失败，现仅作安全回归**。
    ///
    /// 2026-12-09 的**唯一一次**确认跑：安全门通过（0/200，min **+0.0911m**，
    /// seed1935），但 `predictive_triggers=0 / accepted=0` —— **全窗 no-op**，
    /// 按原预注册判据 `triggers/accepted>0` **确认失败**（见
    /// `notes/s4.1R-predictive-separation-prereg.md` §10.1/§10.2；base S4 同窗
    /// **fails=0**、min +0.091070m，200/200 digest 与 S4.1R 逐位相同）。
    ///
    /// Stage-2（2001–2600，base-red holdout）另行预注册确认；本窗**不再**承担
    /// 生效判据，只保留 0/200 + min>0 的安全回归。**不得**据此重跑或调参。
    #[test]
    fn s4_1r_actual_10hz_projection_zero_over_official_1801_2000() {
        let s = run_official_separation_window_impl(
            "s4.1R official 1801-2000",
            1801,
            2000,
            None,
            true,
        );
        println!(
            "[s4.1R official 1801-2000 SUMMARY] predictive_triggers={} \
             predictive_accepted={} predictive_failed={} min_margin_m={:.4} \
             min_margin_seed={}",
            s.predictive_triggers,
            s.predictive_accepted,
            s.predictive_failed,
            s.min_margin_m,
            s.min_margin_seed
        );
        // 记录性：全 no-op 已按原预注册判失败；本测试只断言安全门
        // （0/200 + min>0，由 run_official_separation_window_impl 内部断言）。
    }

    /// Stage 1（base S4 在 2001–2600 的扫描）得到的 base 红 seed 列表；Stage 1 后填入。
    /// **只依赖 base S4**，与 S4.1R 无关。
    ///
    /// Stage 1 读数（base S4，无 S4.1）：
    /// - seed 2047：proj=1 / sep_inf=1 / min −0.051427m，pair(4,5)，t=3544.4；
    /// - seed 2236：proj=7 / sep_inf=3 / min −0.171850m，pair(1,9)，t=431.6；
    /// - 其余 598 seed 全绿；绿 seed 最小余量 0.038505m（seed2324）。
    const S41R_STAGE2_BASE_RED: &[u64] = &[2047, 2236];

    /// **S4.1R-stage2：base-red holdout 确认窗（2001–2600）**。
    ///
    /// Stage 1 在**同一全新区间只跑 base S4**（无 S4.1R），把 base 红 seed 列表
    /// 冻结到 [`S41R_STAGE2_BASE_RED`]；Stage 2 在冻结的 S4.1R 树上**一次性**跑全窗。
    /// 判据（预注册 `notes/s4.1R-stage2-base-red-holdout-prereg.md`）：
    /// - 每个 base 红 seed → 绿（0 proj / 0 inf / min>0）；
    /// - 无 base 绿 → 红（全局 0/200 + min>0 已覆盖）；
    /// - 无 base 绿误接受：接受只允许出现在 base 红 seed 或**预测风险** seed
    ///   （该 seed 的首次预测触发余量 <0，即 1.0s 预演确实看到负分离）；
    /// - `accepted>0` 且 `failed==0`。
    ///
    /// 任一不符 = 失败，停止并回退 S4，不再扩窗/调参。
    #[test]
    fn s4_1r_stage2_base_red_holdout_2001_2600() {
        assert!(
            !S41R_STAGE2_BASE_RED.is_empty(),
            "Stage 1 base 红 seed 列表为空——无结论，不应运行 Stage 2"
        );
        let s = run_official_separation_window_impl(
            "s4.1R-stage2 official 2001-2600",
            2001,
            2600,
            None,
            true,
        );
        println!(
            "[s4.1R-stage2 official 2001-2600 SUMMARY] predictive_triggers={} \
             predictive_accepted={} predictive_failed={} min_margin_m={:.4} \
             min_margin_seed={} accepted_seeds={:?} base_red={:?}",
            s.predictive_triggers,
            s.predictive_accepted,
            s.predictive_failed,
            s.min_margin_m,
            s.min_margin_seed,
            s.accepted_seeds,
            S41R_STAGE2_BASE_RED
        );
        assert!(
            s.predictive_accepted > 0,
            "2001–2600 没有发生任何预测调整（accepted=0）——Stage 2 失败"
        );
        assert_eq!(
            s.predictive_failed, 0,
            "2001–2600 出现 predictive_adjust_failed={}——Stage 2 失败",
            s.predictive_failed
        );
        for &(seed, trigger_margin_m) in &s.accepted_seeds {
            let is_base_red = S41R_STAGE2_BASE_RED.contains(&seed);
            assert!(
                is_base_red || trigger_margin_m < 0.0,
                "base 绿 seed {seed} 发生误接受（首次预测触发余量 {trigger_margin_m:.4}m \
                 不为负，不构成预测风险）——Stage 2 失败"
            );
        }
        // base 红 seed 已在全局 0/200 + min>0 断言中全部要求为绿（`run_..._impl`
        // 对任一 proj/inf/min≤0 的 seed 都会 panic）。
    }
}
