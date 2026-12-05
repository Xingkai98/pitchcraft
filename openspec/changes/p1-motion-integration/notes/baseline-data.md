# 基线数据前置（P1 Phase 0 / 2.7，design D7.4 / M5）

日期：2026-12-05
分支：`p1-c1a/2026-12-05`，HEAD `8dc5057`（`8dc50572f13fa65cac84ef47010338f9502d1af1`）
性质：**本机落盘核对**。所有字节数/sha256 均为本机对现有文件现算；没有重新下载、没有删除数据。
原始数据与转换产物都在 gitignore 范围（`.scratch/tracking-data/`、`viewer/data/real-game-*.json`），不进仓库。

## 0. 结论先行

| 数据集 | 授权/来源 | 文件身份 | 本地离线状态 | 能否离线复算 |
|---|---|---|---|---|
| Metrica sample-data（2 场用） | 仓库公开；README 未声明正式许可，要求注明来源、负责任使用（开发/研究） | 6 个 CSV + README + events PDF，逐文件 sha256 见 §1.2 | **已离线可用**（原始 CSV + 转换产物都在） | **能**；2026-12-05 重跑转换到 `/tmp`，两场产物 sha256 与原产物逐位相同 |
| SkillCorner opendata（20 场） | 仓库根 `LICENSE` = MIT；README 要求注明 SkillCorner | 20 个 `*_match.json`（普通文件）+ 20 个 `*_tracking_extrapolated.jsonl`（Git LFS 指针）见 §2.3 | **20/20 场完整，已离线落盘**于 `.scratch/tracking-data/skillcorner/tracking`（**1,823,448,331 B**，1.7 GiB）；逐场按 LFS 指针 **size+sha256 逐字节校验**，摘要 `/tmp/skillcorner-download-summary.json`（`n=20`、`failed=[]`、`bad=[]`）。`.scratch` 仍 gitignored；重启后若丢失，可按同一 fetch 命令重下并重新校验 | **能**（已落盘；完整重基线链路已验证，见 §2.5） |
| 已入库基线 `viewer/data/benchmark-baseline.json` | P37 生成，含 Metrica + SkillCorner 两侧读数 | 106,457 B，sha256 `5208eea3…`；`engineFingerprint` 见 §3 | 文件在；但 SkillCorner 帧序列不在本地 | **不能重生成**；SkillCorner 在 `tools/benchmark-baseline.mjs` 的 `DATASETS` 里是 `primary: true`，缺帧序列会直接 `throw new Error(MISSING_REAL_HINT)`（**硬阻断**，不是警告跳过） |

> **D7.4 判定（2026-12-06 更新）**：Metrica 2 场与 SkillCorner 20 场均满足**离线复算**
> （SkillCorner 实体已落盘 `.scratch/tracking-data/skillcorner/tracking`，按 LFS
> size+sha256 逐场校验）。**完整重基线链路已验证**（§2.5）：20/20 转换成功、
> `benchmark-baseline.mjs` 重生成与入库文件 2,537/2,539 叶子逐位相同（仅 2 个引擎指纹
> 因 worktree 改动不同）。`.scratch` 仍 gitignored；若清理/迁移导致实体丢失，可按同一
> fetch 命令重下并重新校验。数据前置本身不再阻断 `benchmark-baseline.json` 的重生成；
> 重生成动作不在本任务范围。

## 1. Metrica Sports sample-data（2 场）

### 1.1 来源与授权

- 上游：`https://github.com/metrica-sports/sample-data`（`tools/fetch-tracking-data.mjs` 的
  `DATASETS[0].repo/source`；本地 `README.md` 也在 `.scratch/tracking-data/sample-data/README.md`）。
- 许可：**未声明正式许可**；`tools/fetch-tracking-data.mjs` 的声明是「README 要求使用时
  注明来源并负责任使用（开发/研究用途）」。本地 README 的 "Legal stuff" 原文：
  「Please be responsible with the use of this data. If you use it for anything public,
  please aknowledge the source.」仓库根目录**没有** `LICENSE` 文件。
- 数据格式：2 场标准 CSV（25 Hz，0–1 归一化坐标，105×68 m）；另有 Sample_Game_3（新格式），
  本 change 未用。
- 本地路径：`.scratch/tracking-data/sample-data/`（`data/` + `documentation/` 稀疏检出）。

### 1.2 文件身份（2026-12-05 本机现算）

| 文件 | 字节 | sha256 |
|---|---:|---|
| `.scratch/tracking-data/sample-data/data/Sample_Game_1/Sample_Game_1_RawEventsData.csv` | 139446 | `097dda6345e17390dca095331458fd00e47960c480c76f4356fd4edf2575ef05` |
| `.scratch/tracking-data/sample-data/data/Sample_Game_1/Sample_Game_1_RawTrackingData_Away_Team.csv` | 32782073 | `0a3df68a92af0290ede472e62de3b6489ddee29223da09bdf0cf76c8e0ab0618` |
| `.scratch/tracking-data/sample-data/data/Sample_Game_1/Sample_Game_1_RawTrackingData_Home_Team.csv` | 32782961 | `0a3d0eff7785950379c587d3597b86a2d91c2492281b4652e1abb97c99b6b364` |
| `.scratch/tracking-data/sample-data/data/Sample_Game_2/Sample_Game_2_RawEventsData.csv` | 153897 | `edf31a18599265b77a8baf150f2ce6d89456fb0324b62ea7a391229657a619ba` |
| `.scratch/tracking-data/sample-data/data/Sample_Game_2/Sample_Game_2_RawTrackingData_Away_Team.csv` | 29627711 | `aa639f40762eade46c389020fe4458266b5ba14027b1e96e22e75db62803718b` |
| `.scratch/tracking-data/sample-data/data/Sample_Game_2/Sample_Game_2_RawTrackingData_Home_Team.csv` | 31890338 | `3f9990ac204b07133e4202441d6fcbb386897c7c7f81e1bc3ce4d35bc8644694` |

合计 6 个 CSV = **127,376,426 B**。辅助文件（非每场必需）：

| 文件 | 字节 | sha256 |
|---|---:|---|
| `.scratch/tracking-data/sample-data/README.md` | 2901 | `fa4b178e62c4d3559e13b6d3a4fdd42e45293461c2ab656e05a13360a6adcbcf` |
| `.scratch/tracking-data/sample-data/documentation/events-definitions.pdf` | 802916 | `5afb1ee34931447223ef8b9dc6a30b827fd0ba57ac9b6e2d7125ee87b083a866` |

### 1.3 转换产物与复算

产物（gitignored，但当前存在）：

| 产物 | 字节 | 帧数 | 时长（meta） | 口径 | sha256 |
|---|---:|---:|---|---|---|
| `viewer/data/real-game-1.json` | 17,980,866 | 29,002 | 0.04–5800.24 s | `keyframeHz=5`, `hz=25`, `source=metrica-sports/sample-data`, `format=metrica-3csv` | `46c041fd81faa310726617be81be865aebc0364acdc33079b4f699088df76047` |
| `viewer/data/real-game-2.json` | 17,187,632 | 28,232 | 0.04–5646.24 s | 同上 | `6911a12ba363ebd745ef4ddefb7e5659900ee2035ba6f5362000b3d4f8395c45` |

生成命令（转换器 sha256：`8d7634eb74178f7b4c690f1f6bdfeb5faf04c3195f79b346a52909f60cb723e2`）：

```bash
node tools/convert-tracking-to-frames.mjs \
  --in .scratch/tracking-data/sample-data/data/Sample_Game_1 \
  --out viewer/data/real-game-1.json --keyframe-hz 5

node tools/convert-tracking-to-frames.mjs \
  --in .scratch/tracking-data/sample-data/data/Sample_Game_2 \
  --out viewer/data/real-game-2.json --keyframe-hz 5
```

**复算证据（2026-12-05）**：把同样两条命令的输出改写到 `/tmp/p1-real-game-{1,2}.json`，
耗时 49.65 s（两场合计），产物 sha256 与上表**逐位相同**。因此这两份转换产物可由现有
原始 CSV + 当前转换器确定性重建，不是无法复核的旧文件。
另：`cd viewer && node --test tracking-e2e.test.js` → **5 pass / 0 fail**（9.94 s），
确认现有真实数据能被 viewer 链正常消费。

## 2. SkillCorner opendata（20 场）

### 2.1 来源与授权

- 上游：`https://github.com/SkillCorner/opendata`（`tools/fetch-tracking-data.mjs` 的
  `DATASETS[1].repo/source`）。
- 许可：仓库根 `LICENSE` = **MIT**（本地文件 1097 B，
  sha256 `3384cc66ffd008209759af5e6328677eabded72756fb1f56f4f82e68e9b3c6eb`）。
  README 同时要求使用数据时 credit SkillCorner。
- 内容：澳超 2024/25 的 20 场广播 CV tracking + Dynamic Events + Phases of Play。
  本地 `data/matches.json`（6648 B，sha256 `4dd7a62f966046a8fde2563e69fd044997d471b213118aed436cb23ab1fdfad0`）
  列出 **20** 个 match id；`data/matches/` 下也有 **20** 个目录。
  ⚠ 本地 README 正文仍写 "10 matches"（上游文案未更新），**数量以 `matches.json` 与目录为准 = 20**。
- 本地路径：`.scratch/tracking-data/skillcorner/opendata-master/`（tarball 解包，无 `.git`）。
  上游未固定 commit；身份以上述/下表文件 sha256 为准。

### 2.2 Git LFS 的准确对象（纠正一个容易误解的点）

本地 `.gitattributes`（44 B）只有一行：

```
*.jsonl filter=lfs diff=lfs merge=lfs -text
```

即：**`*_match.json` 不是 LFS，是普通 JSON 文件**；LFS 指针是每场的
`*_tracking_extrapolated.jsonl`（133 B 左右，3 行 `version/oid/size`）。
`tools/fetch-tracking-data.mjs` 也注明：tracking 实体须走
`media.githubusercontent.com/media/SkillCorner/opendata/master/...`（分支是 **master**，
不是 main），并发 6 路下载。

### 2.3 文件身份（20 场；2026-12-05 本机现算）

`match.json` 合计 **614,329 B**；tracking LFS 实体合计 **1,823,448,331 B**（20 场，
~1.82 GB 十进制 / ~1.70 GiB）。LFS 指针文件本身合计 2,661 B（每场 3 行）。

| match id | `{id}_match.json` 字节 | `match.json` sha256 | tracking LFS oid（`sha256:` 后） | tracking size（B） |
|---|---:|---|---|---:|
| 1874553 | 33730 | `e6974e402779d8be44e75bf88ef2a3acfd4d025b87b3fc57f518fa826a645ad8` | `ea97f58f8eaad925feaeacc6395ec24860dd80027af8a89450276adebd29d265` | 90729279 |
| 1886347 | 27541 | `30c608e78663e9f490b3545479a3ce67b171f418c5133d5609cb249a2466abb2` | `3577e2803da95390f8b2f85d47829eb55fbbfee6211c94adc65db0dc78e46b41` | 89280839 |
| 1899585 | 27810 | `41de8cb74a0512fcf0cbaaa5c615ae3e7dcaaf6745b9c78a050b59b906b1cb06` | `90b6289ec2181192d1793ec6240fbbe8225ff0219c7956710c6278c31a661100` | 85550410 |
| 1925299 | 28396 | `f4345b32c0fdd7c9990df70050b3a74f57b1992cf762e20f2a4d309bd2fba7d2` | `48528be40ad82fa3e2b232e1af8d311705f7d6d119925ef199d2b59ea36fd3c9` | 97091519 |
| 1927964 | 33400 | `f967f911c20f5c5f8c89bbe2020a30c92731173616d5a1e4bafeb65435278b76` | `858c7a756ca3d33017f864775af5999d2c0f364e58ab60ae040c8b9ebab17827` | 91049828 |
| 1953632 | 27767 | `366c8dd6b504d4f4ace5685040648b0f30081043a44f01663b8b7e077e6bfde8` | `1c2014f97c3eff1ce2475203512c9d126930d7599c036105c9ac442d1de1667e` | 90027965 |
| 1959846 | 32946 | `4bbe2058af53edd42d5e3acd7fb28ecb8c79e4afb16cb9b77a6fe9b58f6e516b` | `5ba2d87f6fd1ba3138301b369bd9266be69416a2d799a3fba5b5ec8a52e1284b` | 87710167 |
| 1986691 | 33792 | `754f6a6fd0d996236cf553ef5c3c24513274b0db024cb6833a7419b08d55dd68` | `630e946950fe459f5e48872b01a36e6dfc319cf9027e7b98156150bb6e2c30f6` | 88531597 |
| 1996435 | 27830 | `f54179645d3c3f308a7094086283277f2a7c99da5f3919302e622cbd82f9d065` | `f42764d8bde290e8f738fa21141cadbed75408314b0b337bbf1d5a3444540a02` | 88634016 |
| 1996436 | 32859 | `4e8999668a79fccd43f01e5538d7595b4614ec6061d648b831a96951e495c78a` | `fab9d331e06f3042c83ac17798901b49bb259c99a8f3b319cd0146263cde65e7` | 88945845 |
| 2006229 | 28213 | `87386df74b45eb7ccac80742c603763146cb2b61f47561122355fe246d8795eb` | `3ee193ba01f1fe2cbce087eca8a881c21b8b0ea3485ae6c3d7e32e8b2f51e738` | 90078007 |
| 2006363 | 33294 | `26d4068baf7454d1e066b6e70715da6c7ac016b14963a3bfa3ed99ed7c3aba79` | `61dfdbd83f8e654127b249b8503f062338c14ec0c9e65404bcf70fb7c1346bd4` | 90591887 |
| 2007448 | 32670 | `434b31c032656be4a89e7042eadd442d4dfb468e4bfa87ce188102f314262873` | `12d00d6e4257218812df6e4c4263c49387ba0313a83ff8d826c4416828f9c798` | 90025383 |
| 2007721 | 33745 | `0ed112bc955eb341bc25005f9a7bb3fdf040223c8e1765646225c47e974b6139` | `fea913b8d4cbde8d85c6bdf5f1a4b3fd203b78227e976a171c8ab0946705d378` | 92872706 |
| 2010085 | 33744 | `3222413d358251e1ac1cdde1f5ee2fd126b0d9cc3470c2aa1bb07177a09ef24d` | `04562d9754b2977c80430535e9b5733426bc4ce910db56fe7a3760876211ac5a` | 92516156 |
| 2011166 | 28420 | `6b381b8bd338859c394c1992da137436e2e09cd609a81ac94d5f5f941d35d1bc` | `8ec2937050930d87e4f52b2d65515f70ef8edd0ae2814bf40155c4448133390e` | 87441570 |
| 2013725 | 27899 | `c8b9372fbd2e79ddcbb859b51b5086111ed7f3cd84ca0b457091c7d0e5209df3` | `13eb83329814ed5f5d73da8f8ab5c5979d6c8a7858e89e28a7fa8072f91fb250` | 96059074 |
| 2015213 | 27937 | `300342194bf3dcd9fe356ed30df26fd0ee6e8caeb8ce5d8cfd27cf90cd995dff` | `413990d0024d84856ce1f2a16866b8887472c0cea22c61caef0d1f46505a609e` | 102030769 |
| 2016236 | 33791 | `93ccf67cead82def1acda87d3cf550fd42f96cb0e1adbff9eeb8824077980495` | `d78555f9dfd7d1ce9de38066d3c98e6d54417c6d45d73b1f1ce7e26f07263d8f` | 94737872 |
| 2017461 | 28545 | `db27759bf734dc8e3d9e56f047965cc7c74833bc3d0345ee3821ab97681ce4b9` | `59cfa5588efee041da439f44df5b5b92f2b7305571dc831164e3d05f7415787a` | 89543442 |

### 2.4 离线状态与复算缺口

- 现盘：`data/matches/<id>/` 下有 `*_match.json`、`*_dynamic_events.csv`、
  `*_phases_of_play.csv`，以及 **3 行 LFS 指针** `*_tracking_extrapolated.jsonl`。
- **下载状态（2026-12-06，已完成并落盘）**：20 场 tracking 实体在
  `.scratch/tracking-data/skillcorner/tracking`（真实目录；`.scratch` 仍 gitignored）。
  实际文件 **20/20**、合计 **1,823,448,331 B**（与 §2.3 的 LFS size 总和一致），
  0 个 `.part`。**本任务未重复下载**。
- **校验方式**：逐场按 LFS 指针的精确 `size` 与 `sha256`（`oid`）验证实体；
  摘要文件 `/tmp/skillcorner-download-summary.json`：`n=20`、`failed=[]`、`bad=[]`。
- **已离线可复算**：`node tools/convert-skillcorner-to-frames.mjs` 可把 20 场转成 viewer
  帧序列；`tools/benchmark-baseline.mjs` 的 SkillCorner 侧（`primary: true`）也可重生成。
  转换器 sha256：`92c1aae0f999f7cc5611580a98841123f410b5c34ba09a4846d2a5e218dc8a14`。
  （本任务只更新数据前置，**未重跑转换/未重生成 baseline**。）
- **持久性 caveat**：实体已落盘于 `.scratch`（gitignored，不随仓库分发）；若清理/迁移/
  换机导致丢失，**按同一 fetch 命令重下**（`node tools/fetch-tracking-data.mjs
  --dataset skillcorner-opendata`）并重新按 LFS size+sha256 校验。重建帧序列需另跑
  §2.5 的转换命令。
- 历史记录：下载前 `node tools/fetch-tracking-data.mjs --check` 报 0/0 场完整；
  `node tools/benchmark-baseline.mjs --out /tmp/...` 因缺 SkillCorner 帧序列 **exit 1**。
  该阻断在下载+校验后解除（当前已落盘）。

### 2.5 完整重基线链路验证（2026-12-05）

> 性质：**本机实测**，证明 S8b 可用 `node tools/benchmark-baseline.mjs` 完整重生成；
> 数据链路无阻塞。证据文件：`/tmp/skillcorner-convert-timing.json`、
> `/tmp/baseline-v11-regen.json`、`/tmp/baseline-compare.json`、
> `/tmp/baseline-compare-table.txt`。

**转换（20 场）**

- `node tools/convert-skillcorner-to-frames.mjs` 逐场：**20/20 成功、0 失败**；
  **161.9 s（161,854 ms）**；**439,437 帧**、**425.0 MB**（424,995,170 B）。
- 输出（2026-12-05 验证时）`/dev/shm/pitch-skillcorner/frames/skillcorner-<id>.json`；
  `viewer/data/` 下 20 个 `skillcorner-<id>.json` 符号链接当时均可解析。
  ⚠ 会话重启后 `/dev/shm` 帧序列已丢失，当前这些符号链接悬空；tracking 实体已落盘
  `.scratch`，重跑上面的转换命令即可重建 frames（本任务未重跑）。

**基线重生成与对比**

- `node tools/benchmark-baseline.mjs --out /tmp/baseline-v11-regen.json`：**47.6 s**，
  产物 **106,457 B**（与入库 `viewer/data/benchmark-baseline.json` 同字节数）。
- 与入库基线逐叶子对比（`/tmp/baseline-compare.json`，共 **2,539** 个叶子）：
  - **2,537 逐位相同**；0 tolerance-equal；0 missing；**2 项不同**（见下）。
  - 覆盖：Metrica **2 场 / 13 窗**、SkillCorner **20 场 / 139 窗**（含 `1953632`
    `not_started` **7 窗**）、引擎 **30 窗**、**225 项指标行**（`avg/min/max/n`）全部零差异。
- **仅 2 项不同**：`engineFingerprint.wasmSha256`（`f6a9f9…` → `96914d…`）与
  `engineFingerprint.sourceSha256`（`26417d…` → `7fb717…`）。原因是当前 worktree 已有
  S0/S1 未提交改动；**引擎侧指标仍逐位相同**。把这两个字段恢复为入库值后，重生成文件
  与入库文件**逐字节一致**。
- **结论**：S8b 可用 `node tools/benchmark-baseline.mjs` 完整重生成；数据链路无阻塞。
  当前 worktree 的引擎指纹差异属预期，不是数据/指标差异。

## 3. 与已入库基线的衔接

`viewer/data/benchmark-baseline.json`（**tracked**）当前存在的身份：

| 字段 | 值 |
|---|---|
| 字节 / sha256 | 106,457 B / `5208eea3163fb6d5884c944d98cd61b79d9d3edac9743fef08d519c9c4b8ea79` |
| `primaryDataset` | `skillcorner` |
| `datasets` | `metrica`, `skillcorner` |
| `engineFingerprint.sourceSha256` | `26417dcc64dd04c28802a26c233055e47b76779ace62aa2752b3693fe8a454af`（= `de239d1` 的 `engine/src/lib.rs`） |
| `engineFingerprint.wasmSha256` | `f6a9f9ec7a5effaa3b3df6d68e380263f308e7c86e54ad09ea5febb9760ec92f` |
| 转换器指纹 | `convert-tracking-to-frames.mjs` / `convert-skillcorner-to-frames.mjs` 与当前文件 sha256 一致（见 §1.3/§2.4） |

SkillCorner 实体已离线落盘 `.scratch/tracking-data/skillcorner/tracking`（20/20、
size+sha256 校验）：**可以**用 Metrica 2 场跑 `ratchet`/`like-football`，也**可以**完整
重生成带 SkillCorner 20 场的 `benchmark-baseline.json`（本任务未重生成）。D7.3/D7.4
要求 C1 行为变更后重生成该基线——数据前置当前满足；若 `.scratch` 被清理/迁移，按同一
fetch 命令重下并重新校验。

## 4. 未决风险

1. **SkillCorner 实体已落盘（gitignored）**：1,823,448,331 B / 20 场已下载并按
   size+sha256 校验，位于 `.scratch/tracking-data/skillcorner/tracking`。若清理/迁移/
   换机导致丢失，按同一 fetch 命令重下并重新校验；帧序列需重跑转换。
2. **SkillCorner 上游分支是 `master` 且无 commit pin**：tarball 解包无 `.git`；未来若重新
   拉取，须用 §2.3 的 match.json sha256 / LFS oid+size 核对，防止上游漂移。
3. **Metrica 无正式许可证**：只有 README 的注明来源/负责任使用要求；仓库内不复制原始 CSV，
   只保留 gitignored 本地副本与转换产物。公开发布引擎产物时须保持来源声明。
4. **SkillCorner README 的场次数过时**：文案写 10，实际 `matches.json`/目录 20；
   以 20 为准，避免复审时误判数据缺失。
5. **转换器/工具链身份**：转换产物依赖转换器 sha256（已记录）。wasm 构建哈希依赖 Rust
   工具链（本次 1.100.1，2026-11-23 基线为 1.97.1），见 `phase0-closeout.md` 的
   事件流同一性证据；不要把 wasm 构建哈希当行为身份。
