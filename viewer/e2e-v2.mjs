// 端到端 v2：加载 engine.wasm → 产 v2 事件流 → viewer createGame → 步进无 snap
// verify.sh 第 4 步调用。无视觉依赖：纯断言。
import { readFileSync } from 'node:fs';
import { config } from './config.js?v=20261211-1';
import { parseEventStream } from './protocol.js?v=20261211-1';
import { Game } from './game.js';

// 关闭调试日志（e2e 只输出结果断言）
config.debug.enabled = false;
// 关闭跳过机制（跳过导致 playTime 跳变是设计行为；e2e 验证引擎→viewer 事件流连续性，不验证跳过）
// 用 Infinity（game.js 的禁用哨兵）而非 MAX_SAFE_INTEGER，避免尾部 nextHl=null 仍触发跳过
config.playback.skipThresholdSeconds = Infinity;

const wasmPath = new URL('./engine.wasm', import.meta.url).pathname;
const bytes = readFileSync(wasmPath);
const { instance } = await WebAssembly.instantiate(bytes, {});
const wasm = instance.exports;
const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8');
const SCRATCH = 1024;

function run(seed, duration) {
  const cfgBytes = encoder.encode(JSON.stringify({ match_duration_seconds: duration }));
  new Uint8Array(wasm.memory.buffer, SCRATCH, cfgBytes.length).set(cfgBytes);
  wasm.simulate(BigInt(seed), SCRATCH, cfgBytes.length);
  const outPtr = wasm.get_json_ptr();
  const outLen = wasm.get_json_length();
  const events = JSON.parse(decoder.decode(new Uint8Array(wasm.memory.buffer, outPtr, outLen)));
  wasm.free_json();
  return events;
}

const events = run(42, 5400); // P7：默认 90 分钟（5400s）

// ---- v2 协议断言 ----
const types = new Set(events.map((e) => e.type));
for (const t of ['lineup', 'kickoff', 'beat', 'pass', 'shot', 'tackle', 'whistle', 'foul']) {
  if (!types.has(t)) throw new Error(`缺事件类型: ${t}`);
}
if (types.has('dribble')) throw new Error('v2 不应有顶层 dribble 事件');
if (types.has('off_ball_run')) throw new Error('v2 不应有顶层 off_ball_run 事件');

// foul 事件形状：每 seed 有 foul（真实 ~21/场，seed 42 也应有）；card/detail 语义
const fouls = events.filter((e) => e.type === 'foul');
if (fouls.length === 0) throw new Error('seed42 应有 foul 事件');
for (const f of fouls) {
  if (typeof f.subject !== 'number') throw new Error('foul 缺 subject');
  if (!/^foul_[a-z]+$/.test(f.detail || '')) throw new Error(`foul detail 非法: ${f.detail}`);
  if (f.card !== undefined && f.card !== 'yellow' && f.card !== 'red') throw new Error(`foul card 非法: ${f.card}`);
  if (f.x < 0 || f.x > 1 || f.y < 0 || f.y > 1) throw new Error('foul 坐标越界');
}
// 犯规必有任意球重开 pass（detail=free_kick 数量 ≥ 犯规数-1；末段犯规可能无重开）
const freeKicks = events.filter((e) => e.type === 'pass' && e.detail === 'free_kick');
if (freeKicks.length < fouls.length - 1) throw new Error(`free_kick 数(${freeKicks.length}) 与 foul 数(${fouls.length}) 不匹配`);

const beats = events.filter((e) => e.type === 'beat');
if (beats.length < 2000) throw new Error(`beat 数量过少: ${beats.length}`);
const beatWithMain = beats.filter((e) => e.main);
if (beatWithMain.length === 0) throw new Error('beat 应带 main（carrier 带球）');
const beatWithMovers = beats.filter((e) => Array.isArray(e.movers));
if (beatWithMovers.length === 0) throw new Error('beat 应带 movers');
const beatWithLoose = beats.filter((e) => e.ball && e.ball.loose);
// 松散球可选（某些 seed 可能少），不强制非零
const firstBeat = beats[0];
// v11：决策拍 2 Hz（TICK_SECONDS=0.5）⇒ 首个 beat 在 t=0.5；旧 1 Hz 断言是 [1,2]。
if (firstBeat.t < 0.5 - 1e-9 || firstBeat.t > 1.0) throw new Error(`beat 应从 tick 1（2 Hz 下 0.5s）开始: ${firstBeat.t}`);

// 球所有权唯一：同一 beat 不同时含 main 和 ball
for (const b of beats) {
  if (b.main && b.ball) throw new Error('beat 不应同时含 main 和 ball');
}

// config 生效（60s 与 2700s 事件数不同）
const e60 = run(42, 60);
if (e60.length === events.length) throw new Error('config 未生效：60s 与 2700s 事件数相同');
const last60 = e60[e60.length - 1].t;
const last2700 = events[events.length - 1].t;
if (last60 > 61 || last2700 < 2699) throw new Error(`config 时长未生效: t=${last60}/${last2700}`);

// ---- viewer 端到端：连续播放无 snap（覆盖高亮边界 + 角球/界外球/门球重开）----
// 单 seed 无 snap 验证（P6 批次1 重开路径是 snap 高发区）；另跑多 seed 确认豁免窗口覆盖（P7）
function checkNoSnap(seed, duration) {
  const evts = run(seed, duration);
  const { events: parsed, lineup } = parseEventStream(evts);
  const game = new Game(parsed, lineup, 'continuous');
  game.playing = true;
  let prevBall = { ...game.ball };
  let maxBallJump = 0;
  let maxBallJumpT = 0;
  const prevPlayers = new Map(game.players.map((p) => [p.id, { x: p.x, y: p.y }]));
  let maxPlayerJump = 0;
  // 预计算 spec 允许的球瞬移时刻：只豁免设计接受的重开瞬移
  // 1) whistle（进球回中圈/半场/终场落定）→ 球位置合法变化
  // 2) 角球发球前准备期（detail=corner pass 的 t-10..t）→ 球从射门终点/出界点瞬移到角旗
  // 3) 门球开大脚（pass subject=门将、to=None）→ 球瞬移到门将
  // 界外球无瞬移（出界落点=边线出界点，球停那连续到掷球），不需豁免。
  const allowedTeleportTimes = new Set();
  // 设计性的「时刻区间豁免」（v11：2 Hz 下角球准备期从整数秒变成半秒拍——
  // 旧实现按 `e.t - k`（整秒步长）生成豁免时刻，跳变发生在 1028.0 而豁免只有 1028.5，
  // 造成假红。豁免的**语义**是「准备期区间」，不是整秒采样，故改为显式区间。
  const allowedRanges = [];
  for (let i = 0; i < parsed.length; i++) {
    if (parsed[i].type === 'whistle') {
      allowedTeleportTimes.add(parsed[i].t);
    } else if (parsed[i].type === 'foul') {
      // 犯规：哨停把球从持球者脚下交给死球（任意球点 = 犯规点），球瞬移是设计行为（同 whistle 豁免）。
      // 犯规者/被犯规者定格锚点也在犯规点——球员无瞬移（他们本就在犯规点附近），此豁免覆盖球瞬移时刻。
      allowedTeleportTimes.add(parsed[i].t);
    } else if (parsed[i].type === 'pass' && parsed[i].detail === 'corner') {
      // 角球准备期 = 前一非 beat 事件（射门/出界）到 corner pass 之间，球瞬移到角旗。
      // 向前跳过 beat 找准备期起点，豁免 [start, cornerPass] 覆盖球到角旗的瞬移时刻
      let j = i - 1;
      while (j >= 0 && parsed[j].type === 'beat') j--;
      const startT = j >= 0 ? parsed[j].t : parsed[i].t - 20;
      allowedRanges.push([startT, parsed[i].t]);
    } else if (parsed[i].type === 'pass' && parsed[i].to === undefined
        && (parsed[i].subject === 0 || parsed[i].subject === 21)) {
      allowedTeleportTimes.add(parsed[i].t);
    }
  }
  const isAllowedTeleport = (t) => {
    for (const at of allowedTeleportTimes) {
      if (Math.abs(at - t) < 0.1) return true;
    }
    for (const [lo, hi] of allowedRanges) {
      if (t >= lo - 0.1 && t <= hi + 0.1) return true;
    }
    return false;
  };
  let frames = 0;
  const maxFrames = Math.ceil(game.matchEnd * 60) + 60;
  while (game.playing && frames < maxFrames) {
    game.step(1 / 60);
    frames++;
    const bj = Math.hypot(game.ball.x - prevBall.x, game.ball.y - prevBall.y);
    if (!isAllowedTeleport(game.playTime) && bj > maxBallJump) {
      maxBallJump = bj;
      maxBallJumpT = game.playTime;
    }
    prevBall = { ...game.ball };
    for (const p of game.players) {
      const prev = prevPlayers.get(p.id);
      const pj = Math.hypot(p.x - prev.x, p.y - prev.y);
      if (!isAllowedTeleport(game.playTime) && pj > maxPlayerJump) maxPlayerJump = pj;
      prev.x = p.x;
      prev.y = p.y;
    }
  }
  if (maxBallJump > 0.05) throw new Error(`seed${seed} 球事件边界跳变过大 maxBallJump=${maxBallJump} at t=${maxBallJumpT.toFixed(1)}`);
  // 球员阈值 0.1：角球争抢防方胜"移动到位"（拾取瞬移 ~6.7m）是设计行为
  if (maxPlayerJump > 0.1) throw new Error(`seed${seed} 球员事件边界跳变过大 maxPlayerJump=${maxPlayerJump}`);
  return { maxBallJump, maxPlayerJump };
}
// 多 seed 验证（覆盖不同角球/重开分布，防单 seed 侥幸）
const snapResults = [];
for (const seed of [1, 7, 15, 42]) snapResults.push(checkNoSnap(seed, 5400));

const stats = {
  beat: beats.length,
  main: beatWithMain.length,
  movers: beatWithMovers.length,
  loose: beatWithLoose.length,
  pass: events.filter((e) => e.type === 'pass').length,
  shot: events.filter((e) => e.type === 'shot').length,
  tackle: events.filter((e) => e.type === 'tackle').length,
  goal: events.filter((e) => e.type === 'shot' && e.result === 'goal').length,
};
const worstSnap = snapResults.reduce((acc, r) => ({ maxBallJump: Math.max(acc.maxBallJump, r.maxBallJump), maxPlayerJump: Math.max(acc.maxPlayerJump, r.maxPlayerJump) }), { maxBallJump: 0, maxPlayerJump: 0 });
console.log(`E2E v2 OK：${events.length} 事件 | ${JSON.stringify(stats)} | 无顶层 dribble | config 生效 | 无 snap(${snapResults.length} seed: 球 ${worstSnap.maxBallJump.toFixed(4)}, 球员 ${worstSnap.maxPlayerJump.toFixed(4)})`);
