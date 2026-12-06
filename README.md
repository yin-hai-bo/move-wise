# 弈知 MoveWise

面向单人学习的中国象棋桌面应用，使用 Vue 3、TypeScript 和 Tauri 2（Rust）构建。目标是支持与不同难度的象棋引擎对弈，通过着法评分、意图讲解和复盘帮助用户提高棋力。

当前已实现首页、新局设置、棋盘与执棋方向、己方棋子操作、Pikafish 自动应手、三档搜索难度、真实局势评分、中文着法讲解和变化预演，以及合法着法和历史规则裁决。可以执红先走，也可以执黑让引擎先走；完整复盘和存档功能仍待实现。

## 人机对弈

从首页开始新局，选择执棋方和难度。己方始终显示在下方，可以单击选中棋子后点击高亮落点，也可以按住棋子拖动后松开落子。选中的棋子会轻微抬起；没有合法着法的棋子无法拿起，仅播放短促禁止音效。拖到无效位置松开时，棋子归位并播放禁止音效。引擎思考期间暂时禁止操作棋子，仍可返回首页。

- 引擎通过标准 UCI 接口搜索，每次发送从初始局面开始的完整着法历史。
- 所有落子（含引擎应手）都须通过 `--rules` 服务验证后才更新棋盘；胜负、将死、困毙和重复局面裁决也来自规则服务。
- 引擎异常时保留已经落定的棋局，显示错误并允许重试；不会撤销玩家已经成功走出的着法。
- 返回首页、开始新局和退出程序会取消搜索并结束相应子进程。旧棋局的响应不会写入新棋局。

这版 Pikafish 没有内置 Skill Level 或 Elo 限制选项，因此以搜索预算控制难度。引擎固定使用 1 个搜索线程、32 MiB 哈希表，单步搜索达到下面任一上限就结束：

| 难度 | 搜索深度上限 | 节点数上限 | 搜索时间上限 |
|---|---:|---:|---:|
| 入门 | 1 | 500 | 200 ms |
| 进阶 | 5 | 12,000 | 600 ms |
| 挑战 | 12 | 150,000 | 1,800 ms |

这些档位不对应固定 Elo，“入门”也不保证模拟初学者。实际棋力随局面和硬件变化；引擎启动及网络载入时间另计。

### 评分、解说与变化预演

对局右侧使用皮卡鱼实际返回的 UCI 评分和主变化线（PV），已移除人工示例及 `?preview=coach` 入口。推荐着法默认收起，先提供思考提示；点击“显示推荐着法”后可在棋盘标注，或逐步预演最多五个半回合。着法统一使用中文记谱。

分析与对弈采用不同的搜索进程和预算，不随所选对弈难度降低。每个待分析局面限制为深度 18、500,000 个节点或 1,000 ms 搜索时间，任一上限达到即结束；启动和权重载入时间另计。每次分析会复用本局缓存，并补齐目标局面之前最多两个半回合的评分，以比较双方着法前后的局势变化。

- 分数统一为己方视角：正数对你有利，负数对对手有利；100 cp 显示为 1 分。杀棋使用独立的 `M` 标识，不当作普通分数。终局显示规则裁决的胜、负或和。
- 评分条只表示相对优势，不表示胜率；优势分档及着法前后估值变化仅供学习参考，短时搜索可能改变判断。
- 中文讲解由本地模板组织，依据实际吃子、将军、过河、子力移动及引擎参考变化生成。后续走法明确写作“可能”，不把推测当成必然意图；这一版不调用外部语言模型，也不提供完整战略推理。
- 变化线的每一步都经 `--rules` 按完整历史验证，遇到规则终局即停止预演。参考变化并非双方唯一选择。
- 预演和历史回看期间棋盘仅供查看，不会提交着法或改写真实棋谱；点击“返回原局面”或“回到当前局面”恢复实战。单独显示棋盘箭头时仍可行棋。
- 分析不会阻止你操作棋子；实际落子、返回首页或开始新局会取消旧分析。结果按棋局和步数隔离，失败时显示错误并支持重新分析，不用示例值填充。

## 开发环境

当前引擎产物面向 **Windows x64（SSE2）**，以下流程在 Windows 上使用。

- Node.js 与 pnpm：安装与 `package.json` 中 Vite 等依赖兼容的版本。
- Rust 稳定工具链（MSVC）。
- Visual Studio Build Tools 的“使用 C++ 的桌面开发”组件及 Windows SDK。
- Microsoft Edge WebView2 Runtime。
- Windows PowerShell 5.1 或更新版本；`engine:prepare` 使用系统的 `powershell` 命令。
- 首次安装依赖和准备引擎时需要网络访问，包括 GitHub Releases 的附件下载地址。

## 首次运行

```powershell
git clone https://github.com/yin-hai-bo/move-wise.git
cd move-wise
pnpm install
pnpm engine:prepare
pnpm tauri dev
```

正常开发不需要克隆、修改或编译 Pikafish。只运行 `pnpm dev` 会启动前端网页，不能替代提供 Rust 棋规接口的 Tauri 桌面程序。

## 引擎资源准备

### 默认：从固定 Release 下载

在项目根目录执行：

```powershell
pnpm engine:prepare
```

脚本读取 `third_party/pikafish/engine.json` 中的下载地址和 SHA256。EXE 和源码 ZIP 来自固定的 [pikafish-rules-v1](https://github.com/yin-hai-bo/move-wise/releases/tag/pikafish-rules-v1)，NNUE 权重来自官方 Networks 发布页：

| 附件 | 用途 |
|---|---|
| `pikafish.exe` | 改造版 Windows 引擎，通过独立进程提供 `--rules` JSON 接口 |
| `Pikafish-source.zip` | 与该引擎对应的完整源码、构建说明和回归测试 |
| `pikafish.nnue` | UCI 搜索使用的官方评估网络，约 50 MB，采用独立的 NNUE 许可 |

文件放入 `src-tauri/resources/pikafish/`，它们被 Git 忽略，但会作为 Tauri 资源随应用打包。完整许可证和来源说明由同目录的 `COPYING.txt`、`NNUE-LICENSE.md`、`SOURCE.md` 提供。当前按非商业开发用途接入官方权重，未经官方授权不得商用。

官方权重地址中的 `master-net` 可能由上游更新，因此我们同时锁定 `networkSha256`。上游更换文件时准备脚本会因校验失败而停止，不会自动接受新权重；需要核对引擎兼容性及许可后人工升级清单。

准备过程如下：

1. 检查本地三个文件的 SHA256；全部匹配时直接结束，无需访问网络。
2. 只下载缺失或校验不匹配的文件，先保存到临时目录。
3. 所有待下载文件校验通过后，再复制到资源目录。
4. 下载、HTTP 请求或校验失败时返回非零退出码，不用未验证的下载内容覆盖现有资源，并清理临时下载文件。

准备成功后，启动应用本身不需要联网下载引擎。缺少文件时 Rust 构建会提示先运行准备命令；开发和打包流程不会自动下载。

### 可选：从本地 Pikafish 仓库准备

需要开发引擎时，先按照 [补丁恢复说明](third_party/pikafish/README.md) 恢复源码，并在引擎仓库按照 `MOVEWISE_RULES.md` 构建，然后显式指定路径：

```powershell
pnpm engine:prepare -EngineRepository "C:\dev\Pikafish"
```

此模式从本地仓库准备 EXE 和源码 ZIP，不自动安装工具或编译；NNUE 权重仍按清单下载或复用。它会验证：

- 源码 `HEAD` 的 Git tree 与清单中的 `sourceTree` 一致。
- 已跟踪的源码没有未提交修改。
- `src/pikafish.exe` 存在，且 SHA256 与 `binarySha256` 一致。

验证后复制 EXE，并通过 `git archive` 从该源码提交生成完整源码 ZIP。补丁恢复后的提交编号可以不同，只要源码树相同即可。由于提交元数据可能变化，本地生成 ZIP 的字节校验值可能不同于 Release 附件；本地模式以源码树验证为准。随后再运行默认模式时，会将不匹配的 ZIP 替换为固定 Release 附件。

### 更新引擎版本

1. 修改并验证 Pikafish，重新构建，运行引擎自带回归测试。
2. 更新 `third_party/pikafish/` 中的上游基线、Git 补丁及恢复说明。
3. 准备与 EXE 对应的完整源码 ZIP，保留许可证、修改说明和构建方法。
4. 将 EXE 和完整源码 ZIP 上传到一个新的、有明确版本号的 GitHub Release。
5. 人工核对产物，更新 `engine.json` 的 `releaseUrl`、`sourceTree`、`binarySha256`、`sourceSha256`，同步更新 `SOURCE.md`。
6. 运行准备命令和测试，审核后提交清单、补丁和文档。EXE 与 ZIP 不提交到 Git。

如更换权重，还须更新 `networkUrl`、`networkSha256` 和 `NNUE-LICENSE.md`，验证新权重与引擎兼容；权重文件也不提交到 Git。引擎源代码许可不替代权重的使用许可。

不要直接覆盖旧版本附件来升级引擎，也不要把下载后计算出的新校验值自动当成可信版本。GitHub 自动生成的 MoveWise `Source code (zip)` 不包含完整 Pikafish 源码，不能替代手动上传的 `Pikafish-source.zip`。

### 常见问题

- **GitHub 无法连接或下载超时**：检查网络和代理是否能访问 GitHub 及其附件服务，随后重试。脚本支持通过 `HTTPS_PROXY` 环境变量指定代理，避免 Windows PowerShell 5.1 忽略该变量；本机回环地址不使用此代理。未设置时使用系统默认代理行为。已有匹配资源可以离线复用，也可以从可信机器取得同版本的 EXE、源码 ZIP 和权重，放入资源目录，再运行准备命令校验。
- **SHA256 不匹配**：检查 Release 附件是否被替换、下载是否完整、清单是否对应正确版本。不要为了通过检查直接修改清单中的校验值。
- **本地模式提示源码版本不一致**：按补丁说明恢复固定基线；不能只因为引擎名称相同就使用其他版本。
- **本地重新编译后 EXE 校验失败**：编译器版本、选项或构建时间可能改变二进制内容。先验证新构建，再按更新版本流程记录产物。
- **Vite 提示已有开发进程占用 1420 端口**：结束自己之前启动的开发进程后重试，避免重复启动同一个项目。

## 测试与构建

```powershell
# 前端逻辑与引擎准备脚本测试（脚本测试在 Windows 上运行）
pnpm test

# TypeScript 检查与前端构建
pnpm build

# Rust 测试，先准备引擎资源
cargo test --manifest-path src-tauri/Cargo.toml

# 构建桌面安装包，先准备引擎资源
pnpm tauri build
```

引擎准备脚本的测试使用临时目录和本地 HTTP 服务，不下载真实 Release，不修改实际引擎资源。覆盖下载成功、本地复用、损坏文件修复、校验失败、HTTP 失败和显式本地模式。

修改 Rust 后执行：

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml
```

## 目录说明

| 路径 | 内容 |
|---|---|
| `src/` | Vue 页面、组件和前端棋盘逻辑 |
| `src-tauri/` | Rust 后端、窗口配置和资源打包 |
| `scripts/prepare-pikafish.ps1` | 下载校验或从本地仓库准备引擎 |
| `third_party/pikafish/` | 引擎版本清单、修改补丁和源码恢复说明 |
| `tests/` | 前端逻辑与准备脚本测试 |

## 许可

MoveWise 自有代码使用 [MIT 许可证](LICENSE)。Pikafish 使用 GPL-3.0-or-later，通过独立进程与 MoveWise 通信。完整对应源码 ZIP 和许可证仍随应用分发。官方 NNUE 权重单独许可，未经授权不得商用；当前仅按非商业开发用途接入，详见 [第三方许可说明](THIRD_PARTY_NOTICES.md) 和 [权重许可原文](src-tauri/resources/pikafish/NNUE-LICENSE.md)。
