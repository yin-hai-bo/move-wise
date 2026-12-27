# 象棋名谱库调研

## 结论

现有公开仓库已经可以提供《梅花谱》等古谱的结构化着法和大量变着。本次调研尚未找到一套同时具备**完整古谱目录、丰富的逐着人工解说、可机器读取的变着和明确的评注再分发许可**的现成数据集。

- 优先考虑 engineXQ 的古谱 JSON 数据作为名谱研习的着法底库。该项目已整理 13 部明清古谱，保留变着树并校验走法。
- 如果希望进一步保留现成的评注，象棋鱼（Chinese Chess Fish）以及 xqp 仓库中的原始 XQF 棋谱值得研究。实测《梅花谱》变着很丰富，现有评注主要集中在少数着法。正式内置前需要查明评注作者、版本及授权。
- 若逐着讲解是首版的核心要求，向「象棋记忆」项目或现代评注作品的版权方寻求合作授权，是获取优质人工解说的候选路径。也可利用古谱扫描本核对、整理原著评注。

## 数据源比较

| 候选来源 | 古谱与变着 | 人工解说 | 许可及适用性 |
|---|---|---|---|
| [kitsook/engineXQ](https://github.com/kitsook/engineXQ) | 13 部古谱、1,714 条古谱记录、完整变着树、UTF-8 JSON | 已主动剥离现代评注 | 项目 MIT，历史着法标为公版。适合作为首版的着法基础 |
| [weiyinfu/xqp](https://github.com/weiyinfu/xqp) | 约 8,557 个 XQF 文件，含《梅花谱》31 局及衍生名谱 | 实测有注释、但比例较低；其他棋谱评注质量待单独验证 | 公开仓库，未见 LICENSE；README 称数据来自网络，授权不明 |
| [zfdang/chinese-chess-fish-android](https://github.com/zfdang/chinese-chess-fish-android) | 内置 XQF 数据与变着阅读功能，包含独立古谱目录 | 支持阅读节点注释；与 xqp 的 4 个抽样《梅花谱》文件完全一致 | 仓库 MIT；其中第三方棋谱文字评注的授权来源仍需确认 |
| [jxsword/qp-corpus](https://github.com/jxsword/qp-corpus) | 8,806 个 XQF 文件、141,514 盘 PGN 对局，包含名谱 | 名谱 XQF 沿袭 xqp 数据 | 聚合仓库，未见独立数据授权 |
| [CGLemon/chinese-chess-PGN](https://github.com/CGLemon/chinese-chess-PGN) | WXF 和东萍实战对局，共约 14 万局，ICCS PGN | README 样例为线性走法 | 未确认数据许可，适合实战棋谱研究 |
| [维基文库《梅花谱》](https://zh.wikisource.org/w/index.php?title=梅花譜&oldid=2077717) | 当前仅两段走法文本，需转换 | 少量人工行内注释 | 网站文字一般适用 CC BY-SA 4.0，具体评注来源未明，覆盖有限 |
| [「象棋记忆」](https://www.shqipai.org/App/Web/HistoryCultureDetail.aspx?masterIds=20250312100741850567688308363373) | 四部名谱数字化交互电子书，同时展示原稿和电子棋谱 | 由专业象棋编辑参与整理，逐着评注及导出能力尚未确认 | 官方公共展示，未找到开放数据许可，适合联系授权 |

## 《梅花谱》实测

### xqp 与象棋鱼

xqp 的 [全局/梅花谱](https://github.com/weiyinfu/xqp/tree/7a9a02f0b52f51511513267de7b9ff31dc05e0c2/全局/梅花谱) 目录共 31 个 XQF 文件，分属六个章节，另有一个总结文本。

| 章节 | 文件数 |
|---|---:|
| 屏风马破当头炮 | 8 |
| 当头炮破转角马 | 3 |
| 当头炮破过宫炮 | 5 |
| 顺炮横车破直车 | 5 |
| 顺炮直车破横车 | 5 |
| 列手炮 | 5 |
| 合计 | 31 |

此外，仓库 [全局目录](https://github.com/weiyinfu/xqp/tree/7a9a02f0b52f51511513267de7b9ff31dc05e0c2/全局) 还包含《反梅花谱》《吴氏梅花谱》《崇本堂梅花谱》《无双品梅花谱》，以及《橘中秘》等其他古谱。

本次读取了上述 31 个原始二进制文件，按 XQF v12 的数据加密及记录格式解码，检查完整数据段，统计着法节点及附着的非空注释。统计口径参照 engineXQ 的 [XQF 解析器](https://github.com/kitsook/engineXQ/blob/main/scripts/lib/xqfParser.ts)，字节解码后的注释按 GB18030 读取，剔除首尾空白和空字符。

| 指标 | 实测值 |
|---|---:|
| 成功解析的 XQF 文件 | 31/31 |
| 着法节点总数（含全部分支） | 8,941 |
| 有注释的着法节点 | 416（4.65%） |
| 全部着法注释的字符数 | 3,907 |
| 单条最长注释 | 77 字符 |
| 存在同级后续变着标记的节点数 | 464 |
| 同时具备注释和变着的文件 | 31/31 |
| 初始局面注释 | 0 |

这里的节点数包括主线及变着中的所有着法记录，同一棋盘局面可能在不同分支反复出现；464 是同级变着标记的计数，未按完整变着线路数统计。此次只核验了二进制结构及注释数量，尚未逐步校验着法合法性和每条注释的作者及内容质量。

具体例子，《屏风马破当头炮》第 1 局有 268 个着法节点、16 个同级变着标记，但仅 4 个节点带注释，共 8 字符。即使选择注释较多的《顺炮横车破直车》第 4 局，也只有 200 个节点中的 17 个带注释，共 295 字符。可见这套数据的变化深度适合打谱，逐着讲解的覆盖面和篇幅有限。

象棋鱼同样保存了 [《梅花谱》王再越](https://github.com/zfdang/chinese-chess-fish-android/tree/c89b333dc9999742c772ff43bcb1c16d8a290853/app/src/main/assets/XQF/古谱篇/01《梅花谱》王再越) 的 XQF 文件。抽样检查了《屏风马破当头炮》第 1、5 局、《顺炮横车破直车》第 4 局、《列手炮》第 4 局，均与 xqp 的同名 XQF 文件逐字节相同。因此，仅依据象棋鱼提供的注释阅读界面，还无法认定它具备更丰富的《梅花谱》评注。其 [根目录 MIT 许可证](https://github.com/zfdang/chinese-chess-fish-android/blob/master/LICENSE) 以及 [打谱功能说明](https://github.com/zfdang/chinese-chess-fish-android#功能) 可供进一步核对。

### engineXQ

[engineXQ 的第三方许可文件](https://github.com/kitsook/engineXQ/blob/main/THIRD_PARTY_LICENSES.md#9-ming--qing-classical-xiangqi-manuals-publiclibraryclassical--public-domain--mit-source-archive) 第 9 节明确记录，古谱数据源为象棋鱼的 XQF 档案，历史作品年代为 1570–1877 年，共 1,714 条去重、校验后的记录。

收录作品包括《适情雅趣》《橘中秘》《梅花谱》《反梅花谱》《百局象棋谱》《竹香斋象戏谱》《心武残编》《自出洞来无敌手》《金鹏十八变》《梅花泉》《渊深海阔》《象局汇存》《烂柯神机》。

它具备现成的 [JSON 棋谱数据目录](https://github.com/kitsook/engineXQ/tree/main/public/library/classical) 和 [构建脚本](https://github.com/kitsook/engineXQ/blob/main/scripts/build-classical-library.ts)。构建过程读取 XQF、校验起始 FEN 和各分支合法性、去重并转换为 ICCS 着法树。解析器可读取 XQF v1–v18，明确跳过注释字节，因此能提供名谱变化体系，但无法从其导出数据恢复原始评注。

engineXQ 的许可声明将历史棋谱列为公共领域，原始 XQF 档案列为 MIT，并明确排除了现代书目及现代注释。正式采用时仍应保留来源说明及数据版本，抽样核对古谱章节和走法。

## 人工评注的候选来源

- [「象棋记忆」项目介绍](https://www.shqipai.org/App/Web/HistoryCultureDetail.aspx?masterIds=20250312100741850567688308363373) 显示，由棋牌运动管理中心发起，成都时代出版社具体执行，专业象棋编辑参与数字化，提供《适情雅趣》《橘中秘》《象棋梅花谱》《绘图百局象棋谱》四部作品。这是较值得探索合作的官方内容来源。需询问是否提供数据包/API、评注具体覆盖率以及在应用中使用的许可。
- [1936 年文明书局版《象棋梅花譜》](https://commons.wikimedia.org/wiki/File:NLC511-023031404021340-52748_象棋梅花譜.pdf) 为 207 页扫描本，页面标注作者清代王再越，扫描件标注公共领域。可作为核对古谱原文及评注的依据，需要另行检查具体版本中的增补内容和编排，扫描件本身尚无机器可读的着法树。
- [维基文库《梅花谱》](https://zh.wikisource.org/w/index.php?title=梅花譜&oldid=2077717) 网页包含人工行内评注，但仅有两段，未说明评注版本与出处，无法作为完整名谱数据。网站许可条件见其 [使用条款](https://foundation.wikimedia.org/wiki/Policy:Terms_of_Use)。
- [东萍象棋棋谱仓库](https://www.dpxq.com/hldcg/share/) 可按存在一定长度的注释或变着筛选棋谱；[Hi8 象棋棋谱](https://hi8.com/qipu/xiangqi) 提供在线古谱阅读。二者都可以作为查找、核对棋谱的入口，本次未确认开放的数据下载、评注许可和再分发权。

免费访问、仓库公开以及软件代码使用 MIT 许可证，本身不足以证明仓库收集的第三方现代书籍评注已取得再分发许可。应根据具体的数据集和评注来源取得授权，再决定应用中内置的内容。

## 与弈知的接入关系

项目目前的 [PGN Reader](../src-tauri/src/pgn.rs) 使用线性着法记录，读取注释时仅处理应用自身的 SavedAnalysis 数据，并跳过 PGN 变着。直接转成当前可读取的 PGN 会丢失用户希望研习的分支与普通评注。

如果确认采用现成古谱数据，可先以独立名谱研习模型接入 JSON 数据，至少保留书目、章节、起始 FEN、递归着法树、每个节点的文字评注及来源说明。基于该结构提供主线播放、分支选择、注释随局面同步的功能。

XQF 原始文件可用于研究和离线转换。已有的格式参考包括 [象棋鱼 XQFParser](https://github.com/zfdang/chinese-chess-fish-android/tree/master/XQFParser)（源自 [GPL-3.0 cchess](https://github.com/walker8088/cchess)）和 [engineXQ MIT TypeScript XQF 解析器](https://github.com/kitsook/engineXQ/blob/main/scripts/lib/xqfParser.ts)。如需引入人工评注，应在解析或转换时保留每个节点的评注，而不是沿用剥离评注的转换结果。

建议先用《梅花谱》验证数据结构和交互，再扩展其它书目。若采用 xqp/象棋鱼的现存注释，先确认许可。若首版必须具有丰富的人工逐着解说，还需补齐策划和授权工作。
