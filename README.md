# 弈知 MoveWise

面向单人学习的中国象棋桌面应用，使用 Vue 3、TypeScript 和 Tauri 2（Rust）构建。目标是支持与不同难度的象棋引擎对弈，通过着法评分、意图讲解和复盘帮助用户提高棋力。

当前已实现首页、新局设置、棋盘与执棋方向、己方棋子操作，以及基于改造版 Pikafish 的合法着法和历史规则裁决。引擎自动应手、难度控制、评分讲解、复盘和存档功能仍待实现。目前选择红方后可走出己方第一步；选择黑方时会等待尚未接入的引擎先行。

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

脚本读取 `third_party/pikafish/engine.json` 中的固定下载地址和 SHA256，不跟随 `latest`。当前使用 [pikafish-rules-v1](https://github.com/yin-hai-bo/move-wise/releases/tag/pikafish-rules-v1)，下载以下两个附件：

| 附件 | 用途 |
|---|---|
| `pikafish.exe` | 改造版 Windows 引擎，通过独立进程提供 `--rules` JSON 接口 |
| `Pikafish-source.zip` | 与该引擎对应的完整源码、构建说明和回归测试 |

文件放入 `src-tauri/resources/pikafish/`，它们被 Git 忽略，但会作为 Tauri 资源随应用打包。完整许可证和来源说明分别由同目录的 `COPYING.txt`、`SOURCE.md` 提供。

准备过程如下：

1. 检查本地两个文件的 SHA256；两个文件均匹配时直接结束，无需访问网络。
2. 只下载缺失或校验不匹配的文件，先保存到临时目录。
3. 所有待下载文件校验通过后，再复制到资源目录。
4. 下载、HTTP 请求或校验失败时返回非零退出码，不用未验证的下载内容覆盖现有资源，并清理临时下载文件。

准备成功后，启动应用本身不需要联网下载引擎。缺少文件时 Rust 构建会提示先运行准备命令；开发和打包流程不会自动下载。

### 可选：从本地 Pikafish 仓库准备

需要开发引擎时，先按照 [补丁恢复说明](third_party/pikafish/README.md) 恢复源码，并在引擎仓库按照 `MOVEWISE_RULES.md` 构建，然后显式指定路径：

```powershell
pnpm engine:prepare -EngineRepository "C:\dev\Pikafish"
```

此模式不从 Release 下载，也不自动安装工具或编译。它会验证：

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

不要直接覆盖旧版本附件来升级引擎，也不要把下载后计算出的新校验值自动当成可信版本。GitHub 自动生成的 MoveWise `Source code (zip)` 不包含完整 Pikafish 源码，不能替代手动上传的 `Pikafish-source.zip`。

### 常见问题

- **GitHub 无法连接或下载超时**：检查网络和代理是否能访问 GitHub 及其附件服务，随后重试。脚本支持通过 `HTTPS_PROXY` 环境变量指定代理，避免 Windows PowerShell 5.1 忽略该变量；本机回环地址不使用此代理。未设置时使用系统默认代理行为。已有匹配资源可以离线复用，也可以从可信机器取得同版本的两个附件，放入资源目录，再运行准备命令校验。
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

MoveWise 自有代码使用 [MIT 许可证](LICENSE)。Pikafish 使用 GPL-3.0-or-later，通过独立进程与 MoveWise 通信。完整对应源码 ZIP 和许可证仍随应用分发，详见 [第三方许可说明](THIRD_PARTY_NOTICES.md)。
