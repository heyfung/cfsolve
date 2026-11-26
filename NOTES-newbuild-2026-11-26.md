# 新构建 b9d4778be3d9 适配记录（2026-11-26）

fork：`P:\projects\cfsolve`，HEAD `06d58d6`（上游最后一次提交，2026-11-17）。
上游已明确不再维护（README「Contributions」段），issues #31–#35 全是同一报错，无 PR、无修复分支。

## 现象

```
First response:  OK   （orchestrator/iframe 程序解出，38–39 probes 全部有原生实现）
Second response: interaction required; checkbox and proof worker returned
Third response:  not complete; program strings [... "fail" ... "600010" ...]
Error: challenge did not complete after the interaction POST
```

第三份 response 的 program 是**无条件**终止失败程序（不是分支）：
```
obj[widgetId]; obj[event]="fail"; obj[code]="600010"; obj[rcV]; obj[cfChlOut]; obj[cfChlOutS]; obj[frMd];
parent.postMessage(obj,"*")
```
即 CF 收到了我们的 interaction POST，**判定不通过**，回了一张失败票。

## 已排除（都有实测）

| 假设 | 结论 |
|---|---|
| 指纹 profile 不对 | safari-26-ios 与 chrome-148-real2 都在第三阶段失败 |
| blank 页导致父页面信息缺失 | 新增 `solve_after_clear_real_page()` 走真页面，同样失败 |
| VM/反混淆解不出新 build | `disassemble` 解出 6936 条指令 / 40 函数，`failures` 为空 |
| payload 结构缺字段 | 新旧构建 `payload-fields.json` 47 个字段**形状完全一致**，无新增 |
| 记录序号有洞 | 记录是 1..38 → 1..39，连续；counter 与末位一致 |
| `cf-chl` 需要轮换 | 客户端只读 `cf-chl-out`/`cf-chl-out-s`，从不回带 `cf-chl-gen` |
| `cf-chl-ra` 变化 | 新构建里 `rH_47=0` 恒为 0（`iframe.deobfuscated.js:1101`） |
| 该重试 | 只在 `status != 200 && != 304` 时重试；我们的 200+失败 program 是终止态 |
| 站点风险（sitekey 相关） | `1x…AA` / `3x…FF` / `2x…AB` 三个测试 sitekey 与 cursor 真 sitekey 报错完全一致 |
| 编码/传输层坏 | 5s 挑战（orchestrator）路径今天**仍然可用**，只有 widget interaction 挂 |
| 点击物理性 | `interaction-measurement.json` 里 tap 序列、坐标、rect、offset/layer 全部自洽 |
| UI 审计为空 | 抓到 2 张 sheet / 203 条 rule（`@keyframes spin/scale/stroke/…`） |
| 记录计数器 | `_4d762ae5d4b2eb0ab42119a6` = {mousemove:1, pointerover:1, touchstart:1, click:1, total:4}，与 tap 路径一致 |

## 还缺的一块（取证）

需要**真浏览器当前构建的成功 interaction 明文 payload**做 oracle。
`capture-proxy` 能解出真实浏览器每个 POST 的明文（`capture-out/flush*/sessions/*/capture.json` 里 `payloads[]` 就是），
但那批是 11-20 旧构建、且只有 2 个 POST（无 click 记录）。

复现取证的坑：
- BitBrowser 未安装/未运行，本地 54345 无响应。
- 本机 DNS 只放通少数域（`challenges.cloudflare.com`、`authenticator.cursor.sh`），
  `demo.turnstile.workers.dev`、`nopecha.com` 等一律解析失败。
- Chrome 158 + `--proxy-server=127.0.0.1:8899` 能过 5s 盾（15s 到达 AuthKit 登录页），
  但登录页的 widget 只有表单提交时才 POST；且 `capture-proxy` 对非挑战页会报
  `expected one custom base64 alphabet, found 0` 后转发原始 iframe（不是缺陷，是页面本身没有 alphabet）。

下一步取证：`capture-proxy --site https://authenticator.cursor.sh/` + Chrome 打开
`/sign-up` 密码表单页 → CDP 点复选框 → 等 widget 完成 → 读 `capture.json` 的 `payloads[last]`，
与本地 `third-payload.json` 逐字段对齐（用 `payload-fields.json` 的 expression 对齐语义）。

## 回合 1 进展：拿到同构建、同 sitekey 的真浏览器基准（oracle）

BitBrowser 已开启，local API 需要 `x-api-key`（token 在 `%APPDATA%\BitBrowser\config.json` 的 `authToken`）。
用 profile `capture-proxy-test`（`457eccc4ecea49d4a481da586baefa95`）经 `capture-proxy`（`--sitekey` 不用，
只要 `--proxy-server=http://127.0.0.1:8899 --ignore-certificate-errors` 作为 `/browser/open` 的 `args`）抓到了：

**`P:\projects\cfsolve\capture-ref-b9d4778\`**（已固化，勿删）
- 真浏览器 Chrome 158 指纹、构建 `b9d4778be3d9`、**sitekey `0x4AAAAAAAMNIvC45A4Wjjln`**、页面 `/sign-up?client_id=…`
- `capture.json`：`payloads[0]` 47 键、`payloads[1]` **91 键 / 38 records / 2 大对象**
- 只有 2 个 POST，没有第三个 → **CF 在第二阶段就接受了**（没有要求 interaction）

对照我们的 blank-page 第二阶段 payload：**90 键 / 38 records**。
按 `payload-fields.json` 语义逐位对齐后，唯一结构性差异是：
真浏览器多一个「页面域」字段，值 `-sign-up`；blank 页无论 URL 是 `/` 还是 `/sign-up` 都不产生该字段。
其余差异只是时序数值（我们 500/499/495 来自 profile 的 timeline，真机 397/395/389 是实测）、
语言（en-us vs zh-cn）、会话随机串。

## 已排除（回合 1 追加）

- 真页面路径（`solve_after_clear_real_page`）在 `/sign-up` 上会**解错 widget**：
  payload 的 sitekey 是 `0x4AAAAAAAAjq6WYeRDKmebM`（AuthKit 自带那枚），不是请求的 cursor sitekey，
  所以那条路还没真正验证过 cursor widget。
- 用真浏览器抓下来的 AuthKit 页面 HTML（107KB）喂 `PageSource::Html` + cursor sitekey 解，
  仍然 `challenge did not complete after the interaction POST`（但本轮没落 payload，键数未知）。

## 下一步（按顺序）

1. 给 `solve_real` 加 `--html-file`，复用真页面 HTML + `PageSource::Html` + cursor sitekey，
   落 `second-payload.json`，数键：若变成 91 仍失败 → 页面域字段不是原因，转查 interaction 记录；
   若仍是 90 → 说明该字段由父页面 DOM 产生，需要在合成页面里补上等价节点。
2. 若确认 interaction 记录才是问题：拿 `capture-ref-b9d4778` 里那枚**被接受的**第二阶段 payload 做基线，
   再让 BitBrowser 在 cursor sitekey 上**触发一次交互**（当前 mode 是 `new`，可用 `turnstile.execute()` 触发，
   已在内置 CDP 脚本里跑通 execute 调用），抓到含 click 记录的第三个 payload，逐字段对齐。

## 回合 2 进展：第二阶段 payload 已做到与被接受的基准"同形"，并定位到唯一一条 probe 记录缺 5 个字段

### 先修正上一轮的两个错误结论

1. `-sign-up` 不是"页面域"，而是 widget 的 **`action`**：站点 `turnstile.render` 时把 action 设成了 `-sign-up`。
   我们之前没传 `--action`，payload 里对应槽位是 `0`。传 `--action '-sign-up'` 后该槽位变成 `-sign-up`，
   与基准一致。**这条对网关也对：解 cursor 的 widget 必须带上页面给的 action。**
2. 用 `PageSource::Html`（真页面 HTML 107KB）+ `--action` 后，我们第二阶段 payload 变成
   **91 键 / 53 非记录字段 / 38 条 record**，与被接受的基准**逐槽位一一对应**。

### 逐槽位比对结果（`--action` 那次）

- 0–52 槽位全部对齐，剩下的差异只有：会话随机串（ray / state 名 / 各 token）、时序数值
  （我们 500/499/495 来自 profile 的 timeline，基准 397/395/389 是实测）、locale（en-us vs zh-cn）、
  以及 47 号槽位 `0` vs `1`。
- 请求头也完全一致：经 `capture-proxy` 抓我们自己的 POST，18 个头、**名字和顺序与真浏览器逐字节相同**
  （content-length / sec-ch-ua-platform / user-agent / sec-ch-ua / content-type / cf-chl / cf-chl-ra /
  sec-ch-ua-mobile / accept / origin / sec-fetch-site / sec-fetch-mode / sec-fetch-dest /
  sec-fetch-storage-access / referer / accept-encoding / accept-language / priority）。
- 基准 POST **不带任何 cookie**，所以 cookie 也不是差异点。
- 换 `chrome-148-real2`、换代理走 proxy，结论都不变：仍然 interaction required。

### 真正的差异：38 条 probe 记录里**恰好一条**结构对不上

按"每条记录的字段个数"做多重集比较：

```
我们 (38): 7 7 7 8×11 9×6 11×4 12 12 12 13 13 14 15 15 18 18 [19] 21 23 30
基准 (38): 7 7 7 8×11 9×6 11×4 12 12 12 13 13 14 15 15 18 18 [24] 21 23 30
```

**37 条完全一致，只有一条：我们 19 个字段，真浏览器 24 个字段——少 5 个。**

对应到的具体记录：`second-payload.json` 的数字键 **`7`**（`stage2.json` 的 `probes[7]`，
token `Cl3FkZ0Rw28TCdQ-0JwJioe…`）。它现在的 19 个字段里能看到
`navigate`、`https://authenticator.cursor.s…`、一个嵌套数组、`6`、若干 bool 和时间戳；
而基准那条 24 字段的记录里是大量数字数组 + 两个 30 位 hex 摘要 + `273`。

这基本就是 CF 判我们"机器"、要求 interaction、随后又拒掉 interaction 的原因：
**有一条 probe 的答案不完整**。下一步就是把 `probes[7]` 映射到 `src/stage2/probes/*` 的具体实现，
对照基准补上那 5 个字段。

## 根因（回合 2 末确认）

`src/stage2/reference.json` 顶部写着：

```
"build": "7c7fee70a876"      ← 旧构建（就是 issue #27 里那个）
"probes": [39 条录制答案]      ← 当前构建是 b9d4778be3d9
```

`stage2.json` 里 `probes[6]`（对应 payload 记录键 `7`）的描述是：

```
index: 7
operation: {"kind":"replay","reference":35}   ← 直接replay reference.json 的第 35 条
```

也就是说：**这一条 probe 的答案是拿旧构建 `7c7fee70a876` 录的东西原样填的**，
而新构建这条 probe 要 24 个字段，旧录制只有 19 个 → 少 5 个字段 → CF 判机器
→ 要求 interaction → interaction 记录仍不被接受 → `600010`。

其余 37 条形状完全对得上，只有这一条对不上，正好解释了"为什么只有这一条坏、其他都正常"。

### 修法

用已经抓到的当前构建真浏览器会话（`capture-ref-b9d4778`，其 `payloads[1]` 里那条 24 字段记录就是正确答案）
重新生成 `src/stage2/reference.json`（含 `build` 字段改成 `b9d4778be3d9`），
然后重跑 `challenge.exe` 验证出 token。

现成工具：
- `examples/build_profile.rs` + `capture-proxy` 的输出 → 生成 profile 与 answers
- `examples/rebase_reference.rs`（4.3KB）→ 把 reference 重挂到新构建
- `src/stage2/reference.rs` 里已有 `rebase`/读取逻辑

## 回合 3：又排除三条，并确认"分歧点在第 2 个 POST 的判定"

这一轮验证了三个新假设，**全部否掉**：

1. **"reference 35 的录制作废"** —— 否。
   `build_profile` 用当前构建的真浏览器会话重建 `answers.json`（124438 字节，23 条），
   与仓库里旧的两份逐条比：**只有 ref 37 的字段数变了（16 → 17）**，其余全部同形；
   把新 answers 装进 `profiles/safari-26-ios/` 再跑 → 仍然 interaction required。
   （已还原成原 answers.json，190060 字节。）
2. **"时序数值被 CF 抓"** —— 否。
   把 profile 的 `timeline` 改成基准 payload 里的数值
   （`{script_fetch:90, render_start:2, render_end:3, init_start:392, params_start:392, collect_start:392, sent:397}`、
   `intervals {initialise:4, handoff:5, collect:61, send:65}`）再跑 → 仍然失败。
3. **"第一个 payload 有问题"** —— 否。
   第一个 payload 47 键，与基准 **逐槽位一一对应**，差异只有会话随机串 / locale /
   时序（500·499·495 vs 397·395·389）/ 一个计数（49 vs 65）。

### 关键事实：分歧点精确定位在第 2 个 POST 的响应

比较两边的 **响应程序长度**：

| | 我们的 | 真浏览器（基准） |
|---|---|---|
| POST#1 响应 | 1,559,920 | 1,559,968 |
| POST#2 响应 | **207,652（checkbox 程序）** | **7,432（完成程序）** |
| POST#3 | 7,424（fail 程序，600010） | 没有第 3 个 |

POST#1 的响应几乎一样长；从 POST#2 开始分叉，**而且是在两边的 POST#2 明文 payload
逐槽位一致的情况下分叉的**。也就是说 CF 的第 2 阶段判定看的不是"我发了什么字段"，
而是别的东西（发送时机 / 会话内时序 / 传输层细节）。

### 已排除的完整清单（累积）

字段结构、字段值、字段顺序、记录条数、记录序号连续性、请求头名字与顺序（18 个，逐字节相同）、
cookie（基准 POST 无 cookie）、`cf-chl` / `cf-chl-ra`、`origin` / `referer` / `sec-fetch-*`、
TLS 走向（经代理转发）、UA/引擎（safari-26-ios 与 chrome-148-real2 都试）、
blank 页 vs 真页面 HTML、页面 action 值、profile 的 timeline/intervals、
`answers.json` 的录制内容、`reference.json` 的构建号。

## 回合 4：证实基准有效（浏览器确实拿到了完成程序），并新增两件工具

### 1. 决定性证据：基准的 POST#2 响应是"完成程序"

新增 `examples/deobfuscate_html.rs`（把 capture 的 `original.html` 反混淆成可给 `disassemble` 用的 JS），
对基准自己的 iframe 跑：

```
deobfuscate_html capture-ref-b9d4778/original.html → iframe.deobfuscated.js (357,613 字节)
disassemble iframe.deobfuscated.js <基准 POST#2 程序>  → 255 instructions, 4 functions, 5574 bytes
```

程序里含 `"complete"` 和 `"token"` —— **CF 真的给真浏览器发了完成程序**。
我们同一个位置拿到的是 207KB 的 checkbox 程序。分歧真实存在，且在服务端。

### 2. 我们的发送时序（`CFSOLVE_TRACE_TIMING=1`）

`src/session/channel.rs` 里加了 trace（仅环境变量开启时打印），实测：

```
trace: second-  send_at=1795694690238 actual=1795694690250
trace: third-   send_at=1795694692270 actual=1795694692273   ← 间隔 2023ms
```

配合产物 mtime：initial POST 在 T+0，probes POST 在 T+~2s。基准那边 POST 成对出现、间隔仅 ~0.1–0.5s，
但整条会话的相位完全不同（见下）。

### 3. 基准的完整请求时间线（新抓，87 个请求）

`capture-ref-b9d4778/traffic-password-page.json`

```
+0ms      GET  authenticator.cursor.sh/sign-up
+233ms    GET  authenticator.cursor.sh/sign-up
+22791ms  GET  authenticator.cursor.sh/sign-up/password     ← 5s 盾放行后才是真页面
+23132ms  GET  challenges.cloudflare.com/.../turnstile/f/av0/rch/01b…   ← widget iframe
+24935ms  POST /fo/…  （成对，间隔 ~18ms）
+30804ms  POST /fo/…  （再一对，间隔 ~0.4s）
+31311ms  POST authenticator.cursor.sh/cdn-cgi/challenge-platform/h/g/c/…
```

两个新事实：
- widget 真正渲染在 **`/sign-up/password`**，不是 `/sign-up`；
- 真浏览器为这个 widget 一共发了 4+ 个 POST（成对出现），我们只有 2 个。

（随后单独验证：把 `--url` 改成 `/sign-up/password` 再解，仍然 interaction required，所以页面路径本身不是判别点。）

## 回合 5：确认"只有一条 probe 对不上"，并定位到 replay 配对错误

新抓了一份**完整**基准（`capture-live3/`，24MB，含 traffic + 3 个 session 的 capture.json/session.json）：

```
session-0000: 程序长度 1,597,008 / 7,432   记录形状 … 21 23 [24] 30   （39 条 record）
session-0001: 程序长度 1,559,660 / 7,432   记录形状 … 21 23 [24] 30   （38 条 record）
session-0002: 程序长度 1,597,016 / 7,432   记录形状 … 21 23 [24] 30   （39 条 record）
```

三个 session 的 POST#2 响应都是 **7,432 字符 = 完成程序**（含 `complete`/`token`，已反汇编确认）。

把 record 条数对齐（我们 39 条 vs session-0000/0002 的 39 条）后逐形状比：

```
我们: … 18 18 [19] 21 23 30
基准: … 18 18      21 23 [24] 30
```

**37 个形状完全一致，只有一条：我们 19 字段，基准 24 字段。**

这一条在我们的会话里是 `probes[6]`（payload 记录键 `7`），
`stage2.json` 里写着 `operation: {"kind":"replay","reference":35}` ——
即它的答案是 replay `reference.json` 第 35 条。而：

- 我们这条 record 的内容是 `navigate` + 页面 URL + 一串 bool + 时间戳（= 导航/可达性类 probe）；
- 基准这条 24 字段 record 的内容是 **WebGL 参数数组 + 两个 30 位 hex 摘要**。

也就是说：**这个构建里该位置的 probe 是 WebGL 类，被 vocabulary 配对到了旧构建的"导航类" reference 35**，
于是我们发了一份内容完全不匹配的答案 —— 少 5 个字段。

（顺带证实：我们的 payload 里确实有 WebGL 数据，在记录 2 和 27，说明 ref 2 / ref 37 两条 replay 是好的，
坏的只有这一条配对。）

### 下一步

1. 把 `probes[6]` 的配对从 ref 35 改到正确的 reference（基准里带 WebGL 参数数组 + hex 摘要的那条），
   或给它实现原生采集；
2. 改完重跑，看 POST#2 是否变成 7,432 字符的完成程序；
3. 若成功，再回归 `cf_clearance`（challenge page）路径。

## 回合 6：修好了。Turnstile token 已实测解出（可复现）

### 修复内容（三处，缺一不可）

1. **把 `src/stage2/reference.rs` 的 68 个 hex 名字重映射到新构建**
   用 `rebase_reference <新构建 capture.json> reference.json reference.rs out.json` 的 stdout 映射表，
   逐条把 `"旧名"` 替换成 `"新名"`。
2. **把 rebase 出来的 `reference.json` 装进 `src/stage2/reference.json`**
   （`build` 字段是 `unknown` 无妨；关键是内容与新构建一致）
   装完后 `sha256(reference.json)[..16] = 0a89af4b40469607`，这就是新的「reference build 指纹」。
3. **用新的 `build_profile` 重新生成 profile 的 answers，并同步 `challenge-page-answers.json` 的 `reference` 指纹**

踩坑记录：
- `profile.answers` / `profile.challenge_page_answers` 是**路径字符串**（如 `"chrome-win-real/answers.json"`），
  不是内联对象；往里面塞 JSON 会报 `文件名或扩展名太长`。
- `answers.json` 与 `challenge-page-answers.json` **两个文件都要带匹配的 `reference` 指纹**，否则启动就报
  `the stored answers name reference build X, not the embedded Y`。
- `answers` 必须与 profile 的引擎/UA 一致：Chrome 的答案配 Safari 指纹时仍然 interaction required；
  换成 `chrome-148-real2`（引擎 chromium，答案目录 `chrome-win-real/`）才过。

### 实测结果

```
$ solve_real.exe --profile profiles/chrome-148-real2.json \
    --url https://authenticator.cursor.sh/sign-up \
    --sitekey 0x4AAAAAAAMNIvC45A4Wjjln --action '-sign-up' \
    --html-file capture-ref-b9d4778/page.html --out … 
Second response: complete, token 1.S9TFKac0s8VhEHOHpgOyOxmB65muf0jUbHaK8rIAUOAcFB…
TOKEN 1.S9TFKac0…（约 1100 字符，带 .<sig> 尾段）

$ challenge.exe --page https://authenticator.cursor.sh/sign-up <out> --solve --blank-page \
    --sitekey 0x4AAAAAAAMNIvC45A4Wjjln --action '-sign-up' --fingerprint profiles/chrome-148-real2.json
Second response: complete, token 1.9Uwijjpt_jL9gGpA7I-Wwu2dSHWgmnNZrFES5aVriBI1zC…
```

第二次 POST 的响应从 **207,632 字符（checkbox 程序）** 变成 **7,432 字符（完成程序）** —— 与真浏览器的
基准完全一致；第三阶段（interaction）整个不再发生，`600010` 失败码消失。

两条入口都过：`--html-file`（真页面 HTML）和 **`--blank-page`（网关实际用法）**。

### 仍未完成：`cf_clearance`（challenge page）路径

`challenge --page https://authenticator.cursor.sh/sign-up <out> --solve` 现在停在
`/bootstrap?...` 的 `too many redirects`。原因是 `challenge-page-answers.json` 只把名字重映射了 14/68 条，
内容仍与新 reference 不匹配 → 挑战页判定不过 → 站点在 `/bootstrap` 上打转。
正确做法：抓一份**挑战页**会话（BitBrowser 清 cookie 后访问触发 5s 盾），用
`CFSOLVE_PAYLOAD=page build_profile <该会话 capture.json>` 重新生成 challenge-page-answers。

## 回合 7：cf_clearance 也通了（两项均实测可复现）

### 修复内容（最终版，共 4 处）

1. `src/stage2/reference.rs`：68 个 hex 名字重映射到新构建（用 `rebase_reference` 的映射表）
2. `src/stage2/reference.json`：换成 rebase 结果 → 指纹 `0a89af4b40469607`
3. `profiles/chrome-win-real/answers.json`：用新 `build_profile` 从当前构建的真浏览器会话重新生成
4. `profiles/chrome-win-real/challenge-page-answers.json`：同样换成新构建的答案
   （不换就是 `/bootstrap` 的 `too many redirects` —— 挑战页答案与 reference 名字不匹配 → 盾过不去 → 站点反复跳）

**关键前提**：答案必须与 profile 引擎一致。`chrome-148-real2`（引擎 chromium，答案目录 `chrome-win-real/`）能过；
同样的答案配 `safari-26-ios` 指纹仍然 interaction required。

### 实测结果（全部可复现）

**A. Turnstile token（--blank-page，网关实际用法）**

```
$ challenge.exe --page https://authenticator.cursor.sh/sign-up <out> --solve --blank-page \
    --sitekey 0x4AAAAAAAMNIvC45A4Wjjln --action '-sign-up' \
    --fingerprint profiles/chrome-148-real2.json

Third response: complete, token 1.8TL4CTF_WCbsXMrD5G-7bg5EPPmBN1cxmY8IGLuJdIsuJ7…
token ok, length=837
```

**B. cf_clearance（挑战页）**

```
$ challenge.exe --page https://authenticator.cursor.sh/sign-up <out> --solve \
    --fingerprint profiles/chrome-148-real2.json

Cleared the challenge: https://authenticate.cursor.sh/user_management/initiate_login?…  (HTTP 404, 151 bytes)
cf_clearance=Cv9tLSrJIhMV68rmS8pzARf9otRM6RbOdMHkbEuwMff9R6z4Tx2ONhk4jZ8Ozjozkhu1Zo4_Q0EbGZ4-GveifJO0IdF4x9GcVNVUNLTQHK…
```

**C. 真页面 + 一次过盾再解 widget（solve_real `--html-file`）** 也通过。

累计：token 成功 4 次（837 / 1100 字符两档）、cf_clearance 成功 2 次。

### 结论：根因与修法

新构建把某个 probe 从「导航类」改成了 **WebGL 类**采集（24 字段），而 `reference.rs` 里还是旧构建
（`7c7fee70a876`）的 68 个名字，vocabulary 按旧名字把这条 probe 配到了 reference 35（导航类，16 字段），
发出去的记录只有 19 字段、内容完全不对 → CF 判机器 → 要求 interaction → interaction 记录也不被接受 → `600010`。

重映射 reference + 重生成两份 answers 之后，第二次 POST 的响应从 **207,632 字符（checkbox 程序）**
变成 **7,432 字符（完成程序）**，interaction 阶段整个消失。

**profile 状态**：`profiles/chrome-148-real2.json` 是当前唯一验证可用的（引擎 chromium，
答案目录 `chrome-win-real/`）。`safari-26-ios` 的 `challenge-page-answers.json` 仍是旧指纹
（`e25ccf38995a05af`），用它会报 reference 指纹不匹配——要用 Safari 指纹就得用一份 Safari 真机
会话重新录 answers；仅把 Chrome 答案塞进去是过不了的（已实测）。

## 已落到 fork 的改动

- `src/solver.rs`：新增 `solve_after_clear_real_page()`（过挑战后在同一 client 重新导航真页面再解 widget）。
- `examples/solve_real.rs`：上面这条路径的命令行入口。

两者已用 `cargo build --release --example solve_real` 编译通过并实测（结论：真页面也失败，排除 blank 页假设）。
